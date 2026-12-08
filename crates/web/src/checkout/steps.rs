//! Los pasos de Finalizar compra: datos, entrega, pago y resumen.

use super::*;

#[component]
pub(crate) fn Checkout(view: PageView, info: CheckoutInfo) -> impl IntoView {
    let cart = Cart::provide(widgets::Catalog::provide(&view.products, view.catalog.clone()));
    let d = StoredValue::new(info.delivery);
    let first = if d.with_value(|d| d.shipping_enabled) {
        Delivery::Shipping
    } else {
        Delivery::Pickup
    };
    // Quien entró a su cuenta ya tiene sus datos puestos.
    let has_buyer = info.buyer.is_some();
    let buyer = info.buyer.clone().unwrap_or_default();
    // La cuenta guarda «Rosario, Santa Fe»: acá va cada parte en su campo.
    let (city, province) = split_province(&buyer.city);
    let f = Fields {
        name: RwSignal::new(buyer.name),
        email: RwSignal::new(buyer.email),
        phone: RwSignal::new(buyer.phone),
        delivery: RwSignal::new(first),
        address: RwSignal::new(buyer.address),
        city: RwSignal::new(city),
        province: RwSignal::new(province),
        notes: RwSignal::new(String::new()),
        pay: RwSignal::new(info.pay_methods.first().copied().unwrap_or_default()),
        postal: RwSignal::new(buyer.postal_code),
        branch: RwSignal::new(String::new()),
        dni: RwSignal::new(String::new()),
        quote: RwSignal::new(None),
        transfer_off: info.transfer_discount,
        coupon_text: RwSignal::new(String::new()),
        coupon: RwSignal::new(None),
        coupon_msg: RwSignal::new(None),
        reached: RwSignal::new(1),
    };
    remember_buyer(&f);
    let has_andreani = d.with_value(|d| !d.andreani.is_empty());
    let lines_now = move || -> Vec<(String, u32)> {
        cart.items()
            .into_iter()
            .filter(|i| i.product.in_stock)
            .map(|i| (i.product.id, i.qty))
            .collect()
    };
    // Cotiza con Andreani cuando el código postal tiene forma de uno.
    let quoting = Action::new(|(cp, lines): &(String, Vec<(String, u32)>)| {
        quote_shipping(cp.clone(), lines.clone())
    });
    // Lo último que se mandó a cotizar: código postal y productos. Si cambia
    // cualquiera de los dos (por ejemplo, las cantidades desde "Cambiar
    // productos"), se cotiza de nuevo: el envío depende del peso del paquete.
    let quoted_for = StoredValue::new(None::<(String, Vec<(String, u32)>)>);
    let quote_turn = StoredValue::new(0u32);
    Effect::new(move |_| {
        if !has_andreani || !cart.ready.get() {
            return;
        }
        let lines = lines_now();
        let Some(cp) = domain::normalize_postal_code(&f.postal.get()) else {
            f.quote.set(None);
            quoted_for.set_value(None);
            return;
        };
        if lines.is_empty() {
            return;
        }
        let key = (cp, lines);
        let same_postal = quoted_for.with_value(|k| k.as_ref().is_some_and(|k| k.0 == key.0));
        if quoted_for.with_value(|k| k.as_ref() == Some(&key)) {
            return;
        }
        quoted_for.set_value(Some(key.clone()));
        let turn = quote_turn.get_value().wrapping_add(1);
        quote_turn.set_value(turn);
        if !same_postal {
            quoting.dispatch(key);
            return;
        }
        // Cambió el carrito: espera a que termine de tocar + y −, así no se
        // pide una cotización por cada toque.
        set_timeout(
            move || {
                if quote_turn.try_get_value() == Some(turn) {
                    quoting.dispatch(key);
                }
            },
            std::time::Duration::from_millis(500),
        );
    });
    Effect::new(move |_| {
        let Some(r) = quoting.value().get() else {
            return;
        };
        let q = r.unwrap_or_else(|e| AndreaniQuote {
            postal_code: String::new(),
            rates: Vec::new(),
            problem: Some(error_text(&e)),
        });
        // Llegó tarde: el comprador ya cambió el código postal.
        let now = domain::normalize_postal_code(&f.postal.get_untracked()).unwrap_or_default();
        if !q.postal_code.is_empty() && q.postal_code != now {
            return;
        }
        // Si lo elegido ya no está, pasa a lo primero que haya.
        let offered = |x: Delivery| match x {
            Delivery::Andreani(s) => q.cents(s).is_some(),
            Delivery::Shipping => d.with_value(|d| d.shipping_enabled),
            Delivery::Pickup => d.with_value(|d| d.pickup_enabled),
        };
        if !offered(f.delivery.get_untracked()) {
            if let Some(r) = q.rates.first() {
                f.delivery.set(Delivery::Andreani(r.service));
            }
        }
        f.quote.set(Some(q));
    });
    let methods = StoredValue::new(info.pay_methods.clone());
    let step = RwSignal::new(1u8);
    remember_progress(&f, step);
    let errors = RwSignal::new(Vec::<FieldError>::new());
    // Uso y abandono: hasta qué paso llegó (solo hacia adelante).
    Effect::new(move |reached: Option<u8>| {
        let now = step.get();
        if now > f.reached.get_untracked() {
            f.reached.set(now);
        }
        match (now, reached.unwrap_or(1)) {
            (2, r) if r < 2 => crate::analytics::track_client("entrega", None),
            (3, r) if r < 3 => crate::analytics::track_client("pago", None),
            _ => {}
        }
        now.max(reached.unwrap_or(1))
    });
    let problem = RwSignal::new(None::<String>);
    // Los renglones del carrito que hay que quitar para poder seguir.
    let gone = RwSignal::new(Vec::<String>::new());
    // Muestra los errores: abre el paso del primero y lleva el foco ahí.
    let show_errors = move |e: Vec<FieldError>| {
        if let Some(c) = e.iter().find(|e| e.field == "coupon") {
            f.coupon.set(None);
            f.coupon_msg.set(Some(c.message.clone()));
        }
        if let Some(first) = e.first() {
            crate::analytics::track_client("error_compra", Some(first.field.clone()));
            step.set(step_of(&first.field));
        }
        focus_first(&e);
        errors.set(e);
    };
    let place = Action::new(|form: &CheckoutForm| send_order(form.clone()));
    let navigate = leptos_router::hooks::use_navigate();
    Effect::new(move |_| match place.value().get() {
        Some(Ok(PlaceOrder::Placed { id, .. })) => {
            cart.clear();
            forget_buyer();
            navigate(&format!("/pedido/{id}"), Default::default());
        }
        // El carrito queda como está hasta que Mercado Pago apruebe el pago:
        // si la persona vuelve sin pagar, lo encuentra igual.
        Some(Ok(PlaceOrder::Pay { url, .. })) => {
            _ = window().location().set_href(&url);
        }
        Some(Ok(PlaceOrder::Invalid { errors: e })) => show_errors(e),
        Some(Ok(PlaceOrder::CartChanged { message, remove })) => {
            gone.set(remove);
            problem.set(Some(message));
        }
        Some(Err(e)) => problem.set(Some(error_text(&e))),
        None => {}
    });
    let form_now = move || CheckoutForm {
        name: f.name.get_untracked(),
        email: f.email.get_untracked(),
        phone: f.phone.get_untracked(),
        delivery: f.delivery.get_untracked(),
        address: f.address.get_untracked(),
        postal_code: f.postal.get_untracked(),
        city: f.city.get_untracked(),
        province: f.province.get_untracked(),
        notes: f.notes.get_untracked(),
        pay: f.pay.get_untracked(),
        lines: lines_now(),
        branch: f.branch.get_untracked(),
        dni: f.dni.get_untracked(),
        coupon: f
            .coupon
            .get_untracked()
            .map_or_else(|| f.coupon_text.get_untracked(), |c| c.code),
    };
    // "Seguir": revisa solo los campos de este paso y abre el siguiente.
    let next = move |from: u8| {
        let mut form = form_now();
        let e: Vec<_> = d
            .with_value(|d| domain::tidy_checkout(&mut form, d))
            .into_iter()
            .filter(|e| step_of(&e.field) == from)
            .collect();
        if e.is_empty() {
            errors.set(Vec::new());
            step.set(from + 1);
            focus_id(format!("step-{}", from + 1));
        } else {
            show_errors(e);
        }
    };
    // Con la cuenta abierta y los datos completos arranca en el pago; los
    // pasos anteriores quedan con «Cambiar».
    if has_buyer {
        Effect::new(move |ran: Option<()>| {
            if ran.is_none() && step.get_untracked() == 1 {
                let mut form = form_now();
                let ready = d
                    .with_value(|d| domain::tidy_checkout(&mut form, d))
                    .iter()
                    .all(|e| step_of(&e.field) > 2);
                if ready {
                    step.set(3);
                }
            }
        });
    }
    let submit = move || {
        problem.set(None);
        gone.set(Vec::new());
        let mut form = form_now();
        let e = d.with_value(|d| domain::tidy_checkout(&mut form, d));
        if e.is_empty() {
            errors.set(Vec::new());
            place.dispatch(form);
        } else {
            show_errors(e);
        }
    };
    let busy = move || {
        place.pending().get()
            || place.value().with(|v| {
                matches!(
                    v,
                    Some(Ok(PlaceOrder::Placed { .. } | PlaceOrder::Pay { .. }))
                )
            })
    };
    let empty = Memo::new(move |_| cart.count() == 0);
    let branches = RwSignal::new(Vec::<AndreaniBranch>::new());
    let total = move || {
        let sub = cart.total_cents();
        d.with_value(|d| sub - coupon_cents(f, sub) - discount_cents(f, sub) + ship_cents(f, d, sub))
    };
    let go_back = move |_| {
        let n = step.get_untracked();
        if n > 1 {
            step.set(n - 1);
            focus_id(format!("step-{}", n - 1));
        } else {
            cart.open.set(true);
        }
    };
    let go_on = move || {
        let n = step.get_untracked();
        if n < 3 {
            next(n);
        } else {
            submit();
        }
    };
    let titles = ["Tus datos", "Entrega", "Pago"];

    view! {
        <StoreFrame view>
            <StoreHeader name=info.store_name/>
            // «Cambiar productos» abre el carrito acá mismo, sin salir.
            <widgets::CartDrawer in_checkout=true/>
            // Si algo del carrito cambió desde su última visita, se entera acá.
            <widgets::cart::CartChanges cart in_drawer=false/>
            {move || if !cart.ready.get() {
                view! { <ui::CheckoutSkeleton/> }.into_any()
            } else if methods.with_value(|m| m.is_empty()) {
                view! {
                    <div class="card bg-base-100 shadow-sm"><div class="card-body items-center gap-3 py-16 text-center">
                        <h1 class="mk-h text-2xl font-bold">"Esta tienda todavía no está recibiendo compras"</h1>
                        <p class="text-base-content/70">"Tu carrito queda guardado. Volvé a intentarlo en unos días."</p>
                        <a class="btn btn-primary" href="/">"Volver a la tienda"</a>
                    </div></div>
                }.into_any()
            } else if empty.get() {
                view! {
                    <div class="card bg-base-100 shadow-sm"><div class="card-body items-center gap-3 py-16 text-center">
                        <widgets::cart::BagIcon class="h-12 w-12 text-base-content/40"/>
                        <h1 class="mk-h text-2xl font-bold">"Tu carrito está vacío"</h1>
                        <p class="text-base-content/70">"Sumá productos desde la tienda y volvé acá para terminar la compra."</p>
                        <a class="btn btn-primary" href="/">"Ir a la tienda"</a>
                    </div></div>
                }.into_any()
            } else {
                view! {
                    <div class="mk-co-back">
                    <form class="mk-co" novalidate role="group" aria-labelledby="co-title"
                        on:submit=move |ev| { ev.prevent_default(); go_on(); }>
                        <header class="mk-co-head">
                            <h1 id="co-title" class="mk-h">"Finalizar compra"</h1>
                            <a href="/" class="mk-fd-close" aria-label="Cerrar y volver a la tienda">
                                <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18"/></svg>
                            </a>
                        </header>
                        <ol class="mk-co-steps" aria-label="Pasos de la compra">
                            {titles.into_iter().enumerate().map(|(i, title)| {
                                let n = i as u8 + 1;
                                view! {
                                    <li class="mk-co-st" class:is-on=move || step.get() == n class:is-done=move || { step.get() > n }>
                                        <button type="button" disabled=move || step.get() <= n
                                            aria-label=format!("Paso {n}: {title}")
                                            aria-current=move || (step.get() == n).then_some("step")
                                            on:click=move |_| { step.set(n); focus_id(format!("step-{n}")); }>
                                            <span class="mk-co-n" aria-hidden="true">{n}</span>
                                            <span class="mk-co-t">{title}</span>
                                        </button>
                                    </li>
                                }
                            }).collect_view()}
                        </ol>
                        <div class="mk-co-body">
                            <MobileSummary cart f d=d.get_value()/>
                            <Summary cart f d=d.get_value()/>
                            <section class="mk-co-main">
                                {move || match step.get() {
                                    1 => view! {
                                        <h2 id="step-1" tabindex="-1" class="mk-co-h mk-h">"Tus datos"</h2>
                                        <p class="mk-co-sub">"Comprá sin crear una cuenta."</p>
                                        <TextField id="name" label="Nombre y apellido" value=f.name errors autocomplete="name" max=domain::NAME_MAX/>
                                        <div class="grid gap-x-4 sm:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
                                            <TextField id="phone" label="WhatsApp" value=f.phone errors autocomplete="tel" kind="tel" placeholder="11 5555-1234" max=30/>
                                            <TextField id="email" label="Email" value=f.email errors autocomplete="email" kind="email" placeholder="nombre@correo.com" max=domain::EMAIL_MAX/>
                                        </div>
                                        {(!has_buyer).then(|| view! {
                                            <a class="mk-co-link" href="/mi-cuenta/entrar">"Ya tengo cuenta · Ingresar"</a>
                                        })}
                                    }.into_any(),
                                    2 => view! {
                                        <h2 id="step-2" tabindex="-1" class="mk-co-h mk-h">"¿Cómo querés recibirlo?"</h2>
                                        <p class="mk-co-sub">"Las opciones disponibles dependen de la tienda y tu ubicación."</p>
                                        {has_andreani.then(|| view! {
                                            <div class="mb-2 sm:max-w-xs">
                                                <TextField id="postal_code" label="Código postal" value=f.postal errors autocomplete="postal-code" inputmode="numeric" placeholder="1425" max=10/>
                                                <p role="status" class="-mt-1 text-sm"
                                                    class:opacity-70=move || f.quote.with(|q| q.as_ref().is_none_or(|q| q.problem.is_none()))>
                                                    {move || if quoting.pending().get() {
                                                        "Calculando el envío…".to_string()
                                                    } else if let Some(p) = f.quote.with(|q| q.as_ref().and_then(|q| q.problem.clone())) {
                                                        p
                                                    } else if f.quote.with(Option::is_none) {
                                                        "Escribilo para ver las opciones de envío.".to_string()
                                                    } else {
                                                        String::new()
                                                    }}
                                                </p>
                                            </div>
                                        })}
                                        <DeliveryChoice f d=d.get_value() errors/>
                                        {move || (f.delivery.get() == Delivery::Andreani(AndreaniService::Branch)).then(|| view! {
                                            <BranchPicker f errors branches/>
                                        })}
                                        {move || f.delivery.get().needs_address().then(|| view! {
                                            <div class="mt-1 grid gap-x-4 sm:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
                                                <TextField id="address" label="Dirección" value=f.address errors autocomplete="street-address" placeholder="Calle, número, piso y depto." max=domain::ADDRESS_MAX/>
                                                <TextField id="city" label="Localidad" value=f.city errors autocomplete="address-level2" placeholder="CABA" max=domain::CITY_MAX/>
                                            </div>
                                            // Con envío propio: la provincia y, si no se pidió
                                            // arriba para Andreani, el código postal.
                                            {(f.delivery.get() == Delivery::Shipping).then(|| view! {
                                                <div class="grid gap-x-4 sm:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
                                                    <ProvinceField f errors/>
                                                    {(!has_andreani).then(|| view! {
                                                        <TextField id="postal_code" label="Código postal" value=f.postal errors autocomplete="postal-code" inputmode="numeric" placeholder="1425" max=10/>
                                                    })}
                                                </div>
                                            })}
                                        })}
                                        {move || f.delivery.get().andreani().is_some().then(|| view! {
                                            <div class="sm:max-w-xs">
                                                <TextField id="dni" label="DNI de quien recibe" value=f.dni errors inputmode="numeric" placeholder="30123456" max=12/>
                                                <p class="-mt-1 text-sm text-base-content/70">"Andreani lo pide para entregar el paquete."</p>
                                            </div>
                                        })}
                                        <Note f/>
                                    }.into_any(),
                                    _ => view! {
                                        <h2 id="step-3" tabindex="-1" class="mk-co-h mk-h">"Elegí cómo pagar"</h2>
                                        <PayChoice f methods=methods.get_value() errors/>
                                        <CouponBox cart f id="f-coupon"/>
                                        {move || problem.get().map(|m| view! {
                                            <p role="alert" class="mt-3 flex flex-wrap items-center gap-x-3 gap-y-2 text-sm text-error">
                                                <span>{m}</span>
                                                {(!gone.with(Vec::is_empty)).then(|| view! {
                                                    <button type="button" class="btn btn-sm btn-outline btn-error"
                                                        on:click=move |_| {
                                                            for line in gone.get_untracked() {
                                                                cart.remove(&line);
                                                            }
                                                            gone.set(Vec::new());
                                                            problem.set(None);
                                                        }>
                                                        {move || if gone.with(Vec::len) == 1 { "Quitarlo y seguir" } else { "Quitarlos y seguir" }}
                                                    </button>
                                                })}
                                            </p>
                                        })}
                                    }.into_any(),
                                }}
                            </section>
                        </div>
                        <footer class="mk-co-foot">
                            <button type="button" class="btn mk-co-btn" on:click=go_back>
                                {move || if step.get() == 1 { "← Volver al carrito" } else { "← Volver" }}
                            </button>
                            <button type="submit" class="btn btn-primary mk-co-btn" disabled=busy>
                                {move || {
                                    use domain::PayMethod as P;
                                    match (step.get(), busy(), f.pay.get()) {
                                        (1, ..) => "Seguir a la entrega →".to_string(),
                                        (2, ..) => "Seguir al pago →".to_string(),
                                        (_, true, P::MercadoPago) => "Abriendo Mercado Pago…".to_string(),
                                        (_, true, _) => "Enviando…".to_string(),
                                        (_, false, P::MercadoPago) => format!("Ir a Mercado Pago · {}", format_price(total())),
                                        (_, false, _) => format!("Confirmar pedido · {}", format_price(total())),
                                    }
                                }}
                            </button>
                        </footer>
                    </form>
                    </div>
                }.into_any()
            }}
        </StoreFrame>
    }
}

