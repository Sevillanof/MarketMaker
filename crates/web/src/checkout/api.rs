//! Funciones del servidor de la compra: carrito, cupón, envío, pedido y pago.

use super::*;

/// Lo que necesita "Finalizar compra": nombre de la tienda y cómo entrega.
#[server]
pub async fn load_checkout() -> Result<CheckoutInfo, ServerFnError> {
    use crate::server::pool;
    let tenant = crate::auth::current_tenant().await?;
    let pool = pool()?;
    let options = db::orders::payment_options(&pool, tenant.id)
        .await
        .map_err(crate::server::internal)?;
    Ok(CheckoutInfo {
        delivery: delivery_with_andreani(&pool, tenant.id).await?,
        pay_methods: methods(&pool, tenant.id).await?,
        transfer_discount: options.offers(false).transfer_discount,
        store_name: tenant.name,
        buyer: crate::buyer::current_buyer()
            .await?
            .map(|(_, b)| crate::buyer::to_me(b)),
    })
}

/// Cómo entrega la tienda, con los servicios de Andreani que ofrece.
#[cfg(feature = "ssr")]
pub(crate) async fn delivery_with_andreani(
    pool: &db::Pool,
    tenant: uuid::Uuid,
) -> Result<DeliverySettings, ServerFnError> {
    let mut d = db::orders::delivery(pool, tenant)
        .await
        .map_err(crate::server::internal)?;
    if let Some((acc, s)) = andreani_ready(pool, tenant).await? {
        d.andreani = s.services.clone();
        // Los paquetes grandes van como Bigger, si la cuenta lo tiene.
        if domain::contract_services(&acc.contracts.0).contains(&AndreaniService::Bigger) {
            d.andreani.push(AndreaniService::Bigger);
        }
    }
    Ok(d)
}

/// La cuenta de Andreani de la tienda, si está lista para ofrecerse.
#[cfg(feature = "ssr")]
pub(crate) async fn andreani_ready(
    pool: &db::Pool,
    tenant: uuid::Uuid,
) -> Result<Option<(db::andreani::Account, domain::AndreaniSettings)>, ServerFnError> {
    let Some(acc) = db::andreani::account(pool, tenant)
        .await
        .map_err(crate::server::internal)?
    else {
        return Ok(None);
    };
    let Some(s) = acc.settings.clone().map(|j| j.0) else {
        return Ok(None);
    };
    Ok((s.enabled && !s.services.is_empty()).then_some((acc, s)))
}

/// Cotizaciones recientes: el mismo carrito al mismo código postal no se
/// vuelve a preguntar por 15 minutos (y el pedido se cobra con lo que vio
/// el comprador).
#[cfg(feature = "ssr")]
pub(crate) fn quote_cache(
) -> &'static std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, AndreaniQuote)>>
{
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, AndreaniQuote)>>,
    > = std::sync::OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Lo que cuesta mandar estos productos a `postal_code` con Andreani.
