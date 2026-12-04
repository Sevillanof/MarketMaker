//! Catálogo de widgets: props de cada tipo, campos del inspector, límites de
//! tamaño y contenido de ejemplo.

use serde::{Deserialize, Serialize};

use crate::{Field, FieldKind, Layer, Size, SizeLimits};

mod banner;
pub use banner::*;
mod text;
pub use text::*;
mod product_grid;
pub use product_grid::*;
mod category_page;
pub use category_page::*;
mod navbar;
pub use navbar::*;
mod categories;
pub use categories::*;
mod benefits;
pub use benefits::*;
mod card;
pub use card::*;
mod faq;
pub use faq::*;
mod testimonials;
pub use testimonials::*;
mod contact;
pub use contact::*;
mod footer;
pub use footer::*;
mod announcement;
pub use announcement::*;
mod product_sheet;
pub use product_sheet::*;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", content = "props")]
pub enum Widget {
    Banner(BannerProps),
    Text(TextProps),
    ProductGrid(ProductGridProps),
    CategoryPage(CategoryFilterProps),
    Navbar(NavbarProps),
    Categories(CategoriesProps),
    Benefits(BenefitsProps),
    Card(CardProps),
    Faq(FaqProps),
    Testimonials(TestimonialsProps),
    Contact(ContactProps),
    Footer(FooterProps),
    Announcement(AnnouncementProps),
    /// La ficha completa en un solo bloque (foto, datos, compra y descripción).
    ProductSheet(ProductSheetProps),
}

/// Cómo se ven las tarjetas de producto de un bloque (cuadrícula, pestañas,
/// carrusel o producto destacado). Van "planas" en las props, así el
/// inspector las edita como cualquier otro campo.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CardOptions {
    /// El corazón para guardar el producto en favoritos (en las tarjetas y la ficha).
    #[serde(default = "yes")]
    pub card_favorite: bool,
    /// Los puntos de color (o los talles) de los productos con variantes.
    #[serde(default = "yes")]
    pub card_colors: bool,
}

impl Default for CardOptions {
    fn default() -> Self {
        Self {
            card_favorite: true,
            card_colors: true,
        }
    }
}

fn yes() -> bool {
    true
}

fn variant_list() -> String {
    "list".to_string()
}

/// Tipos de widget disponibles, con su nombre para mostrar, en el orden de la paleta.
pub const WIDGET_TYPES: &[(&str, &str)] = &[
    ("Navbar", "Menú superior"),
    ("Banner", "Banner"),
    ("Categories", "Accesos con foto"),
    ("ProductGrid", "Cuadrícula de productos"),
    ("CategoryPage", "Categoría con subcategorías"),
    ("Benefits", "Beneficios"),
    ("Card", "Tarjeta"),
    ("Text", "Texto"),
    ("Faq", "Preguntas frecuentes"),
    ("Testimonials", "Testimonios"),
    ("Contact", "Contacto"),
    ("Footer", "Pie de página"),
    ("Announcement", "Barra de anuncio"),
    ("ProductSheet", "Ficha del producto"),
];

/// Bloques que solo tienen sentido dentro de la ficha de un producto.
pub const PRODUCT_MODAL_ONLY: &[&str] = &["ProductSheet"];

/// Bloques de la página que también se pueden poner en la ficha.
pub const PRODUCT_MODAL_SHARED: &[&str] = &["Text", "Benefits", "Faq", "Testimonials"];

/// ¿Se puede poner un bloque de este tipo en `layer`?
pub fn allowed_in(type_name: &str, layer: Layer) -> bool {
    let only_modal = PRODUCT_MODAL_ONLY.contains(&type_name);
    match layer {
        Layer::Page(_) => !only_modal,
        Layer::ProductModal => only_modal || PRODUCT_MODAL_SHARED.contains(&type_name),
    }
}

// ---------------------------------------------------------------------------
// Campos del inspector

const fn field(key: &'static str, label: &'static str, kind: FieldKind) -> Field {
    Field {
        key,
        label,
        kind,
        advanced: false,
    }
}

const fn adv(key: &'static str, label: &'static str, kind: FieldKind) -> Field {
    Field {
        key,
        label,
        kind,
        advanced: true,
    }
}

const fn text(max: usize) -> FieldKind {
    FieldKind::Text { max }
}

const fn long(max: usize) -> FieldKind {
    FieldKind::LongText { max }
}

// ---------------------------------------------------------------------------
// Límites de tamaño

const fn limits(min_w: u8, max_w: u8, min_h: u8, max_h: u8, w: u8, h: u8) -> SizeLimits {
    SizeLimits {
        min_w,
        max_w,
        min_h,
        max_h,
        default: Size { w, h },
        saved_min_w: min_w,
    }
}

/// Texto suelto de los widgets de ejemplo.
fn s(v: &str) -> String {
    v.to_string()
}

/// Un vínculo de menú con su texto y destino.
fn link(label: &str, href: &str) -> LinkItem {
    LinkItem {
        label: s(label),
        href: s(href),
        ..LinkItem::default()
    }
}

