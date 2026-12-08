//! El panel de la plataforma: el menú al costado con el selector de tienda
//! (que envuelve Productos, Pedidos, Entregas, Cobros y Mis fotos) y el
//! Inicio de cada tienda (`/tienda/:slug`).

use crate::products::{error_text, slug_param, SignInFirst};
use crate::stores::open_store;
use domain::{OrderColumn, OrderStatus, PanelNav, PublishState, StoreOverview};
use leptos::prelude::*;

/// En qué parte del panel se está, para marcarla en el menú.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Home,
    Products,
    Orders,
    Delivery,
    Payments,
    Coupons,
    StoreInfo,
    Photos,
    /// Mi cuenta: no está en el menú, se abre desde tu nombre.
    Account,
}

impl Section {
    /// El nombre de la sección, para la barra de arriba del teléfono.
    fn title(self) -> &'static str {
        match self {
            Section::Home => "Inicio",
            Section::Products => "Productos",
            Section::Orders => "Pedidos",
            Section::Delivery => "Entregas",
            Section::Payments => "Cobros",
            Section::Coupons => "Cupones",
            Section::StoreInfo => "Datos de la tienda",
            Section::Photos => "Mis fotos",
            Section::Account => "Mi cuenta",
        }
    }
}

/// Quién entró y sus tiendas, para el menú. `None` si no entró.
#[server]
pub async fn load_panel_nav() -> Result<Option<PanelNav>, ServerFnError> {
    use crate::server::{internal, pool};
    let Some(user) = crate::auth::current_user().await? else {
        return Ok(None);
    };
    let pool = pool()?;
    let rows = db::auth::stores_for_user(&pool, user.id)
        .await
        .map_err(internal)?;
    let counts = db::orders::to_prepare_by_store(&pool, user.id)
        .await
        .map_err(internal)?;
    let stores = rows
        .into_iter()
        .map(|r| domain::NavStore {
            url: crate::stores::store_url(&r.slug),
            to_prepare: counts
                .iter()
                .find(|(s, _)| *s == r.slug)
                .map_or(0, |(_, n)| *n),
            role: r.role,
            name: r.name,
            slug: r.slug,
        })
        .collect();
    let is_admin = crate::auth::is_admin(&user.email);
    let can_create = crate::auth::may_create_stores(&user.email);
    Ok(Some(PanelNav {
        can_create,
        email: user.email,
        name: user.name,
        avatar: user.avatar_id.map(domain::avatar_url),
        stores,
        is_admin,
    }))
}

/// Los números y pendientes de la tienda `slug`. `None` si no entró.
#[server]
pub async fn load_store_overview(slug: String) -> Result<Option<StoreOverview>, ServerFnError> {
    use crate::server::{internal, pool};
    let Some(tenant) = crate::products::server::owned_store(&slug).await? else {
        return Ok(None);
    };
    let pool = pool()?;
    let page = db::get_current_page(&pool, tenant.id, "home")
        .await
        .map_err(internal)?;
    let publish = page.map_or(PublishState::Never, |p| {
        PublishState::of(p.version, p.published)
    });
    // Un editor ve el estado de la tienda, pero no las ventas ni los cobros.
    let user = crate::auth::current_user().await?;
    let is_editor = match user {
        Some(u) => {
            crate::auth::role_of(tenant.id, u.id).await?.as_deref() == Some("editor")
        }
        None => false,
    };
    if is_editor {
        return Ok(Some(StoreOverview {
            url: crate::stores::store_url(&tenant.slug),
            name: tenant.name,
            slug: tenant.slug,
            publish,
            awaiting_payment: 0,
            to_prepare: 0,
            month_orders: 0,
            month_cents: 0,
            products: db::products::count_real_visible(&pool, tenant.id)
                .await
                .map_err(internal)?,
            examples: 0,
            out_of_stock: db::products::out_of_stock(&pool, tenant.id)
                .await
                .map_err(internal)?,
            delivery_ready: false,
            mp_linked: false,
            pay_ready: false,
            recent: Vec::new(),
            restricted: true,
            low_stock: 0,
            week: domain::WeekStats::default(),
        }));
    }
    let sums = db::orders::summary(&pool, tenant.id)
        .await
        .map_err(internal)?;
    let delivery = db::orders::delivery(&pool, tenant.id)
        .await
        .map_err(internal)?;
    let mp_linked = db::mp::link(&pool, tenant.id)
        .await
        .map_err(internal)?
        .is_some();
    let options = db::orders::payment_options(&pool, tenant.id)
        .await
        .map_err(internal)?;
    let stock = db::products::stock_summary(&pool, tenant.id, domain::FEW_LEFT as i32)
        .await
        .map_err(internal)?;
    Ok(Some(StoreOverview {
        url: crate::stores::store_url(&tenant.slug),
        name: tenant.name,
        slug: tenant.slug,
        publish,
        awaiting_payment: sums.awaiting_payment,
        to_prepare: sums.to_prepare,
        month_orders: sums.month_orders,
        month_cents: sums.month_cents,
        products: stock.visible,
        examples: stock.examples,
        out_of_stock: stock.out_of_stock,
        delivery_ready: (delivery.pickup_enabled || delivery.shipping_enabled)
            && db::orders::delivery_set(&pool, tenant.id)
                .await
                .map_err(internal)?,
        mp_linked,
        pay_ready: mp_linked || options.transfer || options.coordinate,
        recent: db::orders::recent(&pool, tenant.id, 5)
            .await
            .map_err(internal)?,
        restricted: false,
        low_stock: stock.low_stock,
        week: {
            let sales = db::orders::week_sales(&pool, tenant.id)
                .await
                .map_err(internal)?;
            let (visits, carts) = week_funnel(&pool, &slug).await.map_err(internal)?;
            domain::WeekStats {
                weekdays: sales.iter().map(|(d, _)| *d as u8).collect(),
                sales: sales.iter().map(|(_, c)| *c).collect(),
                visits,
                carts,
                orders: db::orders::week_orders(&pool, tenant.id)
                    .await
                    .map_err(internal)?,
                top: db::orders::top_products(&pool, tenant.id)
                    .await
                    .map_err(internal)?,
            }
        },
    }))
}

