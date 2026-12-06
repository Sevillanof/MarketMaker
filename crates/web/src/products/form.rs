//! La ficha completa: formulario, fotos, categoría, etiquetas y encuadre.

use super::*;

/// Lo que se está escribiendo en el formulario.
#[derive(Clone, Copy)]
pub(super) struct Form {
    pub(super) name: RwSignal<String>,
    pub(super) price: RwSignal<String>,
    pub(super) was: RwSignal<String>,
    pub(super) description: RwSignal<String>,
    pub(super) photos: RwSignal<Vec<String>>,
    /// Encuadre de cada foto en este producto.
    pub(super) fits: RwSignal<BTreeMap<String, PhotoFit>>,
    pub(super) tags: RwSignal<Vec<String>>,
    pub(super) category: RwSignal<String>,
    pub(super) subcategory: RwSignal<String>,
    pub(super) in_stock: RwSignal<bool>,
    /// Cantidad disponible; vacío si no se cuenta.
    pub(super) stock: RwSignal<String>,
    pub(super) visible: RwSignal<bool>,
    /// «Producto gratis»: permite el precio $ 0.
    pub(super) free: RwSignal<bool>,
    /// Peso (kg) y medidas (cm) para el envío; todo vacío: el paquete de la tienda.
    pub(super) weight: RwSignal<String>,
    pub(super) length: RwSignal<String>,
    pub(super) width: RwSignal<String>,
    pub(super) height: RwSignal<String>,
    /// Colores y talles, con el stock de cada combinación.
    pub(super) variants: crate::variants_field::VariantsForm,
}

impl Form {
    pub(super) fn new(p: &Product) -> Self {
        let money = |c: i64| {
            if c > 0 {
                domain::price_input(c)
            } else {
                String::new()
            }
        };
        Self {
            name: RwSignal::new(p.name.clone()),
            free: RwSignal::new(p.free),
            price: RwSignal::new(if p.id.is_empty() && p.price_cents == 0 && !p.free {
                String::new()
            } else {
                domain::price_input(p.price_cents)
            }),
            was: RwSignal::new(money(p.compare_at_cents)),
            description: RwSignal::new(p.description.clone()),
            photos: RwSignal::new(p.all_photos()),
            fits: RwSignal::new(p.photo_fits.clone()),
            tags: RwSignal::new(p.tags.clone()),
            category: RwSignal::new(p.category.clone()),
            subcategory: RwSignal::new(p.subcategory.clone()),
            in_stock: RwSignal::new(p.in_stock || p.stock.is_some()),
            stock: RwSignal::new(p.stock.map(|s| s.to_string()).unwrap_or_default()),
            visible: RwSignal::new(p.visible),
            weight: RwSignal::new(
                p.parcel
                    .map(|x| domain::kg_input(x.weight_g))
                    .unwrap_or_default(),
            ),
            length: RwSignal::new(
                p.parcel
                    .map(|x| domain::cm_input(x.length_mm))
                    .unwrap_or_default(),
            ),
            width: RwSignal::new(
                p.parcel
                    .map(|x| domain::cm_input(x.width_mm))
                    .unwrap_or_default(),
            ),
            height: RwSignal::new(
                p.parcel
                    .map(|x| domain::cm_input(x.height_mm))
                    .unwrap_or_default(),
            ),
            variants: crate::variants_field::VariantsForm::new(&p.variants),
        }
    }

    /// El producto tal como quedaría, o los problemas con los precios.
    pub(super) fn product(&self, id: &str) -> Result<Product, Vec<String>> {
        let mut errors = Vec::new();
        if self.name.with(|n| n.trim().is_empty()) {
            errors.push("Poné un nombre al producto.".to_string());
        }
        let price = self.price.get();
        let price_cents = if price.trim().is_empty() && self.free.get() {
            0
        } else if price.trim().is_empty() {
            errors.push("Poné el precio.".to_string());
            0
        } else {
            domain::parse_price(&price).unwrap_or_else(|| {
                errors.extend(domain::price_problem(&price, "El precio"));
                0
            })
        };
        let was = self.was.get();
        let compare_at_cents = if was.trim().is_empty() {
            0
        } else {
            domain::parse_price(&was).unwrap_or_else(|| {
                errors.extend(domain::price_problem(&was, "El precio anterior"));
                0
            })
        };
        let stock_text = self.stock.get();
        let stock = if stock_text.trim().is_empty() {
            None
        } else {
            match stock_text.trim().replace('.', "").parse::<u32>() {
                Ok(n) => Some(n),
                Err(_) => {
                    errors.push(
                        "La cantidad tiene que ser un número entero, como 5, sin signo menos, o quedar vacía."
                            .to_string(),
                    );
                    None
                }
            }
        };
        let variants = self.variants.variants().unwrap_or_else(|e| {
            errors.push(e);
            domain::Variants::default()
        });
        // Con variantes, el stock es la suma de las combinaciones.
        let stock = if variants.is_empty() {
            stock
        } else {
            Some(variants.total())
        };
        let parcel = domain::parse_parcel(
            &self.weight.get(),
            &self.length.get(),
            &self.width.get(),
            &self.height.get(),
        )
        .unwrap_or_else(|e| {
            errors.push(e);
            None
        });
        let photos = self.photos.get();
        let p = Product {
            id: id.to_string(),
            name: self.name.get(),
            price_cents,
            image_url: photos.first().cloned().unwrap_or_default(),
            description: self.description.get(),
            compare_at_cents,
            in_stock: self.in_stock.get() || stock.is_some(),
            stock,
            visible: self.visible.get(),
            photos,
            tags: self.tags.get(),
            category: self.category.get(),
            subcategory: self.subcategory.get(),
            photo_fits: self.fits.get(),
            example: false,
            parcel,
            variants,
            free: self.free.get(),
        };
        if errors.is_empty() {
            Ok(p)
        } else {
            Err(errors)
        }
    }

    pub(super) fn add_tags(&self, text: &str) {
        let new = domain::clean_tags(text.split(','));
        self.tags.update(|t| {
            for tag in new {
                if !t.contains(&tag) {
                    t.push(tag);
                }
            }
        });
    }
}

/// A qué campo del formulario de producto va un error (para mostrarlo
/// debajo): `name`, `price`, `was`, `stock`, `description`, `photos` o
/// `general`.
pub(super) fn error_field(e: &str) -> &'static str {
    let e = e.to_lowercase();
    if e.contains("el peso") || e.contains("medidas en") {
        "parcel"
    } else if e.contains("precio anterior") {
        "was"
    } else if e.contains("precio") {
        "price"
    } else if e.contains("nombre") {
        "name"
    } else if e.contains("cantidad") || e.contains("stock") {
        "stock"
    } else if e.contains("descripción") {
        "description"
    } else if e.contains("foto") {
        "photos"
    } else {
        "general"
    }
}

/// Lleva la vista y el foco al campo del primer error.
pub(super) fn focus_first_error(errors: &[String]) {
    let Some(first) = errors.first() else {
        return;
    };
    let id = match error_field(first) {
        "name" => "p-name",
        "price" => "p-price",
        "was" => "p-was",
        "stock" => "p-stock",
        "parcel" => "p-weight",
        "description" => "p-description",
        _ => return,
    };
    request_animation_frame(move || {
        use leptos::wasm_bindgen::JsCast;
        if let Some(el) = document()
            .get_element_by_id(id)
            .and_then(|e| e.dyn_into::<leptos::web_sys::HtmlElement>().ok())
        {
            _ = el.focus();
        }
    });
}

