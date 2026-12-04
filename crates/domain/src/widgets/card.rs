//! Card: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CardProps {
    /// Antetítulo chico sobre el título (opcional; los documentos anteriores no lo traen).
    #[serde(default)]
    pub kicker: String,
    pub image_url: String,
    /// Descripción de la foto para quien no la ve.
    #[serde(default)]
    pub image_alt: String,
    pub title: String,
    pub body: String,
    pub button_label: String,
    pub button_href: String,
    /// Diseño de los documentos viejos (`side`, `overlay`, `vertical`); el de
    /// ahora se elige en «Estilo y color» del bloque.
    #[serde(default)]
    pub layout: String,
    /// Mostrar el botón.
    #[serde(default = "yes")]
    pub show_button: bool,
    /// Color propio del botón (`#rrggbb`); vacío, el del tema.
    #[serde(default)]
    pub button_color: String,
    /// De qué lado va la foto en «Lado a lado» y «Retrato»: `left` o `right`.
    #[serde(default = "card_side")]
    pub side: String,
    /// Fondo y texto propios (`#rrggbb`); vacío, los del tema.
    #[serde(default)]
    pub bg: String,
    #[serde(default)]
    pub ink: String,
}

fn card_side() -> String {
    "left".to_string()
}

impl Default for CardProps {
    fn default() -> Self {
        Self {
            kicker: String::new(),
            image_url: String::new(),
            image_alt: String::new(),
            title: "Contá tu historia".to_string(),
            body: String::new(),
            button_label: String::new(),
            button_href: String::new(),
            layout: String::new(),
            show_button: true,
            button_color: String::new(),
            side: card_side(),
            bg: String::new(),
            ink: String::new(),
        }
    }
}

pub(super) const CARD_FIELDS: &[Field] = &[
    field("title", "Título", text(80)),
    field("body", "Descripción", long(300)),
    field("button_label", "Texto del botón", text(30)),
    field("button_href", "Destino del botón", FieldKind::Url),
    field("image_url", "Foto de la historia", FieldKind::Url),
    field("image_alt", "Descripción de la fotografía", text(120)),
];

/// Los diseños que ofrece el widget: (número, nombre, descripción).
pub(super) const DESIGNS: &[(u8, &str, &str)] = &[
    (1, "Lado a lado", "Foto y texto en dos mitades"),
    (2, "Panorámica", "Foto ancha arriba y el texto debajo"),
    (
        3,
        "Retrato",
        "Foto circular y texto con una línea de acento",
    ),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = SizeLimits {
    saved_min_w: 8,
    ..limits(12, 48, 36, 96, 48, 56)
};

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::Card(CardProps {
        kicker: String::new(),
        image_url: s("/img/card.webp"),
        title: s("Novedades de la semana"),
        body: s("Contá acá qué hay de nuevo."),
        button_label: s("Ver más"),
        button_href: s("/"),
        layout: s("vertical"),
        ..Default::default()
    })
}