/// Lo que pasó en la tienda `slug`, para la campana: pedidos nuevos, pagos y
/// productos sin stock, lo más nuevo primero. Un editor solo ve el stock.
#[server]
pub async fn store_feed(slug: String) -> Result<Vec<domain::FeedEvent>, ServerFnError> {
    use crate::server::{internal, pool};
    use domain::{FeedEvent, FeedKind};
    let Some(tenant) = crate::products::server::owned_store_min(&slug, "editor").await? else {
        return Ok(Vec::new());
    };
    let pool = pool()?;
    let can_sell = match crate::auth::current_user().await? {
        Some(u) => crate::auth::role_of(tenant.id, u.id)
            .await?
            .is_some_and(|r| domain::role_rank(&r) >= domain::role_rank("admin")),
        None => false,
    };
    let mut events = Vec::new();
    if can_sell {
        for (number, status, who, total, at_ms) in db::orders::feed(&pool, tenant.id, 15)
            .await
            .map_err(internal)?
        {
            let paid = status == "paid";
            let who = if who.trim().is_empty() {
                "Comprador".to_string()
            } else {
                who
            };
            events.push(FeedEvent {
                key: format!("{}-{number}", if paid { "paid" } else { "order" }),
                kind: if paid { FeedKind::Paid } else { FeedKind::NewOrder },
                title: if paid {
                    format!("Pago recibido · Pedido #{number}")
                } else {
                    format!("Pedido nuevo #{number}")
                },
                body: if paid {
                    format!("{who} · {}", ui::format_price(total))
                } else {
                    format!("{who} · {} · espera el pago", ui::format_price(total))
                },
                at_ms,
                href: domain::order_link(&tenant.slug, number),
            });
        }
    }
    for (id, name, at_ms) in db::products::out_of_stock_list(&pool, tenant.id, 10)
        .await
        .map_err(internal)?
    {
        events.push(FeedEvent {
            key: format!("stock-{id}"),
            kind: FeedKind::OutOfStock,
            title: "Se agotó un producto".to_string(),
            body: name,
            at_ms,
            href: domain::product_link(&tenant.slug, &id.to_string()),
        });
    }
    events.sort_by(|a, b| b.at_ms.total_cmp(&a.at_ms));
    events.truncate(20);
    Ok(events)
}

/// Borra los productos de ejemplo que trajo la tienda nueva.
#[server]
pub async fn delete_examples(slug: String) -> Result<(), ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = crate::products::server::require_store(&slug).await?;
    db::products::delete_examples(&pool()?, tenant.id)
        .await
        .map_err(internal)?;
    Ok(())
}

/// Abre el editor de una tienda (en su propia dirección, con la sesión ya
/// abierta). Devuelve la acción y el error para mostrar.
#[allow(clippy::type_complexity)]
fn editor_opener() -> (
    Action<String, Result<String, ServerFnError>>,
    RwSignal<Option<String>>,
) {
    let open = Action::new(|slug: &String| open_store(slug.clone()));
    let problem = RwSignal::new(None::<String>);
    Effect::new(move |_| match open.value().get() {
        Some(Ok(url)) => crate::platform::go(&url),
        Some(Err(_)) => problem.set(Some(
            "No pudimos abrir el editor. Recargá la página y probá de nuevo.".into(),
        )),
        None => {}
    });
    (open, problem)
}

/// Si se está abriendo el editor (el skeleton se dibuja en el marco del panel,
/// fuera del menú, para cubrir toda la pantalla).
#[derive(Clone, Copy)]
struct OpeningEditor(RwSignal<bool>);

/// Avisa al marco del panel que se está abriendo el editor: se pide la
/// dirección y la página se recarga en la de la tienda, y mientras tanto se
/// muestra su skeleton a pantalla completa en vez de una espera en blanco.
#[component]
fn EditorOpening(open: Action<String, Result<String, ServerFnError>>) -> impl IntoView {
    let flag = use_context::<OpeningEditor>().map(|f| f.0);
    Effect::new(move |_| {
        let busy = open.pending().get() || matches!(open.value().get(), Some(Ok(_)));
        if let Some(flag) = flag {
            flag.set(busy);
        }
    });
}

/// Inicial de la tienda sobre un fondo de color, siempre el mismo para la
/// misma dirección.
#[component]
fn StoreMark(name: String, slug: String, #[prop(optional)] small: bool) -> impl IntoView {
    const COLORS: [&str; 6] = [
        "from-indigo-300 to-pink-300",
        "from-amber-200 to-rose-300",
        "from-emerald-200 to-sky-300",
        "from-sky-200 to-violet-300",
        "from-rose-200 to-orange-300",
        "from-lime-200 to-teal-300",
    ];
    let pick = slug.bytes().map(usize::from).sum::<usize>() % COLORS.len();
    let letter = name
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    let size = if small {
        "size-6 text-xs rounded-md"
    } else {
        "size-9 text-base rounded-lg"
    };
    view! {
        <span aria-hidden="true" class=format!(
            "grid shrink-0 place-items-center bg-gradient-to-br font-bold text-white {size} {}",
            COLORS[pick]
        )>{letter}</span>
    }
}

/// La foto de perfil de la persona, o su inicial en un círculo naranja.
#[component]
pub fn Avatar(
    letter: String,
    #[prop(into)] size: String,
    #[prop(default = None)] photo: Option<String>,
) -> impl IntoView {
    match photo {
        Some(src) => view! {
            <img src=src alt="" class=format!("shrink-0 rounded-full bg-base-200 object-cover {size}")/>
        }
        .into_any(),
        None => view! {
            <span aria-hidden="true" class=format!(
                "grid shrink-0 place-items-center rounded-full bg-gradient-to-br from-[#ffb547] to-[#ff7a59] font-bold text-white {size}"
            )>{letter}</span>
        }
        .into_any(),
    }
}

/// El último menú del panel que se cargó (se guarda en el contexto de la app).
#[derive(Clone, Copy)]
pub struct NavCache(pub RwSignal<Option<PanelNav>>);

/// En qué parte del panel está una dirección `/tienda/:slug/...`.
fn section_of(path: &str) -> Section {
    let rest = path
        .trim_start_matches("/tienda/")
        .split_once('/')
        .map_or("", |(_, r)| r);
    match rest.split('/').next().unwrap_or("") {
        "productos" => Section::Products,
        "pedidos" => Section::Orders,
        "ventas" => Section::Delivery,
        "cobros" => Section::Payments,
        "cupones" => Section::Coupons,
        "datos" => Section::StoreInfo,
        _ => Section::Home,
    }
}

/// El marco de todas las páginas de `/tienda/:slug/...`: el menú al costado se
/// arma una sola vez y queda en pantalla mientras cambia solo el contenido
/// (por eso no hay recarga ni parpadeo al tocar una opción).
#[component]
pub fn PanelLayout() -> impl IntoView {
    if matches!(crate::site::current_site(), domain::Site::Store(_)) {
        return view! { <crate::Home/> }.into_any();
    }
    let slug = slug_param();
    let location = leptos_router::hooks::use_location();
    let section = Memo::new(move |_| section_of(&location.pathname.get()));
    view! {
        <Shell slug=slug.into() section=section.into()>
            <leptos_router::components::Outlet/>
        </Shell>
    }
    .into_any()
}

/// Las páginas de una tienda en la plataforma: menú al costado y contenido.
/// (Las que no cuelgan de `/tienda/:slug`, como Mi cuenta y Mis fotos.)
#[component]
pub fn StoreShell(slug: String, section: Section, children: Children) -> impl IntoView {
    view! {
        <Shell slug=Signal::stored(slug) section=Signal::stored(section)>{children()}</Shell>
    }
}

