//! Faq: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FaqItem {
    pub question: String,
    pub answer: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FaqProps {
    pub title: String,
    pub items: Vec<FaqItem>,
    #[serde(default)]
    pub kicker: String,
    /// La primera pregunta se ve abierta.
    #[serde(default = "yes")]
    pub open_first: bool,
    #[serde(default)]
    pub bg: String,
    #[serde(default)]
    pub ink: String,
}

impl Default for FaqProps {
    fn default() -> Self {
        Self {
            title: "Preguntas frecuentes".to_string(),
            items: Vec::new(),
            kicker: String::new(),
            open_first: true,
            bg: String::new(),
            ink: String::new(),
        }
    }
}

const FAQ_ITEM: &[Field] = &[
    field("question", "Pregunta", text(120)),
    field("answer", "Respuesta", long(600)),
];

pub(super) const FAQ_FIELDS: &[Field] = &[
    field("title", "Título", text(80)),
    field(
        "items",
        "Preguntas",
        FieldKind::List {
            item: FAQ_ITEM,
            min: 1,
            max: 12,
        },
    ),
];

/// Los diseños que ofrece el widget: (número, nombre, descripción).
pub(super) const DESIGNS: &[(u8, &str, &str)] = &[
    (1, "Líneas simples", "Preguntas separadas por filetes"),
    (2, "Acordeones enmarcados", "Cada pregunta en su recuadro"),
    (
        3,
        "Índice lateral",
        "Título a un lado y preguntas numeradas",
    ),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(12, 48, 24, 120, 48, 56);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::Faq(FaqProps {
        title: s("Preguntas frecuentes"),
        items: vec![
            FaqItem {
                question: s("¿Cuánto tarda el envío?"),
                answer: s("Escribí acá la respuesta."),
            },
            FaqItem {
                question: s("¿Cómo puedo pagar?"),
                answer: s("Escribí acá la respuesta."),
            },
            FaqItem {
                question: s("¿Cómo hago un cambio?"),
                answer: s("Escribí acá la respuesta."),
            },
        ],
        ..Default::default()
    })
}
