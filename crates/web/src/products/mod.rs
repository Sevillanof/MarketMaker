//! Productos de una tienda, en la plataforma: la lista con búsqueda y filtro
//! por etiqueta (`/tienda/:slug/productos`) y la pantalla para cargar o
//! editar uno (`/tienda/:slug/productos/:id`, `nuevo` para uno nuevo).

use domain::{PhotoFit, Product, ProductEdit, ProductSave, SaveResult, StoreProducts};
use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use std::collections::BTreeMap;

mod api;
pub use api::*;
mod list;
use list::*;
mod managers;
use managers::*;
mod form;
use form::*;

#[cfg(feature = "ssr")]
pub(crate) mod server {
    use crate::server::{internal, pool};
    use leptos::prelude::ServerFnError;

    /// La tienda `slug`, si quien entró está en su equipo (cualquier rol).
    /// `Ok(None)` si no entró.
    pub async fn owned_store(slug: &str) -> Result<Option<db::Tenant>, ServerFnError> {
        owned_store_min(slug, "editor").await
    }

    /// Como [`owned_store`], pero pide al menos el rol `min` (`editor`, `admin`
    /// u `owner`). Pedidos, entregas, cobros y cupones piden `admin`.
    pub async fn owned_store_min(
        slug: &str,
        min: &str,
    ) -> Result<Option<db::Tenant>, ServerFnError> {
        let Some(user) = crate::auth::current_user().await? else {
            return Ok(None);
        };
        let pool = pool()?;
        let tenant = db::get_tenant_by_slug(&pool, slug)
            .await
            .map_err(internal)?
            .ok_or_else(|| ServerFnError::new("Esa tienda no existe."))?;
        match db::auth::role_in(&pool, tenant.id, user.id)
            .await
            .map_err(internal)?
        {
            Some(role) if domain::role_rank(&role) >= domain::role_rank(min) => Ok(Some(tenant)),
            Some(_) => Err(ServerFnError::new(
                "Esta parte es solo para quien administra la tienda. Si la necesitás, pedile acceso a esa persona.",
            )),
            None => Err(ServerFnError::new("Tu cuenta no puede editar esta tienda.")),
        }
    }

    pub async fn require_store(slug: &str) -> Result<db::Tenant, ServerFnError> {
        require_store_min(slug, "editor").await
    }

    pub async fn require_store_min(slug: &str, min: &str) -> Result<db::Tenant, ServerFnError> {
        owned_store_min(slug, min)
            .await?
            .ok_or_else(|| ServerFnError::new("Tenés que entrar con tu cuenta."))
    }

    pub fn parse_id(id: &str) -> Result<uuid::Uuid, ServerFnError> {
        uuid::Uuid::parse_str(id).map_err(|_| ServerFnError::new("Ese producto no existe."))
    }
}

#[component]
pub(crate) fn SignInFirst(back: String) -> impl IntoView {
    view! {
        <div class="card bg-base-100 shadow-sm"><div class="card-body items-start">
            <p>"Entrá con tu cuenta para ver tu tienda."</p>
            <a class="btn btn-primary" href=format!("/entrar?volver={back}")>"Entrar"</a>
        </div></div>
    }
}

/// Si la pantalla es de teléfono (menos de 640 px, como `sm` de Tailwind).
fn is_phone() -> bool {
    window()
        .inner_width()
        .ok()
        .and_then(|w| w.as_f64())
        .is_some_and(|w| w < 640.0)
}

pub(crate) fn slug_param() -> Memo<String> {
    let params = use_params_map();
    Memo::new(move |_| params.read().get("slug").unwrap_or_default())
}

/// `/tienda/:slug/productos` y `/tienda/:slug/productos/:id`: la lista con
/// el panel rápido y, con `:id` (o `nuevo`), la ficha completa abierta.
#[component]
pub fn ProductsPage() -> impl IntoView {
    if matches!(crate::site::current_site(), domain::Site::Store(_)) {
        return view! { <crate::Home/> }.into_any();
    }
    let slug = slug_param();
    let params = use_params_map();
    let first_ficha = params.read_untracked().get("id");
    let data = Resource::new(move || slug.get(), list_store_products);
    view! {
        <leptos_meta::Title text="Productos · MarketMaker"/>
            <div class="flex w-full max-w-[1440px] flex-col gap-5 px-8 max-sm:px-4 py-8 max-sm:py-5 max-sm:pb-24">
                <Suspense fallback=|| view! { <ui::PanelSkeleton kind=ui::PanelSkeletonKind::List/> }>
                    {move || {
                        let first_ficha = first_ficha.clone();
                        Suspend::new(async move {
                            match data.await {
                                Ok(Some(list)) => view! { <ProductList slug=slug.get_untracked() data=list first_ficha/> }.into_any(),
                                Ok(None) => view! { <SignInFirst back=format!("/tienda/{}/productos", slug.get_untracked())/> }.into_any(),
                                Err(e) => view! { <div role="alert" class="alert alert-error">{error_text(&e)}</div> }.into_any(),
                            }
                        })
                    }}
                </Suspense>
            </div>
    }
    .into_any()
}
