//! La lista de productos, el panel rápido y la ventana de la ficha.

use super::*;

/// Los filtros de la lista, con su nombre en pantalla.
pub(super) const FILTERS: [(domain::ProductFilter, &str); 4] = [
    (domain::ProductFilter::All, "Todos"),
    (domain::ProductFilter::Out, "Agotados"),
    (domain::ProductFilter::Few, "Pocas"),
    (domain::ProductFilter::Hidden, "Ocultos"),
];

/// Lo que comparten la lista, el panel rápido y la ficha completa.
#[derive(Clone, Copy)]
pub(super) struct ListCtx {
    pub(super) slug: StoredValue<String>,
    pub(super) products: RwSignal<Vec<Product>>,
    pub(super) order: RwSignal<Vec<String>>,
    /// Lo que se ve en la lista: la página que mandó el servidor, ya con la
    /// búsqueda y el filtro.
    pub(super) shown: Memo<Vec<Product>>,
    /// Vuelve a pedir la página (y los números de la tienda): después de crear,
    /// borrar o importar.
    pub(super) reload: Callback<()>,
    /// Los números de la tienda: cuántos productos, etiquetas y categorías.
    pub(super) stats: RwSignal<domain::ProductStats>,
    /// Solo actualiza los números de la tienda, sin mover la lista (al guardar
    /// un cambio, para que los productos no salten de lugar).
    pub(super) refresh_stats: Callback<()>,
    /// El producto del panel rápido.
    pub(super) selected: RwSignal<Option<String>>,
    /// En el teléfono, el panel rápido abierto a pantalla completa.
    pub(super) phone_open: RwSignal<bool>,
    /// La ficha completa abierta: `Some("")` para uno nuevo.
    pub(super) ficha: RwSignal<Option<String>>,
    /// Lo que la ficha cargó (no cambia cuando se crea el producto nuevo,
    /// para no volver a armar el formulario).
    pub(super) ficha_src: RwSignal<Option<String>>,
    /// El panel rápido tiene cambios sin guardar.
    pub(super) panel_dirty: RwSignal<bool>,
    /// La ficha completa tiene cambios sin guardar.
    pub(super) ficha_dirty: RwSignal<bool>,
    /// Lo que se hace si la persona elige descartar los cambios.
    pub(super) pending: RwSignal<Option<Callback<()>>>,
    /// Sube para volver a armar el panel o la ficha (Descartar).
    pub(super) nonce: RwSignal<u32>,
    pub(super) ask_delete: Callback<(String, String)>,
    pub(super) store_url: StoredValue<String>,
}

impl ListCtx {
    /// Hace `then`, pero si hay cambios sin guardar pregunta antes.
    pub(super) fn guard(self, dirty: RwSignal<bool>, then: impl Fn() + Send + Sync + 'static) {
        if dirty.get_untracked() {
            self.pending.set(Some(Callback::new(move |()| then())));
        } else {
            then();
        }
    }

    pub(super) fn select(self, id: String) {
        self.guard(self.panel_dirty, move || {
            self.panel_dirty.set(false);
            self.selected.set(Some(id.clone()));
            self.phone_open.set(true);
        });
    }

    /// Abre la ficha completa de `id` (vacío: un producto nuevo).
    pub(super) fn open_ficha(self, id: String) {
        self.guard(self.panel_dirty, move || {
            self.panel_dirty.set(false);
            self.show_ficha(Some(id.clone()));
        });
    }

    pub(super) fn show_ficha(self, id: Option<String>) {
        self.ficha_src.set(id.clone());
        self.ficha.set(id);
    }

    /// El vecino de `id` en la lista (`step` -1 o 1).
    pub(super) fn neighbor(self, id: &str, step: i32) -> Option<String> {
        self.shown.with_untracked(|ps| {
            let i = ps.iter().position(|p| p.id == id)? as i32 + step;
            usize::try_from(i)
                .ok()
                .and_then(|i| ps.get(i))
                .map(|p| p.id.clone())
        })
    }

    /// Cambia la dirección sin recargar (para que el enlace abra lo mismo).
    pub(super) fn set_url(self, ficha: Option<&str>) {
        let base = format!("/tienda/{}/productos", self.slug.get_value());
        let url = match ficha {
            Some("") => format!("{base}/nuevo"),
            Some(id) => format!("{base}/{id}"),
            None => base,
        };
        if let Ok(history) = window().history() {
            _ = history.replace_state_with_url(
                &leptos::wasm_bindgen::JsValue::NULL,
                "",
                Some(&url),
            );
        }
    }
}

/// Lo que dice la pastilla de stock de un producto.
pub(super) fn stock_pill(p: &Product) -> (&'static str, String) {
    if !p.in_stock {
        ("mk-stock-out", "Agotado".into())
    } else {
        match p.stock {
            Some(n) => ("", format!("{n} u.")),
            None => ("", "Hay stock".into()),
        }
    }
}

