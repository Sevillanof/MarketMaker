//! Comprar en la tienda: la página "Finalizar compra" (`/comprar`) y la del
//! pedido ya hecho (`/pedido/:id`).
//!
//! El comprador paga como lo ofrezca la tienda: Mercado Pago (el pedido entra
//! recién con el pago aprobado), transferencia o coordinando con la tienda
//! (el dueño marca cuando cobró).

use domain::{
    AndreaniBranch, AndreaniQuote, AndreaniService, CheckoutForm, CheckoutInfo, Delivery,
    DeliverySettings, FieldError, OrderReceipt, PageView, PlaceOrder,
};
use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use leptos_router::hooks::use_params_map;
use ui::{format_price, Image};
use widgets::Cart;

mod api;
pub use api::*;
mod state;
pub(crate) use state::*;
mod steps;
pub(crate) use steps::*;
mod receipt;
pub use receipt::*;

fn error_text(e: &ServerFnError) -> String {
    match e {
        ServerFnError::ServerError(m) => m.clone(),
        _ => "No pudimos conectarnos. Revisá tu conexión y probá de nuevo.".into(),
    }
}

/// Fondo y letras de la tienda, para que estas páginas se vean como ella.
#[component]
pub(crate) fn StoreFrame(view: PageView, children: Children) -> impl IntoView {
    let doc = view.doc;
    view! {
        <div data-theme=doc.theme.clone() data-mode="orig" class="mk-store min-h-screen bg-base-200 text-base-content"
            style=format!("{}; {}", doc.typography.css_vars(), doc.style.css_vars())>
            <widgets::StoreMode native_dark=domain::theme_base(&doc.theme).dark alt_css=doc.style.alt_css(&doc.theme)/>
            <widgets::ModeFloat/>
            <div class="mx-auto flex max-w-[1120px] flex-col gap-5 px-4 py-4">
                {children()}
            </div>
        </div>
    }
}

#[component]
pub(crate) fn StoreHeader(name: String) -> impl IntoView {
    view! {
        <header class="flex h-18 items-center rounded-box bg-base-100 px-6 shadow-sm">
            <a href="/" class="mk-h text-lg font-bold">{name}</a>
            <a href="/" class="link link-hover ml-auto text-sm text-base-content/70">"← Volver a la tienda"</a>
        </header>
    }
}

/// `/comprar` en una tienda.
#[component]
pub fn CheckoutPage() -> impl IntoView {
    if crate::site::current_site() == domain::Site::Platform {
        return view! { <crate::platform::NotAStore/> }.into_any();
    }
    let page = Resource::new(|| (), |_| crate::load_page("home".to_string()));
    let info = Resource::new(|| (), |_| load_checkout());
    view! {
        <leptos_meta::Title text="Finalizar compra"/>
        <Suspense fallback=|| view! { <ui::CheckoutSkeleton/> }>
            {move || Suspend::new(async move {
                match (page.await, info.await) {
                    (Ok(view), Ok(info)) => view! { <Checkout view info/> }.into_any(),
                    _ => view! { <crate::platform::StoreNotFound/> }.into_any(),
                }
            })}
        </Suspense>
    }
    .into_any()
}