/// "+ Agregar una nota para la tienda": la nota es opcional, queda escondida.
#[component]
pub(crate) fn Note(f: Fields) -> impl IntoView {
    let shown = RwSignal::new(!f.notes.get_untracked().is_empty());
    view! {
        {move || if shown.get() {
            view! {
                <fieldset class="fieldset">
                    <label class="fieldset-legend" for="f-notes">"Nota para la tienda "<span class="font-normal text-base-content/60">"(opcional)"</span></label>
                    <textarea id="f-notes" class="textarea w-full" rows="2" maxlength=domain::NOTES_MAX
                        placeholder="Por ejemplo: timbre roto, llamar al llegar"
                        prop:value=move || f.notes.get()
                        on:input=move |ev| f.notes.set(event_target_value(&ev))></textarea>
                </fieldset>
            }.into_any()
        } else {
            view! {
                <button type="button" class="link link-primary link-hover mt-2 self-start text-sm font-semibold no-underline"
                    on:click=move |_| { shown.set(true); focus_id("f-notes".into()); }>
                    "+ Agregar una nota para la tienda"
                </button>
            }.into_any()
        }}
    }
}

/// Lleva el foco (y la vista) a un elemento por su id.
pub(crate) fn focus_id(id: String) {
    use leptos::wasm_bindgen::JsCast;
    request_animation_frame(move || {
        let Some(el) = document()
            .get_element_by_id(&id)
            .and_then(|e| e.dyn_into::<leptos::web_sys::HtmlElement>().ok())
        else {
            return;
        };
        let opts = leptos::web_sys::ScrollIntoViewOptions::new();
        opts.set_block(leptos::web_sys::ScrollLogicalPosition::Center);
        el.scroll_into_view_with_scroll_into_view_options(&opts);
        let focus = leptos::web_sys::FocusOptions::new();
        focus.set_prevent_scroll(true);
        _ = el.focus_with_options(&focus);
    });
}

