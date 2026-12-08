//! Productos de una tienda: los que carga el dueño en la pantalla Productos
//! y los que se muestran en la tienda.

use domain::{Parcel, PhotoFit, Product, Variants};
use sqlx::types::Json;
use sqlx::{FromRow, PgPool};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Más que esto por tienda es seguro un error (o un abuso).
pub const MAX_PER_TENANT: i64 = 2000;

#[derive(FromRow)]
struct Row {
    id: Uuid,
    name: String,
    price_cents: i64,
    image_url: String,
    description: String,
    compare_at_cents: i64,
    in_stock: bool,
    stock: Option<i32>,
    visible: bool,
    photos: Vec<String>,
    tags: Vec<String>,
    category: String,
    subcategory: String,
    photo_fits: Json<BTreeMap<String, PhotoFit>>,
    example: bool,
    parcel: Option<Json<Parcel>>,
    variants: Json<Variants>,
    free: bool,
}

impl From<Row> for Product {
    fn from(r: Row) -> Self {
        Product {
            id: r.id.to_string(),
            name: r.name,
            price_cents: r.price_cents,
            image_url: r.image_url,
            description: r.description,
            compare_at_cents: r.compare_at_cents,
            in_stock: r.in_stock && r.stock != Some(0),
            stock: r.stock.map(|s| s.max(0) as u32),
            visible: r.visible,
            photos: r.photos,
            tags: r.tags,
            category: r.category,
            subcategory: r.subcategory,
            photo_fits: r.photo_fits.0,
            example: r.example,
            parcel: r.parcel.map(|j| j.0),
            variants: r.variants.0,
            free: r.free,
        }
    }
}

/// `SELECT … ` con todas las columnas de un producto, seguido de `rest`.
macro_rules! cols {
    () => {
        "id, name, price_cents, image_url, description, compare_at_cents, in_stock, stock, \
         visible, photos, tags, category, subcategory, photo_fits, example, parcel, variants, free "
    };
}

macro_rules! select {
    ($rest:literal) => {
        concat!("SELECT ", cols!(), $rest)
    };
}

