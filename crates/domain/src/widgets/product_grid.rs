//! ProductGrid: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ProductGridProps {
    pub title: String,
    pub limit: i64,
    #[serde(flatten)]
    pub cards: CardOptions,
    /// Antetítulo chico sobre el título (diseños nuevos).
    #[serde(default)]
    pub kicker: String,
    /// Enlace de la derecha del encabezado («Ver productos»).
    #[serde(default = "yes")]
    pub show_all: bool,
    #[serde(default = "grid_all_label")]
    pub all_label: String,
    #[serde(default)]
    pub all_href: String,
    /// Columnas en escritorio (2 a 6). El diseño «Lateral» usa siempre 2.
    #[serde(default = "grid_cols")]
    pub cols: i64,
    /// Mostrar la categoría del producto bajo el nombre.
    #[serde(default = "yes")]
    pub show_category: bool,
    /// Mostrar las cuotas bajo el precio.
    #[serde(default = "yes")]
    pub show_installments: bool,
    /// Esquinas de las fotos y tarjetas, en px.
    #[serde(default = "grid_radius")]
    pub radius: i64,
    /// Opacidad del panel del diseño «Flotante translúcida» (75 a 100 %).
    #[serde(default = "grid_panel_opacity")]
    pub panel_opacity: i64,
    /// Cómo se agrega al carrito desde la tarjeta: `text` («Agregar al
    /// carrito») o `plus` (un botón «+»).
    #[serde(default = "grid_cart_action")]
    pub cart_action: String,
    /// Fondo y texto propios (`#rrggbb`); vacío, los del tema.
    #[serde(default)]
    pub bg: String,
    #[serde(default)]
    pub ink: String,
}

fn grid_cart_action() -> String {
    "text".to_string()
}

fn grid_panel_opacity() -> i64 {
    75
}

fn grid_all_label() -> String {
    "Ver productos".to_string()
}

fn grid_cols() -> i64 {
    4
}

fn grid_radius() -> i64 {
    2
}

impl Default for ProductGridProps {
    fn default() -> Self {
        Self {
            title: "Hechos para acompañarte".to_string(),
            limit: 8,
            cards: CardOptions::default(),
            kicker: String::new(),
            show_all: true,
            all_label: grid_all_label(),
            all_href: String::new(),
            cols: grid_cols(),
            show_category: true,
            show_installments: true,
            radius: grid_radius(),
            panel_opacity: grid_panel_opacity(),
            cart_action: grid_cart_action(),
            bg: String::new(),
            ink: String::new(),
        }
    }
}

const CART_ACTION_OPTIONS: &[(&str, &str)] = &[("text", "Agregar al carrito"), ("plus", "Botón +")];

pub(super) const PRODUCT_GRID_FIELDS: &[Field] = &[
    field("title", "Título", text(80)),
    field(
        "limit",
        "Productos por página",
        FieldKind::Range {
            min: 1,
            max: 24,
            unit: "",
        },
    ),
    field(
        "cart_action",
        "Acción para agregar al carrito",
        FieldKind::Select {
            options: CART_ACTION_OPTIONS,
        },
    ),
    field("show_category", "Mostrar categoría", FieldKind::Bool),
    field(
        "show_installments",
        "Mostrar cuotas de ejemplo",
        FieldKind::Bool,
    ),
    field("card_favorite", "Mostrar favorito", FieldKind::Bool),
    field(
        "panel_opacity",
        "Opacidad del panel",
        FieldKind::Range {
            min: 75,
            max: 100,
            unit: "%",
        },
    ),
];

/// Alto (en filas de la grilla) para que una cuadrícula de `per_page`
/// productos, `w` columnas de ancho y con `total` productos en la tienda
/// muestre las fotos en proporción 4:3, con lugar para el título y los
/// números de página si hacen falta. Es una cuenta aproximada para el ancho
/// por defecto de la tienda; el dueño lo puede ajustar a mano después.
pub fn product_grid_rows(per_page: usize, w: u8, total: usize, has_title: bool) -> u8 {
    let width =
        f64::from(crate::layout::DEFAULT_WIDTH) * f64::from(w) / f64::from(crate::GRID_COLS);
    let n = per_page.min(total.max(1)).max(1);
    // Igual que `widgets::fill_cols`: 4 desde 768 px, 3 desde 512 px.
    let cols = if width >= 768.0 {
        4
    } else if width >= 512.0 && n != 8 && n != 16 {
        3
    } else {
        2
    }
    .min(n) as f64;
    let (pad, gap, body) = (32.0, 12.0, 96.0);
    let card_w = (width - pad - (cols - 1.0) * gap) / cols;
    let rows = (n as f64 / cols).ceil();
    let mut h = pad + rows * (card_w * 0.75 + body) + (rows - 1.0) * gap;
    if has_title {
        h += 40.0;
    }
    if total > per_page {
        h += 52.0;
    }
    (h / f64::from(crate::ROW_PX)).ceil().clamp(1.0, 255.0) as u8
}

/// Los diseños que ofrece el widget: (número, nombre, descripción).
pub(super) const DESIGNS: &[(u8, &str, &str)] = &[
    (1, "Lateral", "Foto a un lado y el texto al otro, de a dos"),
    (2, "Enmarcada", "Cada producto en una tarjeta con marco"),
    (
        3,
        "Flotante translúcida",
        "El texto flota sobre la foto con un velo",
    ),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(12, 48, 36, 255, 48, 70);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::ProductGrid(ProductGridProps {
        cards: CardOptions::default(),
        title: s("Productos"),
        limit: 8,
        ..Default::default()
    })
}
