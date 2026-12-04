//! ProductSheet: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

/// La ficha del producto (diseños: columnas clásicas, panel enmarcado,
/// centrada). Reúne la foto con miniaturas, el nombre, el precio, las
/// opciones, la compra y la descripción en un solo bloque.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ProductSheetProps {
    /// Cartel sobre la foto, por ejemplo «Más vendido». Vacío: no se muestra.
    pub badge: String,
    pub show_thumbs: bool,
    pub show_favorite: bool,
    pub show_category: bool,
    pub show_share: bool,
    pub show_installments: bool,
    pub show_transfer: bool,
    /// «Quedan N» cuando quedan pocas unidades.
    pub show_stock: bool,
    pub show_description: bool,
    pub desc_title: String,
    pub desc_open: bool,
    pub show_trust: bool,
    /// Un renglón por línea (envíos, cambios, etc.).
    pub trust: String,
    /// Texto del botón de compra.
    pub button_label: String,
    /// Color propio del botón (`#rrggbb`); vacío, el del tema.
    pub button_color: String,
    /// Proporción de la foto principal: `1`, `0.8`, `1.25` o `1.5`.
    pub ratio: String,
    /// Esquinas, en px.
    pub radius: i64,
    pub bg: String,
    pub ink: String,
}

pub const SHEET_RATIO_OPTIONS: &[(&str, &str)] = &[
    ("1", "Cuadrada"),
    ("0.8", "Vertical (4:5)"),
    ("1.25", "Apaisada (5:4)"),
    ("1.5", "Panorámica (3:2)"),
];

impl Default for ProductSheetProps {
    fn default() -> Self {
        Self {
            badge: String::new(),
            show_thumbs: true,
            show_favorite: true,
            show_category: true,
            show_share: true,
            show_installments: true,
            show_transfer: true,
            show_stock: true,
            show_description: true,
            desc_title: "Descripción".to_string(),
            desc_open: true,
            show_trust: true,
            trust: "Envíos a todo el país\nCambios dentro de los 30 días".to_string(),
            button_label: "Agregar al carrito".to_string(),
            button_color: String::new(),
            ratio: "1".to_string(),
            radius: 8,
            bg: String::new(),
            ink: String::new(),
        }
    }
}

pub(super) const PRODUCT_SHEET_FIELDS: &[Field] = &[
    field("badge", "Cartel sobre la foto", text(24)),
    field("show_thumbs", "Mostrar miniaturas", FieldKind::Bool),
    field("show_favorite", "Corazón de favoritos", FieldKind::Bool),
    field("show_category", "Mostrar la categoría", FieldKind::Bool),
    field("show_share", "Botón Compartir", FieldKind::Bool),
    field("show_transfer", "Precio con transferencia", FieldKind::Bool),
    field("show_installments", "Cuotas sin interés", FieldKind::Bool),
    field("show_stock", "Aviso «Quedan N»", FieldKind::Bool),
    field("button_label", "Texto del botón", text(30)),
    field("button_color", "Color del botón", FieldKind::Color),
    field(
        "show_description",
        "Mostrar la descripción",
        FieldKind::Bool,
    ),
    field("desc_title", "Título de la descripción", text(30)),
    field("desc_open", "Descripción abierta", FieldKind::Bool),
    field("show_trust", "Mostrar envíos y cambios", FieldKind::Bool),
    field("trust", "Texto de envíos y cambios", long(300)),
    field(
        "ratio",
        "Proporción de la foto",
        FieldKind::Select {
            options: SHEET_RATIO_OPTIONS,
        },
    ),
    field(
        "radius",
        "Esquinas",
        FieldKind::Range {
            min: 0,
            max: 24,
            unit: "px",
        },
    ),
    field("bg", "Color de fondo", FieldKind::Color),
    field("ink", "Color del texto", FieldKind::Color),
];

/// Los diseños que ofrece el widget: (número, nombre, descripción).
pub(super) const DESIGNS: &[(u8, &str, &str)] = &[
    (
        1,
        "Columnas clásicas",
        "Miniaturas al costado de la foto y el texto al lado",
    ),
    (
        2,
        "Panel enmarcado",
        "La información dentro de un panel con marco",
    ),
    (3, "Centrada", "Foto grande arriba y todo centrado debajo"),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(24, 48, 40, 160, 48, 90);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    // El código se elige de los cupones de la tienda (lo completa el editor).
    Widget::ProductSheet(ProductSheetProps::default())
}