/// Los productos visibles, el más nuevo primero (lo que ve la tienda): así
/// un producto recién cargado aparece en las grillas.
pub async fn list_visible(pool: &PgPool, tenant: Uuid) -> sqlx::Result<Vec<Product>> {
    let rows = sqlx::query_as::<_, Row>(select!(
        "FROM products WHERE tenant_id = $1 AND visible ORDER BY created_at DESC, id"
    ))
    .bind(tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

/// Lo que ven los compradores: los visibles que no son de ejemplo, el más
/// nuevo primero.
pub async fn list_for_buyers(pool: &PgPool, tenant: Uuid) -> sqlx::Result<Vec<Product>> {
    let rows = sqlx::query_as::<_, Row>(select!(
        "FROM products WHERE tenant_id = $1 AND visible AND NOT example
         ORDER BY created_at DESC, id"
    ))
    .bind(tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

macro_rules! search_sql {
    () => {
        "(cardinality($2::text[]) = 0 OR translate(lower(
                 name || ' ' || description || ' ' || array_to_string(tags, ' ')
                 || ' ' || category || ' ' || subcategory),
                 'áàäâéèëêíìïîóòöôúùüû', 'aaaaeeeeiiiioooouuuu') LIKE ALL($2::text[]))"
    };
}

/// El `WHERE` de la tienda: lo que ven los compradores (visibles, sin los de
/// ejemplo) de la tienda `$1`, con las palabras `$2`, alguna de las etiquetas
/// `$3` (vacío: todas) y la categoría `$4` y subcategoría `$5` (vacías:
/// todas). Filtra igual que `domain::passes_filter` y `passes_category`.
macro_rules! buyer_where {
    () => {
        concat!(
            "WHERE tenant_id = $1 AND visible AND NOT example AND ",
            search_sql!(),
            " AND (cardinality($3::text[]) = 0 OR tags && $3::text[])
              AND ($4 = '' OR category = $4) AND ($5 = '' OR subcategory = $5) "
        )
    };
}

/// Una página de la tienda: los agotados al final y, dentro de cada grupo,
/// el más nuevo primero (el orden de siempre de las cuadrículas), con
/// cuántos hay en total para esa búsqueda. Si la página pedida queda más
/// allá del final, devuelve la última.
pub async fn buyer_page(
    pool: &PgPool,
    tenant: Uuid,
    q: &domain::BuyerQuery,
) -> sqlx::Result<domain::BuyerPage> {
    let per_page = (q.per_page as usize).clamp(1, domain::BUYER_PAGE_MAX);
    let patterns = like_patterns(&q.query);
    let total: i64 = sqlx::query_scalar(concat!("SELECT count(*) FROM products ", buyer_where!()))
        .bind(tenant)
        .bind(&patterns)
        .bind(&q.tags)
        .bind(&q.category)
        .bind(&q.sub)
        .fetch_one(pool)
        .await?;
    let total = usize::try_from(total).unwrap_or(0);
    let last = domain::page_count(total, per_page).saturating_sub(1);
    let page = usize::try_from(q.page).unwrap_or(0).min(last);
    let rows = sqlx::query_as::<_, Row>(concat!(
        "SELECT ",
        cols!(),
        "FROM products ",
        buyer_where!(),
        "ORDER BY NOT in_stock, created_at DESC, id LIMIT $6 OFFSET $7"
    ))
    .bind(tenant)
    .bind(&patterns)
    .bind(&q.tags)
    .bind(&q.category)
    .bind(&q.sub)
    .bind(per_page as i64)
    .bind((page * per_page) as i64)
    .fetch_all(pool)
    .await?;
    Ok(domain::BuyerPage {
        products: rows.into_iter().map(Into::into).collect(),
        total,
        page: page as u32,
    })
}

/// Los productos `ids` que ven los compradores (los que ya no están o se
/// ocultaron no vienen).
pub async fn buyer_by_ids(
    pool: &PgPool,
    tenant: Uuid,
    ids: &[Uuid],
) -> sqlx::Result<Vec<Product>> {
    let rows = sqlx::query_as::<_, Row>(select!(
        "FROM products WHERE tenant_id = $1 AND visible AND NOT example AND id = ANY($2)"
    ))
    .bind(tenant)
    .bind(ids)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

#[derive(FromRow)]
struct PhotoRow {
    category: String,
    subcategory: String,
    image_url: String,
}

/// Los números de la tienda para los compradores (ver
/// [`domain::StoreCatalog`]), sin bajar los productos.
pub async fn buyer_catalog(pool: &PgPool, tenant: Uuid) -> sqlx::Result<domain::StoreCatalog> {
    let (total, max_price, max_with_cents): (i64, Option<i64>, Option<i64>) = sqlx::query_as(
        "SELECT count(*), max(price_cents),
                max(price_cents) FILTER (WHERE price_cents % 100 <> 0)
         FROM products WHERE tenant_id = $1 AND visible AND NOT example",
    )
    .bind(tenant)
    .fetch_one(pool)
    .await?;
    let pairs: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT category, subcategory, count(*) FROM products
         WHERE tenant_id = $1 AND visible AND NOT example AND category <> ''
         GROUP BY category, subcategory",
    )
    .bind(tenant)
    .fetch_all(pool)
    .await?;
    let mut categories = domain::categories_from_pairs(&pairs);
    domain::sort_categories(&mut categories);
    // La foto de la tienda, de cada categoría y de cada subcategoría: la del
    // producto más nuevo que tiene foto.
    let mut photos: Vec<domain::CategoryPhoto> = sqlx::query_as::<_, PhotoRow>(
        "SELECT '' AS category, '' AS subcategory, image_url FROM products
         WHERE tenant_id = $1 AND visible AND NOT example AND image_url <> ''
         ORDER BY created_at DESC, id LIMIT 1",
    )
    .bind(tenant)
    .fetch_all(pool)
    .await?
    .into_iter()
    .chain(
        sqlx::query_as::<_, PhotoRow>(
            "SELECT DISTINCT ON (category) category, '' AS subcategory, image_url FROM products
             WHERE tenant_id = $1 AND visible AND NOT example AND image_url <> ''
               AND category <> ''
             ORDER BY category, created_at DESC, id",
        )
        .bind(tenant)
        .fetch_all(pool)
        .await?,
    )
    .chain(
        sqlx::query_as::<_, PhotoRow>(
            "SELECT DISTINCT ON (category, subcategory) category, subcategory, image_url
             FROM products
             WHERE tenant_id = $1 AND visible AND NOT example AND image_url <> ''
               AND category <> '' AND subcategory <> ''
             ORDER BY category, subcategory, created_at DESC, id",
        )
        .bind(tenant)
        .fetch_all(pool)
        .await?,
    )
    .map(|r| domain::CategoryPhoto {
        category: r.category,
        sub: r.subcategory,
        image_url: r.image_url,
    })
    .collect();
    photos.shrink_to_fit();
    Ok(domain::StoreCatalog {
        total: usize::try_from(total).unwrap_or(0),
        max_price_cents: max_price.unwrap_or(0),
        max_price_with_cents: max_with_cents.unwrap_or(0),
        categories,
        photos,
    })
}

/// Los favoritos de `buyer` que se ven en la tienda, el último guardado
/// primero.
pub async fn list_favorites(
    pool: &PgPool,
    tenant: Uuid,
    buyer: Uuid,
) -> sqlx::Result<Vec<Product>> {
    let rows = sqlx::query_as::<_, Row>(select!(
        "FROM products WHERE tenant_id = $1 AND visible AND NOT example
           AND id IN (SELECT product_id FROM buyer_favorites WHERE buyer_id = $2)
         ORDER BY (SELECT created_at FROM buyer_favorites f
                   WHERE f.buyer_id = $2 AND f.product_id = products.id) DESC"
    ))
    .bind(tenant)
    .bind(buyer)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

/// Todos los productos, el último que se tocó primero (lo que ve el dueño).
pub async fn list_all(pool: &PgPool, tenant: Uuid) -> sqlx::Result<Vec<Product>> {
    let rows = sqlx::query_as::<_, Row>(select!(
        "FROM products WHERE tenant_id = $1 ORDER BY updated_at DESC, id"
    ))
    .bind(tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

/// El `WHERE` de la lista del panel: la tienda `$1`, las palabras de la
/// búsqueda `$2` (ya sin tildes, ver `domain::search_patterns`) y el filtro
/// `$3` (0 todos, 1 agotados, 2 pocas unidades, 3 ocultos). Busca igual que
/// `domain::product_matches`: sin mayúsculas ni tildes, todas las palabras.
macro_rules! panel_where {
    () => {
        concat!("WHERE tenant_id = $1
           AND ", search_sql!(), "
           AND CASE $3
                 WHEN 1 THEN NOT (in_stock AND COALESCE(stock, 1) <> 0)
                 WHEN 2 THEN in_stock AND stock BETWEEN 1 AND 3
                 WHEN 3 THEN NOT visible
                 ELSE true
               END ")
    };
}

/// Las palabras de la búsqueda como patrones de `LIKE` (sin los comodines
/// que el comprador haya escrito).
fn like_patterns(query: &str) -> Vec<String> {
    domain::search_patterns(query)
        .into_iter()
        .map(|w| {
            let esc = w
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            format!("%{esc}%")
        })
        .collect()
}

/// Una página de la lista del panel (la más recién tocada primero) con
/// cuántos productos hay en total para esa búsqueda y ese filtro. Si la
/// página pedida queda más allá del final, devuelve la última.
pub async fn page(
    pool: &PgPool,
    tenant: Uuid,
    q: &domain::ProductQuery,
    per_page: usize,
) -> sqlx::Result<domain::ProductPage> {
    let patterns = like_patterns(&q.query);
    let filter = match q.filter {
        domain::ProductFilter::All => 0i32,
        domain::ProductFilter::Out => 1,
        domain::ProductFilter::Few => 2,
        domain::ProductFilter::Hidden => 3,
    };
    let total: i64 = sqlx::query_scalar(concat!("SELECT count(*) FROM products ", panel_where!()))
        .bind(tenant)
        .bind(&patterns)
        .bind(filter)
        .fetch_one(pool)
        .await?;
    let total = usize::try_from(total).unwrap_or(0);
    let last = domain::page_count(total, per_page).saturating_sub(1);
    let page = usize::try_from(q.page).unwrap_or(0).min(last);
    let rows = sqlx::query_as::<_, Row>(concat!(
        "SELECT ",
        cols!(),
        "FROM products ",
        panel_where!(),
        "ORDER BY updated_at DESC, id LIMIT $4 OFFSET $5"
    ))
    .bind(tenant)
    .bind(&patterns)
    .bind(filter)
    .bind(per_page as i64)
    .bind((page * per_page) as i64)
    .fetch_all(pool)
    .await?;
    Ok(domain::ProductPage {
        products: rows.into_iter().map(Into::into).collect(),
        total,
        page: page as u32,
    })
}

#[derive(FromRow)]
struct PickRow {
    id: Uuid,
    name: String,
    image_url: String,
    tags: Vec<String>,
    category: String,
    subcategory: String,
    example: bool,
    visible: bool,
}

/// Lo mínimo de todos los productos (nombre, foto, etiquetas, categoría)
/// para las ventanas de Etiquetas y Categorías y para los números de la
/// lista. Mucho más liviano que `list_all`.
pub async fn picks(pool: &PgPool, tenant: Uuid) -> sqlx::Result<Vec<domain::ProductPick>> {
    let rows = sqlx::query_as::<_, PickRow>(
        "SELECT id, name, image_url, tags, category, subcategory, example, visible
         FROM products WHERE tenant_id = $1 ORDER BY updated_at DESC, id",
    )
    .bind(tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| domain::ProductPick {
            id: r.id.to_string(),
            name: r.name,
            image_url: r.image_url,
            tags: r.tags,
            category: r.category,
            subcategory: r.subcategory,
            example: r.example,
            visible: r.visible,
        })
        .collect())
}

/// Los productos que llevan la etiqueta `tag` (visibles o no).
pub async fn with_tag(pool: &PgPool, tenant: Uuid, tag: &str) -> sqlx::Result<Vec<Product>> {
    let rows = sqlx::query_as::<_, Row>(select!(
        "FROM products WHERE tenant_id = $1 AND tags @> ARRAY[$2]
         ORDER BY created_at, id"
    ))
    .bind(tenant)
    .bind(tag)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn get(pool: &PgPool, tenant: Uuid, id: Uuid) -> sqlx::Result<Option<Product>> {
    let row = sqlx::query_as::<_, Row>(select!("FROM products WHERE tenant_id = $1 AND id = $2"))
        .bind(tenant)
        .bind(id)
        .fetch_optional(pool)
        .await?;
    Ok(row.map(Into::into))
}

pub async fn count(pool: &PgPool, tenant: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM products WHERE tenant_id = $1")
        .bind(tenant)
        .fetch_one(pool)
        .await
}

/// Productos propios (no de ejemplo) que se ven en la tienda.
pub async fn count_real_visible(pool: &PgPool, tenant: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM products WHERE tenant_id = $1 AND visible AND NOT example",
    )
    .bind(tenant)
    .fetch_one(pool)
    .await
}

/// Cuántos productos de ejemplo quedan.
pub async fn count_examples(pool: &PgPool, tenant: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM products WHERE tenant_id = $1 AND example")
        .bind(tenant)
        .fetch_one(pool)
        .await
}

/// Borra los productos de ejemplo que quedan. Devuelve cuántos borró.
pub async fn delete_examples(pool: &PgPool, tenant: Uuid) -> sqlx::Result<u64> {
    let done = sqlx::query("DELETE FROM products WHERE tenant_id = $1 AND example")
        .bind(tenant)
        .execute(pool)
        .await?;
    Ok(done.rows_affected())
}

/// Crea un producto (ya validado con [`domain::tidy_product`]) y devuelve su id.
pub async fn create(pool: &PgPool, tenant: Uuid, p: &Product) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO products (tenant_id, name, price_cents, image_url, description,
                               compare_at_cents, in_stock, visible, photos, tags, stock,
                               photo_fits, parcel, variants, category, subcategory, free)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
         RETURNING id",
    )
    .bind(tenant)
    .bind(&p.name)
    .bind(p.price_cents)
    .bind(&p.image_url)
    .bind(&p.description)
    .bind(p.compare_at_cents)
    .bind(p.in_stock)
    .bind(p.visible)
    .bind(&p.photos)
    .bind(&p.tags)
    .bind(p.stock.map(|s| s as i32))
    .bind(Json(&p.photo_fits))
    .bind(p.parcel.map(Json))
    .bind(Json(&p.variants))
    .bind(&p.category)
    .bind(&p.subcategory)
    .bind(p.free)
    .fetch_one(pool)
    .await
}

/// Guarda los cambios de un producto. `false` si no existe en esa tienda.
pub async fn save(pool: &PgPool, tenant: Uuid, id: Uuid, p: &Product) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE products SET name = $3, price_cents = $4, image_url = $5, description = $6,
                compare_at_cents = $7, in_stock = $8, visible = $9, photos = $10, tags = $11,
                stock = $12, photo_fits = $13, parcel = $14, variants = $15, category = $16, subcategory = $17, free = $18, example = false,
                updated_at = now()
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(id)
    .bind(&p.name)
    .bind(p.price_cents)
    .bind(&p.image_url)
    .bind(&p.description)
    .bind(p.compare_at_cents)
    .bind(p.in_stock)
    .bind(p.visible)
    .bind(&p.photos)
    .bind(&p.tags)
    .bind(p.stock.map(|s| s as i32))
    .bind(Json(&p.photo_fits))
    .bind(p.parcel.map(Json))
    .bind(Json(&p.variants))
    .bind(&p.category)
    .bind(&p.subcategory)
    .bind(p.free)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn set_visible(
    pool: &PgPool,
    tenant: Uuid,
    id: Uuid,
    visible: bool,
) -> sqlx::Result<bool> {
    let done = sqlx::query(
        "UPDATE products SET visible = $3, updated_at = now() WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(id)
    .bind(visible)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn delete(pool: &PgPool, tenant: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let done = sqlx::query("DELETE FROM products WHERE tenant_id = $1 AND id = $2")
        .bind(tenant)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// Cambia las etiquetas de varios productos de una vez (desde "Etiquetas").
/// No toca `updated_at`, así la lista no se reordena.
pub async fn set_tags(
    pool: &PgPool,
    tenant: Uuid,
    changes: &[(Uuid, Vec<String>)],
) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    for (id, tags) in changes {
        sqlx::query("UPDATE products SET tags = $3 WHERE tenant_id = $1 AND id = $2")
            .bind(tenant)
            .bind(id)
            .bind(tags)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

/// Todas las etiquetas de la tienda, de la más usada a la menos usada.
/// Cambia el nombre de la categoría `cat` o, con `sub` no vacío, el de su
/// subcategoría. Si `new` ya existe, los productos se juntan con ella.
pub async fn rename_category(
    pool: &PgPool,
    tenant: Uuid,
    cat: &str,
    sub: &str,
    new: &str,
) -> sqlx::Result<()> {
    if sub.is_empty() {
        sqlx::query("UPDATE products SET category = $3 WHERE tenant_id = $1 AND category = $2")
            .bind(tenant)
            .bind(cat)
            .bind(new)
            .execute(pool)
            .await?;
    } else {
        sqlx::query(
            "UPDATE products SET subcategory = $4
             WHERE tenant_id = $1 AND category = $2 AND subcategory = $3",
        )
        .bind(tenant)
        .bind(cat)
        .bind(sub)
        .bind(new)
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// Saca la categoría `cat` (y sus subcategorías) o, con `sub` no vacío, solo
/// esa subcategoría, de todos los productos. Los productos no se borran.
pub async fn delete_category(
    pool: &PgPool,
    tenant: Uuid,
    cat: &str,
    sub: &str,
) -> sqlx::Result<()> {
    if sub.is_empty() {
        sqlx::query(
            "UPDATE products SET category = '', subcategory = '' WHERE tenant_id = $1 AND category = $2",
        )
        .bind(tenant)
        .bind(cat)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            "UPDATE products SET subcategory = ''
             WHERE tenant_id = $1 AND category = $2 AND subcategory = $3",
        )
        .bind(tenant)
        .bind(cat)
        .bind(sub)
        .execute(pool)
        .await?;
    }
    Ok(())
}

/// Las categorías de la tienda con sus subcategorías: una fila por cada
/// par (categoría, subcategoría) que usa algún producto, con cuántos.
pub async fn category_pairs(
    pool: &PgPool,
    tenant: Uuid,
) -> sqlx::Result<Vec<(String, String, i64)>> {
    sqlx::query_as(
        "SELECT category, subcategory, count(*) FROM products
         WHERE tenant_id = $1 AND category <> ''
         GROUP BY category, subcategory ORDER BY category, subcategory",
    )
    .bind(tenant)
    .fetch_all(pool)
    .await
}

pub async fn tags(pool: &PgPool, tenant: Uuid) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT t FROM products, unnest(tags) AS t
         WHERE tenant_id = $1
         GROUP BY t ORDER BY count(*) DESC, t",
    )
    .bind(tenant)
    .fetch_all(pool)
    .await
}

/// Las etiquetas de la tienda con en cuántos productos está cada una, de la
/// más usada a la menos usada.
pub async fn tag_counts(pool: &PgPool, tenant: Uuid) -> sqlx::Result<Vec<domain::TagCount>> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT t, count(*) FROM products, unnest(tags) AS t
         WHERE tenant_id = $1
         GROUP BY t ORDER BY count(*) DESC, t",
    )
    .bind(tenant)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(tag, products)| domain::TagCount { tag, products })
        .collect())
}

/// Los productos `ids` de la tienda (los que existan), para armar un pedido
/// con los precios de la base y no con los que mande el navegador.
pub async fn by_ids(pool: &PgPool, tenant: Uuid, ids: &[Uuid]) -> sqlx::Result<Vec<Product>> {
    let rows = sqlx::query_as::<_, Row>(select!(
        "FROM products WHERE tenant_id = $1 AND id = ANY($2)"
    ))
    .bind(tenant)
    .bind(ids)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

/// Productos sin stock: marcados "Sin stock" o con 0 unidades.
pub async fn out_of_stock(pool: &PgPool, tenant: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM products WHERE tenant_id = $1 AND (NOT in_stock OR stock = 0)",
    )
    .bind(tenant)
    .fetch_one(pool)
    .await
}

/// Productos visibles a los que les quedan de 1 a `max` unidades (los
/// agotados no cuentan: tienen su propio número).
pub async fn low_stock(pool: &PgPool, tenant: Uuid, max: i32) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM products
         WHERE tenant_id = $1 AND visible AND NOT example AND in_stock
           AND stock BETWEEN 1 AND $2",
    )
    .bind(tenant)
    .bind(max)
    .fetch_one(pool)
    .await
}