/// Lleva el foco al primer campo con problema.
pub(crate) fn focus_first(errors: &[FieldError]) {
    let Some(first) = errors.first() else {
        return;
    };
    let id = match first.field.as_str() {
        "delivery" => "f-delivery-0".to_string(),
        "pay" => "f-pay-0".to_string(),
        "cart" => return,
        f => format!("f-{f}"),
    };
    focus_id(id);
}

pub(crate) fn error_for(errors: RwSignal<Vec<FieldError>>, field: &'static str) -> Option<String> {
    errors.with(|e| {
        e.iter()
            .find(|e| e.field == field)
            .map(|e| e.message.clone())
    })
}

/// La localidad y la provincia de «Rosario, Santa Fe», cada una por su lado
/// (la provincia vacía si no termina en una).
pub(crate) fn split_province(city: &str) -> (String, String) {
    if let Some((c, p)) = city.rsplit_once(", ") {
        let p = if p == "CABA" {
            "Ciudad Autónoma de Buenos Aires"
        } else {
            p
        };
        if domain::PROVINCES.contains(&p) {
            return (c.to_string(), p.to_string());
        }
    }
    (city.to_string(), String::new())
}

/// La provincia del envío, de una lista.
#[component]
pub(crate) fn ProvinceField(f: Fields, errors: RwSignal<Vec<FieldError>>) -> impl IntoView {
    let error = move || error_for(errors, "province");
    view! {
        <fieldset class="fieldset">
            <label class="fieldset-legend" for="f-province">"Provincia"</label>
            <select id="f-province" class="select w-full" class:select-error=move || error().is_some()
                autocomplete="address-level1" required
                aria-invalid=move || error().is_some().to_string()
                aria-describedby=move || error().is_some().then_some("f-province-error")
                on:change=move |ev| {
                    f.province.set(event_target_value(&ev));
                    errors.update(|e| e.retain(|e| e.field != "province"));
                }>
                <option value="" disabled selected=move || f.province.get().is_empty()>"Elegí"</option>
                {domain::PROVINCES.iter().map(|p| view! {
                    <option value=*p selected=move || f.province.get() == *p>{*p}</option>
                }).collect_view()}
            </select>
            {move || error().map(|m| view! { <p id="f-province-error" class="label text-error">{m}</p> })}
        </fieldset>
    }
}