#[cfg(feature = "ssr")]
pub(crate) async fn andreani_quote(
    pool: &db::Pool,
    tenant: uuid::Uuid,
    postal_code: &str,
    lines: &[(String, u32)],
) -> Result<AndreaniQuote, ServerFnError> {
    use crate::server::internal;
    const TTL: std::time::Duration = std::time::Duration::from_secs(15 * 60);
    let problem = |postal_code: String, m: &str| AndreaniQuote {
        postal_code,
        rates: Vec::new(),
        problem: Some(m.to_string()),
    };
    let Some(cp) = domain::normalize_postal_code(postal_code) else {
        return Ok(problem(
            String::new(),
            "Revisá el código postal: son 4 números, por ejemplo 1425.",
        ));
    };
    let Some((acc, settings)) = andreani_ready(pool, tenant).await? else {
        return Ok(problem(cp, "Esta tienda no envía con Andreani."));
    };
    let mut sorted: Vec<_> = lines
        .iter()
        .map(|(id, q)| (id.clone(), (*q).min(widgets::cart::MAX_QTY)))
        .collect();
    sorted.sort();
    let ids: Vec<uuid::Uuid> = sorted
        .iter()
        .filter_map(|(line, _)| uuid::Uuid::parse_str(domain::parse_line_id(line).0).ok())
        .collect();
    let products = db::products::by_ids(pool, tenant, &ids)
        .await
        .map_err(internal)?;
    let mut items = Vec::new();
    for (line, qty) in &sorted {
        let id = domain::parse_line_id(line).0;
        if let Some(p) = products
            .iter()
            .find(|p| p.id == id && p.visible && !p.example && (p.price_cents > 0 || p.free))
        {
            items.push(crate::andreani::Line {
                parcel: p.parcel.unwrap_or(settings.parcel),
                unit_cents: p.price_cents,
                qty: *qty,
            });
        }
    }
    if items.is_empty() {
        return Ok(problem(cp, "Tu carrito está vacío."));
    }
    // La clave incluye lo que cambia el precio del envío: productos (precio y
    // paquete), origen y servicios. Si el dueño cambia algo, se cotiza de nuevo.
    let key = format!(
        "{tenant}|{cp}|{:?}|{}|{:?}|{:?}",
        items
            .iter()
            .map(|l| (l.parcel, l.unit_cents, l.qty))
            .collect::<Vec<_>>(),
        settings.origin.postal_code,
        settings.services,
        acc.contracts
            .0
            .iter()
            .map(|c| c.service)
            .collect::<Vec<_>>(),
    );
    if let Some((at, q)) = quote_cache().lock().unwrap().get(&key) {
        if at.elapsed() < TTL {
            return Ok(q.clone());
        }
    }
    let available = domain::contract_services(&acc.contracts.0);
    let bigger = items.iter().any(|l| l.parcel.is_bigger());
    if bigger && !available.contains(&AndreaniService::Bigger) {
        return Ok(problem(
            cp,
            "Este pedido es muy grande para enviarlo con Andreani. Elegí otra forma de entrega.",
        ));
    }
    let origin = settings.origin.postal_code.clone();
    let rates =
        match crate::andreani::rates(pool, tenant, &acc.client_type, &origin, &cp, &items, bigger)
            .await
        {
            Ok(r) => r,
            Err(e) => {
                leptos::logging::warn!("Andreani: no se pudo cotizar a {cp}: {e}");
                // No se guarda: el próximo intento vuelve a preguntar.
                return Ok(problem(
                    cp,
                    "No pudimos calcular el envío con Andreani. Probá de nuevo en un momento.",
                ));
            }
        };
    let rates: Vec<_> = rates
        .into_iter()
        .filter(|r| {
            if bigger {
                r.service == AndreaniService::Bigger
            } else {
                settings.services.contains(&r.service)
            }
        })
        .collect();
    let q = AndreaniQuote {
        problem: rates
            .is_empty()
            .then(|| "Andreani no llega a ese código postal.".to_string()),
        postal_code: cp,
        rates,
    };
    let mut cache = quote_cache().lock().unwrap();
    cache.retain(|_, (at, _)| at.elapsed() < TTL);
    cache.insert(key, (std::time::Instant::now(), q.clone()));
    Ok(q)
}

#[cfg(feature = "ssr")]
pub(crate) const TOO_MANY_LOOKUPS: &str =
    "Recibimos muchas consultas seguidas desde tu conexión. Esperá unos minutos y probá de nuevo.";

/// Cotizar y buscar sucursales gastan el cupo de Andreani de la tienda: 40
/// consultas de cada una cada 10 minutos por conexión y tienda alcanzan de
/// sobra para comprar.
#[cfg(feature = "ssr")]
pub(crate) fn may_ask_andreani(what: &str, tenant: uuid::Uuid) -> bool {
    crate::limits::allow(
        &format!("{what}|{tenant}|{}", crate::limits::client_ip()),
        40,
        std::time::Duration::from_secs(10 * 60),
    )
}

/// El aviso cuando el código no existe.
#[cfg(feature = "ssr")]
pub(crate) const COUPON_NOT_FOUND: &str = "No encontramos ese cupón. Revisá que esté bien escrito.";

