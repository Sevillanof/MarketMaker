//! Administración de etiquetas y categorías.

use super::*;

/// "Etiquetas": crear una etiqueta y elegir sus productos, cambiarle el
/// nombre o borrarla. A la izquierda las etiquetas; a la derecha la elegida.
#[component]
pub(super) fn TagManager(
    slug: String,
    /// Lo mínimo de todos los productos (se pide al abrir la ventana).
    picks: RwSignal<Vec<domain::ProductPick>>,
    stats: RwSignal<domain::ProductStats>,
    /// Vuelve a pedir la lista de afuera (cambiaron las etiquetas).
    reload: Callback<()>,
    /// El filtro de la lista: se limpia si se borra o renombra su etiqueta.
    tag: RwSignal<Option<String>>,
    dialog: NodeRef<leptos::html::Dialog>,
) -> impl IntoView {
    let slug = StoredValue::new(slug);
    let counts = Memo::new(move |_| stats.with(|s| s.tags.clone()));
    // La etiqueta que se está editando: `Some("")` es una nueva.
    let editing = RwSignal::new(None::<String>);
    let name = RwSignal::new(String::new());
    let picked = RwSignal::new(Vec::<String>::new());
    // Los que ya tenía la etiqueta al abrirla: van primero en la lista (no se reordena al tildar).
    let first = RwSignal::new(Vec::<String>::new());
    let search = RwSignal::new(String::new());
    let problem = RwSignal::new(None::<String>);
    let saved = RwSignal::new(false);
    let confirm = RwSignal::new(false);
    let name_ref = NodeRef::<leptos::html::Input>::new();

    let open = move |t: String| {
        picked.set(picks.with_untracked(|ps| {
            ps.iter()
                .filter(|p| !t.is_empty() && p.tags.contains(&t))
                .map(|p| p.id.clone())
                .collect()
        }));
        first.set(picked.get_untracked());
        name.set(t.clone());
        editing.set(Some(t));
        search.set(String::new());
        problem.set(None);
        saved.set(false);
        confirm.set(false);
        if let Some(i) = name_ref.get_untracked() {
            _ = i.focus();
        }
    };
    let done = move |r: Result<domain::TagSave, ServerFnError>, now: Option<String>| match r {
        Ok(domain::TagSave::Saved {
            stats: st,
            picks: ps,
        }) => {
            let old = editing.get_untracked().unwrap_or_default();
            if !old.is_empty() && tag.get_untracked().as_deref() == Some(old.as_str()) {
                tag.set(None);
            }
            stats.set(st);
            picks.set(ps);
            reload.run(());
            problem.set(None);
            confirm.set(false);
            saved.set(now.is_some());
            if let Some(n) = now.as_ref() {
                ui::use_notifier().success("Etiqueta guardada", n.clone());
            }
            match now {
                Some(n) => {
                    name.set(n.clone());
                    editing.set(Some(n));
                }
                None => editing.set(None),
            }
        }
        Ok(domain::TagSave::Invalid { error }) => problem.set(Some(error)),
        Err(e) => problem.set(Some(error_text(&e))),
    };
    let save = Action::new(move |_: &()| {
        let old = editing.get_untracked().unwrap_or_default();
        let n = name.get_untracked();
        let ids = picked.get_untracked();
        async move {
            let clean = domain::clean_tag(&n);
            let r = save_tag(slug.get_value(), old, n, ids).await;
            done(r, clean);
        }
    });
    let remove = Action::new(move |_: &()| {
        let t = editing.get_untracked().unwrap_or_default();
        async move {
            let r = delete_tag(slug.get_value(), t).await;
            done(r, None);
        }
    });
    let busy = move || save.pending().get() || remove.pending().get();
    let shown = Memo::new(move |_| {
        let q = search.get();
        let first = first.get();
        let words = domain::search_patterns(&q);
        picks.with(|ps| {
            let mut list = ps
                .iter()
                .filter(|p| {
                    let hay = domain::fold(&format!(
                        "{} {} {} {}",
                        p.name,
                        p.tags.join(" "),
                        p.category,
                        p.subcategory
                    ));
                    words.iter().all(|w| hay.contains(w.as_str()))
                })
                .map(|p| (p.id.clone(), p.name.clone(), p.image_url.clone()))
                .collect::<Vec<_>>();
            list.sort_by_key(|(id, _, _)| !first.contains(id));
            list
        })
    });
    let close = move |_| {
        if let Some(d) = dialog.get() {
            d.close();
        }
    };

    view! {
        <div class="flex items-start gap-3">
            <div class="grow">
                <h2 id="etiquetas-titulo" class="text-xl font-bold">"Etiquetas"</h2>
                <p class="text-sm text-base-content/70">"Sirven para agrupar productos. Con un bloque de etiquetas en tu tienda, tus clientes las tocan para ver solo esos."</p>
            </div>
            <button type="button" class="btn btn-ghost btn-sm btn-square" aria-label="Cerrar" on:click=close>"✕"</button>
        </div>
        <div class="mt-4 grid min-h-[26rem] grid-cols-[14rem_1fr] gap-5">
            <div class="flex flex-col gap-1 border-r border-base-300 pr-4">
                <button type="button" class="btn btn-primary btn-sm mb-2 justify-start" on:click=move |_| open(String::new())>"+ Nueva etiqueta"</button>
                <ul class="flex flex-col gap-0.5 overflow-y-auto" aria-label="Etiquetas de la tienda">
                    {move || counts.get().into_iter().map(|c| {
                        let t = c.tag.clone();
                        let t2 = c.tag.clone();
                        let on = move || editing.get().as_deref() == Some(t.as_str());
                        view! {
                            <li>
                                <button type="button" class="flex w-full items-center justify-between gap-2 rounded-field px-3 py-2 text-left text-sm hover:bg-base-200"
                                    class:bg-primary=on.clone()
                                    class:text-primary-content=on.clone()
                                    class:hover:bg-primary=on.clone()
                                    aria-current=move || on().then_some("true")
                                    on:click=move |_| open(t2.clone())>
                                    <span class="truncate">{c.tag.clone()}</span>
                                    <span class="opacity-70">{c.products}</span>
                                </button>
                            </li>
                        }
                    }).collect_view()}
                </ul>
                {move || counts.with(Vec::is_empty).then(|| view! {
                    <p class="px-1 text-sm text-base-content/60">"Todavía no hay etiquetas."</p>
                })}
            </div>
            <div class="flex min-w-0 flex-col gap-3">
                {move || match editing.get() {
                    None => view! {
                        <div class="flex h-full flex-col items-center justify-center gap-2 text-center text-base-content/70">
                            <p>"Elegí una etiqueta de la izquierda para cambiarle el nombre o sus productos, o creá una nueva."</p>
                        </div>
                    }.into_any(),
                    Some(t) => {
                        let is_new = t.is_empty();
                        view! {
                            <form class="flex min-h-0 flex-1 flex-col gap-3" on:submit=move |ev| { ev.prevent_default(); save.dispatch(()); }>
                                <label class="flex flex-col gap-1">
                                    <span class="text-sm font-medium">{if is_new { "Nombre de la etiqueta nueva" } else { "Nombre" }}</span>
                                    <input node_ref=name_ref class="input w-full" maxlength="30" required=true
                                        placeholder="Por ejemplo: ofertas, verano, regalos"
                                        prop:value=move || name.get()
                                        on:input=move |ev| { name.set(event_target_value(&ev)); saved.set(false); }/>
                                </label>
                                <fieldset class="flex min-h-0 flex-1 flex-col gap-2">
                                    <legend class="mb-1 text-sm font-medium">
                                        "Productos con esta etiqueta "
                                        <span class="font-normal text-base-content/60">{move || format!("({} elegidos)", picked.with(Vec::len))}</span>
                                    </legend>
                                    <input type="search" class="input input-sm w-full" placeholder="Buscar producto" aria-label="Buscar producto"
                                        prop:value=move || search.get()
                                        on:input=move |ev| search.set(event_target_value(&ev))/>
                                    <ul class="max-h-64 min-h-0 overflow-y-auto rounded-field border border-base-300">
                                        <For each=move || shown.get() key=|p| p.0.clone() let:p>
                                            {
                                                let (id, pname, img) = p;
                                                let id2 = id.clone();
                                                let checked = move || picked.with(|l| l.contains(&id));
                                                view! {
                                                    <li class="border-b border-base-200 last:border-0">
                                                        <label class="flex cursor-pointer items-center gap-3 px-3 py-1.5 hover:bg-base-200">
                                                            <input type="checkbox" class="checkbox checkbox-sm checkbox-primary"
                                                                prop:checked=checked
                                                                on:change=move |ev| {
                                                                    let on = event_target_checked(&ev);
                                                                    saved.set(false);
                                                                    picked.update(|l| {
                                                                        l.retain(|x| x != &id2);
                                                                        if on { l.push(id2.clone()); }
                                                                    });
                                                                }/>
                                                            <span class="h-8 w-10 shrink-0 overflow-hidden rounded bg-base-200"><ui::Image src=img alt=""/></span>
                                                            <span class="truncate text-sm">{pname}</span>
                                                        </label>
                                                    </li>
                                                }
                                            }
                                        </For>
                                    </ul>
                                </fieldset>
                                {move || problem.get().map(|e| view! { <div role="alert" class="alert alert-error text-sm">{e}</div> })}
                                {move || if confirm.get() {
                                    let n = picked.with(Vec::len);
                                    view! {
                                        <div role="alert" class="alert alert-warning flex flex-wrap text-sm">
                                            <span class="grow">{format!("¿Borrar «{}»? Se va a sacar de {n} producto{}. Los productos no se borran.", editing.get_untracked().unwrap_or_default(), if n == 1 { "" } else { "s" })}</span>
                                            <button type="button" class="btn btn-sm" on:click=move |_| confirm.set(false)>"Cancelar"</button>
                                            <button type="button" class="btn btn-error btn-sm" disabled=busy on:click=move |_| { remove.dispatch(()); }>"Borrar etiqueta"</button>
                                        </div>
                                    }.into_any()
                                } else {
                                    view! {
                                        <div class="flex items-center gap-2">
                                            <button type="submit" class="btn btn-primary" disabled=busy>
                                                {if is_new { "Crear etiqueta" } else { "Guardar cambios" }}
                                            </button>
                                            <span class="grow"></span>
                                            {(!is_new).then(|| view! {
                                                <button type="button" class="btn btn-ghost btn-sm text-error" on:click=move |_| confirm.set(true)>"Borrar etiqueta"</button>
                                            })}
                                        </div>
                                    }.into_any()
                                }}
                            </form>
                        }.into_any()
                    }
                }}
            </div>
        </div>
    }
}

