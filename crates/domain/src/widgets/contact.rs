//! Contact: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

/// Página de contacto: un lado con el título, el texto, el horario y la
/// dirección; el otro con los medios de contacto de "Datos de la tienda".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ContactProps {
    pub title: String,
    pub text: String,
    /// Días y horarios, uno por línea. Vacío: no se muestra.
    pub hours: String,
    /// Dónde retirar o visitar la tienda. Vacío: no se muestra.
    pub address: String,
}

pub(super) const CONTACT_FIELDS: &[Field] = &[
    field("title", "Título", text(60)),
    field("text", "Texto", long(300)),
    field("hours", "Horario de atención", long(200)),
    field("address", "Dirección (opcional)", text(120)),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(24, 48, 36, 72, 48, 52);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    // Otra foto que la de la Tarjeta: agregadas juntas no se repiten.
    Widget::Contact(ContactProps {
                    title: s("Hablemos"),
                    text: s("¿Tenés dudas sobre un producto, un envío o tu pedido? Escribinos y te respondemos a la brevedad."),
                    hours: s("Contá acá tus días y horarios de atención."),
                    address: String::new(),
                })
}
