//! Lo que escribe el comprador y lo que se recuerda entre pasos.

use super::*;

/// Lo que se está escribiendo en el formulario.
#[derive(Clone, Copy)]
pub(crate) struct Fields {
    pub(crate) name: RwSignal<String>,
    pub(crate) email: RwSignal<String>,
    pub(crate) phone: RwSignal<String>,
    pub(crate) delivery: RwSignal<Delivery>,
    pub(crate) address: RwSignal<String>,
    pub(crate) city: RwSignal<String>,
    pub(crate) province: RwSignal<String>,
    pub(crate) notes: RwSignal<String>,
    pub(crate) pay: RwSignal<domain::PayMethod>,
    /// Con Andreani: código postal, sucursal y DNI.
    pub(crate) postal: RwSignal<String>,
    pub(crate) branch: RwSignal<String>,
    pub(crate) dni: RwSignal<String>,
    /// La última cotización de Andreani para `postal`.
    pub(crate) quote: RwSignal<Option<AndreaniQuote>>,
    /// Descuento por transferencia de la tienda, en por ciento.
    pub(crate) transfer_off: u8,
    /// Lo que escribió en «¿Tenés un cupón?».
    pub(crate) coupon_text: RwSignal<String>,
    /// El cupón ya aplicado (el servidor lo vuelve a revisar al confirmar).
    pub(crate) coupon: RwSignal<Option<domain::CouponOffer>>,
    /// Por qué no sirve el código que probó.
    pub(crate) coupon_msg: RwSignal<Option<String>>,
    /// Hasta qué paso llegó (1 datos, 2 entrega, 3 pago). El resumen suma el
    /// envío y el descuento recién cuando vio esos pasos: antes todavía no
    /// eligió y el total no tiene que cambiarle después.
    pub(crate) reached: RwSignal<u8>,
}

/// Lo que descuenta el cupón aplicado (0 si no hay o no llega al mínimo).
pub(crate) fn coupon_cents(f: Fields, subtotal: i64) -> i64 {
    f.coupon
        .with(|c| c.as_ref().map_or(0, |c| c.discount_cents(subtotal)))
}

/// El descuento que corresponde ahora (solo si eligió transferencia, ya en
/// el paso del pago).
pub(crate) fn discount_cents(f: Fields, subtotal: i64) -> i64 {
    if f.reached.get() >= 3 && f.pay.get() == domain::PayMethod::Transfer {
        domain::transfer_discount_cents(subtotal - coupon_cents(f, subtotal), f.transfer_off)
    } else {
        0
    }
}

/// Lo que cuesta el envío elegido (con Andreani, según la cotización). Antes
/// del paso de la entrega todavía no cuenta.
pub(crate) fn ship_cents(f: Fields, d: &DeliverySettings, subtotal: i64) -> i64 {
    if f.reached.get() < 2 {
        return 0;
    }
    match f.delivery.get() {
        Delivery::Andreani(s) => f
            .quote
            .with(|q| q.as_ref().and_then(|q| q.cents(s)))
            .unwrap_or(0),
        x => domain::shipping_for(x, d, subtotal),
    }
}

/// Cómo se muestra el costo del envío elegido.
pub(crate) fn ship_text(f: Fields, d: &DeliverySettings, subtotal: i64) -> String {
    if f.reached.get() < 2 {
        return "Se calcula al continuar".to_string();
    }
    match f.delivery.get() {
        Delivery::Pickup => "Gratis".to_string(),
        Delivery::Shipping => domain::shipping_label(d, subtotal, format_price),
        Delivery::Andreani(s) => f
            .quote
            .with(|q| q.as_ref().and_then(|q| q.cents(s)))
            .map(format_price)
            .unwrap_or_else(|| "A calcular".to_string()),
    }
}

/// En qué paso está cada campo: 1 tus datos, 2 entrega, 3 pago.
pub(crate) fn step_of(field: &str) -> u8 {
    match field {
        "name" | "email" | "phone" => 1,
        "delivery" | "address" | "postal_code" | "city" | "province" | "notes" | "dni"
        | "branch" => 2,
        _ => 3,
    }
}

pub(crate) const BUYER_KEY: &str = "mk-comprador";

pub(crate) fn buyer_storage() -> Option<leptos::web_sys::Storage> {
    window().local_storage().ok().flatten()
}

/// Guarda en este navegador los datos de contacto y de envío que escribe el
/// comprador, así no los vuelve a escribir si el pago falla o si vuelve a la
/// tienda. No guarda la forma de pago (la nota va en [`remember_progress`]).
pub(crate) fn remember_buyer(f: &Fields) {
    let (name, email, phone, address, city, postal, dni) =
        (f.name, f.email, f.phone, f.address, f.city, f.postal, f.dni);
    let province = f.province;
    // Después de hidratar: recupera lo guardado en los campos vacíos.
    Effect::new(move |_| {
        let Some(raw) = buyer_storage().and_then(|s| s.get_item(BUYER_KEY).ok().flatten()) else {
            return;
        };
        let Ok(v) = serde_json::from_str::<std::collections::HashMap<String, String>>(&raw) else {
            return;
        };
        for (sig, key) in [
            (name, "name"),
            (email, "email"),
            (phone, "phone"),
            (address, "address"),
            (city, "city"),
            (province, "province"),
            (postal, "postal"),
            (dni, "dni"),
        ] {
            if sig.get_untracked().is_empty() {
                if let Some(x) = v.get(key) {
                    sig.set(x.clone());
                }
            }
        }
    });
    Effect::new(move |prev: Option<()>| {
        let v = serde_json::json!({
            "name": name.get(), "email": email.get(), "phone": phone.get(),
            "address": address.get(), "city": city.get(), "province": province.get(),
            "postal": postal.get(), "dni": dni.get(),
        });
        // La primera vez corre antes de recuperar: no pisa lo guardado con vacío.
        if prev.is_some() {
            if let Some(s) = buyer_storage() {
                _ = s.set_item(BUYER_KEY, &v.to_string());
            }
        }
    });
}