impl Widget {
    /// Nombre del tipo tal como se guarda en `type`.
    pub fn type_name(&self) -> &'static str {
        match self {
            Widget::Banner(_) => "Banner",
            Widget::Text(_) => "Text",
            Widget::ProductGrid(_) => "ProductGrid",
            Widget::CategoryPage(_) => "CategoryPage",
            Widget::Navbar(_) => "Navbar",
            Widget::Categories(_) => "Categories",
            Widget::Benefits(_) => "Benefits",
            Widget::Card(_) => "Card",
            Widget::Faq(_) => "Faq",
            Widget::Testimonials(_) => "Testimonials",
            Widget::Contact(_) => "Contact",
            Widget::Footer(_) => "Footer",
            Widget::Announcement(_) => "Announcement",
            Widget::ProductSheet(_) => "ProductSheet",
        }
    }

    /// Los widgets nuevos (de la maqueta de 30 diseños): su CSS está en
    /// `style/widgets-new.css` y no usan los cinco estilos de siempre.
    pub fn is_new_design(&self) -> bool {
        matches!(
            self,
            Widget::Announcement(_)
                | Widget::Navbar(_)
                | Widget::Banner(_)
                | Widget::Benefits(_)
                | Widget::Categories(_)
                | Widget::ProductGrid(_)
                | Widget::Card(_)
                | Widget::Testimonials(_)
                | Widget::Faq(_)
                | Widget::Footer(_)
                | Widget::ProductSheet(_)
        )
    }

    /// Los diseños que ofrece el widget: (número, nombre, descripción).
    pub fn designs(&self) -> &'static [(u8, &'static str, &'static str)] {
        match self {
            Widget::Banner(_) => banner::DESIGNS,
            Widget::ProductGrid(_) => product_grid::DESIGNS,
            Widget::Navbar(_) => navbar::DESIGNS,
            Widget::Categories(_) => categories::DESIGNS,
            Widget::Benefits(_) => benefits::DESIGNS,
            Widget::Card(_) => card::DESIGNS,
            Widget::Faq(_) => faq::DESIGNS,
            Widget::Testimonials(_) => testimonials::DESIGNS,
            Widget::Footer(_) => footer::DESIGNS,
            Widget::Announcement(_) => announcement::DESIGNS,
            Widget::ProductSheet(_) => product_sheet::DESIGNS,
            _ => crate::DESIGNS,
        }
    }

    /// Nombre para mostrar del tipo.
    pub fn label(&self) -> &'static str {
        let t = self.type_name();
        WIDGET_TYPES
            .iter()
            .find(|(k, _)| *k == t)
            .map(|(_, l)| *l)
            .unwrap_or("Widget")
    }

    /// Ancho (columnas de 48) y alto (filas de 8 px) mínimos, máximos y por
    /// defecto.
    pub fn limits(&self) -> SizeLimits {
        match self {
            Widget::Banner(_) => banner::LIMITS,
            Widget::Text(_) => text::LIMITS,
            Widget::ProductGrid(_) => product_grid::LIMITS,
            Widget::CategoryPage(_) => category_page::LIMITS,
            Widget::Navbar(_) => navbar::LIMITS,
            Widget::Categories(_) => categories::LIMITS,
            Widget::Benefits(_) => benefits::LIMITS,
            Widget::Card(_) => card::LIMITS,
            Widget::Faq(_) => faq::LIMITS,
            Widget::Testimonials(_) => testimonials::LIMITS,
            Widget::Contact(_) => contact::LIMITS,
            Widget::Footer(_) => footer::LIMITS,
            Widget::Announcement(_) => announcement::LIMITS,
            Widget::ProductSheet(_) => product_sheet::LIMITS,
        }
    }

    pub fn fields(&self) -> &'static [Field] {
        match self {
            Widget::Banner(_) => banner::BANNER_FIELDS,
            Widget::Text(_) => text::TEXT_FIELDS,
            Widget::ProductGrid(_) => product_grid::PRODUCT_GRID_FIELDS,
            Widget::Navbar(_) => navbar::NAVBAR_FIELDS,
            Widget::Categories(_) => categories::CATEGORIES_FIELDS,
            Widget::Benefits(_) => benefits::BENEFITS_FIELDS,
            Widget::Card(_) => card::CARD_FIELDS,
            Widget::Faq(_) => faq::FAQ_FIELDS,
            Widget::Testimonials(_) => testimonials::TESTIMONIALS_FIELDS,
            Widget::Contact(_) => contact::CONTACT_FIELDS,
            Widget::Footer(_) => footer::FOOTER_FIELDS,
            Widget::Announcement(_) => announcement::ANNOUNCEMENT_FIELDS,
            Widget::CategoryPage(_) => category_page::TAG_FILTER_FIELDS,
            Widget::ProductSheet(_) => product_sheet::PRODUCT_SHEET_FIELDS,
        }
    }

    /// Widget nuevo con contenido de ejemplo, para que se vea bien sin configurar nada.
    /// Las imágenes de ejemplo se sirven desde `public/img`, sin depender de terceros.
    pub fn defaults(type_name: &str) -> Option<Widget> {
        Some(match type_name {
            "Banner" => banner::example(),
            "Text" => text::example(),
            "ProductGrid" => product_grid::example(),
            "CategoryPage" => category_page::example(),
            "Navbar" => navbar::example(),
            "Categories" => categories::example(),
            "Benefits" => benefits::example(),
            "Card" => card::example(),
            "Faq" => faq::example(),
            "Testimonials" => testimonials::example(),
            "Contact" => contact::example(),
            "Footer" => footer::example(),
            "Announcement" => announcement::example(),
            "ProductSheet" => product_sheet::example(),
            _ => return None,
        })
    }
}