/// Un campo de texto con su etiqueta y su error debajo.
#[component]
pub(crate) fn TextField(
    id: &'static str,
    label: &'static str,
    value: RwSignal<String>,
    errors: RwSignal<Vec<FieldError>>,
    #[prop(optional)] autocomplete: &'static str,
    #[prop(optional)] kind: &'static str,
    #[prop(optional)] placeholder: &'static str,
    #[prop(optional)] inputmode: &'static str,
    max: usize,
) -> impl IntoView {
    let error = move || error_for(errors, id);
    let inputmode = (!inputmode.is_empty()).then_some(inputmode);
    let input_id = format!("f-{id}");
    let error_id = format!("f-{id}-error");
    let kind = if kind.is_empty() { "text" } else { kind };
    view! {
        <fieldset class="fieldset">
            <label class="fieldset-legend" for=input_id.clone()>{label}</label>
            <input id=input_id class="input w-full" class:input-error=move || error().is_some()
                type=kind autocomplete=autocomplete placeholder=placeholder maxlength=max required inputmode=inputmode
                aria-invalid=move || error().is_some().to_string()
                aria-describedby=move || error().is_some().then(|| error_id.clone())
                prop:value=move || value.get()
                on:input=move |ev| {
                    value.set(event_target_value(&ev));
                    // Al corregir, el aviso de ese campo se va.
                    if error().is_some() {
                        errors.update(|e| e.retain(|e| e.field != id));
                    }
                }/>
            {move || error().map(|m| view! { <p id=format!("f-{id}-error") class="label text-error">{m}</p> })}
        </fieldset>
    }
}