#[component]
pub(super) fn ProductList(
    slug: String,
    data: StoreProducts,
    first_ficha: Option<String>,
) -> impl IntoView {
    let first_ficha = first_ficha.map(|id| if id == "nuevo" { String::new() } else { id });
    let products = RwSignal::new(data.page.products);
    let total = RwSignal::new(data.page.total);
    let page = RwSignal::new(data.page.page);
    let stats = RwSignal::new(data.stats);
    let order = RwSignal::new(data.category_order);
    // Lo mínimo de todos los productos, para Etiquetas y Categorías: se pide al abrirlas.
    let picks = RwSignal::new(Vec::<domain::ProductPick>::new());
    // "Etiquetas" filtra con esto la lista de su ventana.
    let tag = RwSignal::new(None::<String>);
    let manage = NodeRef::<leptos::html::Dialog>::new();
    let manage_cats = NodeRef::<leptos::html::Dialog>::new();
    let query = RwSignal::new(String::new());
    let filter = RwSignal::new(domain::ProductFilter::All);
    let problem = RwSignal::new(None::<String>);
    let slug = StoredValue::new(slug);
    // "Importar": sube para abrir la ventana; al terminar se vuelve a leer la lista.
    let import_open = RwSignal::new(0u32);
    let notifier = ui::use_notifier();
    let import_done = Callback::new(move |done: crate::import::ImportDone| {
        leptos::task::spawn_local(async move {
            if let Ok(Some(fresh)) = list_store_products(slug.get_value()).await {
                products.set(fresh.page.products);
                total.set(fresh.page.total);
                page.set(fresh.page.page);
                stats.set(fresh.stats);
                order.set(fresh.category_order);
            }
            problem.set(done.note.clone());
            notifier.success(
                "Productos importados",
                match done.created {
                    1 => "Importamos 1 producto.".to_string(),
                    n => format!("Importamos {n} productos."),
                },
            );
        });
    });

    let summary = move || {
        stats.with(|s| {
            if s.examples > 0 {
                // Los de ejemplo no los ve nadie: se cuentan aparte.
                let own = s.total - s.examples;
                let mut out = format!(
                    "{own} {} · {} de ejemplo",
                    if own == 1 { "tuyo" } else { "tuyos" },
                    s.examples
                );
                if s.hidden > 0 {
                    out.push_str(&format!(
                        " · {} {}",
                        s.hidden,
                        if s.hidden == 1 { "oculto" } else { "ocultos" }
                    ));
                }
                return out;
            }
            match s.total {
                1 => format!(
                    "1 producto · {}",
                    if s.visible == 1 {
                        "en la tienda"
                    } else {
                        "oculto"
                    }
                ),
                n => format!("{n} productos · {} en la tienda", s.visible),
            }
        })
    };
    let shown = Memo::new(move |_| products.get());
    // Pide la página al servidor. `seq` descarta respuestas viejas si la
    // persona sigue escribiendo o cambiando de página.
    let seq = StoredValue::new(0u32);
    let fetch = move |keep_page: bool, stats_only: bool| {
        seq.update_value(|n| *n += 1);
        let mine = seq.get_value();
        let q = domain::ProductQuery {
            query: query.get_untracked(),
            filter: filter.get_untracked(),
            page: if keep_page { page.get_untracked() } else { 0 },
        };
        leptos::task::spawn_local(async move {
            let Ok(Some((fresh, st))) = products_view(slug.get_value(), q).await else {
                return;
            };
            if seq.get_value() != mine {
                return;
            }
            stats.set(st);
            if !stats_only {
                total.set(fresh.total);
                page.set(fresh.page);
                products.set(fresh.products);
            }
        });
    };
    let reload = Callback::new(move |()| fetch(true, false));
    let refresh_stats = Callback::new(move |()| fetch(true, true));
    // Al escribir se espera un instante para no pedir una vez por letra.
    let on_search = move |text: String| {
        query.set(text);
        page.set(0);
        seq.update_value(|n| *n += 1);
        let mine = seq.get_value();
        set_timeout(
            move || {
                if seq.get_value() == mine {
                    fetch(true, false);
                }
            },
            std::time::Duration::from_millis(250),
        );
    };
    let on_filter = move |f: domain::ProductFilter| {
        filter.set(f);
        page.set(0);
        fetch(true, false);
    };
    let go_page = move |n: u32| {
        page.set(n);
        fetch(true, false);
    };
    let pages = Memo::new(move |_| domain::page_count(total.get(), domain::PRODUCTS_PER_PAGE));

    // Borrar, preguntando antes.
    let confirm = NodeRef::<leptos::html::Dialog>::new();
    let doomed = RwSignal::new(None::<(String, String)>);
    let ask_delete = Callback::new(move |(id, name): (String, String)| {
        doomed.set(Some((id, name)));
        if let Some(d) = confirm.get() {
            _ = d.show_modal();
        }
    });
    let ctx = ListCtx {
        slug,
        products,
        order,
        shown,
        reload,
        stats,
        refresh_stats,
        selected: RwSignal::new(None),
        phone_open: RwSignal::new(false),
        ficha: RwSignal::new(first_ficha.clone()),
        ficha_src: RwSignal::new(first_ficha),
        panel_dirty: RwSignal::new(false),
        ficha_dirty: RwSignal::new(false),
        pending: RwSignal::new(None),
        nonce: RwSignal::new(0),
        ask_delete,
        store_url: StoredValue::new(data.store_url),
    };
    let remove = Action::new(move |id: &String| {
        let id = id.clone();
        async move {
            match delete_product(slug.get_value(), id.clone()).await {
                Ok(()) => {
                    problem.set(None);
                    let next = ctx.neighbor(&id, 1).or_else(|| ctx.neighbor(&id, -1));
                    products.update(|ps| ps.retain(|p| p.id != id));
                    reload.run(());
                    if ctx.selected.get_untracked().as_deref() == Some(id.as_str()) {
                        ctx.panel_dirty.set(false);
                        ctx.selected.set(next);
                        ctx.phone_open.set(false);
                    }
                    if ctx.ficha.get_untracked().as_deref() == Some(id.as_str()) {
                        ctx.ficha_dirty.set(false);
                        ctx.show_ficha(None);
                    }
                    if let Some(d) = confirm.get_untracked() {
                        d.close();
                    }
                }
                Err(e) => problem.set(Some(error_text(&e))),
            }
        }
    });
    // El panel muestra el elegido o, si no hay, el primero de la lista.
    let current = Memo::new(move |_| {
        let sel = ctx.selected.get();
        sel.filter(|id| products.with(|all| all.iter().any(|p| &p.id == id)))
            .or_else(|| shown.with(|ps| ps.first().map(|p| p.id.clone())))
    });
    // Los productos de ejemplo de la tienda nueva, con el botón para borrarlos.
    let examples = Memo::new(move |_| stats.with(|s| s.examples));
    let clear_examples = Action::new(move |_: &()| async move {
        match crate::panel::delete_examples(slug.get_value()).await {
            Ok(()) => {
                problem.set(None);
                products.update(|ps| ps.retain(|p| !p.example));
                reload.run(());
            }
            Err(e) => problem.set(Some(error_text(&e))),
        }
    });

    // "¿Descartar los cambios?"
    let leave = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| {
        let open = ctx.pending.with(Option::is_some);
        if let Some(d) = leave.get() {
            if open && !d.open() {
                _ = d.show_modal();
            } else if !open && d.open() {
                d.close();
            }
        }
    });

    // Las ventanas de Etiquetas y Categorías necesitan lo mínimo de todos los productos.
    let load_picks = move || {
        leptos::task::spawn_local(async move {
            if let Ok(fresh) = product_picks(slug.get_value()).await {
                picks.set(fresh);
            }
        });
    };
    let new_product = move |_| ctx.open_ficha(String::new());
    let empty = move || stats.with(|s| s.total == 0);
    view! {
        <div class="flex flex-wrap items-center gap-3">
            <div class="grow max-sm:basis-full">
                <h1 class="text-3xl font-bold max-sm:sr-only">"Productos"</h1>
                <p class="text-sm text-base-content/70">{summary}</p>
            </div>
            <button type="button" class="btn btn-ghost max-sm:hidden" on:click=move |_| import_open.update(|n| *n += 1)>"Importar"</button>
            <button type="button" class="btn max-sm:min-h-11 max-sm:flex-1" on:click=move |_| {
                load_picks();
                if let Some(d) = manage.get() { _ = d.show_modal(); }
            }>"Etiquetas"</button>
            <button type="button" class="btn max-sm:min-h-11 max-sm:flex-1" on:click=move |_| {
                load_picks();
                if let Some(d) = manage_cats.get() { _ = d.show_modal(); }
            }>"Categorías"</button>
            // En el teléfono va a todo el ancho, debajo del título (ver `.mk-fab`).
            <button type="button" class="btn btn-primary mk-fab max-sm:order-first" on:click=new_product>"+ Nuevo producto"</button>
        </div>
        <dialog node_ref=manage class="modal" aria-labelledby="etiquetas-titulo">
            <div class="modal-box max-w-3xl">
                <TagManager slug=slug.get_value() picks stats reload tag dialog=manage/>
            </div>
            <form method="dialog" class="modal-backdrop"><button>"Cerrar"</button></form>
        </dialog>
        <dialog node_ref=manage_cats class="modal" aria-labelledby="categorias-titulo">
            <div class="modal-box max-w-xl">
                <CategoryManager slug=slug.get_value() picks stats reload order dialog=manage_cats/>
            </div>
            <form method="dialog" class="modal-backdrop"><button>"Cerrar"</button></form>
        </dialog>
        <dialog node_ref=confirm class="modal" aria-labelledby="borrar-producto-titulo">
            <div class="modal-box max-w-sm">
                <h2 id="borrar-producto-titulo" class="text-lg font-semibold">
                    {move || doomed.get().map(|(_, n)| format!("¿Borrar «{n}»?")).unwrap_or_default()}
                </h2>
                <p class="mt-1 text-sm text-base-content/70">"Deja de verse en tu tienda y no se puede deshacer. Los pedidos que ya tenga no cambian y sus fotos siguen en Mis fotos."</p>
                <div class="modal-action mt-4">
                    <form method="dialog"><button class="btn btn-ghost" autofocus>"No, dejarlo"</button></form>
                    <button type="button" class="btn btn-error" disabled=move || remove.pending().get()
                        on:click=move |_| { if let Some((id, _)) = doomed.get_untracked() { remove.dispatch(id); } }>
                        {move || if remove.pending().get() { "Borrando…" } else { "Sí, borrar" }}
                    </button>
                </div>
            </div>
            <form method="dialog" class="modal-backdrop"><button>"Cerrar"</button></form>
        </dialog>
        <dialog node_ref=leave class="modal" aria-labelledby="descartar-titulo"
            on:close=move |_| ctx.pending.set(None)>
            <div class="modal-box max-w-sm">
                <h2 id="descartar-titulo" class="text-lg font-semibold">"¿Descartar los cambios?"</h2>
                <p class="mt-1 text-sm text-base-content/70">"Hay cambios sin guardar en este producto."</p>
                <div class="modal-action mt-4">
                    <form method="dialog"><button class="btn btn-ghost" autofocus>"Seguir editando"</button></form>
                    <button type="button" class="btn btn-error"
                        on:click=move |_| {
                            if let Some(then) = ctx.pending.get_untracked() {
                                ctx.pending.set(None);
                                then.run(());
                            }
                        }>"Descartar cambios"</button>
                </div>
            </div>
            <form method="dialog" class="modal-backdrop"><button>"Cerrar"</button></form>
        </dialog>
        {move || (examples.get() > 0).then(|| view! {
            <div role="region" aria-label="Productos de ejemplo" class="flex flex-wrap items-center gap-3 rounded-box border border-amber-300 bg-amber-50 px-4 py-3 text-amber-900">
                <p class="grow text-sm">
                    <b>{move || match examples.get() { 1 => "1 producto es de ejemplo.".to_string(), n => format!("{n} productos son de ejemplo.") }}</b>
                    " Tus clientes no los ven. Borralos cuando cargues los tuyos."
                </p>
                <button type="button" class="btn btn-sm" disabled=move || clear_examples.pending().get()
                    on:click=move |_| { clear_examples.dispatch(()); }>
                    {move || if clear_examples.pending().get() { "Borrando…" } else { "Borrar los de ejemplo" }}
                </button>
            </div>
        })}
        {move || problem.get().map(|e| view! { <p role="alert" class="text-sm text-error">{e}</p> })}
        <crate::import::ImportDialog slug open=import_open on_done=import_done/>
        <Show when=move || !empty() fallback=move || view! {
            <div class="card bg-base-100 shadow-sm"><div class="card-body items-start">
                <h2 class="card-title">"Todavía no cargaste productos"</h2>
                <p>"Cargá el primero con su nombre, precio y fotos. Las grillas de tu tienda lo muestran solas."</p>
                <button type="button" class="btn btn-primary" on:click=new_product>"+ Nuevo producto"</button>
            </div></div>
        }>
            <div class="grid items-start gap-4 min-[1360px]:grid-cols-[400px_minmax(0,1fr)]">
                <section class="card overflow-hidden bg-base-100 shadow-sm md:sticky md:top-4 md:max-h-[calc(100dvh-2rem)]" class=("sm:max-[1359px]:hidden", move || ctx.phone_open.get()) aria-label="Lista de productos">
                    <div class="flex flex-col gap-2 border-b border-base-200 p-3">
                        <label class="input w-full max-sm:h-12">
                            <span class="text-base-content/50" aria-hidden="true">"⌕"</span>
                            <input type="search" placeholder="Buscar producto"
                                aria-label="Buscar por nombre, descripción o etiqueta"
                                prop:value=move || query.get()
                                on:input=move |ev| on_search(event_target_value(&ev))/>
                        </label>
                        <div class="tabs tabs-box tabs-sm grid grid-cols-4 max-sm:tabs-md" role="group" aria-label="Filtrar">
                            {FILTERS.into_iter().map(|(f, label)| view! {
                                <button type="button" class="tab px-1 text-base-content/80" class:tab-active=move || filter.get() == f
                                    aria-pressed=move || (filter.get() == f).to_string()
                                    on:click=move |_| on_filter(f)>{label}</button>
                            }).collect_view()}
                        </div>
                    </div>
                    <ul class="overflow-y-auto md:max-h-[calc(100dvh-14rem)]" aria-label="Productos">
                        <For each=move || shown.get() key=|p| (p.id.clone(), p.name.clone(), p.price_cents, p.stock, p.in_stock, p.visible, p.image_url.clone(), p.category.clone()) let:p>
                            {
                                let id = p.id.clone();
                                let id_sel = p.id.clone();
                                let (pill_class, pill) = stock_pill(&p);
                                let sub = [
                                    (!p.category.is_empty()).then(|| p.category.clone()),
                                    p.example.then(|| "De ejemplo".to_string()),
                                    (!p.visible).then(|| "Oculto".to_string()),
                                ].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                                let on = Memo::new(move |_| current.with(|c| c.as_deref() == Some(id_sel.as_str())));
                                view! {
                                    <li class="mk-row border-b border-base-200 last:border-0">
                                        <button type="button" class="mk-prow" class:mk-prow-on=move || on.get()
                                            aria-current=move || on.get().then_some("true")
                                            on:click=move |_| ctx.select(id.clone())>
                                            <span class="size-11 shrink-0 overflow-hidden rounded-field bg-base-200 max-sm:size-12" class:opacity-60=!p.visible>
                                                <ui::Image src=p.image_url.clone() alt="" fit=p.fit(&p.image_url)/>
                                            </span>
                                            <span class="min-w-0 grow text-left">
                                                <span class="block truncate font-semibold">{p.name.clone()}</span>
                                                <span class="block truncate text-xs text-base-content/60">{sub}</span>
                                            </span>
                                            <span class="shrink-0 text-right">
                                                <span class="block text-sm font-semibold">{ui::format_price(p.price_cents)}</span>
                                                <span class=format!("mk-stock {pill_class}")>{pill}</span>
                                            </span>
                                        </button>
                                    </li>
                                }
                            }
                        </For>
                        {move || shown.with(Vec::is_empty).then(|| view! {
                            <li class="p-6 text-center text-sm text-base-content/70">"Ningún producto coincide."</li>
                        })}
                    </ul>
                    <nav aria-label="Páginas de productos" class="flex flex-col items-center gap-1 border-t border-base-200 px-3 py-2"
                        class:hidden=move || pages.get() < 2>
                        <span class="text-xs text-base-content/60" role="status" aria-live="polite">
                            {move || {
                                let from = page.get() as usize * domain::PRODUCTS_PER_PAGE + 1;
                                let to = (from + shown.with(Vec::len)).saturating_sub(1);
                                format!("{from}–{to} de {}", total.get())
                            }}
                        </span>
                        <div class="flex items-center gap-1">
                            <button type="button" class="mk-imp-pg" aria-label="Página anterior"
                                disabled=move || page.get() == 0
                                on:click=move |_| go_page(page.get_untracked().saturating_sub(1))>"‹"</button>
                            {move || domain::page_items(page.get() as usize, pages.get()).into_iter().map(|p| match p {
                                Some(n) => view! {
                                    <button type="button" class="mk-imp-pg" class:mk-imp-pg-on=move || page.get() as usize == n
                                        aria-current=move || (page.get() as usize == n).then_some("page")
                                        aria-label=format!("Página {}", n + 1)
                                        on:click=move |_| go_page(n as u32)>{n + 1}</button>
                                }.into_any(),
                                None => view! { <span class="px-1 text-base-content/50" aria-hidden="true">"…"</span> }.into_any(),
                            }).collect_view()}
                            <button type="button" class="mk-imp-pg" aria-label="Página siguiente"
                                disabled=move || page.get() as usize + 1 >= pages.get()
                                on:click=move |_| go_page(page.get_untracked() + 1)>"›"</button>
                        </div>
                    </nav>
                </section>
                // El panel rápido no se arma mientras la ficha completa está
                // abierta: los dos usan los mismos campos.
                {move || {
                    ctx.nonce.track();
                    let open = ctx.ficha.with(Option::is_some);
                    let p = (!open).then(|| current.get()).flatten().and_then(|id| {
                        products.with_untracked(|ps| ps.iter().find(|p| p.id == id).cloned())
                    });
                    p.map(|p| view! { <QuickPanel ctx product=p/> })
                }}
            </div>
        </Show>
        <FichaDialog ctx/>
    }
}