#[component]
pub(super) fn ProductForm(slug: String, id: String, edit: ProductEdit, host: FichaHost) -> impl IntoView {
    let form = Form::new(&edit.product);
    let id = RwSignal::new(id);
    let slug = StoredValue::new(slug);
    let store_tags = StoredValue::new(edit.store_tags);
    let store_categories = StoredValue::new(edit.store_categories);
    // Peso y medidas solo sirven con Andreani (o si ya estaban cargados).
    let show_parcel = edit.andreani || edit.product.parcel.is_some();
    let errors = RwSignal::new(Vec::<String>::new());
    let saved = RwSignal::new(false);
    let dirty = host.dirty;
    dirty.set(false);
    // El nombre del producto recién creado: muestra qué hacer después.
    let created = RwSignal::new(None::<(String, bool)>);
    let store_url = edit.store_url.clone();
    let published = edit.published;
    // Cualquier cambio en el formulario saca el "Guardado".
    Effect::new(move |first: Option<()>| {
        form.name.track();
        form.price.track();
        form.free.track();
        form.was.track();
        form.description.track();
        form.photos.track();
        form.fits.track();
        form.tags.track();
        form.category.track();
        form.subcategory.track();
        form.in_stock.track();
        form.stock.track();
        form.visible.track();
        form.weight.track();
        form.length.track();
        form.width.track();
        form.height.track();
        form.variants.track();
        if first.is_some() {
            dirty.set(true);
            saved.set(false);
            errors.set(Vec::new());
        }
    });

    // Cerrar la pestaña o recargar con cambios sin guardar: el navegador avisa.
    #[cfg(feature = "hydrate")]
    {
        let handle = window_event_listener(leptos::ev::beforeunload, move |ev| {
            if dirty.get_untracked() {
                ev.prevent_default();
                ev.set_return_value("");
            }
        });
        on_cleanup(move || handle.remove());
    }

    let save = Action::new(move |p: &Product| {
        let p = p.clone();
        async move {
            (
                save_product(slug.get_value(), id.get_untracked(), p.clone()).await,
                p,
            )
        }
    });
    Effect::new(move |_| match save.value().get() {
        Some((
            Ok(SaveResult {
                id: new_id,
                outcome: ProductSave::Saved,
            }),
            mut p,
        )) => {
            errors.set(Vec::new());
            dirty.set(false);
            saved.set(true);
            ui::use_notifier().success(
                if id.get_untracked().is_empty() {
                    "Producto creado"
                } else {
                    "Producto guardado"
                },
                form.name.get_untracked().trim().to_string(),
            );
            if id.get_untracked().is_empty() {
                created.set(Some((
                    form.name.get_untracked().trim().to_string(),
                    form.visible.get_untracked(),
                )));
                id.set(new_id.clone());
            }
            _ = domain::tidy_product(&mut p);
            p.id = new_id;
            host.saved.run(p);
        }
        Some((
            Ok(SaveResult {
                outcome: ProductSave::Invalid { errors: e },
                ..
            }),
            _,
        )) => {
            focus_first_error(&e);
            errors.set(e);
        }
        Some((Err(e), _)) => errors.set(vec![error_text(&e)]),
        None => {}
    });
    let on_save = move || match form.product(&id.get_untracked()) {
        Ok(p) => {
            errors.set(Vec::new());
            save.dispatch(p);
        }
        Err(e) => {
            focus_first_error(&e);
            errors.set(e);
        }
    };
    // Los errores de un campo, para mostrarlos debajo de él.
    let field_error = move |field: &'static str| {
        move || {
            errors.with(|es| {
                es.iter()
                    .filter(|e| error_field(e) == field)
                    .map(
                        |e| view! { <p class="label whitespace-normal text-error">{e.clone()}</p> },
                    )
                    .collect_view()
            })
        }
    };
    let has_error =
        move |field: &'static str| errors.with(|es| es.iter().any(|e| error_field(e) == field));
    // Al salir de un precio: si se entiende, se reescribe como se va a leer
    // (1500.50 → 1.500,50) para que no haya sorpresas; si no, el error va
    // debajo del campo sin esperar a "Guardar".
    let check_price = move |value: RwSignal<String>, campo: &'static str, field: &'static str| {
        let text = value.get_untracked();
        let problem = if text.trim().is_empty() {
            None
        } else if let Some(cents) = domain::parse_price(&text) {
            value.set(domain::price_input(cents));
            None
        } else {
            domain::price_problem(&text, campo)
        };
        errors.update(|es| {
            es.retain(|e| error_field(e) != field);
            es.extend(problem);
        });
    };
    let save_label = move || {
        if save.pending().get() {
            "Guardando…"
        } else if id.get().is_empty() {
            "Crear producto"
        } else {
            "Guardar"
        }
    };
    let ask_delete = move |_| {
        host.delete
            .run((id.get_untracked(), form.name.get_untracked()))
    };
    let menu_id = format!("mk-fmenu-{}", id.get_untracked());

    let title = move || {
        let n = form.name.get();
        if !n.trim().is_empty() {
            n
        } else if id.get().is_empty() {
            "Nuevo producto".into()
        } else {
            "Producto sin nombre".into()
        }
    };
    let preview = move || {
        form.product(&id.get()).ok().map(|mut p| {
            _ = domain::tidy_product(&mut p);
            p
        })
    };
    // La foto que se está encuadrando sobre la vista previa (si sigue estando).
    let adjusting = RwSignal::new(None::<String>);
    let adjusting_now = Memo::new(move |_| {
        adjusting
            .get()
            .filter(|url| form.photos.with(|p| p.contains(url)))
    });

    view! {
        // Arriba: el nombre, la posición en la lista, ‹ › y cerrar.
        <header class="flex items-center gap-2 border-b border-base-200 px-5 py-3 max-sm:px-3">
            <button type="button" class="btn btn-ghost btn-sm btn-square min-h-11 min-w-11 sm:hidden" aria-label="Cerrar la ficha" on:click=move |_| host.close.run(())>"✕"</button>
            <div class="min-w-0 grow">
                <p class="text-xs font-semibold uppercase tracking-wide text-base-content/60 max-sm:hidden">"Ficha completa"</p>
                <h2 class="truncate text-xl font-bold max-sm:text-base">{title}</h2>
            </div>
            <span class="text-sm text-base-content/60 max-sm:hidden" role="status" aria-live="polite">
                {move || if save.pending().get() { "Guardando…" } else { "" }}
            </span>
            <span class="text-xs text-base-content/60 max-sm:hidden">{move || host.position.get()}</span>
            <button type="button" class="btn btn-sm btn-square min-h-11 min-w-11 sm:min-h-8 sm:min-w-8" aria-label="Producto anterior" disabled=move || !host.has_prev.get() on:click=move |_| host.prev.run(())>"‹"</button>
            <button type="button" class="btn btn-sm btn-square min-h-11 min-w-11 sm:min-h-8 sm:min-w-8" aria-label="Producto siguiente" disabled=move || !host.has_next.get() on:click=move |_| host.next.run(())>"›"</button>
            // En el teléfono Borrar va en ⋯, lejos de Guardar.
            {move || (!id.get().is_empty()).then(|| {
                let menu_id = menu_id.clone();
                view! {
                    <button type="button" class="btn btn-sm btn-square min-h-11 min-w-11 sm:hidden" aria-label="Más acciones" popovertarget=menu_id.clone()>"⋯"</button>
                    <div id=menu_id popover="auto" class="mk-pmenu">
                        <button type="button" class="btn btn-ghost w-full justify-start text-error" on:click=ask_delete>"Borrar producto…"</button>
                    </div>
                }
            })}
            <button type="button" class="btn btn-ghost btn-sm btn-square max-sm:hidden" aria-label="Cerrar la ficha" on:click=move |_| host.close.run(())>"✕"</button>
        </header>
        <div class="flex min-h-0 grow flex-col gap-5 overflow-y-auto overscroll-contain px-5 py-4 max-sm:px-4">
        {move || created.get().filter(|_| !dirty.get()).map(|(name, shown)| {
            let store = store_url.clone();
            view! {
                <div role="status" class="flex flex-wrap items-center gap-3 rounded-box border border-emerald-300 bg-emerald-50 px-4 py-3 text-emerald-900">
                    <span class="grid size-7 shrink-0 place-items-center rounded-full bg-success text-success-content"><ui::Icon class="size-[18px]" name="check"/></span>
                    <p class="min-w-0 grow"><b>{format!("Creaste «{name}».")}</b>{if !shown { " Está oculto: tus clientes no lo ven hasta que lo muestres." } else if published { " Ya está en tu tienda." } else { " Se va a ver cuando publiques la tienda." }}</p>
                    <button type="button" class="btn btn-primary btn-sm" on:click=move |_| host.again.run(())>"+ Cargar otro producto"</button>
                    <a class="btn btn-outline btn-sm" href=store target="_blank" rel="noopener">
                        "Ver en mi tienda"<ui::Icon class="size-4" name="external"/><span class="sr-only">" (se abre en otra pestaña)"</span>
                    </a>
                    <button type="button" class="btn btn-ghost btn-sm" on:click=move |_| host.close.run(())>"Volver a la lista"</button>
                </div>
            }
        })}
        // Solo lo que no es de un campo (la conexión, por ejemplo); lo demás
        // va debajo de cada campo.
        <div role="alert" class="text-sm text-error empty:hidden">
            {move || errors.with(|es| es.iter().filter(|e| error_field(e) == "general").map(|e| view! { <p>{e.clone()}</p> }).collect_view())}
        </div>
        <div class="grid items-start gap-6 lg:grid-cols-[1fr_340px]">
            <div><div class="flex flex-col gap-5">
                <fieldset class="fieldset">
                    <legend class="fieldset-legend">"Nombre"</legend>
                    <input id="p-name" class="input w-full" class:input-error=move || has_error("name")
                        aria-invalid=move || has_error("name").to_string()
                        maxlength=domain::PRODUCT_NAME_MAX placeholder="Por ejemplo: Taza de cerámica"
                        prop:value=move || form.name.get()
                        on:input=move |ev| form.name.set(event_target_value(&ev))/>
                    {field_error("name")}
                </fieldset>
                <div class="grid gap-4 sm:grid-cols-2">
                    <fieldset class="fieldset">
                        <legend class="fieldset-legend">"Precio"</legend>
                        <label class="input w-full" class:input-error=move || has_error("price")><span>"$"</span>
                            <input id="p-price" inputmode="decimal" placeholder="45.999,90" aria-label="Precio en pesos"
                                aria-invalid=move || has_error("price").to_string()
                                prop:value=move || form.price.get()
                                on:input=move |ev| form.price.set(event_target_value(&ev))
                                on:blur=move |_| check_price(form.price, "El precio", "price")/>
                        </label>
                        {field_error("price")}
                        <FreeSwitch form/>
                    </fieldset>
                    <fieldset class="fieldset">
                        <legend class="fieldset-legend mk-tip-legend">"Precio anterior " <span class="font-normal text-base-content/60">"(opcional)"</span>
                            <ui::HelpTip id="tip-was" label="Precio anterior" text="Si está en oferta, se muestra tachado al lado del precio. Vacío si no."/></legend>
                        <label class="input w-full" class:input-error=move || has_error("was")><span>"$"</span>
                            <input id="p-was" inputmode="decimal" placeholder="Vacío si no está en oferta" aria-label="Precio anterior en pesos"
                                aria-invalid=move || has_error("was").to_string()
                                prop:value=move || form.was.get()
                                on:input=move |ev| form.was.set(event_target_value(&ev))
                                on:blur=move |_| check_price(form.was, "El precio anterior", "was")/>
                        </label>
                        {field_error("was")}
                    </fieldset>
                </div>
                <PhotosField photos=form.photos fits=form.fits adjusting/>
                {field_error("photos")}
                <fieldset class="fieldset">
                    <legend class="fieldset-legend w-full">"Descripción"
                        <SheetPreview slug=slug.get_value() product=Signal::derive(preview)/></legend>
                    <textarea id="p-description" class="textarea h-28 w-full" maxlength=domain::PRODUCT_DESC_MAX
                        placeholder="Qué es, de qué está hecho, medidas, cómo se usa…"
                        prop:value=move || form.description.get()
                        on:input=move |ev| form.description.set(event_target_value(&ev))></textarea>
                    <p class="label">{move || format!("{} de {} letras", form.description.with(|d| d.chars().count()), domain::PRODUCT_DESC_MAX)}</p>
                    {field_error("description")}
                </fieldset>
                <CategoryField form store_categories=store_categories.get_value()/>
                <TagsField form store_tags=store_tags.get_value()/>
                <crate::variants_field::VariantsField form=form.variants photos=form.photos/>
                <div class="grid gap-4 sm:grid-cols-2">
                    {move || form.variants.active().then(|| view! {
                        <fieldset class="fieldset">
                            <legend class="fieldset-legend mk-tip-legend">"Stock"
                                <ui::HelpTip id="tip-stock-variants" label="Stock" text="Se cuenta por color y talle. Cada venta descuenta de la combinación elegida."/></legend>
                            <p class="text-sm">{move || format!("{} unidades en total", form.variants.total())}</p>
                            {field_error("stock")}
                        </fieldset>
                    })}
                    <fieldset class="fieldset" class:hidden=move || form.variants.active()>
                        <legend class="fieldset-legend mk-tip-legend">"Stock"
                            <ui::HelpTip id="p-stock-hint" label="Stock" text=Signal::derive(move || if form.stock.with(|s| s.trim().is_empty()) {
                                "Dejala vacía si no querés llevar la cuenta. Sin stock se ve \"Agotado\".".to_string()
                            } else {
                                "Cada venta descuenta. En 0 se ve \"Agotado\"; con 3 o menos, \"Quedan N\".".to_string()
                            })/></legend>
                        <label class="fieldset-label" for="p-stock">"Cantidad disponible " <span class="text-base-content/60">"(opcional)"</span></label>
                        <input id="p-stock" class="input w-40" class:input-error=move || has_error("stock") inputmode="numeric" placeholder="Sin contar"
                            aria-invalid=move || has_error("stock").to_string()
                            aria-describedby="p-stock-hint"
                            prop:value=move || form.stock.get()
                            on:input=move |ev| form.stock.set(event_target_value(&ev))/>
                        {move || form.stock.with(|s| s.trim().is_empty()).then(|| view! {
                            <div class="join mt-1" role="group" aria-label="Stock">
                                <button type="button" class="btn btn-sm join-item" class:btn-primary=move || form.in_stock.get()
                                    aria-pressed=move || form.in_stock.get().to_string()
                                    on:click=move |_| form.in_stock.set(true)>"Hay stock"</button>
                                <button type="button" class="btn btn-sm join-item" class:btn-primary=move || !form.in_stock.get()
                                    aria-pressed=move || (!form.in_stock.get()).to_string()
                                    on:click=move |_| form.in_stock.set(false)>"Sin stock"</button>
                            </div>
                        })}
                        {field_error("stock")}
                    </fieldset>
                    <fieldset class="fieldset">
                        <legend class="fieldset-legend mk-tip-legend">"En la tienda"
                            <ui::HelpTip id="tip-visible" label="En la tienda" text="Apagalo para prepararlo sin que lo vean."/></legend>
                        <label class="flex items-center gap-3">
                            <input type="checkbox" class="toggle toggle-primary"
                                prop:checked=move || form.visible.get()
                                on:change=move |ev| form.visible.set(event_target_checked(&ev))/>
                            {move || if form.visible.get() { "Visible" } else { "Oculto" }}
                        </label>
                    </fieldset>
                </div>
                <fieldset class="fieldset" aria-describedby="p-parcel-hint" class:hidden=!show_parcel>
                    <legend class="fieldset-legend mk-tip-legend">"Envío " <span class="font-normal text-base-content/60">"(opcional)"</span>
                        <ui::HelpTip id="p-parcel-hint" label="Envío" text="Peso y medidas del producto ya empaquetado, para cotizar con Andreani. Vacío: se usa el paquete de tu tienda (en Entregas)."/></legend>
                    <div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
                        <crate::sales::ParcelInput id="p-weight" label="Peso" unit="kg" value=form.weight invalid=Signal::derive(move || has_error("parcel"))/>
                        <crate::sales::ParcelInput id="p-length" label="Largo" unit="cm" value=form.length invalid=Signal::derive(move || has_error("parcel"))/>
                        <crate::sales::ParcelInput id="p-width" label="Ancho" unit="cm" value=form.width invalid=Signal::derive(move || has_error("parcel"))/>
                        <crate::sales::ParcelInput id="p-height" label="Alto" unit="cm" value=form.height invalid=Signal::derive(move || has_error("parcel"))/>
                    </div>
                    {field_error("parcel")}
                </fieldset>
            </div></div>
            <aside class="flex flex-col gap-3 lg:sticky lg:top-0">
                <span class="text-sm font-medium text-base-content/70">"Así se ve en tu tienda"</span>
                {move || match adjusting_now.get() {
                    // En el teléfono el ajuste ocupa toda la pantalla; en las demás, `contents`
                    // lo deja como siempre, sobre la vista previa.
                    Some(url) => view! {
                        <div class="contents max-sm:fixed max-sm:inset-0 max-sm:z-[70] max-sm:flex max-sm:flex-col max-sm:gap-3 max-sm:overflow-y-auto max-sm:overscroll-contain max-sm:bg-base-200 max-sm:p-4" role="group" aria-label="Ajustar foto">
                            <div class="flex items-center gap-3 sm:hidden">
                                <h2 class="grow text-lg font-semibold">"Ajustar foto"</h2>
                                <button type="button" class="btn btn-primary" on:click=move |_| adjusting.set(None)>"Listo"</button>
                            </div>
                            <PhotoAdjust url fits=form.fits name=form.name
                                price=Signal::derive(move || preview().map(|p| (p.price_cents, p.compare_at_cents)))
                                on_done=Callback::new(move |()| adjusting.set(None))/>
                        </div>
                    }.into_any(),
                    None => view! {
                <div class="h-80">
                    {move || match preview() {
                        Some(p) => view! { <widgets::ProductCard product=p show_price=true/> }.into_any(),
                        None => view! {
                            <div class="flex h-full items-center justify-center rounded-box border border-dashed border-base-300 p-6 text-center text-sm text-base-content/60">
                                "Poné un precio para ver cómo queda."
                            </div>
                        }.into_any(),
                    }}
                </div>
                <p class="text-xs text-base-content/60">
                    {move || if form.visible.get() {
                        "Al guardar, se ve en las grillas de tu tienda sin tocar el editor."
                    } else {
                        "Está oculto: no aparece en la tienda hasta que lo hagas visible."
                    }}
                </p>
                    }.into_any(),
                }}
            </aside>
        </div>
        </div>
        // Abajo: Cambios sin guardar | Borrar | Descartar y Guardar. En el
        // teléfono, Guardar a todo el ancho y Borrar en ⋯ (arriba).
        <footer class="mk-qfoot border-t border-base-200 px-5 py-3 max-sm:px-4">
            <div class="mk-qfoot-row">
                <span class="flex items-center gap-3 text-sm">
                    <span class="text-base-content/60" class:invisible=move || !dirty.get()>"Cambios sin guardar"</span>
                    {move || {
                        let n = errors.with(Vec::len);
                        (n > 0).then(|| view! {
                            <span class="text-error max-sm:hidden">{if n == 1 { "Revisá el campo marcado.".to_string() } else { format!("Revisá los {n} campos marcados.") }}</span>
                        })
                    }}
                </span>
                <span class="max-sm:hidden">
                    {move || (!id.get().is_empty()).then(|| view! {
                        <button type="button" class="btn btn-ghost btn-sm text-error" on:click=ask_delete>"Borrar"</button>
                    })}
                </span>
                <span class="flex justify-end gap-2">
                    <button type="button" class="btn max-sm:btn-ghost" disabled=move || !dirty.get() on:click=move |_| host.discard.run(())>"Descartar"</button>
                    <button type="button" class="btn btn-primary max-sm:hidden" disabled=move || save.pending().get() on:click=move |_| on_save()>{save_label}</button>
                </span>
            </div>
            <button type="button" class="btn btn-primary w-full sm:hidden" disabled=move || save.pending().get() on:click=move |_| on_save()>{save_label}</button>
        </footer>
    }
}