/// Cómo lo recibe: Andreani (cuando ya hay cotización), envío propio o
/// retiro, lado a lado (solo los que ofrece la tienda).
#[component]
pub(crate) fn DeliveryChoice(
    f: Fields,
    d: DeliverySettings,
    errors: RwSignal<Vec<FieldError>>,
) -> impl IntoView {
    let cart = use_context::<Cart>();
    let mut own = Vec::new();
    if d.shipping_enabled {
        // El costo se completa en `options`, porque depende de lo que hay en el carrito.
        own.push((Delivery::Shipping, String::new()));
    }
    let ship_d = StoredValue::new(d.clone());
    if d.pickup_enabled {
        let detail = if d.pickup_address.is_empty() {
            "Gratis".to_string()
        } else {
            format!("Gratis · {}", d.pickup_address)
        };
        own.push((Delivery::Pickup, detail));
    }
    let options = move || {
        let mut v: Vec<(Delivery, String)> = f.quote.with(|q| {
            q.iter()
                .flat_map(|q| q.rates.iter())
                .map(|r| {
                    let price = format_price(r.cents);
                    let detail = if r.service.needs_branch() {
                        format!("{price} · retirás en una sucursal")
                    } else {
                        price
                    };
                    (Delivery::Andreani(r.service), detail)
                })
                .collect()
        });
        v.extend(own.iter().cloned().map(|(kind, detail)| {
            if kind == Delivery::Shipping {
                let sub = cart.map_or(0, |c| c.total_cents());
                let label = ship_d.with_value(|d| domain::shipping_label(d, sub, format_price));
                // Sin llegar al monto: avisa cuánto falta para que sea gratis.
                let left = ship_d.with_value(|d| match (d.shipping_cents, d.free_from_cents) {
                    (Some(c), Some(f)) if c > 0 && sub < f => Some(domain::missing_cents(f, sub)),
                    _ => None,
                });
                let detail = match left {
                    Some(l) => format!("{label} · gratis con {} más", format_price(l)),
                    None => label,
                };
                (kind, detail)
            } else {
                (kind, detail)
            }
        }));
        v
    };
    let error = move || error_for(errors, "delivery");
    // El aviso que la tienda escribió en Entregas, debajo del envío propio.
    let note = StoredValue::new(d.shipping_note.trim().to_string());
    view! {
        <div role="radiogroup" aria-label="Cómo lo recibís" class="mk-co-opts">
            {move || options().into_iter().enumerate().map(|(i, (kind, detail))| {
                // El precio va a la derecha; lo demás, debajo del título.
                let (price, rest) = match detail.split_once(" · ") {
                    Some((p, r)) => (p.to_string(), r.to_string()),
                    None => (detail.clone(), String::new()),
                };
                let free = price.starts_with("Gratis");
                view! {
                    <label class="mk-co-opt">
                        <input type="radio" name="delivery" class="radio radio-sm" id=format!("f-delivery-{i}")
                            prop:checked=move || f.delivery.get() == kind
                            on:change=move |_| {
                                f.delivery.set(kind);
                                errors.update(|e| e.retain(|e| e.field != "delivery"));
                            }/>
                        <span class="mk-co-opt-txt">
                            // Con Andreani al lado, «Envío a domicilio» se confundiría con
                            // «Andreani a domicilio»: el propio dice de quién es.
                            <strong>{move || if kind == Delivery::Shipping && f.quote.with(|q| q.as_ref().is_some_and(|q| !q.rates.is_empty())) { "Envío de la tienda" } else { kind.label() }}</strong>
                            {(!rest.is_empty()).then(|| view! { <span class="mk-co-opt-sub">{rest}</span> })}
                            {(kind == Delivery::Shipping && note.with_value(|n| !n.is_empty())).then(|| view! {
                                <span class="mk-co-opt-sub">{note.get_value()}</span>
                            })}
                        </span>
                        <span class="mk-co-opt-price" class:is-free=free>{price}</span>
                    </label>
                }
            }).collect_view()}
            {move || error().map(|m| view! { <p class="text-sm text-error">{m}</p> })}
        </div>
    }
}

