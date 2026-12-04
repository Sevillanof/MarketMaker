//! Footer: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FooterProps {
    pub brand: String,
    pub description: String,
    /// Las columnas: cada enlace con `children` es una columna (su texto es
    /// el título). Los enlaces sueltos de los documentos viejos van juntos.
    pub links: Vec<LinkItem>,
    pub legal: String,
    /// El punto de acento después del nombre.
    #[serde(default = "yes")]
    pub show_dot: bool,
    /// Mostrar la descripción bajo el nombre.
    #[serde(default = "yes")]
    pub show_description: bool,
    #[serde(default)]
    pub bg: String,
    #[serde(default)]
    pub ink: String,
}

impl Default for FooterProps {
    fn default() -> Self {
        Self {
            brand: String::new(),
            description: String::new(),
            links: Vec::new(),
            legal: String::new(),
            show_dot: true,
            show_description: true,
            bg: String::new(),
            ink: String::new(),
        }
    }
}

/// Enlace del pie: con "enlaces del grupo" la lista se arma en columnas con título.
const FOOTER_LINK_ITEM: &[Field] = &[
    field("label", "Título de la columna", text(30)),
    field(
        "children",
        "Enlaces",
        FieldKind::List {
            item: SUBLINK_LEAF,
            min: 0,
            max: 8,
        },
    ),
    adv("href", "Enlace del título (opcional)", FieldKind::Url),
];

pub(super) const FOOTER_FIELDS: &[Field] = &[
    field("brand", "Nombre de la tienda", text(40)),
    field("description", "Descripción", text(200)),
    field(
        "links",
        "Columnas de enlaces",
        FieldKind::List {
            item: FOOTER_LINK_ITEM,
            min: 0,
            max: 3,
        },
    ),
    field("legal", "Texto legal", text(120)),
];

/// Los diseños que ofrece el widget: (número, nombre, descripción).
pub(super) const DESIGNS: &[(u8, &str, &str)] = &[
    (1, "Columnas", "Marca y columnas de enlaces en una fila"),
    (
        2,
        "Marca protagonista",
        "La marca centrada arriba y los enlaces abajo",
    ),
    (
        3,
        "Bloque contenido",
        "Todo dentro de un recuadro sobre el fondo",
    ),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(24, 48, 14, 60, 48, 32);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::Footer(FooterProps {
        // Vacíos: muestran el nombre de Datos de la tienda.
        brand: String::new(),
        description: s("Una frase corta sobre tu tienda."),
        links: vec![link("Inicio", "/")],
        legal: String::new(),
        ..Default::default()
    })
}