#[component]
fn Shell(slug: Signal<String>, section: Signal<Section>, children: Children) -> impl IntoView {
    let location = leptos_router::hooks::use_location();
    let opening = RwSignal::new(false);
    provide_context(OpeningEditor(opening));
    let opening_late = ui::delayed(opening, ui::SKELETON_AFTER);
    // Los avisos se corren a la derecha del menú mientras estás en el panel.
    let notifier = ui::use_notifier();
    notifier.set_in_panel(true);
    on_cleanup(move || notifier.set_in_panel(false));
    // La campana: lo que pasó en la tienda (pedidos, pagos, stock). Se vuelve a
    // pedir al cambiar de pantalla y cada minuto, solo en el navegador.
    let feed_tick = RwSignal::new(0_u32);
    let feed = LocalResource::new(move || {
        let s = slug.get();
        _ = (feed_tick.get(), location.pathname.get());
        async move { store_feed(s).await }
    });
    Effect::new(move |_| {
        if let Some(Ok(events)) = feed.get() {
            notifier.set_feed(&slug.get_untracked(), events);
        }
    });
    Effect::new(move |_| {
        if let Ok(h) = set_interval_with_handle(
            move || feed_tick.update(|t| *t = t.wrapping_add(1)),
            std::time::Duration::from_secs(60),
        ) {
            on_cleanup(move || h.clear());
        }
    });

    // La primera página de un marco nuevo no tiene anterior que mostrar.
    crate::motion::provide_frame();
    // Los "Ver cómo" de los Primeros pasos abren la Ayuda en su película.
    provide_context(crate::help::HelpRequest(RwSignal::new(None)));
    // Se vuelve a pedir en cada cambio de página para refrescar el número de
    // pedidos por preparar; con `Transition` el menú no se vacía mientras tanto.
    let nav = Resource::new(
        move || (slug.get(), location.pathname.get()),
        |_| load_panel_nav(),
    );
    // Lo último que se supo del menú: al pasar a Mi cuenta o Mis fotos (que
    // arman su propio marco) se muestra al instante en vez de un hueco.
    let last = use_context::<NavCache>().map(|c| c.0);
    Effect::new(move |_| {
        if let (Some(last), Some(Ok(Some(n)))) = (last, nav.get()) {
            last.set(Some(n));
        }
    });
    // En pantallas chicas, al elegir una opción el menú se cierra solo.
    Effect::new(move |_| {
        location.pathname.track();
        if let Some(el) = document().get_element_by_id("mk-panel-nav") {
            use leptos::wasm_bindgen::JsCast;
            if let Ok(input) = el.dyn_into::<leptos::web_sys::HtmlInputElement>() {
                input.set_checked(false);
            }
        }
    });
    // La Whitelist se abre desde el menú de la cuenta, pero su ventana va fuera
    // del cajón del costado: ahí adentro quedaba apretada al ancho del menú.
    let whitelist = NodeRef::<leptos::html::Dialog>::new();
    let whitelist_version = RwSignal::new(0u32);
    // Reportes: otra ventana del administrador, con el número de los nuevos.
    let reports = NodeRef::<leptos::html::Dialog>::new();
    let reports_version = RwSignal::new(0u32);
    // La ventana existe solo en el navegador: se arma después de cargar la
    // página y solo para el administrador.
    let on_client = RwSignal::new(false);
    Effect::new(move |_| on_client.set(true));
    let is_admin = move || {
        on_client.get()
            && nav
                .get()
                .and_then(|r| r.ok())
                .flatten()
                .is_some_and(|n| n.is_admin)
    };
    let reports_new = LocalResource::new(move || {
        let _ = reports_version.get();
        async move {
            if is_admin() {
                crate::reports::bug_report_new().await.unwrap_or(0)
            } else {
                0
            }
        }
    });
    let reports_new = Signal::derive(move || reports_new.get().unwrap_or(0));
    view! {
        // Mientras se mira el panel, el editor se va bajando en segundo plano.
        <crate::prefetch::EditorPrefetch slug/>
        // En pantallas chicas el menú se esconde y se abre con el botón de
        // arriba (cajón de daisyUI: funciona aunque la página no cargó el JS).
        <div data-theme="light" class="drawer min-h-screen bg-base-200 text-base-content lg:drawer-open">
            <input id="mk-panel-nav" type="checkbox" class="drawer-toggle" aria-hidden="true" tabindex="-1"/>
            <div class="drawer-content min-w-0 max-sm:pb-20">
                <header class="sticky top-0 z-20 flex h-14 items-center gap-2 border-b border-base-300 bg-base-100 px-2 lg:hidden">
                    <label for="mk-panel-nav" role="button" tabindex="0" class="btn btn-ghost btn-square max-sm:size-12" aria-label="Abrir el menú"
                        on:keydown=|ev| {
                            if ev.key() == "Enter" || ev.key() == " " {
                                ev.prevent_default();
                                if let Some(el) = document().get_element_by_id("mk-panel-nav") {
                                    use leptos::wasm_bindgen::JsCast;
                                    if let Ok(input) = el.dyn_into::<leptos::web_sys::HtmlInputElement>() {
                                        input.set_checked(!input.checked());
                                    }
                                }
                            }
                        }>
                        <ui::Icon class="size-6" name="menu"/>
                    </label>
                    <a href="/" class="text-lg font-bold max-sm:hidden">"MarketMaker"</a>
                    // En el teléfono, el nombre de la sección en que estás.
                    <p class="min-w-0 truncate text-lg font-bold sm:hidden">{move || section.get().title()}</p>
                    <ui::NoticeBell id="mk-bell-mobile" class="ml-auto max-sm:size-12"/>
                </header>
                <crate::motion::PanelContent>{children()}</crate::motion::PanelContent>
            </div>
            <div class="drawer-side z-30">
                <label for="mk-panel-nav" aria-label="Cerrar el menú" class="drawer-overlay"></label>
                <aside class="sticky top-0 flex h-screen w-64 shrink-0 flex-col gap-3 border-r border-base-300 bg-base-100 p-3 max-sm:w-[min(20rem,86vw)]">
                    <div class="flex items-center justify-between pr-1">
                        <a href="/" class="px-2 pt-1 text-lg font-bold">"MarketMaker"</a>
                        <ui::NoticeBell id="mk-bell-side" class="max-lg:hidden"/>
                    </div>
                    <Transition fallback=move || match last.and_then(|l| l.get_untracked()) {
                            Some(nav) => view! { <SideNav nav slug=slug.get_untracked() section whitelist whitelist_version reports reports_version reports_new/> }.into_any(),
                            None => view! { <ui::Skeleton class="h-12 w-full"/> }.into_any(),
                        }>
                        {move || Suspend::new(async move {
                            match nav.await {
                                Ok(Some(nav)) => view! { <SideNav nav slug=slug.get_untracked() section whitelist whitelist_version reports reports_version reports_new/> }.into_any(),
                                _ => ().into_any(),
                            }
                        })}
                    </Transition>
                </aside>
            </div>
            // La pantalla del panel se queda; solo si tarda aparece el skeleton.
            <Show when=move || opening_late.get()>
                <div class="fixed inset-0 z-[60] max-sm:hidden"><ui::EditorSkeleton/></div>
                <div class="fixed inset-0 z-[60] grid place-items-center bg-base-200 sm:hidden" role="status" aria-label="Abriendo">
                    <span class="loading loading-spinner loading-lg text-primary"></span>
                </div>
            </Show>
            {move || is_admin().then(|| view! {
                <crate::whitelist::WhitelistDialog dialog=whitelist version=whitelist_version/>
                <crate::reports::ReportsDialog dialog=reports version=reports_version/>
            })}
            <crate::help::HelpButton section/>
            <crate::welcome::WelcomeTour section/>
        </div>
    }
}