/// La sucursal de Andreani donde retira, entre las cercanas a su código postal.
#[component]
pub(crate) fn BranchPicker(
    f: Fields,
    errors: RwSignal<Vec<FieldError>>,
    branches: RwSignal<Vec<AndreaniBranch>>,
) -> impl IntoView {
    let load = Action::new(|cp: &String| find_branches(cp.clone()));
    let loaded = RwSignal::new(String::new());
    let problem = RwSignal::new(None::<String>);
    Effect::new(move |_| {
        let cp = f
            .quote
            .with(|q| q.as_ref().map(|q| q.postal_code.clone()))
            .unwrap_or_default();
        if cp.is_empty() || loaded.get_untracked() == cp {
            return;
        }
        loaded.set(cp.clone());
        load.dispatch(cp);
    });
    Effect::new(move |_| match load.value().get() {
        Some(Ok(list)) => {
            problem.set(list.is_empty().then(|| {
                "No hay sucursales de Andreani cerca de ese código postal. Elegí envío a domicilio.".to_string()
            }));
            let code = f.branch.get_untracked();
            if !list.iter().any(|b| b.code == code) {
                f.branch.set(if list.len() == 1 {
                    list[0].code.clone()
                } else {
                    String::new()
                });
            }
            branches.set(list);
        }
        Some(Err(e)) => problem.set(Some(error_text(&e))),
        None => {}
    });
    let error = move || error_for(errors, "branch");
    let chosen = move || {
        let code = f.branch.get();
        branches.with(|v| v.iter().find(|b| b.code == code).cloned())
    };
    view! {
        <fieldset class="fieldset mt-1">
            <label class="fieldset-legend" for="f-branch">"Sucursal donde lo retirás"</label>
            <select id="f-branch" class="select w-full" class:select-error=move || error().is_some() required
                aria-invalid=move || error().is_some().to_string()
                aria-describedby=move || error().is_some().then_some("f-branch-error")
                disabled=move || load.pending().get()
                on:change=move |ev| {
                    f.branch.set(event_target_value(&ev));
                    errors.update(|e| e.retain(|e| e.field != "branch"));
                }>
                <option value="" disabled selected=move || f.branch.get().is_empty()>
                    {move || if load.pending().get() { "Buscando sucursales…" } else { "Elegí una sucursal" }}
                </option>
                {move || branches.get().into_iter().map(|b| {
                    let code = b.code.clone();
                    view! {
                        <option value=b.code.clone() selected=move || f.branch.get() == code>
                            {format!("{} · {}", b.name, b.address)}
                        </option>
                    }
                }).collect_view()}
            </select>
            {move || chosen().filter(|b| !b.hours.is_empty()).map(|b| view! {
                <p class="label whitespace-normal">{format!("Horario: {}", b.hours)}</p>
            })}
            {move || problem.get().map(|m| view! { <p role="status" class="label whitespace-normal text-base-content">{m}</p> })}
            {move || error().map(|m| view! { <p id="f-branch-error" class="label text-error">{m}</p> })}
        </fieldset>
    }
}