/// «Ver en la tienda» junto a Descripción: abre, sobre la ficha, la ficha
/// del producto como la ven los compradores (con el diseño y los colores de
/// la tienda), al día con lo que se está escribiendo. Se cierra tocando
/// afuera o con Esc.
#[component]
pub(super) fn SheetPreview(slug: String, product: Signal<Option<Product>>) -> impl IntoView {
    let wanted = RwSignal::new(false);
    let pos = RwSignal::new(String::new());
    let btn = NodeRef::<leptos::html::Button>::new();
    let slug = StoredValue::new(slug);
    let look = LocalResource::new(move || {
        let go = wanted.get();
        async move {
            if go {
                Some(store_sheet_look(slug.get_value()).await)
            } else {
                None
            }
        }
    });
    // Debajo del botón, alineada a su derecha y sin salirse de la pantalla.
    let place = move |_| {
        wanted.set(true);
        let Some(b) = btn.get_untracked() else { return };
        let r = b.get_bounding_client_rect();
        let w = leptos::web_sys::window();
        let vw = w
            .as_ref()
            .and_then(|w| w.inner_width().ok())
            .and_then(|v| v.as_f64())
            .unwrap_or(1024.0);
        let vh = w
            .as_ref()
            .and_then(|w| w.inner_height().ok())
            .and_then(|v| v.as_f64())
            .unwrap_or(768.0);
        if vw < 640.0 {
            pos.set(String::new());
            return;
        }
        let right = (vw - r.right()).max(16.0);
        let below = vh - r.bottom() - 16.0;
        pos.set(if below >= 360.0 {
            format!(
                "top:{}px;right:{right}px;max-height:{}px",
                r.bottom() + 8.0,
                below - 8.0
            )
        } else {
            format!(
                "bottom:{}px;right:{right}px;max-height:{}px",
                vh - r.top() + 8.0,
                r.top() - 24.0
            )
        });
    };
    view! {
        <button type="button" node_ref=btn class="btn btn-ghost btn-xs ml-auto gap-1 font-normal text-primary"
            popovertarget="mk-sheetpop" on:click=place>
            <ui::Icon name="eye" class="size-4"/>"Ver en la tienda"
        </button>
        <div id="mk-sheetpop" popover="auto" class="mk-sheetpop" style=move || pos.get()
            role="dialog" aria-label="Así se ve la ficha en tu tienda">
            <div class="flex items-center gap-2 border-b border-base-200 px-4 py-2 text-sm">
                <span class="grow font-medium">"Así se ve en tu tienda"</span>
                <button type="button" class="btn btn-ghost btn-sm btn-circle" aria-label="Cerrar"
                    popovertarget="mk-sheetpop" popovertargetaction="hide">"✕"</button>
            </div>
            {move || match look.get() {
                Some(Some(Ok(l))) => {
                    let SheetLook { theme, style, modal, store } = l;
                    provide_context(store);
                    view! {
                        <div data-theme=theme class="mk-store bg-base-100 text-base-content" style=style>
                            <div class="mk-dialog-box mk-sheet">
                                {move || match product.get() {
                                    Some(_) => view! { <widgets::ProductSheetPreview modal=modal.clone() product/> }.into_any(),
                                    None => view! { <p class="p-6 text-center text-sm text-base-content/60">"Poné un precio para ver cómo queda."</p> }.into_any(),
                                }}
                            </div>
                        </div>
                    }.into_any()
                }
                Some(Some(Err(e))) => view! { <p class="p-4 text-sm text-error">{error_text(&e)}</p> }.into_any(),
                _ => view! {
                    <div class="flex flex-col gap-3 p-4" aria-busy="true">
                        <div class="grid grid-cols-2 gap-4">
                            <ui::Skeleton class="aspect-square w-full"/>
                            <div class="flex flex-col gap-3"><ui::Skeleton class="h-6 w-3/4"/><ui::Skeleton class="h-5 w-1/3"/><ui::Skeleton class="h-20 w-full"/><ui::Skeleton class="h-10 w-full"/></div>
                        </div>
                    </div>
                }.into_any(),
            }}
        </div>
    }
}

