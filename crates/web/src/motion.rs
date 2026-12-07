//! Cambiar de página sin pantallas vacías: la anterior queda a la vista hasta
//! que la nueva tiene sus datos, ahí se funden, y recién si tarda más de
//! `ui::SKELETON_AFTER` aparece el skeleton de la pantalla que viene.

use leptos::prelude::*;
use leptos::reactive::transition::AsyncTransition;
use leptos_router::{hooks::use_location, ChooseView};
use std::future::Future;

/// `true` mientras el router busca la página siguiente (ver `App`).
#[derive(Clone, Copy)]
pub struct Routing(pub RwSignal<bool>);

/// Marco recién armado: todavía no tiene una página anterior que mostrar, así
/// que la primera entra con su skeleton en vez de dejar el hueco vacío.
#[derive(Clone, Copy)]
struct FreshFrame(StoredValue<bool>);

/// Lo llama el componente que hace de marco, antes de sus hijos.
pub fn provide_frame() {
    let fresh = StoredValue::new(true);
    provide_context(FreshFrame(fresh));
    Effect::new(move |_| fresh.set_value(false));
}

/// La vista de una ruta, entregada cuando ya tiene sus datos y fundida con la
/// anterior. Toda ruta de `App` va envuelta en esto; las páginas no cambian.
#[derive(Clone)]
pub struct Smooth<V>(pub V);

impl<V: ChooseView> ChooseView for Smooth<V> {
    async fn choose(self) -> AnyView {
        // En el servidor y al hidratar no se está navegando: pasa derecho.
        let navigating = use_context::<Routing>().is_some_and(|r| r.0.get_untracked());
        let fresh = use_context::<FreshFrame>().is_some_and(|f| f.0.get_value());
        if !navigating || fresh {
            return self.0.choose().await;
        }
        let view = AsyncTransition::run(|| self.0.choose()).await;
        ui::cross_fade().await;
        view
    }

    fn preload(&self) -> impl Future<Output = ()> {
        self.0.preload()
    }
}

/// `true` si la navegación en curso ya tarda demasiado.
fn slow() -> Signal<bool> {
    match use_context::<Routing>() {
        Some(r) => ui::delayed(r.0, ui::SKELETON_AFTER),
        None => Signal::stored(false),
    }
}

/// El skeleton de las pantallas del panel (las que llevan el menú al costado).
fn panel_kind(path: &str) -> Option<ui::PanelSkeletonKind> {
    use ui::PanelSkeletonKind as K;
    let mut parts = path.trim_matches('/').split('/');
    match (parts.next()?, parts.next(), parts.next()) {
        ("cuenta", None, _) => Some(K::Account),
        ("mis-fotos", None, _) => Some(K::Photos),
        ("tienda", Some(_), page) => Some(match page {
            None => K::Home,
            Some("productos") => K::List,
            Some("pedidos") => K::Board,
            Some("ventas") => K::Delivery,
            Some("cobros") => K::Payments,
            Some("cupones") => K::Coupons,
            Some("datos") => K::StoreInfo,
            _ => return None,
        }),
        _ => None,
    }
}

/// El contenido del panel: la página actual y, si la siguiente tarda, su
/// skeleton en su lugar. El menú no se toca.
#[component]
pub fn PanelContent(children: Children) -> impl IntoView {
    let late = slow();
    let path = use_location().pathname;
    let kind = Memo::new(move |_| late.get().then(|| panel_kind(&path.get())).flatten());
    view! {
        <div class="mk-panel-in" class:hidden=move || kind.get().is_some()>{children()}</div>
        {move || kind.get().map(|kind| view! {
            <div class="flex w-full max-w-[1440px] flex-col gap-5 px-8 py-8 max-sm:px-4 max-sm:py-5">
                <ui::PanelSkeleton kind/>
            </div>
        })}
    }
}

/// Lo mismo para las páginas de una tienda, a pantalla completa.
#[component]
pub fn StoreSlow() -> impl IntoView {
    let late = slow();
    let path = use_location().pathname;
    let in_store = matches!(crate::site::current_site(), domain::Site::Store(_));
    move || {
        (in_store && late.get()).then(|| {
            view! {
                <div class="fixed inset-0 z-[70] overflow-hidden bg-base-100">
                    {store_skeleton(&path.get())}
                </div>
            }
        })
    }
}

fn store_skeleton(path: &str) -> AnyView {
    use ui::BuyerPageKind as B;
    let buyer = |kind| view! { <ui::BuyerPageSkeleton kind/> }.into_any();
    match path.trim_end_matches('/') {
        "/editor" => view! { <ui::EditorSkeleton/> }.into_any(),
        "/comprar" => view! { <ui::CheckoutSkeleton/> }.into_any(),
        "/mi-cuenta/pedidos" => buyer(B::Orders),
        "/mi-cuenta/favoritos" => buyer(B::Favorites),
        "/mi-cuenta/datos" | "/mi-cuenta/direcciones" => buyer(B::Form),
        p if p.starts_with("/mi-cuenta/pedidos/") => buyer(B::Order),
        _ => view! { <ui::PageSkeleton/> }.into_any(),
    }
}
