//! La página del pedido: comprobante y datos de transferencia.

use super::*;

/// `/pedido/:id` en una tienda: el pedido recién hecho.
#[component]
pub fn OrderPage() -> impl IntoView {
    if crate::site::current_site() == domain::Site::Platform {
        return view! { <crate::platform::NotAStore/> }.into_any();
    }
    let params = use_params_map();
    let id = params.read_untracked().get("id").unwrap_or_default();
    let page = Resource::new(|| (), |_| crate::load_page("home".to_string()));
    // Al volver de Mercado Pago, la dirección trae `payment_id` y `status`.
    let query = leptos_router::hooks::use_query_map();
    let payment_id = query.read_untracked().get("payment_id");
    let receipt = Resource::new(
        move || (id.clone(), payment_id.clone()),
        |(id, p)| load_order(id, p),
    );
    view! {
        <leptos_meta::Title text="Tu pedido"/>
        <Suspense fallback=|| view! { <ui::PageSkeleton/> }>
            {move || Suspend::new(async move {
                match (page.await, receipt.await) {
                    (Ok(view), Ok(Some(r))) => view! { <Receipt view r/> }.into_any(),
                    (Ok(view), _) => {
                        // Que buscadores y enlaces vean un 404 de verdad.
                        crate::not_found_status();
                        view! {
                        <StoreFrame view>
                            <div class="card bg-base-100 shadow-sm"><div class="card-body items-center gap-3 py-16 text-center">
                                <h1 class="mk-h text-2xl font-bold">"No encontramos este pedido"</h1>
                                <p class="text-base-content/70">"Revisá el enlace del email que te mandamos."</p>
                                <a class="btn btn-primary" href="/">"Ir a la tienda"</a>
                            </div></div>
                        </StoreFrame>
                    }.into_any()
                    },
                    _ => view! { <crate::platform::StoreNotFound/> }.into_any(),
                }
            })}
        </Suspense>
    }
    .into_any()
}

