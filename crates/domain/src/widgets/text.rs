//! Text: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TextProps {
    pub heading: String,
    pub body: String,
    /// Alineación de los documentos anteriores a [`crate::TextStyle`]; la del
    /// estilo del bloque, si hay, tiene prioridad.
    #[serde(default)]
    pub align: String,
}

// La alineación del texto se elige en "Letras de este bloque" (`Node::style`);
// `TextProps::align` queda como valor de partida de los documentos viejos.
pub(super) const TEXT_FIELDS: &[Field] = &[
    field("heading", "Título", text(80)),
    field("body", "Texto", long(1000)),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = SizeLimits {
    saved_min_w: 8,
    ..limits(12, 48, 12, 96, 24, 24)
};

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::Text(TextProps {
        heading: s("Quiénes somos"),
        body: s("Contá acá quiénes son, qué venden y cómo trabajan."),
        align: s("left"),
    })
}