/// «Categorías»: las de la tienda con sus subcategorías, para cambiarles el
/// nombre o sacarlas. Se crean al ponerlas en un producto.
#[component]
pub(super) fn CategoryManager(
    slug: String,
    picks: RwSignal<Vec<domain::ProductPick>>,
    stats: RwSignal<domain::ProductStats>,
    /// Vuelve a pedir la lista de afuera (cambiaron las categorías).
    reload: Callback<()>,
    /// Orden elegido por el dueño (y las categorías nuevas aún sin productos).
    order: RwSignal<Vec<String>>,
    dialog: NodeRef<leptos::html::Dialog>,
) -> impl IntoView {
    let slug = StoredValue::new(slug);
    let cats = Memo::new(move |_| {
        let counted = stats.with(|s| s.categories.clone());
        order.with(|o| domain::order_categories(counted, o, true))
    });
    // La que se está renombrando o por borrar: (categoría, subcategoría).
    let editing = RwSignal::new(None::<(String, String)>);
    let doomed = RwSignal::new(None::<(String, String)>);
    let name = RwSignal::new(String::new());
    let fresh = RwSignal::new(String::new());
    let problem = RwSignal::new(None::<String>);
    let add_problem = RwSignal::new(None::<String>);
    // Índice de la categoría que se está arrastrando.
    let dragging = RwSignal::new(None::<usize>);
    let done = move |r: Result<domain::TagSave, ServerFnError>| match r {
        Ok(domain::TagSave::Saved {
            stats: st,
            picks: ps,
        }) => {
            // El servidor ya cambió el orden guardado; acá se hace lo mismo.
            if let Some((c, _)) = editing.get_untracked().filter(|(_, s)| s.is_empty()) {
                let n = domain::clean_category(&name.get_untracked());
                order.update(|o| {
                    o.iter_mut()
                        .filter(|x| **x == c)
                        .for_each(|x| x.clone_from(&n))
                });
            }
            if let Some((c, _)) = doomed.get_untracked().filter(|(_, s)| s.is_empty()) {
                order.update(|o| o.retain(|x| *x != c));
            }
            stats.set(st);
            picks.set(ps);
            reload.run(());
            problem.set(None);
            editing.set(None);
            doomed.set(None);
        }
        Ok(domain::TagSave::Invalid { error }) => problem.set(Some(error)),
        Err(e) => problem.set(Some(error_text(&e))),
    };
    let rename = Action::new(move |_: &()| {
        let (c, s) = editing.get_untracked().unwrap_or_default();
        let n = name.get_untracked();
        async move { done(rename_category(slug.get_value(), c, s, n).await) }
    });
    let remove = Action::new(move |_: &()| {
        let (c, s) = doomed.get_untracked().unwrap_or_default();
        async move { done(delete_category(slug.get_value(), c, s).await) }
    });
    // Guarda el orden; `adding` dice si el error va bajo el campo de nueva.
    let save = Action::new(move |(names, adding): &(Vec<String>, bool)| {
        let (names, adding) = (names.clone(), *adding);
        let before = order.get_untracked();
        order.set(names.clone());
        async move {
            let shown = if adding { add_problem } else { problem };
            match save_category_order(slug.get_value(), names).await {
                Ok(Ok(clean)) => {
                    order.set(clean);
                    shown.set(None);
                    if adding {
                        fresh.set(String::new());
                    }
                }
                Ok(Err(e)) => {
                    order.set(before);
                    shown.set(Some(e));
                }
                Err(e) => {
                    order.set(before);
                    shown.set(Some(error_text(&e)));
                }
            }
        }
    });
    let busy = move || rename.pending().get() || remove.pending().get() || save.pending().get();
    let names_now =
        move || cats.with_untracked(|cs| cs.iter().map(|c| c.name.clone()).collect::<Vec<_>>());
    let move_to = move |from: usize, to: usize| {
        let mut names = names_now();
        if from >= names.len() || to >= names.len() || from == to {
            return;
        }
        let n = names.remove(from);
        names.insert(to, n);
        save.dispatch((names, false));
    };
    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let n = domain::clean_category(&fresh.get_untracked());
        if n.is_empty() {
            add_problem.set(Some("Escribí un nombre.".into()));
            return;
        }
        let mut names = names_now();
        if names.iter().any(|c| c.to_lowercase() == n.to_lowercase()) {
            add_problem.set(Some("Ya hay una categoría con ese nombre.".into()));
            return;
        }
        names.push(n);
        save.dispatch((names, true));
    };
    let close = move |_| {
        if let Some(d) = dialog.get() {
            d.close();
        }
    };
    let row = move |label: String, cat: String, sub: String, n: usize, at: Option<usize>| {
        let key = (cat, sub);
        let (k_edit, k_doom, k_start, k_ask) = (key.clone(), key.clone(), key.clone(), key.clone());
        let is_sub = !key.1.is_empty();
        let label2 = label.clone();
        let label3 = label.clone();
        view! {
            <li class=if is_sub { "ml-12 border-b border-base-200 py-1.5 last:border-0" } else { "border-b border-base-200 py-2 last:border-0" }>
                {move || if editing.get().as_ref() == Some(&k_edit) {
                    view! {
                        <form class="flex flex-wrap items-center gap-2" on:submit=move |ev| { ev.prevent_default(); rename.dispatch(()); }>
                            <input class="input input-sm grow" maxlength=domain::CATEGORY_MAX required=true
                                aria-label="Nombre nuevo"
                                prop:value=move || name.get()
                                on:input=move |ev| name.set(event_target_value(&ev))/>
                            <button type="submit" class="btn btn-primary btn-sm" disabled=busy>"Guardar"</button>
                            <button type="button" class="btn btn-ghost btn-sm" on:click=move |_| editing.set(None)>"Cancelar"</button>
                        </form>
                    }.into_any()
                } else if doomed.get().as_ref() == Some(&k_doom) {
                    view! {
                        <div role="alert" class="alert alert-warning flex flex-wrap text-sm">
                            <span class="grow">{if n == 0 {
                                format!("¿Sacar «{label2}»?")
                            } else {
                                format!("¿Sacar «{}»? Los productos no se borran: quedan {}.", label2, if is_sub { "sin subcategoría" } else { "sin categoría" })
                            }}</span>
                            <button type="button" class="btn btn-sm" on:click=move |_| doomed.set(None)>"Cancelar"</button>
                            <button type="button" class="btn btn-error btn-sm" disabled=busy on:click=move |_| { remove.dispatch(()); }>"Sacar"</button>
                        </div>
                    }.into_any()
                } else {
                    let (ks, ka) = (k_start.clone(), k_ask.clone());
                    let l = label3.clone();
                    let l2 = label3.clone();
                    view! {
                        <div class="flex items-center gap-2">
                            {at.map(|i| view! {
                                <button type="button" draggable="true"
                                    class="btn btn-ghost btn-xs btn-square cursor-grab text-base-content/50 active:cursor-grabbing"
                                    aria-label=format!("Mover {l2}. Usá las flechas arriba y abajo")
                                    title="Arrastrá para ordenar"
                                    disabled=busy
                                    on:keydown=move |ev| match ev.key().as_str() {
                                        "ArrowUp" if i > 0 => { ev.prevent_default(); move_to(i, i - 1); }
                                        "ArrowDown" => { ev.prevent_default(); move_to(i, i + 1); }
                                        _ => {}
                                    }
                                    on:dragstart=move |ev| {
                                        use leptos::wasm_bindgen::JsCast;
                                        if let Some(dt) = ev.data_transfer() {
                                            _ = dt.set_data("text/plain", &i.to_string());
                                            dt.set_effect_allowed("move");
                                            if let Some(li) = ev.target()
                                                .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
                                                .and_then(|e| e.closest("li").ok().flatten())
                                            {
                                                dt.set_drag_image(&li, 16, 16);
                                            }
                                        }
                                        dragging.set(Some(i));
                                    }
                                    on:dragend=move |_| dragging.set(None)>
                                    "⠿"
                                </button>
                            })}
                            <span class="grow truncate">{label3.clone()}</span>
                            <span class="text-sm text-base-content/60">{n}</span>
                            <button type="button" class="btn btn-ghost btn-xs" aria-label=format!("Cambiar el nombre de {l}")
                                on:click=move |_| { name.set(if ks.1.is_empty() { ks.0.clone() } else { ks.1.clone() }); problem.set(None); doomed.set(None); editing.set(Some(ks.clone())); }>"Renombrar"</button>
                            <button type="button" class="btn btn-ghost btn-xs text-error" aria-label=format!("Sacar {l}")
                                on:click=move |_| { problem.set(None); editing.set(None); doomed.set(Some(ka.clone())); }>"Sacar"</button>
                        </div>
                    }.into_any()
                }}
            </li>
        }
    };
    view! {
        <div class="flex items-start gap-3">
            <div class="grow">
                <h2 id="categorias-titulo" class="text-xl font-bold">"Categorías"</h2>
                <p class="text-sm text-base-content/70">"Arrastrá ⠿ para elegir en qué orden las ven tus clientes. Cada producto tiene una categoría y, si querés, una subcategoría."</p>
            </div>
            <button type="button" class="btn btn-ghost btn-sm btn-square" aria-label="Cerrar" on:click=close>"✕"</button>
        </div>
        <form class="mt-4 flex items-start gap-2" on:submit=add>
            <div class="grow">
                <input class="input input-sm w-full" maxlength=domain::CATEGORY_MAX
                    placeholder="Nueva categoría" aria-label="Nombre de la categoría nueva"
                    aria-invalid=move || add_problem.with(Option::is_some).then_some("true")
                    prop:value=move || fresh.get()
                    on:input=move |ev| { fresh.set(event_target_value(&ev)); add_problem.set(None); }/>
                {move || add_problem.get().map(|e| view! { <p class="mt-1 text-sm text-error">{e}</p> })}
            </div>
            <button type="submit" class="btn btn-sm" disabled=busy>"+ Agregar"</button>
        </form>
        <ul class="mt-3 max-h-96 overflow-y-auto" aria-label="Categorías de la tienda">
            {move || cats.get().into_iter().enumerate().map(|(i, c)| {
                let over = RwSignal::new(false);
                view! {
                    <li class="rounded-field transition-colors"
                        class:bg-base-200=move || over.get()
                        class:opacity-40=move || dragging.get() == Some(i)
                        on:dragover=move |ev| {
                            if dragging.get_untracked().is_some() {
                                ev.prevent_default();
                                over.set(true);
                            }
                        }
                        on:dragleave=move |_| over.set(false)
                        on:drop=move |ev| {
                            ev.prevent_default();
                            over.set(false);
                            if let Some(from) = dragging.get_untracked() {
                                dragging.set(None);
                                move_to(from, i);
                            }
                        }>
                        <ul>
                            {row(c.name.clone(), c.name.clone(), String::new(), c.products, Some(i))}
                            {c.subs.iter().map(|(s, n)| row(s.clone(), c.name.clone(), s.clone(), *n, None)).collect_view()}
                        </ul>
                    </li>
                }
            }).collect_view()}
        </ul>
        {move || cats.with(Vec::is_empty).then(|| view! {
            <p class="mt-2 text-sm text-base-content/60">"Todavía no hay categorías. Agregá una arriba o elegila al cargar un producto."</p>
        })}
        {move || problem.get().map(|e| view! { <p role="alert" class="mt-3 text-sm text-error">{e}</p> })}
    }
}