#[component]
fn SideNav(
    nav: PanelNav,
    slug: String,
    section: Signal<Section>,
    whitelist: NodeRef<leptos::html::Dialog>,
    whitelist_version: RwSignal<u32>,
    reports: NodeRef<leptos::html::Dialog>,
    reports_version: RwSignal<u32>,
    reports_new: Signal<i64>,
) -> impl IntoView {
    let current = nav
        .stores
        .iter()
        .find(|s| s.slug == slug)
        .or(nav.stores.first())
        .cloned();
    // Un editor no ve pedidos, entregas, cobros ni cupones.
    let can_sell = current
        .as_ref()
        .is_some_and(|c| domain::role_rank(&c.role) >= domain::role_rank("admin"));
    let can_create = nav.can_create;
    let (open, open_problem) = editor_opener();
    let out = Action::new(|_: &()| crate::auth::sign_out());
    Effect::new(move |_| {
        if let Some(Ok(())) = out.value().get() {
            crate::platform::go("/");
        }
    });
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let is_admin = nav.is_admin;
    let menu = NodeRef::<leptos::html::Details>::new();
    let account_menu = NodeRef::<leptos::html::Details>::new();
    let open_dialog = move |_| {
        if let Some(m) = menu.get() {
            m.set_open(false);
        }
        if let Some(d) = dialog.get() {
            _ = d.show_modal();
        }
    };
    let close_dialog = Callback::new(move |_: ()| {
        if let Some(d) = dialog.get() {
            d.close();
        }
    });

    let item = move |s: Section,
                     href: String,
                     icon: &'static str,
                     label: &'static str,
                     badge: i64| {
        let on = move || s == section.get();
        view! {
            <li>
                <a href=href data-tour=label class=move || if on() { "bg-primary/15 font-semibold text-primary shadow-[inset_3px_0_0_var(--color-primary)]" } else { "focus:bg-transparent focus-visible:bg-base-200" } aria-current=move || on().then_some("page")>
                    <ui::Icon class="size-[18px]" name=icon/>
                    {label}
                    {(badge > 0).then(|| view! {
                        <span class="badge badge-primary badge-sm mk-bump ml-auto" aria-label=format!("{badge} para preparar")>{badge}</span>
                    })}
                </a>
            </li>
        }
    };

    let switcher = current.clone().map(|c| {
        let others = nav.stores.clone();
        view! {
            <details node_ref=menu class="dropdown w-full">
                <summary class="flex cursor-pointer list-none items-center gap-2.5 rounded-xl border border-base-300 p-2 hover:bg-base-200">
                    <StoreMark name=c.name.clone() slug=c.slug.clone()/>
                    <span class="min-w-0 grow">
                        <span class="block truncate font-semibold">{c.name.clone()}</span>
                        <span class="block text-xs text-base-content/60">"Cambiar de tienda"</span>
                    </span>
                    <ui::Icon class="size-[18px]" name="chevron-down"/>
                </summary>
                <ul class="dropdown-content menu z-20 mt-1 w-full rounded-box border border-base-300 bg-base-100 p-1.5 shadow-lg">
                    <li class="menu-title text-base-content/75">"Tus tiendas"</li>
                    {others.into_iter().map(|s| {
                        let on = s.slug == c.slug;
                        // Mis fotos y Mi cuenta leen la tienda una sola vez: ahí se
                        // recarga la página. Las demás cambian de tienda sin recargar.
                        let (href, external) = match section.get_untracked() {
                            Section::Photos => (format!("/mis-fotos?tienda={}", s.slug), true),
                            Section::Account => (format!("/cuenta?tienda={}", s.slug), true),
                            _ => (format!("/tienda/{}", s.slug), false),
                        };
                        view! {
                            <li><a href=href rel=external.then_some("external") class=if on { "bg-base-200 font-semibold" } else { "" }>
                                <StoreMark name=s.name.clone() slug=s.slug.clone() small=true/>
                                <span class="grow truncate">{s.name.clone()}</span>
                                {on.then(|| view! { <ui::Icon class="size-[18px]" name="check"/> })}
                            </a></li>
                        }
                    }).collect_view()}
                    {can_create.then(|| view! {
                        <li class="mt-1 border-t border-base-300 pt-1">
                            <button type="button" class="font-semibold text-primary" on:click=open_dialog>
                                <ui::Icon class="size-[18px]" name="plus"/>"Crear tienda"
                            </button>
                        </li>
                    })}
                </ul>
            </details>
        }
    });

    let s = current.clone().map(|c| c.slug).unwrap_or_default();
    let to_prepare = current.as_ref().map_or(0, |c| c.to_prepare);
    let base = format!("/tienda/{s}");
    let design_slug = s.clone();
    let initial = nav
        .name
        .chars()
        .next()
        .or(nav.email.chars().next())
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    let shown_name = if nav.name.is_empty() {
        "Mi cuenta".to_string()
    } else {
        nav.name.clone()
    };
    view! {
        {switcher}
        <EditorOpening open/>
        {move || open_problem.get().map(|e| view! { <div role="alert" class="alert alert-error text-xs">{e}</div> })}
        <nav aria-label="Tu tienda" class="grow overflow-y-auto">
            <ul class="menu mk-panel-menu w-full gap-0.5 p-0">
                {item(Section::Home, base.clone(), "home", "Inicio", 0)}
                <li>
                    <button type="button" data-tour="Diseño" disabled=move || open.pending().get()
                        on:click=move |_| { open.dispatch(design_slug.clone()); }>
                        <ui::Icon class="size-[18px]" name="pencil"/>"Diseño"
                        <span class="ml-auto text-xs text-base-content/70 max-[799px]:hidden">"Abre el editor"</span>
                        <span class="ml-auto text-xs text-base-content/70 min-[800px]:hidden">"Solo computadora"</span>
                    </button>
                </li>
                {item(Section::Products, format!("{base}/productos"), "box", "Productos", 0)}
                {can_sell.then(|| item(Section::Orders, format!("{base}/pedidos"), "bag", "Pedidos", to_prepare))}
                {can_sell.then(|| view! { <li class="menu-title mt-3 text-base-content/75">"Cómo vendés"</li> })}
                {can_sell.then(|| item(Section::Delivery, format!("{base}/ventas"), "truck", "Entregas", 0))}
                {can_sell.then(|| item(Section::Payments, format!("{base}/cobros"), "card", "Cobros", 0))}
                {can_sell.then(|| item(Section::Coupons, format!("{base}/cupones"), "ticket", "Cupones", 0))}
                {item(Section::StoreInfo, format!("{base}/datos"), "store", "Datos de la tienda", 0)}
                <li class="menu-title mt-3 text-base-content/75">"Tu cuenta"</li>
                {item(Section::Photos, format!("/mis-fotos?tienda={s}"), "photo", "Mis fotos", 0)}
            </ul>
        </nav>
        <details node_ref=account_menu class="dropdown dropdown-top w-full border-t border-base-300 pt-3">
            <summary class=move || if section.get() == Section::Account { "flex cursor-pointer list-none items-center gap-2 rounded-lg bg-base-200 p-1.5" } else { "flex cursor-pointer list-none items-center gap-2 rounded-lg p-1.5 hover:bg-base-200" }
                aria-label="Tu cuenta">
                <Avatar letter=initial.clone() size="size-8 text-sm" photo=nav.avatar.clone()/>
                <span class="flex min-w-0 grow flex-col leading-tight">
                    <span class="truncate text-sm font-semibold">{shown_name.clone()}</span>
                    <span class="truncate text-xs text-base-content/60">{nav.email.clone()}</span>
                </span>
            </summary>
            <div class="dropdown-content z-30 mb-2 w-64 rounded-2xl border border-base-300 bg-base-100 p-1.5 shadow-xl">
                <div class="mb-1 flex items-center gap-3 border-b border-base-300 px-2.5 pt-2.5 pb-3">
                    <Avatar letter=initial size="size-10 text-base" photo=nav.avatar.clone()/>
                    <div class="min-w-0">
                        <div class="truncate font-bold">{shown_name}</div>
                        <div class="truncate text-xs text-base-content/60">{nav.email.clone()}</div>
                    </div>
                </div>
                <ul class="menu w-full p-0">
                    <li><a href=format!("/cuenta?tienda={s}") class=move || if section.get() == Section::Account { "bg-base-200" } else { "" }>
                        <ui::Icon class="size-[18px] text-base-content/60" name="user"/>"Mi cuenta"
                    </a></li>
                    {is_admin.then(|| view! {
                        <li><a href="/admin/uso">
                            <ui::Icon class="size-[18px] text-base-content/60" name="chart"/>"Uso y abandono"
                        </a></li>
                    })}
                    {is_admin.then(|| view! {
                        <li><button type="button" on:click=move |_| {
                            if let Some(m) = account_menu.get() { m.set_open(false); }
                            // daisyUI mantiene abierto el menú mientras tiene el foco.
                            if let Some(el) = document().active_element() {
                                use leptos::wasm_bindgen::JsCast;
                                if let Ok(el) = el.dyn_into::<leptos::web_sys::HtmlElement>() { _ = el.blur(); }
                            }
                            crate::reports::open_reports(reports, reports_version);
                        }>
                            <ui::Icon class="size-[18px] text-base-content/60" name="flag"/>"Reportes"
                            {move || (reports_new.get() > 0).then(|| view! {
                                <span class="badge badge-error badge-soft badge-sm">{reports_new.get()}</span>
                            })}
                        </button></li>
                    })}
                    {is_admin.then(|| view! {
                        <li><button type="button" on:click=move |_| {
                            if let Some(m) = account_menu.get() { m.set_open(false); }
                            // daisyUI mantiene abierto el menú mientras tiene el foco.
                            if let Some(el) = document().active_element() {
                                use leptos::wasm_bindgen::JsCast;
                                if let Ok(el) = el.dyn_into::<leptos::web_sys::HtmlElement>() { _ = el.blur(); }
                            }
                            crate::whitelist::open_whitelist(whitelist, whitelist_version);
                        }>
                            <ui::Icon class="size-[18px] text-base-content/60" name="shield"/>"Whitelist"
                        </button></li>
                    })}
                    <li class="mt-1 border-t border-base-300 pt-1"><button type="button" on:click=move |_| { out.dispatch(()); }>
                        <ui::Icon class="size-[18px] text-base-content/60" name="log-out"/>"Salir"
                    </button></li>
                </ul>
            </div>
        </details>
        <dialog node_ref=dialog class="modal" aria-labelledby="crear-tienda-titulo">
            <div class="modal-box max-w-4xl">
                <crate::platform::NewStore first=false on_cancel=close_dialog/>
            </div>
            <form method="dialog" class="modal-backdrop"><button>"Cerrar"</button></form>
        </dialog>
    }
}

