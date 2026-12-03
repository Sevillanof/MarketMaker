//! CategoryPage: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

/// Las categorías de los productos, para que el comprador filtre las
/// cuadrículas de la misma página (los cinco bloques de categorías).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CategoryFilterProps {
    pub title: String,
    /// Texto de la opción que muestra todos los productos.
    pub all_label: String,
    /// Mostrar cuántos productos tiene cada categoría.
    #[serde(default)]
    pub show_counts: bool,
}

pub(super) const TAG_FILTER_FIELDS: &[Field] = &[
    field("title", "Título (opcional)", text(60)),
    adv("all_label", "Texto del botón de todos", text(20)),
    adv(
        "show_counts",
        "Mostrar cuántos productos hay",
        FieldKind::Bool,
    ),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(12, 48, 20, 96, 48, 36);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::CategoryPage(CategoryFilterProps {
        title: String::new(),
        all_label: s("Todas"),
        show_counts: false,
    })
}