#[component]
pub(crate) fn Receipt(view: PageView, r: OrderReceipt) -> impl IntoView {
    let cart = Cart::provide(widgets::Catalog::provide(&view.products, view.catalog.clone()));
    let OrderReceipt {
        store_name,
        order,
        delivery,
        can_pay,
        transfer_info,
    } = r;
    // El pedido ya entró (pagado, o por transferencia o a coordinar): el
    // carrito se vacía. Si todavía falta pagar en Mercado Pago, queda igual.
    if order.status != domain::OrderStatus::PendingPayment {
        Effect::new(move |_| {
            if cart.ready.get() && cart.count() > 0 {
                cart.clear();
            }
            forget_progress();
        });
    }
    let title = if order.number > 0 {
        format!("Pedido #{}", order.number)
    } else {
        "Tu compra".to_string()
    };
    let first_name = order
        .customer_name
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    let where_ = match order.delivery {
        Delivery::Pickup => [
            delivery.pickup_address.clone(),
            delivery.pickup_hours.clone(),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · "),
        _ => order.destination().unwrap_or_default(),
    };
    let shipping_text = match order.delivery {
        Delivery::Pickup => "Gratis".to_string(),
        Delivery::Shipping if delivery.shipping_cents.is_none() && order.shipping_cents == 0 => {
            "A coordinar".to_string()
        }
        Delivery::Shipping if order.shipping_cents == 0 => "Gratis".to_string(),
        Delivery::Shipping | Delivery::Andreani(_) => format_price(order.shipping_cents),
    };
    let whatsapp = view.store.whatsapp_url().unwrap_or_default();
    view! {
        <StoreFrame view>
            <StoreHeader name=store_name/>
            <div class="mx-auto flex w-full max-w-2xl flex-col gap-5">
                <ReceiptHead first_name number=order.number phone=order.phone.clone() status=order.status can_pay id=order.id.clone() pickup=matches!(order.delivery, Delivery::Pickup)
                    method=order.pay transfer_info total=order.total_cents whatsapp=whatsapp/>
                <div class="card bg-base-100 shadow-sm"><div class="card-body gap-0 p-6">
                    <h2 class="mk-h mb-1 text-lg font-bold">{title}</h2>
                    <ul>
                        {order.items.iter().map(|i| view! {
                            <li class="flex items-center gap-3 border-b border-base-200 py-3">
                                <div class="h-12 w-12 shrink-0 overflow-hidden rounded-field"><Image src=i.image_url.clone() alt=""/></div>
                                <div class="min-w-0 flex-1">
                                    <widgets::ItemName name=i.name.clone() color=i.color.clone() size=i.size.clone()/>
                                    <p class="text-xs text-base-content/70">{format!("{} × {}", i.qty, format_price(i.unit_cents))}</p>
                                </div>
                                <span class="text-sm font-semibold tabular-nums">{format_price(i.total_cents())}</span>
                            </li>
                        }).collect_view()}
                    </ul>
                    <div class="mt-3 flex justify-between text-sm text-base-content/75"><span>"Subtotal"</span><span>{format_price(order.subtotal_cents)}</span></div>
                    {(order.coupon_cents > 0).then(|| view! { <div class="mt-1 flex justify-between text-sm text-success"><span>{format!("Cupón {}", order.coupon_code)}</span><span>{format!("−{}", format_price(order.coupon_cents))}</span></div> })}
                    {(order.discount_cents > 0).then(|| view! { <div class="mt-1 flex justify-between text-sm text-success"><span>"Descuento por transferencia"</span><span>{format!("−{}", format_price(order.discount_cents))}</span></div> })}
                    <div class="mt-1 flex justify-between text-sm text-base-content/75"><span>"Envío"</span><span>{shipping_text}</span></div>
                    <div class="mt-3 flex justify-between text-lg font-bold"><span>"Total"</span><span>{format_price(order.total_cents)}</span></div>
                    <h3 class="mt-5 font-semibold">{order.delivery.label()}</h3>
                    <p class="text-sm text-base-content/75">{where_}</p>
                    {order.shipment.as_ref().filter(|s| !s.tracking.is_empty()).map(|s| view! {
                        <p class="mt-1 text-sm">"Seguimiento de Andreani: "
                            <a class="link link-primary" href=domain::tracking_url(&s.tracking) target="_blank" rel="noopener noreferrer">{s.tracking.clone()}</a>
                        </p>
                    })}
                    <h3 class="mt-4 font-semibold">"Tus datos"</h3>
                    <p class="text-sm text-base-content/75">{format!("{} · {} · {}", order.customer_name, order.email, order.phone)}</p>
                    {(!order.notes.is_empty()).then(|| view! {
                        <h3 class="mt-4 font-semibold">"Tu nota para la tienda"</h3>
                        <p class="text-sm text-base-content/75 whitespace-pre-line">{order.notes.clone()}</p>
                    })}
                    <div class="mt-5 flex items-center gap-3 rounded-box border border-base-300 p-3.5">
                        <p class="min-w-0 flex-1 text-sm font-semibold leading-snug">"Seguí tu pedido con tu email"</p>
                        <a class="btn btn-primary btn-sm" href="/mi-cuenta/pedidos">"Ver mis pedidos"</a>
                    </div>
                </div></div>
            </div>
        </StoreFrame>
    }
}

/// Arriba de la página del pedido: gracias, o lo que falta (pagar).
#[component]
pub(crate) fn ReceiptHead(
    first_name: String,
    number: i32,
    phone: String,
    status: domain::OrderStatus,
    can_pay: bool,
    id: String,
    method: domain::PayMethod,
    transfer_info: String,
    total: i64,
    /// Lo retira en el local: "Enviado" quiere decir que está listo para retirar.
    #[prop(optional)]
    pickup: bool,
    /// Enlace de WhatsApp de la tienda (vacío si no tiene), para mandar el
    /// comprobante de la transferencia.
    #[prop(optional)]
    whatsapp: String,
) -> impl IntoView {
    use domain::OrderStatus as S;
    let query = leptos_router::hooks::use_query_map();
    // Lo que dice Mercado Pago al volver; solo para el texto, el estado real
    // es el del pedido.
    let back = query.with_untracked(|q| q.get("status").or_else(|| q.get("collection_status")));
    let pay = Action::new(move |id: &String| pay_order(id.clone()));
    let problem = RwSignal::new(None::<String>);
    Effect::new(move |_| match pay.value().get() {
        Some(Ok(url)) => _ = window().location().set_href(&url),
        Some(Err(e)) => problem.set(Some(error_text(&e))),
        None => {}
    });
    let busy = move || pay.pending().get() || pay.value().with(|v| matches!(v, Some(Ok(_))));
    let check = view! {
        <div class="grid h-14 w-14 place-items-center rounded-full bg-success/15 text-success" aria-hidden="true">
            <svg class="h-7 w-7" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12l5 5L20 7"/></svg>
        </div>
    };
    // Para escribirle a la tienda sin esperar a que escriba ella (pedido a
    // acordar o cancelado), con el número de pedido ya puesto.
    let write_to_store = || {
        (!whatsapp.is_empty()).then(|| {
            let text = format!("Hola, te escribo por el pedido #{number}.");
            let href = format!("{whatsapp}?text={}", url_encode(&text));
            view! {
                <a class="btn btn-success mt-2" href=href target="_blank" rel="noopener">"Escribirle a la tienda por WhatsApp"</a>
            }
        })
    };
    let body = match status {
        S::Paid | S::Shipped | S::Delivered => view! {
            {check}
            // El título sigue al pedido: no queda en "pago aprobado" cuando
            // ya está enviado o entregado.
            <h1 class="mk-h text-2xl font-bold">{match status {
                S::Shipped if pickup => format!("{first_name}, tu pedido está listo para retirar"),
                S::Shipped => format!("{first_name}, tu pedido está en camino"),
                S::Delivered => format!("{first_name}, tu pedido fue entregado"),
                _ => format!("¡Gracias, {first_name}! Tu pago está aprobado"),
            }}</h1>
            // Lo que dice tiene que seguir al pedido: antes repetía "lo está
            // preparando" aunque ya estuviera enviado.
            <p class="text-base-content/75">{match status {
                S::Shipped if pickup => format!("Pedido #{number} · Ya está listo para que lo retires. Si hace falta algo, la tienda te escribe al {phone}."),
                S::Shipped => format!("Pedido #{number} · La tienda ya lo envió. Si hace falta algo, te escribe al {phone}."),
                S::Delivered => format!("Pedido #{number} · Tu pedido ya fue entregado. ¡Que lo disfrutes!"),
                _ => format!("Pedido #{number} · La tienda ya lo está preparando. Si hace falta algo, te escribe al {phone}."),
            }}</p>
            {
                let done = match status { S::Delivered => 4, S::Shipped => 3, _ => 2 };
                let names = ["Recibido", "Pagado", if pickup { "Listo" } else { "Enviado" }, "Entregado"];
                view! {
                    <ol class="mk-osteps mt-3 flex w-full max-w-sm justify-between" aria-label="Estado del pedido">
                        {names.into_iter().enumerate().map(|(i, n)| {
                            let on = i < done;
                            view! {
                                <li class="flex flex-1 flex-col items-center gap-1.5 text-xs font-semibold" class=("text-base-content/40", !on)
                                    aria-current=(i + 1 == done).then_some("step")>
                                    <span class=if on { "h-3 w-3 rounded-full bg-primary" } else { "h-3 w-3 rounded-full bg-base-300" } aria-hidden="true"></span>
                                    {n}
                                    {(!on).then(|| view! { <span class="sr-only">" (falta)"</span> })}
                                </li>
                            }
                        }).collect_view()}
                    </ol>
                }
            }
            <a class="btn btn-primary mt-3" href="/">"Seguir comprando"</a>
        }.into_any(),
        S::Cancelled => view! {
            <h1 class="mk-h text-2xl font-bold">{format!("Pedido #{number} cancelado")}</h1>
            <p class="text-base-content/75">"Si tenés dudas, escribile a la tienda."</p>
            {write_to_store()}
            <a class="btn btn-primary mt-3" href="/">"Ir a la tienda"</a>
        }.into_any(),
        _ if can_pay => {
            let (title, text) = match back.as_deref() {
                Some("pending" | "in_process") => (
                    "Tu pago está pendiente".to_string(),
                    "Mercado Pago lo está procesando (por ejemplo, si pagás en efectivo). Cuando se apruebe, la tienda empieza a preparar tu pedido.".to_string(),
                ),
                Some("rejected" | "failure") => (
                    "El pago no se completó".to_string(),
                    "No se cobró nada. Podés intentar de nuevo, con otra tarjeta o medio de pago.".to_string(),
                ),
                _ => (
                    format!("{first_name}, falta pagar tu compra"),
                    "Tu compra se confirma cuando Mercado Pago aprueba el pago. Tu carrito sigue guardado.".to_string(),
                ),
            };
            let id = id.clone();
            view! {
                <h1 class="mk-h text-2xl font-bold">{title}</h1>
                <p class="text-base-content/75">{text}</p>
                {move || problem.get().map(|m| view! { <div role="alert" class="alert alert-warning text-sm">{m}</div> })}
                <button type="button" class="btn btn-primary mt-3" disabled=busy on:click=move |_| { problem.set(None); pay.dispatch(id.clone()); }>
                    {move || if busy() { "Abriendo Mercado Pago…" } else { "Pagar con Mercado Pago" }}
                </button>
                <a class="link link-hover text-sm text-base-content/70" href="/">"Volver a la tienda"</a>
            }.into_any()
        }
        S::PendingPayment => view! {
            <h1 class="mk-h text-2xl font-bold">"Tu compra no se completó"</h1>
            <p class="text-base-content/75">"No se cobró nada. Tu carrito sigue guardado en la tienda."</p>
            <a class="btn btn-primary mt-3" href="/">"Volver a la tienda"</a>
        }.into_any(),
        S::New if method == domain::PayMethod::Transfer => view! {
            <h1 class="mk-h text-2xl font-bold">{format!("{first_name}, ya casi está: falta la transferencia")}</h1>
            <p class="text-base-content/75">{format!("Pedido #{number} · Transferí {} a:", format_price(total))}</p>
            <TransferBox info=transfer_info total/>
            <p class="text-sm text-base-content/75">{format!("Cuando la tienda reciba la transferencia, empieza a preparar tu pedido. Si no la recibe en 48 horas, el pedido se cancela. Si hace falta algo, te escribe al {phone}.")}</p>
            {(!whatsapp.is_empty()).then(|| {
                let text = format!("Hola, te mando el comprobante de la transferencia del pedido #{number}.");
                let href = format!("{whatsapp}?text={}", url_encode(&text));
                view! {
                    <a class="btn btn-success mt-2" href=href target="_blank" rel="noopener">"Mandar el comprobante por WhatsApp"</a>
                }
            })}
        }.into_any(),
        _ => view! {
            {check}
            <h1 class="mk-h text-2xl font-bold">{format!("¡Gracias, {first_name}! Recibimos tu pedido")}</h1>
            <p class="text-base-content/75">{format!("Pedido #{number} · La tienda te va a escribir al {phone} para coordinar el pago. Cuando lo reciba, empieza a prepararlo.")}</p>
            {write_to_store()}
            <a class="btn btn-primary mt-3" href="/">"Seguir comprando"</a>
        }.into_any(),
    };
    view! {
        <div class="card bg-base-100 shadow-sm"><div class="card-body items-center gap-2 py-10 text-center">
            {body}
        </div></div>
    }
}

/// Codifica un texto para la dirección de WhatsApp (`?text=`).
pub(crate) fn url_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Los datos para transferir, en filas: el alias y el monto con su botón
/// "Copiar", y el titular si está cargado.
#[component]
pub(crate) fn TransferBox(info: String, total: i64) -> impl IntoView {
    let mut lines = info.lines();
    let alias = lines.next().unwrap_or("").trim().to_string();
    let holder = lines
        .find_map(|l| {
            l.trim()
                .strip_prefix("Titular:")
                .map(|h| h.trim().to_string())
        })
        .unwrap_or_default();
    // El monto sin el signo, como se escribe en la app del banco.
    let amount = format_price(total);
    let plain = amount.trim_start_matches('$').trim().to_string();
    view! {
        <div class="w-full max-w-md divide-y divide-base-300 rounded-box border border-base-300 text-left">
            <TransferRow label="Alias o CBU para transferir" value=alias.clone() copy=Some(alias) mono=true/>
            {(!holder.is_empty()).then(|| view! { <TransferRow label="Titular" value=holder copy=None/> })}
            <TransferRow label="Monto" value=amount copy=Some(plain)/>
        </div>
    }
}

#[component]
pub(crate) fn TransferRow(
    label: &'static str,
    value: String,
    copy: Option<String>,
    #[prop(optional)] mono: bool,
) -> impl IntoView {
    let done = RwSignal::new(None::<bool>);
    view! {
        <div class="flex items-center gap-3 px-4 py-3">
            <div class="min-w-0 flex-1">
                <p class="text-xs text-base-content/60">{label}</p>
                <p class="break-all font-semibold" class:font-mono=mono>{value}</p>
            </div>
            {copy.map(|text| {
                let text = StoredValue::new(text);
                view! {
                    <button type="button" class="btn btn-sm btn-outline shrink-0"
                        on:click=move |_| {
                            text.with_value(|t| widgets::copy_text(t, move |ok| {
                                done.set(Some(ok));
                                set_timeout(move || _ = done.try_set(None), std::time::Duration::from_millis(1800));
                            }));
                        }>
                        {move || match done.get() {
                            Some(true) => "¡Copiado!",
                            Some(false) => "No se pudo copiar",
                            None => "Copiar",
                        }}
                    </button>
                    // El aviso para lectores de pantalla va afuera del botón:
                    // adentro de un botón no siempre se anuncia.
                    <span class="sr-only" role="status">{move || match done.get() {
                        Some(true) => format!("{label} copiado"),
                        Some(false) => "No se pudo copiar".to_string(),
                        None => String::new(),
                    }}</span>
                }
            })}
        </div>
    }
}