/// `/tienda/:slug`: el Inicio de la tienda.
#[component]
pub fn StoreHomePage() -> impl IntoView {
    if matches!(crate::site::current_site(), domain::Site::Store(_)) {
        return view! { <crate::Home/> }.into_any();
    }
    let slug = slug_param();
    let data = Resource::new(move || slug.get(), load_store_overview);
    view! {
        <leptos_meta::Title text="Inicio · MarketMaker"/>
            <div class="flex w-full max-w-[1440px] flex-col gap-6 px-8 py-8 max-sm:gap-4 max-sm:px-4 max-sm:pt-5 max-sm:pb-20">
                <Suspense fallback=|| view! { <ui::PanelSkeleton kind=ui::PanelSkeletonKind::Home/> }>
                    {move || Suspend::new(async move {
                        match data.await {
                            Ok(Some(o)) => view! { <Overview o/> }.into_any(),
                            Ok(None) => view! { <SignInFirst back=format!("/tienda/{}", slug.get_untracked())/> }.into_any(),
                            Err(e) => view! { <div role="alert" class="alert alert-error">{error_text(&e)}</div> }.into_any(),
                        }
                    })}
                </Suspense>
            </div>
    }
    .into_any()
}

/// Colores de las etiquetas de estado (texto oscuro, contraste AA).
const OK: &str = "bg-emerald-100 text-emerald-800";
const WARN: &str = "bg-amber-100 text-amber-800";

fn status_badge(status: OrderStatus) -> impl IntoView {
    let (label, class) = match OrderColumn::of(status) {
        Some(OrderColumn::AwaitingPayment) => ("Esperando pago", WARN),
        Some(OrderColumn::ToPrepare) => ("Para preparar", "bg-primary/10 text-primary"),
        Some(OrderColumn::Shipped) => ("Enviado", "bg-base-200 text-base-content/80"),
        Some(OrderColumn::Delivered) => ("Entregado", OK),
        None => ("Cancelado", "bg-base-200 text-base-content/60"),
    };
    view! { <span class=format!("badge badge-sm border-0 font-semibold {class}")>{label}</span> }
}

#[component]
fn Kpi(
    label: &'static str,
    value: String,
    #[prop(optional)] link: Option<(String, &'static str)>,
    #[prop(optional)] note: Option<String>,
) -> impl IntoView {
    view! {
        <div class="card border border-base-300 bg-base-100">
            <div class="card-body items-center gap-1 p-5 text-center">
                <h2 class="text-xs font-bold uppercase tracking-wide text-base-content/60">{label}</h2>
                <p class="whitespace-nowrap text-3xl font-bold tabular-nums max-sm:text-2xl">{value}</p>
                {link.map(|(href, text)| view! { <a class="link link-primary link-hover mk-hit-lg text-sm font-semibold" href=href>{text}</a> })}
                {note.map(|n| view! { <p class="text-sm text-base-content/60">{n}</p> })}
            </div>
        </div>
    }
}

/// Stock en una sola tarjeta: los que quedan con pocas unidades y los agotados.
#[component]
fn StockKpi(low: i64, out: i64, href: String) -> impl IntoView {
    view! {
        <div class="card border border-base-300 bg-base-100">
            <div class="card-body items-center gap-1 p-5 px-3 text-center">
                <h2 class="text-xs font-bold uppercase tracking-wide text-base-content/60">"Stock"</h2>
                {if low == 0 && out == 0 {
                    view! { <p class="text-3xl font-bold max-sm:text-2xl">"Todo en orden"</p> }.into_any()
                } else {
                    view! {
                        <div class="grid w-full grid-cols-[1fr_auto_1fr] items-center gap-2">
                            <div>
                                <p class="text-3xl font-bold tabular-nums text-warning-content/90 max-sm:text-2xl" class:text-base-content=low == 0 style=(low > 0).then_some("color:#b27400")>{low}</p>
                                <p class="whitespace-nowrap text-xs text-base-content/60">"con poco"</p>
                            </div>
                            <span class="h-10 w-px bg-base-300" aria-hidden="true"></span>
                            <div>
                                <p class="text-3xl font-bold tabular-nums max-sm:text-2xl" style=(out > 0).then_some("color:#c42b2b")>{out}</p>
                                <p class="whitespace-nowrap text-xs text-base-content/60">"sin stock"</p>
                            </div>
                        </div>
                    }.into_any()
                }}
                <a class="link link-primary link-hover mk-hit-lg text-sm font-semibold" href=href>"Ver productos"</a>
            </div>
        </div>
    }
}