/// "Finalizar compra": ¿sirve este código? Devuelve el cupón (para mostrar el
/// descuento en el resumen) o por qué no sirve. La compra mínima se mira en
/// el navegador con el carrito, y otra vez al confirmar el pedido.
#[server]
pub async fn check_coupon(code: String) -> Result<domain::CouponCheck, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = crate::auth::current_tenant().await?;
    let problem = |m: &str| {
        Ok(domain::CouponCheck {
            offer: None,
            problem: m.to_string(),
        })
    };
    // Frena la adivinanza de códigos.
    if !crate::limits::allow(
        &format!("coupon|{}|{}", tenant.id, crate::limits::client_ip()),
        20,
        std::time::Duration::from_secs(10 * 60),
    ) {
        return problem("Probaste muchos códigos seguidos. Esperá unos minutos y probá de nuevo.");
    }
    let code = domain::normalize_coupon_code(&code);
    if code.is_empty() {
        return problem("Escribí el código del cupón.");
    }
    let pool = pool()?;
    let today = db::coupons::today(&pool).await.map_err(internal)?;
    match db::coupons::by_code(&pool, tenant.id, &code)
        .await
        .map_err(internal)?
    {
        None => problem(COUPON_NOT_FOUND),
        Some(c) => match c.status_problem(&today) {
            Some(m) => problem(&m),
            None => Ok(domain::CouponCheck {
                offer: Some(c.offer()),
                problem: String::new(),
            }),
        },
    }
}

/// "Finalizar compra": lo que cuesta el envío con Andreani a `postal_code`.
#[server(input = Json)]
pub async fn quote_shipping(
    postal_code: String,
    lines: Vec<(String, u32)>,
) -> Result<AndreaniQuote, ServerFnError> {
    let tenant = crate::auth::current_tenant().await?;
    if !may_ask_andreani("quote", tenant.id) {
        return Err(ServerFnError::new(TOO_MANY_LOOKUPS));
    }
    let lines: Vec<_> = lines.into_iter().take(domain::MAX_ORDER_LINES).collect();
    andreani_quote(&crate::server::pool()?, tenant.id, &postal_code, &lines).await
}

/// Sucursales cerca de un código postal, guardadas 15 minutos: el comprador
/// las ve al elegir y se vuelven a mirar al confirmar el pedido.
#[cfg(feature = "ssr")]
pub(crate) async fn andreani_branches(
    pool: &db::Pool,
    tenant: uuid::Uuid,
    cp: &str,
) -> Result<Vec<AndreaniBranch>, crate::andreani::Error> {
    type Cache = std::sync::Mutex<
        std::collections::HashMap<String, (std::time::Instant, Vec<AndreaniBranch>)>,
    >;
    static CACHE: std::sync::OnceLock<Cache> = std::sync::OnceLock::new();
    const TTL: std::time::Duration = std::time::Duration::from_secs(15 * 60);
    let cache = CACHE.get_or_init(Default::default);
    let key = format!("{tenant}|{cp}");
    if let Some((at, b)) = cache.lock().unwrap().get(&key) {
        if at.elapsed() < TTL {
            return Ok(b.clone());
        }
    }
    let b = crate::andreani::branches(pool, tenant, cp).await?;
    if !b.is_empty() {
        let mut c = cache.lock().unwrap();
        c.retain(|_, (at, _)| at.elapsed() < TTL);
        c.insert(key, (std::time::Instant::now(), b.clone()));
    }
    Ok(b)
}

/// "Finalizar compra": las sucursales de Andreani cerca de `postal_code`.
#[server]
pub async fn find_branches(postal_code: String) -> Result<Vec<AndreaniBranch>, ServerFnError> {
    let tenant = crate::auth::current_tenant().await?;
    let Some(cp) = domain::normalize_postal_code(&postal_code) else {
        return Ok(Vec::new());
    };
    if andreani_ready(&crate::server::pool()?, tenant.id)
        .await?
        .is_none()
    {
        return Ok(Vec::new());
    }
    if !may_ask_andreani("branches", tenant.id) {
        return Err(ServerFnError::new(TOO_MANY_LOOKUPS));
    }
    andreani_branches(&crate::server::pool()?, tenant.id, &cp)
        .await
        .map_err(|e| {
            leptos::logging::warn!("Andreani: sucursales de {cp}: {e}");
            ServerFnError::new(
                "No pudimos traer las sucursales de Andreani. Probá de nuevo en un momento.",
            )
        })
}

/// Las formas de pago que ofrece la tienda, en orden.
#[cfg(feature = "ssr")]
pub(crate) async fn methods(
    pool: &db::Pool,
    tenant: uuid::Uuid,
) -> Result<Vec<domain::PayMethod>, ServerFnError> {
    let options = db::orders::payment_options(pool, tenant)
        .await
        .map_err(crate::server::internal)?;
    Ok(domain::pay_methods(online(pool, tenant).await?, &options))
}