/// Cómo paga: las formas que ofrece la tienda, una fila cada una.
#[component]
pub(crate) fn PayChoice(
    f: Fields,
    methods: Vec<domain::PayMethod>,
    errors: RwSignal<Vec<FieldError>>,
) -> impl IntoView {
    use domain::PayMethod as P;
    let error = move || error_for(errors, "pay");
    view! {
        <div role="radiogroup" aria-label="Cómo pagás" class="mk-co-opts">
            {methods.into_iter().enumerate().map(|(i, kind)| {
                let (title, detail) = match kind {
                    P::MercadoPago => ("Mercado Pago", "Continuás en Mercado Pago."),
                    P::Transfer => ("Transferencia", "Recibís los datos al confirmar."),
                    P::Coordinate => ("Coordinar con la tienda", ""),
                };
                // "Efectivo al retirar" solo si lo retira en el local.
                let detail = move || match kind {
                    P::Coordinate if f.delivery.get() == Delivery::Pickup => "Por ejemplo, efectivo al retirar.",
                    P::Coordinate => "La tienda se comunica para acordar el pago.",
                    _ => detail,
                };
                view! {
                    <label class="mk-co-opt">
                        <input type="radio" name="pay" class="radio radio-sm" id=format!("f-pay-{i}")
                            prop:checked=move || f.pay.get() == kind
                            on:change=move |_| {
                                f.pay.set(kind);
                                errors.update(|e| e.retain(|e| e.field != "pay"));
                            }/>
                        <span class="mk-co-opt-txt">
                            <strong>{title}</strong>
                            <span class="mk-co-opt-sub">{detail}</span>
                        </span>
                    </label>
                }
            }).collect_view()}
        </div>
        {move || error().map(|m| view! { <p class="mt-1 text-sm text-error">{m}</p> })}
    }
}

/// Los productos del carrito, uno por fila.
#[component]
pub(crate) fn OrderLines(cart: Cart) -> impl IntoView {
    view! {
        <ul class="mk-co-lines">
            {move || cart.items().into_iter().filter(|i| i.product.in_stock).map(|i| {
                let line = i.product.price_cents * i64::from(i.qty);
                let (_, c, z) = domain::parse_line_id(&i.product.id);
                let variant = domain::variant_label(c, z);
                let unidades = if i.qty == 1 { "1 unidad".to_string() } else { format!("{} unidades", i.qty) };
                let sub = if variant.is_empty() { unidades } else { format!("{variant} · {unidades}") };
                view! {
                    <li class="mk-co-line">
                        <div class="mk-co-thumb"><Image src=i.product.image_url.clone() alt=""/></div>
                        <div class="mk-co-line-txt">
                            <strong>{i.product.name.clone()}</strong>
                            <span>{sub}</span>
                            <b>{format_price(line)}</b>
                        </div>
                    </li>
                }
            }).collect_view()}
        </ul>
    }
}

