//! Banner: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

/// Portada (diseños: marco editorial, fotografía inmersiva, arco).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct BannerProps {
    /// Antetítulo chico sobre el título.
    pub kicker: String,
    pub show_kicker: bool,
    pub title: String,
    pub subtitle: String,
    pub image_url: String,
    /// Descripción de la foto para quien no la ve.
    pub image_alt: String,
    pub show_button: bool,
    pub button_label: String,
    pub button_href: String,
    /// Color propio del botón (`#rrggbb`); vacío, el del tema.
    pub button_color: String,
    /// Oscuridad del velo sobre la foto en «Fotografía inmersiva» (60 a 85).
    pub veil: i64,
    /// Alineación del texto: `start` o `center`.
    pub align: String,
    /// Fondo y texto propios (`#rrggbb`); vacío, los del tema.
    pub bg: String,
    pub ink: String,
}

impl Default for BannerProps {
    fn default() -> Self {
        Self {
            kicker: String::new(),
            show_kicker: true,
            title: "Bienvenidos a nuestra tienda".to_string(),
            subtitle: "Escribí acá una frase sobre tu tienda".to_string(),
            image_url: "/img/banner.webp".to_string(),
            image_alt: String::new(),
            show_button: true,
            button_label: String::new(),
            button_href: String::new(),
            button_color: String::new(),
            veil: 68,
            align: "start".to_string(),
            bg: String::new(),
            ink: String::new(),
        }
    }
}

pub(super) const BANNER_FIELDS: &[Field] = &[
    field("kicker", "Antetítulo", text(40)),
    field("title", "Título", text(80)),
    field("subtitle", "Descripción", long(160)),
    field("image_url", "Foto de la portada", FieldKind::Url),
    field("image_alt", "Descripción de la fotografía", text(120)),
    field("button_label", "Texto del botón", text(30)),
    field("button_href", "Destino del botón", FieldKind::Url),
    field(
        "veil",
        "Oscurecer la fotografía",
        FieldKind::Range {
            min: 60,
            max: 85,
            unit: "%",
        },
    ),
];

/// Los diseños que ofrece el widget: (número, nombre, descripción).
pub(super) const DESIGNS: &[(u8, &str, &str)] = &[
    (
        1,
        "Marco editorial",
        "Texto y fotografía contenidos, con aire interior",
    ),
    (
        2,
        "Fotografía inmersiva",
        "La imagen ocupa el fondo y el texto queda en primer plano",
    ),
    (
        3,
        "Arco",
        "Un recorte curvo acompaña el texto sobre fondo abierto",
    ),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(16, 48, 24, 120, 48, 68);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::Banner(BannerProps {
        kicker: String::new(),
        title: s("Bienvenidos a nuestra tienda"),
        subtitle: s("Escribí acá una frase sobre tu tienda"),
        image_url: s("/img/banner.webp"),
        button_label: String::new(),
        button_href: String::new(),
        ..Default::default()
    })
}