/// La tienda cobra con Mercado Pago (está configurado y la vinculó).
#[cfg(feature = "ssr")]
pub(crate) async fn online(pool: &db::Pool, tenant: uuid::Uuid) -> Result<bool, ServerFnError> {
    Ok(crate::mp::config().is_some()
        && db::mp::credentials(pool, tenant)
            .await
            .map_err(crate::server::internal)?
            .is_some())
}

/// Dirección de esta tienda, para volver de Mercado Pago.
#[cfg(feature = "ssr")]
pub(crate) fn store_base() -> String {
    format!(
        "{}://{}",
        crate::site::scheme(),
        crate::site::current_host()
    )
}

/// Guarda el pedido. Los precios salen de la base, no del navegador.
#[server(input = Json)]
pub async fn send_order(form: CheckoutForm) -> Result<PlaceOrder, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = crate::auth::current_tenant().await?;
    let pool = pool()?;
    let delivery = delivery_with_andreani(&pool, tenant.id).await?;
    let mut form = form;
    let errors = domain::tidy_checkout(&mut form, &delivery);
    if !errors.is_empty() {
        return Ok(PlaceOrder::Invalid { errors });
    }
    let open = db::get_published_page(&pool, tenant.id, "home")
        .await
        .map_err(internal)?
        .is_some_and(|p| p.published > 0)
        && !db::auth::store_paused(&pool, tenant.id)
            .await
            .map_err(internal)?;
    let offered = methods(&pool, tenant.id).await?;
    if !open || offered.is_empty() {
        return Ok(PlaceOrder::CartChanged {
            remove: Vec::new(),
            message: "Esta tienda todavía no está recibiendo compras.".into(),
        });
    }
    if !offered.contains(&form.pay) {
        return Ok(PlaceOrder::Invalid {
            errors: vec![FieldError {
                field: "pay".into(),
                message: "Elegí cómo querés pagar.".into(),
            }],
        });
    }
    // Frena los pedidos falsos en serie: los de transferencia guardan stock
    // y mandan emails. 5 cada 10 minutos por comprador (email) y tienda; por
    // conexión el tope es más alto, porque en el celular muchos comparten la
    // misma dirección de internet.
    let ip = crate::limits::client_ip();
    let who = form.email.trim().to_lowercase();
    let window = std::time::Duration::from_secs(10 * 60);
    if !crate::limits::allow(&format!("order|{}|{ip}", tenant.id), 20, window)
        || !crate::limits::allow(&format!("order-email|{}|{who}", tenant.id), 5, window)
    {
        return Ok(PlaceOrder::CartChanged {
            remove: Vec::new(),
            message: "Recibimos varios pedidos seguidos desde tu conexión. Esperá unos minutos y probá de nuevo.".into(),
        });
    }
    // Un pedido por transferencia o a coordinar manda la confirmación al
    // email que escribió el comprador, sin saber si es suyo: tope por
    // dirección y por tienda para que no sirva para molestar a terceros.
    if form.pay != domain::PayMethod::MercadoPago {
        let day = std::time::Duration::from_secs(24 * 60 * 60);
        let to = form.email.trim().to_lowercase();
        if !crate::limits::allow(&format!("order-mail|{to}"), 6, day) {
            return Ok(PlaceOrder::CartChanged {
                remove: Vec::new(),
                message: "Ya recibimos varios pedidos con ese email hoy. Si necesitás hacer otro, escribile a la tienda.".into(),
            });
        }
        if !crate::limits::allow(
            &format!("order-store|{}", tenant.id),
            120,
            std::time::Duration::from_secs(60 * 60),
        ) {
            return Ok(PlaceOrder::CartChanged {
                remove: Vec::new(),
                message: "La tienda está recibiendo muchos pedidos en este momento. Probá de nuevo en unos minutos.".into(),
            });
        }
    }
    let mut ids = Vec::new();
    for (line, _) in &form.lines {
        let (id, _, _) = domain::parse_line_id(line);
        match uuid::Uuid::parse_str(id) {
            Ok(id) => ids.push(id),
            Err(_) => {
                return Ok(domain::cart_changed(
                    "Un producto del carrito ya no está en la tienda.",
                ))
            }
        }
    }
    let products = db::products::by_ids(&pool, tenant.id, &ids)
        .await
        .map_err(internal)?;
    let items = match domain::items_from_cart(&form.lines, &products, widgets::cart::MAX_QTY) {
        Ok(items) => items,
        Err(problem) => return Ok(problem),
    };
    // Con Andreani: el envío se cobra con la cotización de recién (la misma
    // que vio el comprador) y la sucursal tiene que existir.
    let invalid = |field: &str, message: &str| {
        Ok(PlaceOrder::Invalid {
            errors: vec![FieldError {
                field: field.into(),
                message: message.into(),
            }],
        })
    };
    let items_total: i64 = items.iter().map(domain::OrderItem::total_cents).sum();
    if let Some(problem) =
        domain::min_order_problem(delivery.min_order_cents, items_total, format_price)
    {
        return Ok(problem);
    }
    let mut shipment = None;
    let mut shipping_cents = domain::shipping_for(form.delivery, &delivery, items_total);
    if let Some(svc) = form.delivery.andreani() {
        let q = andreani_quote(&pool, tenant.id, &form.postal_code, &form.lines).await?;
        let Some(cents) = q.cents(svc) else {
            return invalid(
                "delivery",
                q.problem
                    .as_deref()
                    .unwrap_or("Ese envío ya no está disponible. Elegí otra forma de entrega."),
            );
        };
        let mut s = domain::Shipment {
            service: svc,
            quote_cents: cents,
            dni: form.dni.clone(),
            branch_code: String::new(),
            branch_name: String::new(),
            branch_address: String::new(),
            state: domain::ShipmentState::Waiting,
            pedido_id: String::new(),
            tracking: String::new(),
            status: String::new(),
            error: String::new(),
        };
        if svc.needs_branch() {
            let branches = match andreani_branches(&pool, tenant.id, &q.postal_code).await {
                Ok(b) => b,
                Err(e) => {
                    leptos::logging::warn!("Andreani: sucursales al confirmar: {e}");
                    return invalid(
                        "branch",
                        "No pudimos confirmar la sucursal con Andreani. Probá de nuevo en un momento.",
                    );
                }
            };
            let Some(b) = branches.into_iter().find(|b| b.code == form.branch) else {
                return invalid("branch", "Elegí la sucursal donde lo retirás.");
            };
            s.branch_code = b.code;
            s.branch_name = b.name;
            s.branch_address = b.address;
        }
        shipping_cents = cents;
        shipment = Some(s);
    }
    // Sin nada para pagar no pasa por Mercado Pago (ver `domain::pay_for_total`).
    form.pay = domain::pay_for_total(form.pay, items_total, shipping_cents);
    let pay_online = form.pay == domain::PayMethod::MercadoPago;
    let subtotal: i64 = items.iter().map(domain::OrderItem::total_cents).sum();
    // El cupón que escribió el comprador: se revisa de nuevo acá, con los
    // precios de ahora.
    let mut coupon_used: Option<(String, i64)> = None;
    if !form.coupon.trim().is_empty() {
        let code = domain::normalize_coupon_code(&form.coupon);
        let today = db::coupons::today(&pool).await.map_err(internal)?;
        let found = db::coupons::by_code(&pool, tenant.id, &code)
            .await
            .map_err(internal)?;
        match found.as_ref().map(|c| c.problem(subtotal, &today)) {
            None => return invalid("coupon", COUPON_NOT_FOUND),
            Some(Some(problem)) => return invalid("coupon", &problem),
            Some(None) => {}
        }
        if let Some(c) = found {
            coupon_used = Some((c.code.clone(), c.offer().discount_cents(subtotal)));
        }
    }
    let after_coupon = subtotal - coupon_used.as_ref().map_or(0, |(_, c)| *c);
    // Con transferencia, el descuento que configuró la tienda en Cobros
    // (sobre lo que queda después del cupón).
    let discount_cents = if form.pay == domain::PayMethod::Transfer {
        let pct = db::orders::payment_options(&pool, tenant.id)
            .await
            .map_err(internal)?
            .offers(false)
            .transfer_discount;
        domain::transfer_discount_cents(after_coupon, pct)
    } else {
        0
    };
    let new = db::orders::NewOrder {
        status: if pay_online {
            domain::OrderStatus::PendingPayment
        } else {
            domain::OrderStatus::New
        },
        customer_name: &form.name,
        email: &form.email,
        phone: &form.phone,
        delivery: form.delivery,
        address: &form.address,
        postal_code: &form.postal_code,
        city: &form.city,
        notes: &form.notes,
        items: &items,
        shipping_cents,
        discount_cents,
        coupon: coupon_used.as_ref().map(|(c, n)| (c.as_str(), *n)),
        pay: form.pay,
        shipment: shipment.as_ref(),
    };
    let (id, number) = match db::orders::create(&pool, tenant.id, &new)
        .await
        .map_err(internal)?
    {
        db::orders::Created::Saved { id, number } => (id, number),
        db::orders::Created::CouponGone => {
            return invalid("coupon", "Este cupón ya no tiene usos disponibles.")
        }
        db::orders::Created::Short { name, left } => {
            return Ok(domain::short_stock(&items, &form.lines, &name, left))
        }
    };
    if !pay_online {
        // Transferencia o a coordinar: el pedido ya está, espera que el dueño
        // marque el pago. Con Mercado Pago se avisa cuando se aprueba.
        crate::email::order_emails(&pool, tenant.id, id, false).await;
    }
    if pay_online {
        let order = db::orders::get(&pool, tenant.id, id)
            .await
            .map_err(internal)?
            .ok_or_else(|| ServerFnError::new("No encontramos el pedido."))?;
        match crate::mp::create_preference(&pool, tenant.id, &tenant.name, &store_base(), &order)
            .await
        {
            Ok(url) => {
                return Ok(PlaceOrder::Pay {
                    id: id.to_string(),
                    url,
                })
            }
            // El intento ya está guardado: desde su página se puede reintentar.
            Err(e) => {
                leptos::logging::log!("Mercado Pago: no pudimos crear el pago del pedido {id}: {e}")
            }
        }
    }
    Ok(PlaceOrder::Placed {
        id: id.to_string(),
        number,
    })
}