/// «¿Tenés un cupón?»: el campo, el botón y el aviso de si sirve.
#[component]
pub(crate) fn CouponBox(cart: Cart, f: Fields, id: &'static str) -> impl IntoView {
    let check = Action::new(|code: &String| check_coupon(code.clone()));
    // Solo cuando llega una respuesta: si siguiera al carrito, un cupón que
    // el comprador quitó volvería solo al tocar + o −.
    Effect::new(move |_| match check.value().get() {
        Some(Ok(c)) => match c.offer {
            Some(o) => match o.min_problem(untrack(|| cart.total_cents())) {
                Some(p) => f.coupon_msg.set(Some(p)),
                None => {
                    f.coupon.set(Some(o));
                    f.coupon_msg.set(None);
                }
            },
            None => f.coupon_msg.set(Some(c.problem)),
        },
        Some(Err(e)) => f.coupon_msg.set(Some(error_text(&e))),
        None => {}
    });
    let apply = move || {
        f.coupon_msg.set(None);
        let code = f.coupon_text.get_untracked();
        if code.trim().is_empty() {
            f.coupon_msg
                .set(Some("Escribí el código del cupón.".into()));
        } else {
            check.dispatch(code);
        }
    };
    let applied = move || f.coupon.with(|c| c.is_some());
    // Si el carrito bajó del mínimo, el cupón deja de descontar: se avisa.
    let note = move || {
        f.coupon_msg.get().or_else(|| {
            f.coupon
                .with(|c| c.as_ref().and_then(|c| c.min_problem(cart.total_cents())))
        })
    };
    let err_id = format!("{id}-msg");
    let err_id2 = err_id.clone();
    view! {
        <details class="mk-co-coupon" open=move || applied() || note().is_some()>
            <summary>"¿Tenés un cupón?"</summary>
            <label for=id class="sr-only">"Código del cupón"</label>
            <div class="mt-1.5 flex gap-2">
                <input id=id type="text" name="coupon" class="input input-sm h-10 min-w-0 flex-1 uppercase placeholder:normal-case"
                    autocomplete="off" autocapitalize="characters" spellcheck="false" maxlength="30"
                    placeholder="Escribí tu código"
                    disabled=applied
                    aria-invalid=move || (note().is_some() && !applied()).to_string()
                    aria-describedby=err_id.clone()
                    prop:value=move || f.coupon_text.get()
                    on:input=move |ev| { f.coupon_text.set(event_target_value(&ev)); f.coupon_msg.set(None); }
                    on:keydown=move |ev| {
                        if ev.key() == "Enter" {
                            ev.prevent_default();
                            if !applied() { apply(); }
                        }
                    }/>
                {move || (!applied()).then(|| view! {
                    <button type="button" class="btn btn-outline btn-sm h-10"
                        disabled=move || check.pending().get()
                        on:click=move |_| apply()>
                        {move || if check.pending().get() { "Revisando…" } else { "Aplicar" }}
                    </button>
                })}
            </div>
            <p id=err_id2 role="status" class="mt-1.5 text-xs">
                {move || match (f.coupon.get(), note()) {
                    (Some(c), None) => view! {
                        <span class="text-success">{format!("✓ Cupón aplicado: {}", c.label())}</span>
                        " "
                        <button type="button" class="link link-hover text-base-content/70"
                            on:click=move |_| { f.coupon.set(None); f.coupon_text.set(String::new()); }>"Quitar"</button>
                    }.into_any(),
                    (Some(_), Some(p)) => view! {
                        <span class="text-error">{p}</span>
                        " "
                        <button type="button" class="link link-hover text-base-content/70"
                            on:click=move |_| { f.coupon.set(None); f.coupon_text.set(String::new()); }>"Quitar"</button>
                    }.into_any(),
                    (None, Some(p)) => view! { <span class="text-error">{p}</span> }.into_any(),
                    (None, None) => ().into_any(),
                }}
            </p>
        </details>
    }
}

/// Subtotal, envío y total.
#[component]
pub(crate) fn Totals(
    cart: Cart,
    f: Fields,
    d: DeliverySettings,
) -> impl IntoView {
    let d = StoredValue::new(d);
    let subtotal = move || cart.total_cents();
    let shipping = move || d.with_value(|d| ship_cents(f, d, subtotal()));
    let shipping_text = move || d.with_value(|d| ship_text(f, d, subtotal()));
    view! {
        <div class="mk-co-tot">
            <div><span>"Subtotal"</span><span>{move || format_price(subtotal())}</span></div>
            {move || (coupon_cents(f, subtotal()) > 0).then(|| view! {
                <div class="is-off"><span>{move || format!("Cupón {}", f.coupon.with(|c| c.as_ref().map(|c| c.code.clone()).unwrap_or_default()))}</span><span>{move || format!("−{}", format_price(coupon_cents(f, subtotal())))}</span></div>
            })}
            {move || (discount_cents(f, subtotal()) > 0).then(|| view! {
                <div class="is-off"><span>{format!("Descuento por transferencia ({} %)", f.transfer_off)}</span><span>{move || format!("−{}", format_price(discount_cents(f, subtotal())))}</span></div>
            })}
            <div><span>"Envío"</span><span>{shipping_text}</span></div>
            {move || d.with_value(|d| d.min_order_cents).filter(|m| subtotal() < *m).map(|m| view! {
                <p role="alert" class="mk-co-min">{format!("Pedido mínimo: {}. Agregá {} más.", format_price(m), format_price(domain::missing_cents(m, subtotal())))}</p>
            })}
            <div class="mk-co-total"><span>{move || if f.reached.get() < 2 { "Total estimado" } else { "Total" }}</span><span>{move || format_price(subtotal() - coupon_cents(f, subtotal()) - discount_cents(f, subtotal()) + shipping())}</span></div>
        </div>
    }
}

/// En el celular, el pedido va arriba y plegado.
#[component]
pub(crate) fn MobileSummary(cart: Cart, f: Fields, d: DeliverySettings) -> impl IntoView {
    let d2 = d.clone();
    let total = move || {
        let sub = cart.total_cents();
        sub - coupon_cents(f, sub) - discount_cents(f, sub) + ship_cents(f, &d2, sub)
    };
    view! {
        <details class="mk-co-msum">
            <summary>
                <span>{move || { let n = cart.count(); format!("Tu pedido · {n} {}", if n == 1 { "producto" } else { "productos" }) }}</span>
                <span class="mk-co-msum-total">{move || format_price(total())}</span>
                <svg class="mk-co-chev" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M6 9l6 6 6-6"/></svg>
            </summary>
            <div class="mk-co-msum-in">
                <OrderLines cart/>
                <Totals cart f d/>
            </div>
        </details>
    }
}

/// "Tu pedido" a la izquierda (en compu): productos, envío y total.
#[component]
pub(crate) fn Summary(cart: Cart, f: Fields, d: DeliverySettings) -> impl IntoView {
    view! {
        <aside class="mk-co-sum" aria-label="Tu pedido">
            <h2 class="mk-co-sum-h">"Tu pedido"</h2>
            <div class="mk-co-sum-scroll">
                <OrderLines cart/>
            </div>
            <Totals cart f d/>
        </aside>
    }
}