/// Panel rápido: lo que más se cambia del producto, sin salir de la lista.
#[component]
pub(super) fn QuickPanel(ctx: ListCtx, product: Product) -> impl IntoView {
    let form = Form::new(&product);
    let id = StoredValue::new(product.id.clone());
    let name_now = StoredValue::new(product.name.clone());
    let errors = RwSignal::new(Vec::<String>::new());
    let saved = RwSignal::new(false);
    let store_tags = ctx.stats.with_untracked(|s| s.own_tags.clone());
    let store_categories = domain::order_categories(
        ctx.stats.with_untracked(|s| s.categories.clone()),
        &ctx.order.get_untracked(),
        true,
    );
    ctx.panel_dirty.set(false);
    Effect::new(move |first: Option<()>| {
        form.name.track();
        form.price.track();
        form.free.track();
        form.was.track();
        form.description.track();
        form.tags.track();
        form.category.track();
        form.subcategory.track();
        form.in_stock.track();
        form.stock.track();
        form.visible.track();
        if first.is_some() {
            ctx.panel_dirty.set(true);
            saved.set(false);
        }
    });
    let save = Action::new(move |p: &Product| {
        let p = p.clone();
        async move {
            (
                save_product(ctx.slug.get_value(), id.get_value(), p.clone()).await,
                p,
            )
        }
    });
    Effect::new(move |_| match save.value().get() {
        Some((
            Ok(SaveResult {
                outcome: ProductSave::Saved,
                ..
            }),
            mut p,
        )) => {
            _ = domain::tidy_product(&mut p);
            errors.set(Vec::new());
            ctx.panel_dirty.set(false);
            saved.set(true);
            ui::use_notifier().success("Producto guardado", p.name.clone());
            ctx.products.update(|ps| {
                if let Some(old) = ps.iter_mut().find(|x| x.id == p.id) {
                    *old = p;
                }
            });
            ctx.refresh_stats.run(());
        }
        Some((
            Ok(SaveResult {
                outcome: ProductSave::Invalid { errors: e },
                ..
            }),
            _,
        )) => errors.set(e),
        Some((Err(e), _)) => errors.set(vec![error_text(&e)]),
        None => {}
    });
    let on_save = move |_| match form.product(&id.get_value()) {
        Ok(p) => {
            errors.set(Vec::new());
            save.dispatch(p);
        }
        Err(e) => errors.set(e),
    };
    let discard = move |_| {
        ctx.panel_dirty.set(false);
        ctx.nonce.update(|n| *n += 1);
    };
    // «Duplicar»: copia lo ya guardado, oculta, y la deja abierta.
    let duplicate = Action::new(move |_: &()| {
        let source = ctx
            .products
            .with_untracked(|ps| ps.iter().find(|x| x.id == id.get_value()).cloned());
        async move {
            let Some(mut copy) = source else {
                return Err(ServerFnError::new("Ese producto ya no está en la lista."));
            };
            let suffix = " (copia)";
            let room = domain::PRODUCT_NAME_MAX - suffix.chars().count();
            copy.name = format!(
                "{}{suffix}",
                copy.name.chars().take(room).collect::<String>()
            );
            copy.visible = false;
            copy.example = false;
            let saved = save_product(ctx.slug.get_value(), String::new(), copy.clone()).await?;
            Ok((saved, copy))
        }
    });
    Effect::new(move |_| match duplicate.value().get() {
        Some(Ok((
            SaveResult {
                id: new_id,
                outcome: ProductSave::Saved,
            },
            mut copy,
        ))) => {
            copy.id = new_id.clone();
            ctx.products.update(|ps| ps.insert(0, copy));
            ctx.reload.run(());
            ctx.panel_dirty.set(false);
            ctx.selected.set(Some(new_id));
        }
        Some(Ok((
            SaveResult {
                outcome: ProductSave::Invalid { errors: e },
                ..
            },
            _,
        ))) => errors.set(e),
        Some(Err(e)) => errors.set(vec![error_text(&e)]),
        None => {}
    });
    let on_duplicate = move |_| {
        ctx.guard(ctx.panel_dirty, move || {
            duplicate.dispatch(());
        });
    };
    let position = move || {
        ctx.shown.with(|ps| {
            ps.iter()
                .position(|p| p.id == id.get_value())
                .map(|i| format!("{} de {}", i + 1, ps.len()))
                .unwrap_or_default()
        })
    };
    let prev = move || ctx.neighbor(&id.get_value(), -1);
    let next = move || ctx.neighbor(&id.get_value(), 1);
    let go = move |to: Option<String>| {
        if let Some(to) = to {
            ctx.select(to);
        }
    };
    let close_phone = move |_| {
        ctx.guard(ctx.panel_dirty, move || {
            ctx.panel_dirty.set(false);
            ctx.nonce.update(|n| *n += 1);
            ctx.phone_open.set(false);
        })
    };
    let ficha = move |_| ctx.open_ficha(id.get_value());
    let ask_delete = move |_| ctx.ask_delete.run((id.get_value(), name_now.get_value()));
    let price_error = move |field: &'static str| {
        move || {
            errors.with(|es| {
                es.iter()
                    .filter(|e| error_field(e) == field)
                    .map(|e| view! { <p class="mt-1 text-xs text-error">{e.clone()}</p> })
                    .collect_view()
            })
        }
    };
    let other_errors = move || {
        errors.with(|es| {
            es.iter()
                .filter(|e| !matches!(error_field(e), "price" | "was" | "stock" | "name"))
                .map(|e| view! { <p>{e.clone()}</p> })
                .collect_view()
        })
    };
    let visible_toggle = move || {
        view! {
            <label class="flex cursor-pointer items-center justify-between gap-3 rounded-box border border-base-300 px-4 py-3">
                <span><span class="block font-semibold">"En la tienda"</span>
                    <span class="block text-xs text-base-content/60">{move || if form.visible.get() { "Visible en la tienda" } else { "Oculto: no aparece en la tienda" }}</span></span>
                <input type="checkbox" class="toggle toggle-primary"
                    prop:checked=move || form.visible.get()
                    on:change=move |ev| form.visible.set(event_target_checked(&ev))/>
            </label>
        }
    };
    let photos = product.all_photos();
    let fit_of = StoredValue::new(product.clone());
    let menu_id = format!("mk-pmenu-{}", product.id);
    let menu_id_dup = menu_id.clone();
    let store_href = format!("{}/?ver={}", ctx.store_url.get_value(), product.id);
    view! {
        <section class="mk-qpanel card bg-base-100 shadow-sm" class=("max-[1359px]:hidden", move || !ctx.phone_open.get())
            aria-label=format!("Editar {}", product.name)>
            // Teléfono: volver, posición, anterior/siguiente y ⋯ (Borrar, lejos de Guardar).
            <div class="sticky top-0 z-10 flex items-center gap-2 border-b border-base-200 bg-base-100 px-3 py-2 sm:hidden">
                <button type="button" class="btn btn-ghost btn-sm min-h-11 px-2" on:click=close_phone>"‹ Productos"</button>
                <button type="button" class="btn btn-sm btn-square ml-auto min-h-11 min-w-11" aria-label="Anterior" disabled=move || prev().is_none() on:click=move |_| go(prev())>"‹"</button>
                <button type="button" class="btn btn-sm btn-square min-h-11 min-w-11" aria-label="Siguiente" disabled=move || next().is_none() on:click=move |_| go(next())>"›"</button>
                <button type="button" class="btn btn-sm btn-square min-h-11 min-w-11" aria-label="Más acciones" popovertarget=menu_id.clone()>"⋯"</button>
                <div id=menu_id popover="auto" class="mk-pmenu">
                    <a class="btn btn-ghost w-full justify-start" href=store_href.clone() target="_blank" rel="noopener">"Ver en la tienda"</a>
                    <button type="button" class="btn btn-ghost w-full justify-start border-t border-base-200" popovertarget=menu_id_dup popovertargetaction="hide" on:click=on_duplicate>"Duplicar producto"</button>
                    <button type="button" class="btn btn-ghost w-full justify-start border-t border-base-200 text-error" on:click=ask_delete>"Borrar producto…"</button>
                </div>
            </div>
            <div class="card-body gap-4 p-5 max-sm:p-4 max-sm:pb-40">
                <div class="flex items-center gap-2 max-sm:hidden">
                    <button type="button" class="btn btn-ghost btn-sm -ml-2 min-[1360px]:hidden" on:click=close_phone>"‹ Volver a la lista"</button>
                    <span class="text-sm text-base-content/60">{position}</span>
                    <span class="ml-auto text-sm text-base-content/60" role="status" aria-live="polite">
                        {move || if save.pending().get() { "Guardando…" } else { "" }}
                    </span>
                    <button type="button" class="btn btn-sm" disabled=move || prev().is_none() on:click=move |_| go(prev())>"‹ Anterior"</button>
                    <button type="button" class="btn btn-sm" disabled=move || next().is_none() on:click=move |_| go(next())>"Siguiente ›"</button>
                </div>
                <div class="grid gap-5 sm:grid-cols-[minmax(0,15rem)_1fr]">
                    <div class="flex min-w-0 flex-col gap-4">
                    // Fotos: tocarlas abre la ficha completa (ahí se suben y encuadran).
                    <div class="flex flex-col gap-2 max-sm:flex-row max-sm:overflow-x-auto">
                        <button type="button" class="aspect-square w-full overflow-hidden rounded-box bg-base-200 max-sm:w-32 max-sm:shrink-0"
                            aria-label="Cambiar las fotos en la ficha completa" on:click=ficha>
                            {photos.first().cloned().map(|u| view! { <ui::Image src=u.clone() alt="" fit=fit_of.with_value(|p| p.fit(&u))/> })}
                        </button>
                        <div class="grid grid-cols-4 gap-2 max-sm:flex">
                            {photos.iter().skip(1).take(3).map(|u| view! {
                                <button type="button" class="aspect-square overflow-hidden rounded-field bg-base-200 max-sm:size-32 max-sm:shrink-0" tabindex="-1" aria-hidden="true" on:click=ficha>
                                    <ui::Image src=u.clone() alt="" fit=fit_of.with_value(|p| p.fit(u))/>
                                </button>
                            }).collect_view()}
                            <button type="button" class="grid aspect-square place-items-center rounded-field border border-dashed border-base-300 text-base-content/50 max-sm:size-32 max-sm:shrink-0"
                                aria-label="Agregar fotos en la ficha completa" on:click=ficha>"+"</button>
                        </div>
                    </div>
                    // Compu: debajo de las fotos. Teléfono: al final, antes de los botones.
                    <div class="max-sm:hidden">{visible_toggle()}</div>
                    </div>
                    <div class="flex min-w-0 flex-col gap-3">
                        <input class="input input-ghost w-full px-1 text-xl font-bold" aria-label="Nombre"
                            placeholder="Nombre del producto"
                            class:input-error=move || errors.with(|es| es.iter().any(|e| error_field(e) == "name"))
                            maxlength=domain::PRODUCT_NAME_MAX
                            prop:value=move || form.name.get()
                            on:input=move |ev| form.name.set(event_target_value(&ev))/>
                        <div class="-mt-2 min-h-4">{price_error("name")}</div>
                        <TagsField form store_tags/>
                        <div class="grid grid-cols-2 gap-3">
                            <label class="flex flex-col gap-1 text-xs text-base-content/70">"Precio"
                                <span class="input w-full"><span>"$"</span>
                                    <input inputmode="decimal" aria-label="Precio en pesos"
                                        prop:value=move || form.price.get()
                                        on:input=move |ev| form.price.set(event_target_value(&ev))/>
                                </span>
                                {price_error("price")}
                            </label>
                            <label class="flex flex-col gap-1 text-xs text-base-content/70"><span class="mk-tip-legend flex items-center">"Precio anterior"
                                <ui::HelpTip id="tip-q-was" label="Precio anterior" text="Opcional. Si está en oferta, se muestra tachado al lado del precio."/></span>
                                <span class="input w-full"><span>"$"</span>
                                    <input inputmode="decimal" aria-label="Precio anterior en pesos" placeholder="Opcional"
                                        prop:value=move || form.was.get()
                                        on:input=move |ev| form.was.set(event_target_value(&ev))/>
                                </span>
                                {price_error("was")}
                            </label>
                        </div>
                        <FreeSwitch form/>
                        <CategoryField form store_categories/>
                        <StockStepper form/>
                        {price_error("stock")}
                    </div>
                </div>
                <label class="flex flex-col gap-1 text-xs font-semibold uppercase tracking-wide text-base-content/70">"Descripción"
                    <textarea class="textarea h-32 w-full text-sm font-normal normal-case tracking-normal text-base-content" maxlength=domain::PRODUCT_DESC_MAX
                        prop:value=move || form.description.get()
                        on:input=move |ev| form.description.set(event_target_value(&ev))></textarea>
                </label>
                <div class="sm:hidden">{visible_toggle()}</div>
                <div role="alert" class="text-sm text-error empty:hidden">{other_errors}</div>
                // Compu: Ficha completa, Borrar al centro, Descartar y Guardar.
                // Teléfono: barra fija abajo, sin Borrar (está en ⋯).
                <div class="mk-qfoot">
                    <div class="mk-qfoot-row">
                        <span class="flex gap-1"><button type="button" class="btn max-sm:btn-ghost max-sm:px-1" on:click=ficha>"Ficha completa ›"</button>
                            <button type="button" class="btn btn-ghost max-sm:hidden" disabled=move || duplicate.pending().get() on:click=on_duplicate>"Duplicar"</button></span>
                        <span class="max-sm:hidden"><button type="button" class="btn btn-ghost btn-sm text-error" on:click=ask_delete>"Borrar"</button></span>
                        <span class="text-xs text-base-content/60 sm:hidden" class:invisible=move || !ctx.panel_dirty.get()>"Cambios sin guardar"</span>
                        <span class="flex items-center justify-end gap-2">
                            <span class="mr-1 text-xs whitespace-nowrap text-base-content/60 max-sm:hidden" class:invisible=move || !ctx.panel_dirty.get()>"Cambios sin guardar"</span>
                            <button type="button" class="btn max-sm:btn-ghost" disabled=move || !ctx.panel_dirty.get() on:click=discard>"Descartar"</button>
                            <button type="button" class="btn btn-primary max-sm:hidden" disabled=move || save.pending().get() on:click=on_save>"Guardar"</button>
                        </span>
                    </div>
                    <button type="button" class="btn btn-primary w-full sm:hidden" disabled=move || save.pending().get() on:click=on_save>
                        {move || if save.pending().get() { "Guardando…" } else { "Guardar" }}
                    </button>
                </div>
            </div>
        </section>
    }
}

