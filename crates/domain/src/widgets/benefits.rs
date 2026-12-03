//! Benefits: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BenefitItem {
    pub icon: String,
    pub title: String,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BenefitsProps {
    pub items: Vec<BenefitItem>,
    /// Mostrar el texto chico bajo cada título.
    #[serde(default = "yes")]
    pub show_text: bool,
    /// Color propio de los íconos; vacío, el del tema.
    #[serde(default)]
    pub icon_color: String,
    #[serde(default)]
    pub bg: String,
    #[serde(default)]
    pub ink: String,
}

impl Default for BenefitsProps {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            show_text: true,
            icon_color: String::new(),
            bg: String::new(),
            ink: String::new(),
        }
    }
}

pub const BENEFIT_ICON_OPTIONS: &[(&str, &str)] = &[
    ("truck", "Envío"),
    ("shield", "Seguridad"),
    ("refresh", "Devoluciones"),
    ("card", "Pagos"),
    ("chat", "Atención"),
    ("star", "Calidad"),
    ("gift", "Regalo"),
    ("clock", "Rapidez"),
];

const BENEFIT_ITEM: &[Field] = &[
    field(
        "icon",
        "Ícono",
        FieldKind::Select {
            options: BENEFIT_ICON_OPTIONS,
        },
    ),
    field("title", "Título", text(40)),
    field("text", "Texto", text(100)),
];

pub(super) const BENEFITS_FIELDS: &[Field] = &[field(
    "items",
    "Beneficios",
    FieldKind::List {
        item: BENEFIT_ITEM,
        min: 1,
        max: 6,
    },
)];

/// Los diseños que ofrece el widget: (número, nombre, descripción).
pub(super) const DESIGNS: &[(u8, &str, &str)] = &[
    (1, "En línea", "Beneficios en fila, separados por filetes"),
    (
        2,
        "Tarjetas suaves",
        "Cada beneficio en su tarjeta, con ícono redondo",
    ),
    (3, "Sellos", "Íconos arriba, en círculo, y texto centrado"),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(12, 48, 12, 48, 48, 14);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::Benefits(BenefitsProps {
        items: vec![
            BenefitItem {
                icon: s("truck"),
                title: s("Envíos"),
                text: s("Contá acá cómo y adónde enviás"),
            },
            BenefitItem {
                icon: s("card"),
                title: s("Medios de pago"),
                text: s("Contá acá cómo te pueden pagar"),
            },
            BenefitItem {
                icon: s("refresh"),
                title: s("Cambios"),
                text: s("Contá acá cómo son los cambios"),
            },
            BenefitItem {
                icon: s("shield"),
                title: s("Atención"),
                text: s("Contá acá cómo te pueden contactar"),
            },
        ],
        ..Default::default()
    })
}