/// «Tu tienda esta semana»: ventas por día, visitas y lo más vendido.
#[component]
fn WeekCard(week: domain::WeekStats) -> impl IntoView {
    let max = week.sales.iter().copied().max().unwrap_or(0).max(1);
    let today = week.sales.len().saturating_sub(1);
    let bars = week
        .sales
        .iter()
        .enumerate()
        .map(|(i, cents)| {
            let pct = if *cents == 0 { 4 } else { (cents * 100 / max).max(8) };
            let label = format!("{}: {}", week.day_label(i), ui::format_price(*cents).trim_end_matches(",00"));
            let tip = label.clone();
            view! {
                <li class="flex h-full flex-1 flex-col items-center justify-end gap-1" title=tip>
                    <span class="sr-only">{label}</span>
                    <span class=if i == today { "w-full rounded-t bg-primary" } else { "w-full rounded-t bg-primary/30" } style=format!("height:{pct}%") aria-hidden="true"></span>
                    <span class="text-[11px] text-base-content/60" aria-hidden="true">{week.day_label(i)}</span>
                </li>
            }
        })
        .collect_view();
    let top = week.top.clone();
    view! {
        <section aria-labelledby="tu-semana" class="grid gap-4 lg:grid-cols-[3fr_2fr]">
            <div class="card border border-base-300 bg-base-100">
                <div class="card-body gap-3 p-5">
                    <div class="flex items-center gap-2">
                        <h2 id="tu-semana" class="text-lg font-semibold">"Tu tienda esta semana"</h2>
                        <span class="badge badge-ghost badge-sm">"Últimos 7 días"</span>
                    </div>
                    <ul class="flex h-28 items-stretch gap-2" aria-label="Ventas por día">{bars}</ul>
                    <dl class="grid grid-cols-3 gap-2 text-center">
                        <div class="flex flex-col rounded-box bg-base-200/60 py-2"><dt class="order-2 text-xs text-base-content/60">"visitas"</dt><dd class="text-xl font-bold tabular-nums">{week.visits}</dd></div>
                        <div class="flex flex-col rounded-box bg-base-200/60 py-2"><dt class="order-2 text-xs text-base-content/60">"al carrito"</dt><dd class="text-xl font-bold tabular-nums">{week.carts}</dd></div>
                        <div class="flex flex-col rounded-box bg-base-200/60 py-2"><dt class="order-2 text-xs text-base-content/60">"compras"</dt><dd class="text-xl font-bold tabular-nums">{week.orders}</dd></div>
                    </dl>
                </div>
            </div>
            <div class="card border border-base-300 bg-base-100">
                <div class="card-body gap-1 p-5">
                    <h2 class="mb-1 text-lg font-semibold">"Lo más vendido"</h2>
                    {if top.is_empty() {
                        view! { <p class="border-t border-base-300 pt-3 text-base-content/70">"Cuando vendas, vas a ver acá lo que más sale."</p> }.into_any()
                    } else {
                        view! {
                            <ul>{top.into_iter().map(|(name, units)| view! {
                                <li class="flex items-center gap-3 border-t border-base-300 py-2.5">
                                    <span class="min-w-0 grow truncate">{name}</span>
                                    <b class="whitespace-nowrap tabular-nums">{if units == 1 { "1 u.".to_string() } else { format!("{units} u.") }}</b>
                                </li>
                            }).collect_view()}</ul>
                        }.into_any()
                    }}
                    <p class="mt-1 text-xs text-base-content/60">"Del último mes."</p>
                </div>
            </div>
        </section>
    }
}

/// Aviso de los productos de ejemplo de la tienda nueva, con el botón para
/// borrarlos.
#[component]
fn ExamplesNotice(slug: String, count: i64) -> impl IntoView {
    let remove = Action::new(move |_: &()| delete_examples(slug.clone()));
    let gone = move || matches!(remove.value().get(), Some(Ok(())));
    let failed = move || matches!(remove.value().get(), Some(Err(_)));
    view! {
        <Show when=move || !gone()>
            <div role="region" aria-label="Productos de ejemplo" class="flex flex-wrap items-center gap-3 rounded-box border border-amber-300 bg-amber-50 px-4 py-3 text-amber-900">
                <p class="grow text-sm">
                    <b>{format!("Tu tienda trae {count} productos de ejemplo.")}</b>
                    " Sirven para ver cómo queda el diseño: tus clientes no los ven y no se pueden comprar. Si editás uno y lo guardás, pasa a ser tuyo."
                </p>
                <button type="button" class="btn btn-sm" disabled=move || remove.pending().get()
                    on:click=move |_| { remove.dispatch(()); }>
                    {move || if remove.pending().get() { "Borrando…" } else { "Borrar los de ejemplo" }}
                </button>
                {move || failed().then(|| view! { <p class="w-full text-sm text-error">"No pudimos borrarlos. Probá de nuevo."</p> })}
            </div>
        </Show>
    }
}