/// Stock del panel rápido: − número + (con «unidades» debajo). Con colores o
/// talles, el total, que se cambia en la ficha completa.
#[component]
pub(super) fn StockStepper(form: Form) -> impl IntoView {
    let count = move || {
        form.stock
            .with(|s| s.trim().replace('.', "").parse::<u32>().ok())
    };
    let set = move |n: u32| {
        form.stock.set(n.to_string());
        form.in_stock.set(n > 0);
    };
    view! {
        <div class="flex flex-col gap-1 text-xs text-base-content/70">
            <span class="mk-tip-legend flex items-center">"Stock"
                {move || form.variants.active().then(|| view! {
                    <ui::HelpTip id="tip-q-stock" label="Stock" text="Se cuenta por color y talle. Se cambia en Ficha completa."/>
                })}</span>
            {move || if form.variants.active() {
                view! {
                    <p class="rounded-box border border-base-300 px-4 py-3 text-sm text-base-content">
                        <b>{move || format!("{} unidades", form.variants.total())}</b>
                        <span class="text-base-content/60">" · por color y talle"</span>
                    </p>
                }.into_any()
            } else {
                view! {
                    <div class="flex items-center justify-center gap-4 rounded-box border border-base-300 px-3 py-2" role="group" aria-label="Stock">
                        <button type="button" class="btn btn-circle btn-soft" aria-label="Una unidad menos"
                            disabled=move || count().is_none_or(|n| n == 0)
                            on:click=move |_| if let Some(n) = count() { set(n.saturating_sub(1)); }>"−"</button>
                        <span class="flex min-w-16 flex-col items-center text-base-content">
                            <input class="w-16 bg-transparent text-center text-xl font-bold outline-none" inputmode="numeric"
                                aria-label="Unidades" placeholder="—"
                                prop:value=move || form.stock.get()
                                on:input=move |ev| {
                                    let v = event_target_value(&ev);
                                    if let Ok(n) = v.trim().parse::<u32>() { form.in_stock.set(n > 0); }
                                    form.stock.set(v);
                                }/>
                            <span class="text-xs text-base-content/60">
                                {move || match count() {
                                    Some(1) => "unidad",
                                    Some(_) => "unidades",
                                    None if form.in_stock.get() => "sin contar",
                                    None => "agotado",
                                }}
                            </span>
                        </span>
                        <button type="button" class="btn btn-circle btn-soft" aria-label="Una unidad más"
                            on:click=move |_| set(count().map_or(1, |n| n + 1))>"+"</button>
                    </div>
                }.into_any()
            }}
        </div>
    }
}