/// Un pedido de esta tienda, para su página. El id largo hace de llave.
#[server]
pub async fn load_order(
    id: String,
    payment_id: Option<String>,
) -> Result<Option<OrderReceipt>, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = crate::auth::current_tenant().await?;
    let Ok(id) = uuid::Uuid::parse_str(&id) else {
        return Ok(None);
    };
    let pool = pool()?;
    // Volvió de Mercado Pago: se pregunta por el pago (no se cree lo que dice
    // la dirección). Así anda aunque Mercado Pago no pueda avisarnos.
    if let Some(p) = payment_id.filter(|p| !p.is_empty() && p != "null") {
        if let Err(e) = crate::mp::check_payment(&pool, tenant.id, &p).await {
            leptos::logging::log!("Mercado Pago: pago {p}: {e}");
        }
    }
    let Some(order) = db::orders::get(&pool, tenant.id, id)
        .await
        .map_err(internal)?
    else {
        return Ok(None);
    };
    let can_pay = order.status == domain::OrderStatus::PendingPayment
        && order.pay == domain::PayMethod::MercadoPago
        && online(&pool, tenant.id).await?;
    let transfer_info = if order.pay == domain::PayMethod::Transfer {
        db::orders::payment_options(&pool, tenant.id)
            .await
            .map_err(internal)?
            .transfer_text()
    } else {
        String::new()
    };
    Ok(Some(OrderReceipt {
        transfer_info,
        delivery: db::orders::delivery(&pool, tenant.id)
            .await
            .map_err(internal)?,
        store_name: tenant.name,
        order,
        can_pay,
    }))
}

/// "Pagar con Mercado Pago" desde la página del pedido: el mismo enlace de
/// antes, o uno nuevo si no había.
#[server]
pub async fn pay_order(id: String) -> Result<String, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = crate::auth::current_tenant().await?;
    let order_id =
        uuid::Uuid::parse_str(&id).map_err(|_| ServerFnError::new("No encontramos el pedido."))?;
    let pool = pool()?;
    if let Some(url) = db::mp::init_point(&pool, tenant.id, order_id)
        .await
        .map_err(internal)?
    {
        return Ok(url);
    }
    let order = db::orders::get(&pool, tenant.id, order_id)
        .await
        .map_err(internal)?
        .filter(|o| {
            o.status == domain::OrderStatus::PendingPayment
                && o.pay == domain::PayMethod::MercadoPago
        })
        .ok_or_else(|| ServerFnError::new("Este pedido ya no se puede pagar."))?;
    crate::mp::create_preference(&pool, tenant.id, &tenant.name, &store_base(), &order)
        .await
        .map_err(|e| {
            leptos::logging::log!("Mercado Pago: pedido {}: {e}", order.id);
            ServerFnError::new("No pudimos conectar con Mercado Pago. Probá de nuevo en un rato.")
        })
}