#[component]
fn Overview(o: StoreOverview) -> impl IntoView {
    if o.restricted {
        return view! { <EditorHome o/> }.into_any();
    }
    let (open, open_problem) = editor_opener();
    let base = format!("/tienda/{}", o.slug);
    let address = o
        .url
        .split_once("://")
        .map_or(o.url.clone(), |(_, a)| a.to_string());
    let publish_class = match o.publish {
        PublishState::Published => OK,
        PublishState::Changes | PublishState::Never => WARN,
    };
    let slug = o.slug.clone();
    let orders_href = format!("{base}/pedidos");
    let month_note = match o.month_orders {
        0 => "Sin ventas todavía".to_string(),
        1 => "1 pedido".to_string(),
        n => format!("{n} pedidos"),
    };

    // Lo que falta para vender: cada paso con su enlace.
    // El último dato es la guía de "Ver cómo" (ninguna si no hay una que sirva).
    #[allow(clippy::type_complexity)]
    let steps: Vec<(
        bool,
        &'static str,
        String,
        Option<(String, &'static str)>,
        Option<usize>,
    )> = vec![
        (
            o.products > 0,
            "Cargá tus productos",
            match o.products {
                0 => "Con nombre, precio y fotos.".to_string(),
                1 => "1 producto".to_string(),
                n => format!("{n} productos"),
            },
            Some((format!("{base}/productos"), "Cargar")),
            Some(crate::help::FILM_PRODUCT),
        ),
        (
            o.pay_ready,
            "Elegí cómo te pagan",
            if o.pay_ready {
                "Mercado Pago, transferencia o coordinar.".to_string()
            } else {
                "Sin una forma de cobro, tu tienda no puede vender.".to_string()
            },
            Some((format!("{base}/cobros"), "Elegir")),
            Some(crate::help::FILM_PAYMENTS),
        ),
        (
            o.delivery_ready,
            "Elegí cómo entregás",
            "Retiro en el local, envío o los dos.".to_string(),
            Some((format!("{base}/ventas"), "Elegir")),
            // La guía de Andreani es la opción más difícil: para empezar
            // alcanza con el botón.
            None,
        ),
        (
            o.publish == PublishState::Published,
            "Publicá tu tienda",
            match o.publish {
                PublishState::Changes => "Tenés cambios guardados sin publicar.".to_string(),
                PublishState::Published => "Tus clientes ya la pueden ver.".to_string(),
                PublishState::Never => "Cambiá el diseño a tu gusto y tocá Publicar.".to_string(),
            },
            None,
            Some(crate::help::FILM_EDITOR),
        ),
    ];
    let done = steps.iter().filter(|s| s.0).count();
    let total = steps.len();
    // Mientras falten pasos, van arriba de todo y a lo ancho; con todo listo,
    // quedan en la columna de al lado de los pedidos.
    let starting = done < total;
    let steps_head = move || {
        view! {
            <div class="mb-2 flex items-center">
                <h2 id="lista-para-vender" class="grow text-lg font-semibold">
                    {if done == total { "Tu tienda, lista para vender" } else { "Primeros pasos" }}
                </h2>
                <span class="whitespace-nowrap pl-2 text-sm text-base-content/60">{format!("{done} de {total}")}</span>
            </div>
            <progress class="progress progress-primary mb-2 h-2 w-full" value=done max=total
                aria-label=format!("{done} de {total} pasos listos")></progress>
        }
    };
    let see_how = move |title: &'static str, film: Option<usize>| {
        film.map(|film| {
            view! {
                <button type="button" class="btn btn-ghost btn-sm text-primary"
                    aria-label=format!("Ver cómo: {title}")
                    on:click=move |_| {
                        if let Some(req) = use_context::<crate::help::HelpRequest>() {
                            req.0.set(Some(film));
                        }
                    }>
                    <ui::Icon class="size-4" name="play"/>"Ver cómo"
                </button>
            }
        })
    };
    let first_open = steps.iter().position(|s| !s.0);
    let step_slug = o.slug.clone();
    let (cards, rows) = if starting {
        let cards = steps.into_iter().enumerate().map(|(i, (ok, title, detail, action, film))| {
            let main = if first_open == Some(i) { "btn btn-primary btn-sm" } else { "btn btn-outline btn-sm" };
            let step_slug = step_slug.clone();
            view! {
                <li class="flex flex-col items-start gap-2.5 rounded-box border border-base-300 p-4">
                    {if ok {
                        view! { <span class="grid size-7 place-items-center rounded-full bg-success text-success-content"><ui::Icon class="size-[18px]" name="check"/></span> }.into_any()
                    } else {
                        view! { <span aria-hidden="true" class="grid size-7 place-items-center rounded-full border-2 border-base-300 text-xs font-bold text-base-content/60">{i + 1}</span> }.into_any()
                    }}
                    <span>
                        <span class="block font-semibold">{title}<span class="sr-only">{if ok { " (listo)" } else { " (pendiente)" }}</span></span>
                        <span class="mt-0.5 block text-sm text-base-content/60">{detail}</span>
                    </span>
                    {if ok {
                        view! { <span class="mt-auto text-sm font-semibold text-emerald-700">"Listo"</span> }.into_any()
                    } else {
                        view! {
                            <span class="mt-auto flex flex-wrap items-center gap-1">
                                {match action {
                                    Some((href, text)) => view! { <a class=main href=href>{text}</a> }.into_any(),
                                    // Publicar se hace desde el editor, que es solo para computadora.
                                    None => view! {
                                        <button type="button" class=format!("{main} max-[799px]:hidden") disabled=move || open.pending().get()
                                            on:click=move |_| { open.dispatch(step_slug.clone()); }>"Editar diseño"</button>
                                    }.into_any(),
                                }}
                                {see_how(title, film)}
                            </span>
                        }.into_any()
                    }}
                </li>
            }
        }).collect_view().into_any();
        (Some(cards), None)
    } else {
        let rows = steps.into_iter().map(|(ok, title, detail, action, film)| view! {
            <li class="flex flex-wrap items-start gap-x-3 gap-y-2 border-t border-base-300 py-3">
                <span class=if ok {
                    "mt-0.5 grid size-6 shrink-0 place-items-center rounded-full bg-success text-success-content"
                } else {
                    "mt-0.5 size-6 shrink-0 rounded-full border-2 border-base-300"
                }>
                    {ok.then(|| view! { <ui::Icon class="size-[18px]" name="check"/> })}
                </span>
                <span class="min-w-0 grow basis-40">
                    <span class="block">{title}<span class="sr-only">{if ok { " (listo)" } else { " (pendiente)" }}</span></span>
                    <span class="block text-sm text-base-content/60">{detail}</span>
                </span>
                {(!ok).then(|| view! {
                    <span class="flex shrink-0 items-center gap-1">
                        {see_how(title, film)}
                        {action.map(|(href, text)| view! {
                            <a class="btn btn-outline btn-sm" href=href>{text}</a>
                        })}
                    </span>
                })}
            </li>
        }).collect_view().into_any();
        (None, Some(rows))
    };

    view! {
        <header class="flex flex-wrap items-center gap-4">
            <div class="grow">
                <h1 class="text-3xl font-bold max-sm:text-2xl">{o.name.clone()}</h1>
                <p class="mt-1 flex flex-wrap items-center gap-2 text-sm text-base-content/70">
                    <span class="font-medium">{address}</span>
                    <span class=format!("badge badge-sm border-0 font-semibold {publish_class}")>{o.publish.label()}</span>
                </p>
            </div>
            <a class="btn btn-outline max-w-72 max-sm:w-full max-sm:max-w-none" href=o.url.clone() target="_blank" rel="noopener">
                <ui::Icon class="size-[18px]" name="external"/><span class="truncate">{format!("Ver {}", o.name)}</span><span class="sr-only">" (se abre en otra pestaña)"</span>
            </a>
            // El diseño se edita desde una computadora: en el teléfono no hay botón.
            <button type="button" class="btn btn-primary max-[799px]:hidden" disabled=move || open.pending().get()
                on:click=move |_| { open.dispatch(slug.clone()); }>
                <ui::Icon class="size-[18px]" name="pencil"/>"Editar diseño"
            </button>
        </header>
        // Teléfono: lo urgente primero.
        {(o.to_prepare > 0).then(|| view! {
            <section aria-label="Pedidos para preparar" class="rounded-box border border-amber-300 bg-amber-50 p-4 text-amber-900 sm:hidden">
                <p class="font-bold">{if o.to_prepare == 1 { "1 pedido para preparar".to_string() } else { format!("{} pedidos para preparar", o.to_prepare) }}</p>
                <p class="mt-1 text-sm">"Ya están pagos. Preparalos y marcalos como enviados."</p>
                <a class="btn btn-primary mt-3 w-full" href=orders_href.clone()>"Ver pedidos"</a>
            </section>
        })}
        <EditorOpening open/>
        {move || open_problem.get().map(|e| view! { <div role="alert" class="alert alert-error text-sm">{e}</div> })}
        {cards.map(|cards| view! {
            {(o.publish == PublishState::Never).then(|| view! {
                <p class="text-base-content/80"><b>"¡Listo, creaste tu tienda!"</b>" Seguí estos pasos para empezar a vender. Podés hacerlos en el orden que quieras."</p>
            })}
            <section data-tour="Primeros pasos" class="card border border-base-300 bg-base-100" aria-labelledby="lista-para-vender">
                <div class="card-body gap-0 p-5">
                    {steps_head()}
                    <ol class="mt-2 grid gap-3 sm:grid-cols-2 xl:grid-cols-4">{cards}</ol>
                </div>
            </section>
        })}
        {(o.examples > 0).then(|| view! { <ExamplesNotice slug=o.slug.clone() count=o.examples/> })}
        <section aria-label="Resumen" class="grid grid-cols-2 gap-4 lg:grid-cols-4">
            <Kpi label="Para preparar" value=o.to_prepare.to_string() link=(orders_href.clone(), "Ver pedidos")/>
            <Kpi label="Esperando pago" value=o.awaiting_payment.to_string() link=(orders_href.clone(), "Ver pedidos")/>
            <Kpi label="Ventas del mes" value=ui::format_price(o.month_cents).trim_end_matches(",00").to_string() note=month_note/>
            <StockKpi low=o.low_stock out=o.out_of_stock href=format!("{base}/productos")/>
        </section>
        {(!starting).then(|| view! { <WeekCard week=o.week.clone()/> })}

        <div class=if starting { "grid grid-cols-[minmax(0,1fr)] items-start gap-4" } else { "grid grid-cols-[minmax(0,1fr)] items-start gap-4 xl:grid-cols-[3fr_2fr]" }>
            <section class="card min-w-0 border border-base-300 bg-base-100" aria-labelledby="ultimos-pedidos">
                <div class="card-body gap-0 p-5">
                    <div class="mb-2 flex items-center">
                        <h2 id="ultimos-pedidos" class="grow text-lg font-semibold">"Últimos pedidos"</h2>
                        {(!o.recent.is_empty()).then(|| view! {
                            <a class="link link-primary link-hover mk-hit-lg text-sm font-semibold" href=orders_href.clone()>"Ver todos"</a>
                        })}
                    </div>
                    {if o.recent.is_empty() {
                        view! {
                            <p class="border-t border-base-300 pt-4 text-base-content/70">
                                "Todavía no hay pedidos. Cuando alguien compre en tu tienda, lo vas a ver acá."
                            </p>
                        }.into_any()
                    } else {
                        view! {
                            <ul>
                                {o.recent.into_iter().map(|r| view! {
                                    <li>
                                        <a href=orders_href.clone() class="flex items-center gap-3 border-t border-base-300 py-3 hover:bg-base-200/60 max-sm:grid max-sm:grid-cols-[minmax(0,1fr)_auto] max-sm:gap-x-3 max-sm:gap-y-1">
                                            <span class="font-bold tabular-nums max-sm:col-start-1 max-sm:row-start-1">"#"{r.number}</span>
                                            <span class="min-w-0 grow truncate max-sm:col-start-1 max-sm:row-start-2">{r.customer_name.clone()}</span>
                                            <span class="whitespace-nowrap text-sm text-base-content/60 max-sm:hidden">{domain::order_time_ar(&r.created_at)}</span>
                                            <span class="max-sm:col-start-2 max-sm:row-start-2 max-sm:justify-self-end sm:contents">{status_badge(r.status)}</span>
                                            <span class="w-28 shrink-0 whitespace-nowrap text-right tabular-nums max-sm:col-start-2 max-sm:row-start-1 max-sm:w-auto max-sm:justify-self-end">{ui::format_price(r.total_cents)}</span>
                                        </a>
                                    </li>
                                }).collect_view()}
                            </ul>
                        }.into_any()
                    }}
                </div>
            </section>
            {rows.map(|rows| view! {
                <section data-tour="Primeros pasos" class="card border border-base-300 bg-base-100" aria-labelledby="lista-para-vender">
                    <div class="card-body gap-0 p-5">
                        {steps_head()}
                        <ul>{rows}</ul>
                    </div>
                </section>
            })}
        </div>
    }
    .into_any()
}