pub(crate) fn forget_buyer() {
    if let Some(s) = buyer_storage() {
        _ = s.remove_item(BUYER_KEY);
    }
    forget_progress();
}

pub(crate) const PROGRESS_KEY: &str = "mk-compra";

pub(crate) fn progress_storage() -> Option<leptos::web_sys::Storage> {
    window().session_storage().ok().flatten()
}

/// Lo que se pierde fácil a mitad de una compra: el cupón aplicado, la nota
/// y en qué paso iba. Vale solo para esta pestaña y hasta terminar la compra.
#[derive(serde::Serialize, serde::Deserialize, Default)]
pub(crate) struct Progress {
    #[serde(default)]
    pub(crate) coupon: Option<domain::CouponOffer>,
    #[serde(default)]
    pub(crate) notes: String,
    #[serde(default)]
    pub(crate) step: u8,
    /// La entrega y la forma de pago elegidas: en el celular la página se
    /// recarga sola al volver de la app del banco o de WhatsApp.
    #[serde(default)]
    pub(crate) delivery: String,
    #[serde(default)]
    pub(crate) branch: String,
    #[serde(default)]
    pub(crate) pay: Option<domain::PayMethod>,
}

/// El paso que guarda la entrada actual del historial (ver [`remember_progress`]).
pub(crate) fn step_in_history() -> Option<u8> {
    let n = window().history().ok()?.state().ok()?.as_f64()?;
    (1.0..=3.0).contains(&n).then_some(n as u8)
}

/// Recuerda el cupón, la nota y el paso mientras dura la compra: al recargar,
/// o al ir a cambiar productos y volver, todo sigue como estaba. Además cada
/// paso suma una entrada al historial, así el botón Atrás vuelve al paso
/// anterior en lugar de salir de la compra.
pub(crate) fn remember_progress(f: &Fields, step: RwSignal<u8>) {
    let (coupon, coupon_text, notes) = (f.coupon, f.coupon_text, f.notes);
    let (delivery, branch, pay) = (f.delivery, f.branch, f.pay);
    // El paso cambió por Atrás o Adelante (o al recuperarlo): no suma entrada.
    let quiet = StoredValue::new(false);
    Effect::new(move |_| {
        let saved = progress_storage()
            .and_then(|s| s.get_item(PROGRESS_KEY).ok().flatten())
            .and_then(|raw| serde_json::from_str::<Progress>(&raw).ok());
        if let Some(p) = saved {
            if let Some(c) = p.coupon {
                coupon_text.set(c.code.clone());
                coupon.set(Some(c));
            }
            if notes.get_untracked().is_empty() {
                notes.set(p.notes);
            }
            if !p.delivery.is_empty() {
                delivery.set(Delivery::from_str(&p.delivery));
            }
            if !p.branch.is_empty() && branch.get_untracked().is_empty() {
                branch.set(p.branch);
            }
            if let Some(m) = p.pay {
                pay.set(m);
            }
            if (2..=3).contains(&p.step) {
                quiet.set_value(true);
                step.set(p.step);
            }
        }
        let handle = window_event_listener(leptos::ev::popstate, move |_| {
            let n = step_in_history().unwrap_or(1);
            if n != step.get_untracked() {
                quiet.set_value(true);
                step.set(n);
            }
        });
        on_cleanup(move || handle.remove());
    });
    Effect::new(move |prev: Option<u8>| {
        let now = step.get();
        let was_quiet = quiet.get_value();
        quiet.set_value(false);
        if let Some(prev) = prev {
            if now > prev && !was_quiet {
                if let Ok(h) = window().history() {
                    _ = h.push_state(&wasm_bindgen::JsValue::from_f64(f64::from(now)), "");
                }
            }
        }
        now
    });
    Effect::new(move |prev: Option<()>| {
        let p = Progress {
            coupon: coupon.get(),
            notes: notes.get(),
            step: step.get(),
            delivery: delivery.get().as_str().to_string(),
            branch: branch.get(),
            pay: Some(pay.get()),
        };
        // La primera vez corre antes de recuperar: no pisa lo guardado.
        if prev.is_some() {
            if let (Some(s), Ok(raw)) = (progress_storage(), serde_json::to_string(&p)) {
                _ = s.set_item(PROGRESS_KEY, &raw);
            }
        }
    });
}

pub(crate) fn forget_progress() {
    if let Some(s) = progress_storage() {
        _ = s.remove_item(PROGRESS_KEY);
    }
}