/// Los cuatro números de producto del Inicio del panel, en una sola consulta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct StockSummary {
    /// Propios (no de ejemplo) que se ven en la tienda.
    pub visible: i64,
    /// De ejemplo que quedan.
    pub examples: i64,
    /// Sin stock: marcados "Sin stock" o con 0 unidades.
    pub out_of_stock: i64,
    /// Visibles a los que les quedan de 1 a `low_max` unidades.
    pub low_stock: i64,
}

/// Lo mismo que [`count_real_visible`], [`count_examples`], [`out_of_stock`]
/// y [`low_stock`], pero con una sola pasada por los productos de la tienda.
pub async fn stock_summary(pool: &PgPool, tenant: Uuid, low_max: i32) -> sqlx::Result<StockSummary> {
    sqlx::query_as(
        "SELECT count(*) FILTER (WHERE visible AND NOT example) AS visible,
                count(*) FILTER (WHERE example) AS examples,
                count(*) FILTER (WHERE NOT in_stock OR stock = 0) AS out_of_stock,
                count(*) FILTER (WHERE visible AND NOT example AND in_stock
                                   AND stock BETWEEN 1 AND $2) AS low_stock
         FROM products WHERE tenant_id = $1",
    )
    .bind(tenant)
    .bind(low_max)
    .fetch_one(pool)
    .await
}

