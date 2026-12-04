//! Testimonials: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Testimonial {
    /// Quién la dice.
    pub name: String,
    pub text: String,
    pub rating: i64,
    /// Aclaración chica junto al nombre («Opinión de ejemplo»).
    #[serde(default)]
    pub note: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TestimonialsProps {
    /// Título de los documentos viejos; el diseño nuevo no lo muestra.
    #[serde(default)]
    pub title: String,
    pub items: Vec<Testimonial>,
    #[serde(default = "yes")]
    pub show_stars: bool,
    /// Color propio de las estrellas; vacío, el del tema.
    #[serde(default)]
    pub star_color: String,
    #[serde(default)]
    pub bg: String,
    #[serde(default)]
    pub ink: String,
}

impl Default for TestimonialsProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            items: Vec::new(),
            show_stars: true,
            star_color: String::new(),
            bg: String::new(),
            ink: String::new(),
        }
    }
}

const TESTIMONIAL_ITEM: &[Field] = &[
    field("text", "Opinión", long(300)),
    field("name", "Autor", text(40)),
    field(
        "rating",
        "Estrellas de la opinión",
        FieldKind::Range {
            min: 1,
            max: 5,
            unit: "★",
        },
    ),
];

pub(super) const TESTIMONIALS_FIELDS: &[Field] = &[field(
    "items",
    "Opiniones",
    FieldKind::List {
        item: TESTIMONIAL_ITEM,
        min: 1,
        max: 3,
    },
)];

pub const VARIANT_PRODUCT_IMAGE: &[(&str, &str)] = &[
    ("a", "Clásico: foto y miniaturas abajo"),
    ("b", "Galería grande con flechas"),
    ("c", "Mosaico de fotos"),
    ("d", "Miniaturas al costado"),
    ("e", "Visor que se desliza"),
];

/// Los diseños que ofrece el widget: (número, nombre, descripción).
pub(super) const DESIGNS: &[(u8, &str, &str)] = &[
    (1, "Editorial", "Cita centrada, sin caja"),
    (
        2,
        "Enmarcada",
        "La cita dentro de una tarjeta sobre fondo suave",
    ),
    (
        3,
        "Cita lateral",
        "Comillas de color y la cita entre filetes",
    ),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(16, 48, 36, 120, 48, 56);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::Testimonials(TestimonialsProps {
        title: s("Lo que dicen nuestros clientes"),
        // Sin nombres inventados: se completan con opiniones reales.
        items: (1..=3)
            .map(|i| Testimonial {
                name: format!("Cliente {i}"),
                text: s("Copiá acá lo que te dijo un cliente real."),
                rating: 5,
                note: String::new(),
            })
            .collect(),
        ..Default::default()
    })
}