/// La ficha completa: todo el producto, en una ventana sobre la lista.
#[component]
pub(super) fn FichaDialog(ctx: ListCtx) -> impl IntoView {
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    // La ficha se arma recién en el navegador, ya hidratada la página: el
    // servidor no la manda (así no hay diferencias al hidratar).
    let mounted = RwSignal::new(false);
    Effect::new(move |_| mounted.set(true));
    // Solo en el navegador: la ficha se arma dentro de la lista, que ya
    // está dentro de un Suspense.
    let data = LocalResource::new(move || {
        let id = ctx.ficha_src.get();
        ctx.nonce.track();
        async move {
            match id {
                Some(id) => {
                    let key = if id.is_empty() {
                        "nuevo".to_string()
                    } else {
                        id
                    };
                    product_to_edit(ctx.slug.get_value(), key).await.map(Some)
                }
                None => Ok(None),
            }
        }
    });
    Effect::new(move |_| {
        let open = ctx.ficha.get();
        ctx.set_url(open.as_deref());
        if let Some(d) = dialog.get() {
            if open.is_some() && !d.open() {
                _ = d.show_modal();
            } else if open.is_none() && d.open() {
                d.close();
            }
        }
    });
    let close = move || {
        ctx.guard(ctx.ficha_dirty, move || {
            ctx.ficha_dirty.set(false);
            ctx.show_ficha(None);
        });
    };
    let step = move |dir: i32| {
        let Some(id) = ctx.ficha.get_untracked().filter(|id| !id.is_empty()) else {
            return;
        };
        if let Some(to) = ctx.neighbor(&id, dir) {
            ctx.guard(ctx.ficha_dirty, move || {
                ctx.ficha_dirty.set(false);
                ctx.selected.set(Some(to.clone()));
                ctx.show_ficha(Some(to.clone()));
            });
        }
    };
    let host = FichaHost {
        dirty: ctx.ficha_dirty,
        close: Callback::new(move |()| close()),
        prev: Callback::new(move |()| step(-1)),
        next: Callback::new(move |()| step(1)),
        has_prev: Signal::derive(move || {
            ctx.ficha
                .get()
                .filter(|i| !i.is_empty())
                .and_then(|i| ctx.neighbor(&i, -1))
                .is_some()
        }),
        has_next: Signal::derive(move || {
            ctx.ficha
                .get()
                .filter(|i| !i.is_empty())
                .and_then(|i| ctx.neighbor(&i, 1))
                .is_some()
        }),
        position: Signal::derive(move || {
            ctx.ficha
                .get()
                .filter(|i| !i.is_empty())
                .and_then(|id| {
                    ctx.shown.with(|ps| {
                        ps.iter()
                            .position(|p| p.id == id)
                            .map(|i| format!("{} de {}", i + 1, ps.len()))
                    })
                })
                .unwrap_or_default()
        }),
        saved: Callback::new(move |p: Product| {
            let id = p.id.clone();
            let is_new = ctx
                .products
                .with_untracked(|ps| ps.iter().all(|x| x.id != id));
            ctx.products
                .update(|ps| match ps.iter_mut().find(|x| x.id == id) {
                    Some(old) => *old = p,
                    None => ps.insert(0, p),
                });
            if is_new {
                ctx.reload.run(());
            } else {
                ctx.refresh_stats.run(());
            }
            ctx.selected.set(Some(id.clone()));
            // El nuevo pasa a ser este (‹ ›, Borrar y la dirección), sin
            // volver a cargar la ficha.
            ctx.ficha.update(|f| {
                if f.as_deref() == Some("") {
                    *f = Some(id);
                }
            });
        }),
        delete: ctx.ask_delete,
        again: Callback::new(move |()| {
            ctx.ficha_dirty.set(false);
            ctx.show_ficha(Some(String::new()));
            ctx.nonce.update(|n| *n += 1);
        }),
        discard: Callback::new(move |()| {
            ctx.ficha_dirty.set(false);
            ctx.nonce.update(|n| *n += 1);
        }),
    };
    view! {
        <dialog node_ref=dialog class="modal mk-ficha" aria-label="Ficha completa del producto"
            on:cancel=move |ev: leptos::ev::Event| { ev.prevent_default(); close(); }>
            <div class="modal-box flex h-[calc(100dvh-2rem)] w-[min(72rem,calc(100vw-2rem))] max-w-none flex-col gap-0 p-0 max-sm:h-dvh max-sm:max-h-none max-sm:w-full max-sm:rounded-none">
                {move || (mounted.get() && ctx.ficha_src.with(Option::is_some)).then(|| view! {
                <Transition fallback=|| view! { <ui::PanelSkeleton kind=ui::PanelSkeletonKind::Product/> }>
                    {move || Suspend::new(async move {
                        match data.await {
                            Ok(Some(Some(edit))) => {
                                let id = ctx.ficha_src.get_untracked().unwrap_or_default();
                                view! { <ProductForm slug=ctx.slug.get_value() id edit host/> }.into_any()
                            }
                            Ok(Some(None)) => view! { <SignInFirst back=format!("/tienda/{}/productos", ctx.slug.get_value())/> }.into_any(),
                            Ok(None) => ().into_any(),
                            Err(e) => view! {
                                <div class="flex flex-col items-start gap-3 p-6">
                                    <p role="alert" class="text-sm text-error">{error_text(&e)}</p>
                                    <button type="button" class="btn" on:click=move |_| { ctx.ficha_dirty.set(false); ctx.show_ficha(None); }>"Cerrar"</button>
                                </div>
                            }.into_any(),
                        }
                    })}
                </Transition>
                })}
            </div>
        </dialog>
    }
}

/// Lo que la ficha completa le avisa a la lista (o le pide) cuando se abre
/// en ventana.
#[derive(Clone, Copy)]
pub(super) struct FichaHost {
    pub(super) dirty: RwSignal<bool>,
    pub(super) close: Callback<()>,
    pub(super) prev: Callback<()>,
    pub(super) next: Callback<()>,
    pub(super) has_prev: Signal<bool>,
    pub(super) has_next: Signal<bool>,
    pub(super) position: Signal<String>,
    pub(super) saved: Callback<Product>,
    /// Borrar (id, nombre): pregunta la lista.
    pub(super) delete: Callback<(String, String)>,
    /// «+ Cargar otro producto»: la ficha vacía.
    pub(super) again: Callback<()>,
    pub(super) discard: Callback<()>,
}
