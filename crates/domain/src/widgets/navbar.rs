//! Navbar: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

/// Enlace con texto, usado en la navbar y el footer. En la navbar puede
/// tener `children`: las opciones de un desplegable.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct LinkItem {
    pub label: String,
    pub href: String,
    /// Opciones del desplegable (solo en el menú superior). Las páginas
    /// guardadas antes de los desplegables no lo traen.
    #[serde(default)]
    pub children: Vec<LinkItem>,
    /// Foto del panel ancho del desplegable (solo en el menú superior).
    #[serde(default)]
    pub image_url: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NavbarProps {
    /// Cómo se abre un enlace con opciones: `list` (lista) o `panel` (panel ancho).
    #[serde(default = "variant_list")]
    pub menu: String,
    pub brand: String,
    pub logo_url: String,
    pub links: Vec<LinkItem>,
    pub button_label: String,
    pub button_href: String,
    /// Enlaces en mayúsculas.
    #[serde(default)]
    pub upper: bool,
    /// Buscador de productos (filtra los productos de la página).
    #[serde(default)]
    pub search: bool,
    /// Tamaño del nombre de la tienda, en píxeles.
    #[serde(default = "brand_size")]
    pub size: i64,
    /// Fondo y texto propios (`#rrggbb`); vacío, los del tema.
    #[serde(default)]
    pub bg: String,
    #[serde(default)]
    pub ink: String,
}

fn brand_size() -> i64 {
    26
}

pub const NAV_MENU_OPTIONS: &[(&str, &str)] = &[
    ("list", "Lista"),
    ("panel", "Panel ancho con foto"),
    ("columns", "En columnas con título"),
];

pub const NAV_TONE_OPTIONS: &[(&str, &str)] = &[
    ("", "Claro"),
    ("glass", "Vidrio (se ve la foto a través)"),
    ("dark", "Oscuro"),
    ("color", "Color del bloque"),
    ("soft", "Color suave del bloque"),
];

pub(super) const SUBLINK_LEAF: &[Field] = &[
    field("label", "Texto", text(30)),
    field("href", "Enlace", FieldKind::Url),
];

const SUBLINK_ITEM: &[Field] = &[
    field("label", "Texto", text(30)),
    field("href", "Enlace", FieldKind::Url),
    adv(
        "children",
        "Enlaces de la columna (desplegable en columnas)",
        FieldKind::List {
            item: SUBLINK_LEAF,
            min: 0,
            max: 8,
        },
    ),
];

const NAV_LINK_ITEM: &[Field] = &[
    field("label", "Texto", text(30)),
    field("href", "Enlace", FieldKind::Url),
    adv(
        "children",
        "Opciones del desplegable",
        FieldKind::List {
            item: SUBLINK_ITEM,
            min: 0,
            max: 9,
        },
    ),
    adv("image_url", "Foto del panel ancho", FieldKind::Url),
];

pub(super) const NAVBAR_FIELDS: &[Field] = &[
    field("brand", "Nombre de la marca", text(40)),
    field(
        "logo_url",
        "Foto o logo de la tienda (opcional)",
        FieldKind::Url,
    ),
    field(
        "links",
        "Enlaces",
        FieldKind::List {
            item: NAV_LINK_ITEM,
            min: 0,
            max: 8,
        },
    ),
    field(
        "menu",
        "Presentación del desplegable",
        FieldKind::Select {
            options: NAV_MENU_OPTIONS,
        },
    ),
    field("search", "Mostrar búsqueda", FieldKind::Bool),
];

/// Los diseños que ofrece el widget: (número, nombre, descripción).
pub(super) const DESIGNS: &[(u8, &str, &str)] = &[
    (
        1,
        "Equilibrado",
        "Marca a un lado y navegación en una línea",
    ),
    (
        2,
        "Marca al centro",
        "Dos niveles: marca y accesos arriba, páginas abajo",
    ),
    (
        3,
        "Menú contenido",
        "Una barra que se separa suavemente del fondo",
    ),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(24, 48, 12, 24, 48, 12);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::Navbar(NavbarProps {
        menu: s("list"),
        // Vacío: muestra el nombre de Datos de la tienda.
        brand: String::new(),
        logo_url: s("/img/logo.svg"),
        links: vec![link("Inicio", "/")],
        button_label: String::new(),
        button_href: String::new(),
        upper: false,
        search: false,
        size: 26,
        bg: String::new(),
        ink: String::new(),
    })
}
