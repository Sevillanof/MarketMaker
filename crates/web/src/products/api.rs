//! Funciones del servidor de Productos: lista, etiquetas, categorías y guardado.

use super::*;

/// La primera página de productos de la tienda `slug` y los números de la
/// tienda. `None` si no entró con su cuenta.
#[server]
pub async fn list_store_products(slug: String) -> Result<Option<StoreProducts>, ServerFnError> {
    use crate::server::{internal, pool};
    let Some(tenant) = server::owned_store(&slug).await? else {
        return Ok(None);
    };
    let pool = pool()?;
    Ok(Some(StoreProducts {
        store_name: tenant.name,
        page: db::products::page(
            &pool,
            tenant.id,
            &domain::ProductQuery::default(),
            domain::PRODUCTS_PER_PAGE,
        )
        .await
        .map_err(internal)?,
        stats: store_stats(&pool, tenant.id).await?,
        category_order: db::products::category_order(&pool, tenant.id)
            .await
            .map_err(internal)?,
        store_url: crate::email::store_url(&slug),
    }))
}

/// Los números de la tienda (cuántos productos, etiquetas, categorías).
#[cfg(feature = "ssr")]
async fn store_stats(
    pool: &db::Pool,
    tenant: uuid::Uuid,
) -> Result<domain::ProductStats, ServerFnError> {
    let picks = db::products::picks(pool, tenant)
        .await
        .map_err(crate::server::internal)?;
    Ok(domain::ProductStats::from_picks(&picks))
}

/// Una página de la lista con su búsqueda y filtro, y los números de la
/// tienda al día. La búsqueda y el filtro los hace la base, no el navegador.
#[server(input = leptos::server_fn::codec::Json)]
pub async fn products_view(
    slug: String,
    query: domain::ProductQuery,
) -> Result<Option<(domain::ProductPage, domain::ProductStats)>, ServerFnError> {
    use crate::server::{internal, pool};
    let Some(tenant) = server::owned_store(&slug).await? else {
        return Ok(None);
    };
    let pool = pool()?;
    let page = db::products::page(&pool, tenant.id, &query, domain::PRODUCTS_PER_PAGE)
        .await
        .map_err(internal)?;
    Ok(Some((page, store_stats(&pool, tenant.id).await?)))
}

/// Lo mínimo de todos los productos, para las ventanas de Etiquetas y
/// Categorías (se pide al abrirlas).
#[server]
pub async fn product_picks(slug: String) -> Result<Vec<domain::ProductPick>, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = server::require_store(&slug).await?;
    db::products::picks(&pool()?, tenant.id)
        .await
        .map_err(internal)
}

/// Los números y los productos mínimos, como quedaron tras un cambio.
#[cfg(feature = "ssr")]
async fn saved_tags(pool: &db::Pool, tenant: uuid::Uuid) -> Result<domain::TagSave, ServerFnError> {
    let picks = db::products::picks(pool, tenant)
        .await
        .map_err(crate::server::internal)?;
    Ok(domain::TagSave::Saved {
        stats: domain::ProductStats::from_picks(&picks),
        picks,
    })
}

/// Cómo se ve la ficha del producto en la tienda `slug`: su tema, letras,
/// estilo y diseño de la ficha (lo publicado; si nunca publicó, el borrador).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct SheetLook {
    pub theme: String,
    pub style: String,
    pub modal: domain::ProductModal,
    pub store: domain::StoreInfo,
}

#[server]
pub async fn store_sheet_look(slug: String) -> Result<SheetLook, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = server::require_store(&slug).await?;
    let pool = pool()?;
    let published = db::get_published_page(&pool, tenant.id, "home")
        .await
        .map_err(internal)?
        .and_then(|p| p.doc);
    let doc = match published {
        Some(d) => Some(d),
        None => db::get_current_page(&pool, tenant.id, "home")
            .await
            .map_err(internal)?
            .and_then(|p| p.doc),
    };
    let doc = match doc {
        Some(v) => domain::parse_doc(v).map_err(internal)?,
        None => domain::PageDoc::default(),
    };
    let store = db::auth::store_info(&pool, tenant.id)
        .await
        .map_err(internal)?;
    Ok(SheetLook {
        style: format!("{}; {}", doc.typography.css_vars(), doc.style.css_vars()),
        theme: doc.theme,
        modal: doc.product_modal,
        store,
    })
}

