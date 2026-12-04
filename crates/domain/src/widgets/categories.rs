//! Categories: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CategoryItem {
    pub label: String,
    pub image_url: String,
    pub href: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CategoriesProps {
    pub title: String,
    pub items: Vec<CategoryItem>,
    #[serde(default)]
    pub kicker: String,
    #[serde(default)]
    pub show_all: bool,
    #[serde(default = "cats_all_label")]
    pub all_label: String,
    #[serde(default)]
    pub all_href: String,
    /// Proporción de las fotos: `1.25`, `1`, `0.8` o `1.78`. En «Círculos» son cuadradas.
    #[serde(default = "cats_ratio")]
    pub ratio: String,
    /// Esquinas de las fotos, en px.
    #[serde(default = "cats_radius")]
    pub radius: i64,
    /// La flecha ↗ junto al nombre.
    #[serde(default = "yes")]
    pub arrow: bool,
    #[serde(default)]
    pub bg: String,
    #[serde(default)]
    pub ink: String,
}

fn cats_all_label() -> String {
    "Ver todo".to_string()
}

fn cats_ratio() -> String {
    "1.25".to_string()
}

fn cats_radius() -> i64 {
    2
}

impl Default for CategoriesProps {
    fn default() -> Self {
        Self {
            title: "Explorá por categoría".to_string(),
            items: Vec::new(),
            kicker: String::new(),
            show_all: false,
            all_label: cats_all_label(),
            all_href: String::new(),
            ratio: cats_ratio(),
            radius: cats_radius(),
            arrow: true,
            bg: String::new(),
            ink: String::new(),
        }
    }
}

const CATEGORY_ITEM: &[Field] = &[
    field("label", "Nombre", text(40)),
    field("image_url", "Imagen", FieldKind::Url),
    field("href", "Enlace", FieldKind::Url),
];

const CATEGORY_RATIO_OPTIONS: &[(&str, &str)] = &[
    ("1.25", "Apaisada (5:4)"),
    ("1", "Cuadrada"),
    ("0.8", "Vertical (4:5)"),
    ("1.78", "Panorámica (16:9)"),
];

pub(super) const CATEGORIES_FIELDS: &[Field] = &[
    field("title", "Título", text(80)),
    field(
        "items",
        "Categorías",
        FieldKind::List {
            item: CATEGORY_ITEM,
            min: 1,
            max: 12,
        },
    ),
];

/// Los diseños que ofrece el widget: (número, nombre, descripción).
pub(super) const DESIGNS: &[(u8, &str, &str)] = &[
    (1, "Sobre la imagen", "El nombre sobre la foto, con degradé"),
    (2, "Pie editorial", "Foto con el nombre debajo y una línea"),
    (3, "Círculos", "Fotos redondas con el nombre centrado"),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(12, 48, 24, 96, 48, 64);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::Categories(CategoriesProps {
        title: s("Categorías"),
        items: [
            ("Tecnología", "tecnologia", "tecnología"),
            ("Hogar", "hogar", "hogar"),
            ("Moda", "moda", "accesorios"),
            ("Deportes", "deportes", "deporte"),
        ]
        .iter()
        // Cada cuadro muestra los productos de ejemplo con esa etiqueta.
        .map(|(label, slug, tag)| CategoryItem {
            label: s(label),
            image_url: format!("/img/category-{slug}.webp"),
            href: crate::tag_href(tag),
        })
        .collect(),
        ..Default::default()
    })
}