/// Inicio de un editor: el estado de la tienda y sus dos tareas, sin ventas.
#[component]
fn EditorHome(o: StoreOverview) -> impl IntoView {
    let (open, open_problem) = editor_opener();
    let base = format!("/tienda/{}", o.slug);
    let slug = o.slug.clone();
    let address = o
        .url
        .split_once("://")
        .map_or(o.url.clone(), |(_, a)| a.to_string());
    let products = match o.products {
        0 => "Todavía no hay productos".to_string(),
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    };
    view! {
        <div class="flex flex-col gap-6">
            <div>
                <h1 class="text-3xl font-extrabold max-sm:text-2xl">{o.name.clone()}</h1>
                <p class="text-base-content/70">{address}</p>
            </div>
            {move || open_problem.get().map(|e| view! { <div role="alert" class="alert alert-error text-sm">{e}</div> })}
            <div class="grid gap-4 sm:grid-cols-2">
                <section class="card border border-base-300 bg-base-100" aria-labelledby="editor-productos">
                    <div class="card-body gap-3 p-5">
                        <h2 id="editor-productos" class="text-lg font-bold">"Productos"</h2>
                        <p class="text-sm text-base-content/70">{products}</p>
                        <a class="btn btn-primary self-start" href=format!("{base}/productos")>"Cargar productos"</a>
                    </div>
                </section>
                <section class="card border border-base-300 bg-base-100 max-[799px]:hidden" aria-labelledby="editor-diseno">
                    <div class="card-body gap-3 p-5">
                        <h2 id="editor-diseno" class="text-lg font-bold">"Diseño"</h2>
                        <p class="text-sm text-base-content/70">"Cambiá cómo se ve la tienda."</p>
                        <button type="button" class="btn self-start" disabled=move || open.pending().get()
                            on:click=move |_| { open.dispatch(slug.clone()); }>"Abrir el editor"</button>
                    </div>
                </section>
            </div>
        </div>
    }
}

/// Visitas de la semana y carritos, guardados unos minutos: recorrer los
/// eventos de la semana en cada apertura del Inicio no hace falta, el número
/// no cambia de golpe.
#[cfg(feature = "ssr")]
async fn week_funnel(pool: &db::Pool, slug: &str) -> Result<(i64, i64), String> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    type Cache = Mutex<HashMap<String, (Instant, (i64, i64))>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    const TTL: Duration = Duration::from_secs(5 * 60);
    let cache = CACHE.get_or_init(Default::default);
    if let Some((at, v)) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(slug) {
        if at.elapsed() < TTL {
            return Ok(*v);
        }
    }
    let v = db::analytics::store_week(pool, slug)
        .await
        .map_err(|e| e.to_string())?;
    let mut map = cache.lock().unwrap_or_else(|e| e.into_inner());
    map.retain(|_, (at, _)| at.elapsed() < TTL);
    map.insert(slug.to_string(), (Instant::now(), v));
    Ok(v)
}