/// Guarda una etiqueta desde "Etiquetas": la crea (`old` vacío) o la
/// renombra, y queda puesta justo en los productos `ids`.
#[server]
pub async fn save_tag(
    slug: String,
    old: String,
    name: String,
    ids: Vec<String>,
) -> Result<domain::TagSave, ServerFnError> {
    use domain::TagSave;
    let name = match domain::check_tag_name(&name) {
        Ok(n) => n,
        Err(error) => return Ok(TagSave::Invalid { error }),
    };
    retag_products(&slug, |all| {
        if name != old && all.iter().any(|p| p.tags.contains(&name)) {
            return Err(format!(
                "Ya hay una etiqueta «{name}». Elegí otro nombre o editá esa."
            ));
        }
        Ok(all
            .iter()
            .map(|p| {
                let tags = domain::retag(&p.tags, &old, &name, ids.contains(&p.id));
                (p.id.clone(), tags)
            })
            .collect())
    })
    .await
}

/// Saca la etiqueta `tag` de todos los productos.
#[server]
pub async fn delete_tag(slug: String, tag: String) -> Result<domain::TagSave, ServerFnError> {
    retag_products(&slug, |all| {
        Ok(all
            .iter()
            .map(|p| (p.id.clone(), domain::retag(&p.tags, &tag, &tag, false)))
            .collect())
    })
    .await
}

/// Cambia el nombre de una categoría (o de una subcategoría, si `sub` no
/// está vacío) en todos los productos. Devuelve cómo quedaron.
#[server]
pub async fn rename_category(
    slug: String,
    cat: String,
    sub: String,
    new: String,
) -> Result<domain::TagSave, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = server::require_store(&slug).await?;
    let new = domain::clean_category(&new);
    if new.is_empty() {
        return Ok(domain::TagSave::Invalid {
            error: "Escribí un nombre.".into(),
        });
    }
    let pool = pool()?;
    db::products::rename_category(&pool, tenant.id, &cat, &sub, &new)
        .await
        .map_err(internal)?;
    if sub.is_empty() {
        let mut order = db::products::category_order(&pool, tenant.id)
            .await
            .map_err(internal)?;
        for o in order.iter_mut().filter(|o| **o == cat) {
            o.clone_from(&new);
        }
        order.dedup();
        db::products::set_category_order(&pool, tenant.id, &order)
            .await
            .map_err(internal)?;
    }
    saved_tags(&pool, tenant.id).await
}

/// Saca una categoría (o una subcategoría) de todos los productos. Los
/// productos no se borran.
#[server]
pub async fn delete_category(
    slug: String,
    cat: String,
    sub: String,
) -> Result<domain::TagSave, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = server::require_store(&slug).await?;
    let pool = pool()?;
    db::products::delete_category(&pool, tenant.id, &cat, &sub)
        .await
        .map_err(internal)?;
    if sub.is_empty() {
        let mut order = db::products::category_order(&pool, tenant.id)
            .await
            .map_err(internal)?;
        order.retain(|o| *o != cat);
        db::products::set_category_order(&pool, tenant.id, &order)
            .await
            .map_err(internal)?;
    }
    saved_tags(&pool, tenant.id).await
}

/// Guarda el orden de las categorías (las de arriba van primero en la
/// tienda). Una categoría nueva, sin productos todavía, se crea sumándola acá.
#[server(input = leptos::server_fn::codec::Json)]
pub async fn save_category_order(
    slug: String,
    order: Vec<String>,
) -> Result<Result<Vec<String>, String>, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = server::require_store(&slug).await?;
    let mut clean: Vec<String> = Vec::new();
    for name in order.iter().map(|n| domain::clean_category(n)) {
        if name.is_empty() {
            return Ok(Err("Escribí un nombre.".into()));
        }
        if !clean
            .iter()
            .any(|c| c.to_lowercase() == name.to_lowercase())
        {
            clean.push(name);
        }
    }
    if clean.len() > 200 {
        return Ok(Err("Son demasiadas categorías.".into()));
    }
    db::products::set_category_order(&pool()?, tenant.id, &clean)
        .await
        .map_err(internal)?;
    Ok(Ok(clean))
}