/// El orden de las categorías de la tienda (ver `domain::order_categories`).
pub async fn category_order(pool: &PgPool, tenant: Uuid) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar("SELECT category_order FROM tenants WHERE id = $1")
        .bind(tenant)
        .fetch_optional(pool)
        .await
        .map(Option::unwrap_or_default)
}

pub async fn set_category_order(pool: &PgPool, tenant: Uuid, order: &[String]) -> sqlx::Result<()> {
    sqlx::query("UPDATE tenants SET category_order = $2 WHERE id = $1")
        .bind(tenant)
        .bind(order)
        .execute(pool)
        .await?;
    Ok(())
}

/// Los productos tuyos (no de ejemplo) que se quedaron sin stock, el último
/// cambio primero: id, nombre y cuándo, en milisegundos desde 1970.
pub async fn out_of_stock_list(
    pool: &PgPool,
    tenant: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<(Uuid, String, f64)>> {
    sqlx::query_as(
        "SELECT id, name, (extract(epoch FROM updated_at) * 1000)::float8
         FROM products
         WHERE tenant_id = $1 AND visible AND NOT example
           AND (NOT in_stock OR stock = 0)
         ORDER BY updated_at DESC LIMIT $2",
    )
    .bind(tenant)
    .bind(limit)
    .fetch_all(pool)
    .await
}