/// Las fotos del producto: elegir de Mis fotos o subir, ordenar y sacar.
#[component]
pub(super) fn PhotosField(
    photos: RwSignal<Vec<String>>,
    fits: RwSignal<BTreeMap<String, PhotoFit>>,
    /// La foto que se está encuadrando sobre la vista previa.
    adjusting: RwSignal<Option<String>>,
) -> impl IntoView {
    let library = editor::MyPhotos::new();
    let picking = RwSignal::new(false);
    let full = move || photos.with(|p| p.len() >= domain::PRODUCT_PHOTOS_MAX);
    let add = move |url: String| {
        photos.update(|p| {
            if !p.contains(&url) && p.len() < domain::PRODUCT_PHOTOS_MAX {
                p.push(url);
            }
        });
    };
    let shift = move |i: usize, to: usize| photos.update(|p| p.swap(i, to));
    // Teléfono: al tocar una foto se abre una hoja con sus acciones (encuadrar,
    // hacerla principal, moverla, sacarla), con botones grandes en vez de
    // flechitas.
    let sheet = RwSignal::new(None::<usize>);
    let sheet_el = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| {
        let Some(d) = sheet_el.get() else { return };
        if sheet.get().is_some() {
            if !d.open() {
                _ = d.show_modal();
            }
        } else if d.open() {
            d.close();
        }
    });
    view! {
        <fieldset class="fieldset">
            <legend class="fieldset-legend mk-tip-legend">"Fotos"
                <ui::HelpTip id="tip-photos" label="Fotos" text="La primera es la principal. Tocá una foto para encuadrarla."/></legend>
            <ul class="flex flex-wrap gap-3 max-sm:grid max-sm:grid-cols-3 max-sm:gap-2" aria-label="Fotos del producto">
                {move || {
                    let list = photos.get();
                    let last = list.len().saturating_sub(1);
                    list.into_iter().enumerate().map(|(i, url)| {
                        let n = i + 1;
                        let fit = fits.with(|f| f.get(&url).copied());
                        let mine = url.clone();
                        let here = Memo::new(move |_| adjusting.with(|a| a.as_deref() == Some(mine.as_str())));
                        let pick = url.clone();
                        view! {
                            <li class="group relative h-24 w-32 overflow-hidden rounded-box bg-base-200 max-sm:aspect-square max-sm:h-auto max-sm:w-auto"
                                class:ring-2=move || i == 0 || here.get()
                                class:ring-primary=move || i == 0 || here.get()
                                class:ring-4=move || here.get()>
                                <ui::Image src=url alt=format!("Foto {n}") fit/>
                                <button type="button" class="absolute inset-0 cursor-pointer rounded-box focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary"
                                    aria-label=format!("Encuadrar la foto {n}")
                                    aria-pressed=move || here.get().to_string()
                                    on:click=move |_| {
                                        if is_phone() {
                                            sheet.set(Some(i));
                                        } else {
                                            adjusting.set(Some(pick.clone()));
                                        }
                                    }></button>
                                <span aria-hidden="true" class="pointer-events-none absolute right-1 top-1 grid size-7 place-items-center rounded-full bg-black/70 text-white sm:hidden">"⋯"</span>
                                {move || if here.get() {
                                    view! { <span class="badge badge-primary badge-sm absolute left-1 top-1">"Encuadrando"</span> }.into_any()
                                } else if i == 0 {
                                    view! { <span class="badge badge-primary badge-sm absolute left-1 top-1">"Principal"</span> }.into_any()
                                } else {
                                    ().into_any()
                                }}
                                <div class="absolute inset-x-1 bottom-1 flex justify-between gap-1 max-sm:hidden">
                                    <button type="button" class="btn btn-xs btn-square" aria-label=format!("Mover la foto {n} a la izquierda")
                                        disabled=i == 0 on:click=move |_| shift(i, i - 1)>"←"</button>
                                    <button type="button" class="btn btn-xs btn-square" aria-label=format!("Sacar la foto {n}")
                                        on:click=move |_| photos.update(|p| { p.remove(i); })>"✕"</button>
                                    <button type="button" class="btn btn-xs btn-square" aria-label=format!("Mover la foto {n} a la derecha")
                                        disabled=i == last on:click=move |_| shift(i, i + 1)>"→"</button>
                                </div>
                            </li>
                        }
                    }).collect_view()
                }}
                <li>
                    <button type="button" class="flex h-24 w-32 flex-col items-center justify-center gap-1 rounded-box border-2 border-dashed border-base-300 text-sm text-base-content/70 hover:border-primary max-sm:aspect-square max-sm:h-auto max-sm:w-full max-sm:text-xs"
                        aria-expanded=move || picking.get().to_string()
                        disabled=full
                        on:click=move |_| { library.ensure_loaded(); picking.update(|v| *v = !*v); }>
                        <span class="text-xl" aria-hidden="true">"+"</span>"Elegir de Mis fotos"
                    </button>
                </li>
                <li>
                    <label for="producto-subir" class="flex h-24 w-32 cursor-pointer flex-col items-center justify-center gap-1 rounded-box border-2 border-dashed border-base-300 text-sm text-base-content/70 hover:border-primary max-sm:aspect-square max-sm:h-auto max-sm:w-full max-sm:text-xs"
                        class:pointer-events-none=move || library.progress.get().is_some() || full()>
                        <span class="text-xl" aria-hidden="true">"⇪"</span>"Subir fotos"
                    </label>
                    <input id="producto-subir" type="file" class="sr-only" multiple
                        accept="image/jpeg,image/png,image/webp,image/gif"
                        on:change=move |ev| library.upload_each(editor::take_files(&ev), Callback::new(move |item: domain::MediaItem| add(item.url)))/>
                </li>
            </ul>
            <dialog node_ref=sheet_el class="mk-sheet" aria-labelledby="foto-hoja-titulo"
                on:close=move |_| sheet.set(None)
                on:click=move |ev| {
                    // Tocar el fondo oscuro cierra.
                    use leptos::wasm_bindgen::JsCast;
                    if ev.target().and_then(|t| t.dyn_into::<leptos::web_sys::HtmlDialogElement>().ok()).is_some() {
                        sheet.set(None);
                    }
                }>
                {move || sheet.get().and_then(|i| photos.with(|p| p.get(i).cloned()).map(|url| (i, url))).map(|(i, url)| {
                    let last = photos.with(Vec::len).saturating_sub(1);
                    let fit = fits.with(|f| f.get(&url).copied());
                    let pick = url.clone();
                    view! {
                        <div class="mx-auto mb-3 mt-1 h-1.5 w-10 rounded-full bg-base-300" aria-hidden="true"></div>
                        <div class="flex items-center gap-3 pb-2">
                            <div class="size-14 shrink-0 overflow-hidden rounded-field bg-base-200"><ui::Image src=url alt="" fit/></div>
                            <h2 id="foto-hoja-titulo" class="font-semibold">{if i == 0 { "Foto principal".to_string() } else { format!("Foto {}", i + 1) }}</h2>
                        </div>
                        <ul class="menu w-full p-0 [&_button]:min-h-12 [&_button]:text-base">
                            <li><button type="button" on:click=move |_| { sheet.set(None); adjusting.set(Some(pick.clone())); }>"Ajustar encuadre"</button></li>
                            {(i > 0).then(|| view! {
                                <li><button type="button" on:click=move |_| {
                                    photos.update(|p| { let x = p.remove(i); p.insert(0, x); });
                                    sheet.set(None);
                                }>"Hacer principal"</button></li>
                                <li><button type="button" on:click=move |_| { shift(i, i - 1); sheet.set(None); }>"Mover a la izquierda"</button></li>
                            })}
                            {(i < last).then(|| view! {
                                <li><button type="button" on:click=move |_| { shift(i, i + 1); sheet.set(None); }>"Mover a la derecha"</button></li>
                            })}
                            <li><button type="button" class="text-error" on:click=move |_| {
                                photos.update(|p| { p.remove(i); });
                                sheet.set(None);
                            }>"Quitar de este producto"</button></li>
                        </ul>
                    }
                })}
            </dialog>
            {move || {
                let e = library.upload_errors.get();
                (!e.is_empty()).then(|| view! {
                    <ul role="alert" class="mt-1 flex flex-col gap-0.5 text-sm text-error">
                        {e.into_iter().map(|e| view! { <li>{e}</li> }).collect_view()}
                    </ul>
                })
            }}
            {move || full().then(|| view! { <p class="label">{format!("Llegaste al máximo de {} fotos.", domain::PRODUCT_PHOTOS_MAX)}</p> })}
            {move || picking.get().then(|| view! {
                <div class="mt-2 rounded-box border border-base-300 p-3">
                    <div class="mb-2 flex items-center gap-2">
                        <span class="grow text-sm font-medium">"Tocá una foto para sumarla"</span>
                        <button type="button" class="btn btn-ghost btn-xs" on:click=move |_| picking.set(false)>"Listo"</button>
                    </div>
                    <div class="mb-3 flex flex-wrap items-center gap-2">
                        <span class="text-xs text-base-content/70">"¿Está en otro sitio?"</span>
                        <editor::LinkImport photos=library done=Callback::new(|_| ()) each=Callback::new(move |item: domain::MediaItem| add(item.url)) uid="producto" small=true/>
                    </div>
                    {move || library.load_error.get().map(|e| view! { <p role="alert" class="text-sm text-error">{e}</p> })}
                    {move || match library.items.get() {
                        None => view! { <ui::Skeleton class="h-24 w-full"/> }.into_any(),
                        Some(items) if items.is_empty() => view! {
                            <p class="text-sm text-base-content/70">"Todavía no tenés fotos. Usá \"Subir fotos\"."</p>
                        }.into_any(),
                        Some(items) => view! {
                            <div class="grid max-h-72 grid-cols-4 gap-2 overflow-y-auto sm:grid-cols-6">
                                {items.into_iter().map(|item| {
                                    let url = item.url.clone();
                                    let url2 = item.url.clone();
                                    let chosen = Memo::new(move |_| photos.with(|p| p.contains(&url2)));
                                    view! {
                                        <button type="button" class="relative aspect-square overflow-hidden rounded-field bg-base-200"
                                            class:ring-2=move || chosen.get() class:ring-primary=move || chosen.get()
                                            aria-pressed=move || chosen.get().to_string()
                                            aria-label=item.name.clone()
                                            on:click=move |_| {
                                                if chosen.get_untracked() {
                                                    photos.update(|p| p.retain(|u| u != &url));
                                                } else {
                                                    add(url.clone());
                                                }
                                            }>
                                            <ui::Image src=item.url.clone() alt=""/>
                                            {move || chosen.get().then(|| view! { <span class="badge badge-primary badge-sm absolute right-1 top-1">"✓"</span> })}
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                        }.into_any(),
                    }}
                </div>
            })}
        </fieldset>
    }
}

/// La categoría y la subcategoría: dos campos de texto con sugerencias de
/// las que ya usa la tienda (para no escribirlas distinto) y la opción de
/// escribir una nueva. Cada producto tiene una sola de cada una.
#[component]
pub(super) fn CategoryField(form: Form, store_categories: Vec<domain::CategoryCount>) -> impl IntoView {
    let cats = StoredValue::new(store_categories);
    let subs = move || {
        let typed = domain::clean_category(&form.category.get());
        cats.with_value(|all| {
            all.iter()
                .find(|c| c.name.to_lowercase() == typed.to_lowercase())
                .map(|c| c.subs.iter().map(|s| s.0.clone()).collect::<Vec<_>>())
                .unwrap_or_default()
        })
    };
    view! {
        <div class="grid gap-4 sm:grid-cols-2">
            <fieldset class="fieldset">
                <legend class="fieldset-legend mk-tip-legend">"Categoría"
                    <ui::HelpTip id="tip-category" label="Categoría" text="Elegí una de tu tienda o escribí una nueva. Es una sola por producto."/></legend>
                <input id="p-category" type="text" class="input w-full" list="p-category-list"
                    maxlength=domain::CATEGORY_MAX autocomplete="off"
                    placeholder="Ej.: Remeras"
                    prop:value=move || form.category.get()
                    on:input=move |ev| form.category.set(event_target_value(&ev))/>
                <datalist id="p-category-list">
                    {cats.with_value(|all| all.iter().map(|c| view! { <option value=c.name.clone()></option> }).collect_view())}
                </datalist>
            </fieldset>
            <fieldset class="fieldset">
                <legend class="fieldset-legend mk-tip-legend">"Subcategoría " <span class="font-normal text-base-content/60">"(opcional)"</span>
                    <ui::HelpTip id="tip-subcategory" label="Subcategoría" text="Va dentro de la categoría."/></legend>
                <input id="p-subcategory" type="text" class="input w-full" list="p-subcategory-list"
                    maxlength=domain::CATEGORY_MAX autocomplete="off"
                    placeholder="Ej.: Manga larga"
                    disabled=move || form.category.with(|c| c.trim().is_empty())
                    prop:value=move || form.subcategory.get()
                    on:input=move |ev| form.subcategory.set(event_target_value(&ev))/>
                <datalist id="p-subcategory-list">
                    {move || subs().into_iter().map(|s| view! { <option value=s></option> }).collect_view()}
                </datalist>
            </fieldset>
        </div>
    }
}

/// Las etiquetas: un campo con las elegidas y, al tocarlo o escribir, un
/// menú con las que ya usa la tienda (y en cuántos productos) para no
/// escribirlas distinto, más la opción de crear una nueva.
#[component]
pub(super) fn TagsField(form: Form, store_tags: Vec<domain::TagCount>) -> impl IntoView {
    use domain::TagOption;
    let text = RwSignal::new(String::new());
    let open = RwSignal::new(false);
    let active = RwSignal::new(0usize);
    let store_tags = StoredValue::new(store_tags);
    let options = Memo::new(move |_| {
        let typed = text.get();
        form.tags
            .with(|mine| store_tags.with_value(|all| domain::tag_options(all, mine, &typed)))
    });
    let pick = move |opt: &TagOption| {
        let tag = match opt {
            TagOption::Existing(t) => t.tag.clone(),
            TagOption::Create(t) => t.clone(),
        };
        form.add_tags(&tag);
        text.set(String::new());
        active.set(0);
        // Elegida la etiqueta, la lista se cierra para no tapar lo que sigue.
        // Vuelve a abrirse al escribir o al tocar el campo.
        open.set(false);
    };
    let commit = move || {
        let t = text.get_untracked();
        if !t.trim().is_empty() {
            form.add_tags(&t);
            text.set(String::new());
        }
    };
    let input_ref = NodeRef::<leptos::html::Input>::new();
    view! {
        <fieldset class="fieldset">
            <legend class="fieldset-legend mk-tip-legend">"Etiquetas"
                <ui::HelpTip id="tip-tags" label="Etiquetas" text="Para encontrar y agrupar productos (por ejemplo: regalo, cocina, verano)."/></legend>
            <div class="relative">
                <div class="flex min-h-10 w-full cursor-text flex-wrap items-center gap-1.5 rounded-field border border-base-content/20 bg-base-100 px-3 py-1.5 focus-within:border-primary focus-within:outline-2 focus-within:outline-offset-1 focus-within:outline-primary"
                    on:click=move |_| { if let Some(i) = input_ref.get() { _ = i.focus(); } }>
                    {move || form.tags.get().into_iter().map(|t| {
                        let t2 = t.clone();
                        view! {
                            <span class="inline-flex items-center gap-1 rounded-full bg-primary/10 py-0.5 pl-2.5 pr-1 text-sm text-primary">
                                {t.clone()}
                                <button type="button" class="mk-hit cursor-pointer rounded-full px-1 opacity-60 hover:opacity-100" aria-label=format!("Sacar la etiqueta {t}")
                                    on:click=move |ev| { ev.stop_propagation(); form.tags.update(|l| l.retain(|x| x != &t2)); }>"✕"</button>
                            </span>
                        }
                    }).collect_view()}
                    <input node_ref=input_ref class="min-w-32 grow bg-transparent py-0.5 outline-none max-sm:py-2"
                        placeholder=move || if form.tags.with(Vec::is_empty) { "Tocá para elegir o escribí una nueva" } else { "" }
                        role="combobox" aria-label="Agregar etiqueta" aria-autocomplete="list"
                        aria-controls="etiquetas-menu"
                        aria-expanded=move || (open.get() && !options.with(Vec::is_empty)).to_string()
                        aria-activedescendant=move || (open.get() && !options.with(Vec::is_empty)).then(|| format!("etiqueta-op-{}", active.get()))
                        maxlength=domain::TAG_MAX
                        prop:value=move || text.get()
                        on:focus=move |_| open.set(true)
                        on:click=move |_| open.set(true)
                        on:input=move |ev| {
                            let v = event_target_value(&ev);
                            open.set(true);
                            active.set(0);
                            if v.contains(',') {
                                form.add_tags(&v);
                                text.set(String::new());
                            } else {
                                text.set(v);
                            }
                        }
                        on:keydown=move |ev| {
                            let n = options.with_untracked(Vec::len);
                            match ev.key().as_str() {
                                "ArrowDown" if n > 0 => {
                                    ev.prevent_default();
                                    open.set(true);
                                    active.update(|a| *a = (*a + 1) % n);
                                }
                                "ArrowUp" if n > 0 => {
                                    ev.prevent_default();
                                    active.update(|a| *a = (*a + n - 1) % n);
                                }
                                "Enter" => {
                                    ev.prevent_default();
                                    let chosen = open.get_untracked().then(|| options.with_untracked(|o| o.get(active.get_untracked()).cloned())).flatten();
                                    match chosen {
                                        Some(opt) => pick(&opt),
                                        None => commit(),
                                    }
                                    open.set(false);
                                }
                                "Escape" => open.set(false),
                                "Backspace" if text.with_untracked(String::is_empty) => {
                                    form.tags.update(|l| { l.pop(); });
                                }
                                _ => {}
                            }
                        }
                        on:blur=move |_| { open.set(false); commit(); }/>
                </div>
                {move || (open.get() && !options.with(Vec::is_empty)).then(|| view! {
                    <ul id="etiquetas-menu" role="listbox" aria-label="Etiquetas"
                        class="absolute left-0 top-full z-20 mt-1.5 max-h-72 w-full max-w-sm overflow-y-auto rounded-box border border-base-300 bg-base-100 py-1 shadow-xl">
                        {options.get().into_iter().enumerate().map(|(i, opt)| {
                            let opt2 = opt.clone();
                            let row = match &opt {
                                TagOption::Existing(t) => view! {
                                    <span class="grow">{t.tag.clone()}</span>
                                    <span class="text-xs text-base-content/50">{if t.products == 1 { "1 producto".to_string() } else { format!("{} productos", t.products) }}</span>
                                }.into_any(),
                                TagOption::Create(t) => view! {
                                    <span class="grow font-medium text-primary">{format!("+ Crear la etiqueta «{t}»")}</span>
                                }.into_any(),
                            };
                            let is_create = matches!(opt, TagOption::Create(_));
                            view! {
                                <li id=format!("etiqueta-op-{i}") role="option"
                                    aria-selected=move || (active.get() == i).to_string()
                                    class="mx-1 flex cursor-pointer items-center gap-3 rounded-field px-3 py-2 text-sm"
                                    class:bg-base-200=move || active.get() == i
                                    class:border-t=is_create
                                    class:border-base-200=is_create
                                    on:mouseenter=move |_| active.set(i)
                                    // mousedown, antes de que el campo pierda el foco.
                                    on:mousedown=move |ev| { ev.prevent_default(); pick(&opt2); }>
                                    {row}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                })}
            </div>
        </fieldset>
    }
}

/// Forma con la que se prueba el encuadre. La forma de verdad la decide cada
/// bloque de la tienda; el encuadre vale para todas.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Shape {
    Square,
    Tall,
    Wide,
}

impl Shape {
    pub(super) const ALL: [Shape; 3] = [Shape::Square, Shape::Tall, Shape::Wide];

    pub(super) fn class(self) -> &'static str {
        match self {
            Shape::Square => "aspect-square",
            Shape::Tall => "aspect-[4/5]",
            Shape::Wide => "aspect-[4/3]",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Shape::Square => "Cuadrada",
            Shape::Tall => "Vertical",
            Shape::Wide => "Horizontal",
        }
    }

    /// Íconito de la forma.
    pub(super) fn icon(self) -> &'static str {
        match self {
            Shape::Square => "h-3.5 w-3.5",
            Shape::Tall => "h-4 w-3",
            Shape::Wide => "h-3 w-4",
        }
    }
}

/// Cuánto % se mueve el punto a la vista al arrastrar `drag` px, en un lado
/// de `boxed` px donde la foto (ya cubriendo el lugar) mide `shown` px.
pub(super) fn drag_to_pct(drag: f64, boxed: f64, shown: f64, zoom: f64) -> f64 {
    // Al subir 1 % el punto, la foto se corre (sobrante × zoom + lugar ×
    // (zoom − 1)) / 100 px: lo que sobra por object-position más lo que
    // agrega el zoom alrededor del punto.
    let travel = (shown - boxed).max(0.0) * zoom + boxed * (zoom - 1.0);
    if travel < 1.0 {
        0.0
    } else {
        -drag * 100.0 / travel
    }
}

/// Encuadrar una foto sobre la vista previa: se arrastra para moverla, zoom
/// con la barrita (o la rueda) y se prueba en cada forma. No toca la foto
/// guardada: queda en `fits` y se guarda con el producto.
#[component]
pub(super) fn PhotoAdjust(
    url: String,
    fits: RwSignal<BTreeMap<String, PhotoFit>>,
    name: RwSignal<String>,
    /// Precio y precio anterior, si se pueden leer.
    #[prop(into)]
    price: Signal<Option<(i64, i64)>>,
    on_done: Callback<()>,
) -> impl IntoView {
    let key = StoredValue::new(url.clone());
    let opened = fits.with_untracked(|f| f.get(&url).copied().unwrap_or_default());
    // Mientras se arrastra se mueve esta; al soltar se guarda en `fits`.
    let fit = RwSignal::new(opened);
    let commit = move || {
        let f = fit.get_untracked().clamped();
        fits.update(|all| {
            if f.is_default() {
                all.remove(&key.get_value());
            } else {
                all.insert(key.get_value(), f);
            }
        });
    };
    let shape = RwSignal::new(Shape::Square);
    let moved = RwSignal::new(false);
    let img = NodeRef::<leptos::html::Img>::new();
    // Dónde empezó el arrastre: puntero, encuadre y medidas.
    let start = StoredValue::new(None::<(f64, f64, PhotoFit)>);
    // Dedos apoyados (id, x, y) y, con dos, la distancia inicial y el encuadre
    // de partida: el pellizco acerca o aleja la foto.
    let touches = StoredValue::new(Vec::<(i32, f64, f64)>::new());
    let pinch = StoredValue::new(None::<(f64, PhotoFit)>);
    let gap = |t: &[(i32, f64, f64)]| {
        let (a, b) = (t[0], t[1]);
        ((a.1 - b.1).powi(2) + (a.2 - b.2).powi(2)).sqrt()
    };

    let measure = move || {
        let el = img.get_untracked()?;
        let (bw, bh) = (f64::from(el.client_width()), f64::from(el.client_height()));
        let (nw, nh) = (
            f64::from(el.natural_width()),
            f64::from(el.natural_height()),
        );
        if bw < 1.0 || bh < 1.0 || nw < 1.0 || nh < 1.0 {
            return None;
        }
        let cover = (bw / nw).max(bh / nh);
        Some((bw, bh, nw * cover, nh * cover))
    };
    let nudge = move |dx: f64, dy: f64, base: PhotoFit| {
        let Some((bw, bh, sw, sh)) = measure() else {
            return;
        };
        let z = f64::from(base.zoom) / 100.0;
        let x = f64::from(base.x) + drag_to_pct(dx, bw, sw, z);
        let y = f64::from(base.y) + drag_to_pct(dy, bh, sh, z);
        fit.set(PhotoFit {
            x: x.round().clamp(0.0, 100.0) as u8,
            y: y.round().clamp(0.0, 100.0) as u8,
            ..base
        });
    };
    let set_zoom = move |z: f64| {
        let z = z
            .round()
            .clamp(f64::from(domain::ZOOM_MIN), f64::from(domain::ZOOM_MAX));
        fit.update(|f| f.zoom = z as u16);
    };

    let on_down = move |ev: leptos::ev::PointerEvent| {
        if ev.button() != 0 {
            return;
        }
        ev.prevent_default();
        if let Some(t) = ev.current_target().and_then(|t| {
            leptos::wasm_bindgen::JsCast::dyn_into::<leptos::web_sys::Element>(t).ok()
        }) {
            _ = t.set_pointer_capture(ev.pointer_id());
        }
        touches.update_value(|t| {
            t.retain(|p| p.0 != ev.pointer_id());
            t.push((
                ev.pointer_id(),
                f64::from(ev.client_x()),
                f64::from(ev.client_y()),
            ));
        });
        let two = touches.with_value(|t| t.len() >= 2);
        if two {
            // Con el segundo dedo deja de arrastrar y empieza el pellizco.
            start.set_value(None);
            let d = touches.with_value(|t| gap(t));
            pinch.set_value((d > 1.0).then(|| (d, fit.get_untracked())));
        } else {
            start.set_value(Some((
                f64::from(ev.client_x()),
                f64::from(ev.client_y()),
                fit.get_untracked(),
            )));
        }
    };
    let on_move = move |ev: leptos::ev::PointerEvent| {
        touches.update_value(|t| {
            if let Some(p) = t.iter_mut().find(|p| p.0 == ev.pointer_id()) {
                p.1 = f64::from(ev.client_x());
                p.2 = f64::from(ev.client_y());
            }
        });
        if let Some((d0, base)) = pinch.get_value() {
            if touches.with_value(|t| t.len() >= 2) {
                let d = touches.with_value(|t| gap(t));
                moved.set(true);
                set_zoom(f64::from(base.zoom) * d / d0);
            }
            return;
        }
        if let Some((x0, y0, base)) = start.get_value() {
            moved.set(true);
            nudge(
                f64::from(ev.client_x()) - x0,
                f64::from(ev.client_y()) - y0,
                base,
            );
        }
    };
    let on_up = move |ev: leptos::ev::PointerEvent| {
        touches.update_value(|t| t.retain(|p| p.0 != ev.pointer_id()));
        if pinch.get_value().is_some() {
            // Terminó el pellizco; si queda un dedo, sigue arrastrando desde ahí.
            pinch.set_value(None);
            commit();
            if let Some((_, x, y)) = touches.with_value(|t| t.first().copied()) {
                start.set_value(Some((x, y, fit.get_untracked())));
            }
            return;
        }
        if start.get_value().is_some() {
            start.set_value(None);
            commit();
        }
    };
    let on_wheel = move |ev: leptos::ev::WheelEvent| {
        ev.prevent_default();
        set_zoom(f64::from(fit.get_untracked().zoom) - ev.delta_y() / 4.0);
        commit();
    };
    let on_key = move |ev: leptos::ev::KeyboardEvent| {
        let base = fit.get_untracked();
        let step = 8.0;
        match ev.key().as_str() {
            "ArrowLeft" => nudge(-step, 0.0, base),
            "ArrowRight" => nudge(step, 0.0, base),
            "ArrowUp" => nudge(0.0, -step, base),
            "ArrowDown" => nudge(0.0, step, base),
            "+" | "=" => set_zoom(f64::from(base.zoom) + 10.0),
            "-" => set_zoom(f64::from(base.zoom) - 10.0),
            _ => return,
        }
        ev.prevent_default();
        moved.set(true);
        commit();
    };

    view! {
        <div class="card overflow-hidden border border-base-300 bg-base-100 shadow-sm outline-3 outline-offset-2 outline-primary">
            <div class=move || format!("relative w-full cursor-grab touch-none select-none overflow-hidden bg-base-200 active:cursor-grabbing focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary {}", shape.get().class())
                tabindex="0" role="application"
                aria-label="Encuadre de la foto. Arrastrala o usá las flechas para moverla, y + o − para el zoom. En pantalla táctil, pellizcá para acercar."
                on:pointerdown=on_down on:pointermove=on_move on:pointerup=on_up on:pointercancel=on_up
                on:wheel=on_wheel on:keydown=on_key>
                <img node_ref=img src=url class="pointer-events-none block h-full w-full object-cover"
                    style=move || fit.get().css() alt="" draggable="false"/>
                {move || (!moved.get()).then(|| view! {
                    <span class="pointer-events-none absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-black/60 px-3 py-1.5 text-sm whitespace-nowrap text-white max-sm:w-max max-sm:max-w-[85%] max-sm:whitespace-normal max-sm:text-center">
                        "✥ Arrastrá para mover"<span class="sm:hidden">" · pellizcá para acercar"</span>
                    </span>
                })}
            </div>
            <div class="card-body gap-0 p-4">
                <h3 class="truncate text-sm font-semibold">{move || name.get()}</h3>
                {move || price.get().map(|(cents, was)| view! { <ui::PriceWas cents was/> })}
            </div>
        </div>
        <div class="flex flex-col gap-3 rounded-box bg-base-100 p-4 shadow-md max-sm:[&_.btn]:min-h-11">
            <label class="flex items-center gap-3 text-sm">
                <span>"Zoom"</span>
                <input type="range" class="range range-primary range-xs grow"
                    min=domain::ZOOM_MIN max=domain::ZOOM_MAX step="5"
                    aria-valuetext=move || format!("{} %", fit.get().zoom)
                    prop:value=move || fit.get().zoom.to_string()
                    on:input=move |ev| { if let Ok(z) = event_target_value(&ev).parse::<f64>() { set_zoom(z) } }
                    on:change=move |_| commit()/>
                <span class="w-14 text-right whitespace-nowrap text-base-content/60 tabular-nums">{move || format!("{} %", fit.get().zoom)}</span>
            </label>
            <div class="flex items-center gap-3 text-sm">
                <span>"Ver en forma"</span>
                <div class="join" role="group" aria-label="Probar en otra forma">
                    {Shape::ALL.into_iter().map(|s| view! {
                        <button type="button" class="btn btn-sm join-item" title=s.label() aria-label=s.label()
                            class:btn-active=move || shape.get() == s
                            class:text-primary=move || shape.get() == s
                            aria-pressed=move || (shape.get() == s).to_string()
                            on:click=move |_| shape.set(s)>
                            <span class=format!("inline-block rounded-[2px] border-[1.5px] border-current {}", s.icon())></span>
                        </button>
                    }).collect_view()}
                </div>
            </div>
            <p class="text-xs text-base-content/60">"Cada bloque de tu tienda tiene su forma; lo que encuadres vale para todas."</p>
            <div class="flex items-center gap-2">
                <button type="button" class="btn btn-ghost btn-sm -ml-2"
                    on:click=move |_| { fit.set(opened); commit(); }>"↺ Como estaba"</button>
                <button type="button" class="btn btn-ghost btn-sm"
                    on:click=move |_| { fit.set(PhotoFit::default()); commit(); }>"Centrar"</button>
                <span class="grow"></span>
                <button type="button" class="btn btn-primary btn-sm" on:click=move |_| on_done.run(())>"Listo"</button>
            </div>
        </div>
        <p class="text-xs text-base-content/60">"La foto original no cambia. Al tocar Guardar, tu tienda la muestra así."</p>
    }
}

/// «Producto gratis»: sin él, el precio $ 0 no se puede guardar. Al prenderlo
/// el precio queda en 0; al apagarlo, vacío para escribir uno.
#[component]
pub(super) fn FreeSwitch(form: Form) -> impl IntoView {
    view! {
        <label class="mt-1 flex cursor-pointer items-center gap-2 text-xs text-base-content/70">
            <input type="checkbox" class="toggle toggle-xs toggle-primary"
                prop:checked=move || form.free.get()
                on:change=move |ev| {
                    let on = event_target_checked(&ev);
                    form.free.set(on);
                    if on {
                        form.price.set("0".to_string());
                    } else if form.price.with_untracked(|p| p.trim() == "0") {
                        form.price.set(String::new());
                    }
                }/>
            "Producto gratis ($ 0)"
        </label>
    }
}