/// Aplica `change` (las etiquetas nuevas de cada producto, o un problema)
/// a los productos de la tienda y devuelve cómo quedaron.
#[cfg(feature = "ssr")]
pub(super) async fn retag_products(
    slug: &str,
    change: impl FnOnce(&[Product]) -> Result<Vec<(String, Vec<String>)>, String>,
) -> Result<domain::TagSave, ServerFnError> {
    use crate::server::{internal, pool};
    use domain::TagSave;
    let tenant = server::require_store(slug).await?;
    let pool = pool()?;
    let all = db::products::list_all(&pool, tenant.id)
        .await
        .map_err(internal)?;
    let new = match change(&all) {
        Ok(n) => n,
        Err(error) => return Ok(TagSave::Invalid { error }),
    };
    let mut changes = Vec::new();
    for (p, (id, tags)) in all.iter().zip(new) {
        if p.tags != tags {
            changes.push((server::parse_id(&id)?, tags));
        }
    }
    db::products::set_tags(&pool, tenant.id, &changes)
        .await
        .map_err(internal)?;
    saved_tags(&pool, tenant.id).await
}

/// El producto `id` para editarlo (o uno vacío si `id` es `nuevo`).
#[server]
pub async fn product_to_edit(
    slug: String,
    id: String,
) -> Result<Option<ProductEdit>, ServerFnError> {
    use crate::server::{internal, pool};
    let Some(tenant) = server::owned_store(&slug).await? else {
        return Ok(None);
    };
    let pool = pool()?;
    let product = if id == "nuevo" {
        // Arranca visible: lo normal es cargarlo para venderlo. Quien quiera
        // prepararlo antes apaga "Mostrar en la tienda".
        Product::default()
    } else {
        db::products::get(&pool, tenant.id, server::parse_id(&id)?)
            .await
            .map_err(internal)?
            .ok_or_else(|| ServerFnError::new("Ese producto ya no está en la tienda."))?
    };
    Ok(Some(ProductEdit {
        store_name: tenant.name,
        product,
        store_tags: db::products::tag_counts(&pool, tenant.id)
            .await
            .map_err(internal)?,
        store_categories: domain::order_categories(
            domain::categories_from_pairs(
                &db::products::category_pairs(&pool, tenant.id)
                    .await
                    .map_err(internal)?,
            ),
            &db::products::category_order(&pool, tenant.id)
                .await
                .map_err(internal)?,
            true,
        ),
        andreani: db::andreani::account(&pool, tenant.id)
            .await
            .map_err(internal)?
            .is_some(),
        store_url: crate::email::store_url(&slug),
        published: db::get_current_page(&pool, tenant.id, "home")
            .await
            .map_err(internal)?
            .is_some_and(|p| p.published > 0),
    }))
}

/// Guarda el producto: lo crea si `id` está vacío.
#[server]
pub async fn save_product(
    slug: String,
    id: String,
    product: Product,
) -> Result<SaveResult, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = server::require_store(&slug).await?;
    let pool = pool()?;
    let mut product = product;
    let errors = domain::tidy_product(&mut product);
    if !errors.is_empty() {
        return Ok(SaveResult {
            id,
            outcome: ProductSave::Invalid { errors },
        });
    }
    if id.is_empty() {
        let count = db::products::count(&pool, tenant.id)
            .await
            .map_err(internal)?;
        if count >= db::products::MAX_PER_TENANT {
            return Ok(SaveResult {
                id,
                outcome: ProductSave::Invalid {
                    errors: vec![format!(
                        "La tienda ya tiene {count} productos, que es el máximo por ahora."
                    )],
                },
            });
        }
        let new = db::products::create(&pool, tenant.id, &product)
            .await
            .map_err(internal)?;
        return Ok(SaveResult {
            id: new.to_string(),
            outcome: ProductSave::Saved,
        });
    }
    if !db::products::save(&pool, tenant.id, server::parse_id(&id)?, &product)
        .await
        .map_err(internal)?
    {
        return Err(ServerFnError::new("Ese producto ya no está en la tienda."));
    }
    Ok(SaveResult {
        id,
        outcome: ProductSave::Saved,
    })
}

#[server]
pub async fn delete_product(slug: String, id: String) -> Result<(), ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = server::require_store(&slug).await?;
    db::products::delete(&pool()?, tenant.id, server::parse_id(&id)?)
        .await
        .map_err(internal)?;
    Ok(())
}

pub(crate) fn error_text(e: &ServerFnError) -> String {
    match e {
        ServerFnError::ServerError(m) => m.clone(),
        _ => "No pudimos conectarnos con el servidor. Revisá tu conexión y probá de nuevo.".into(),
    }
}
