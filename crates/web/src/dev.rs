//! Rutas de desarrollo: `/dev/widgets` (cada widget en su tamaño mínimo, por
//! defecto y máximo), `/dev/designs`, `/dev/menus`, `/dev/bloque` (un widget
//! aislado, ver `DevBlockPage`) y `/dev/skeleton` (un skeleton de carga solo).
//! Solo responde en compilaciones de desarrollo (`cargo leptos watch`); en
//! `--release` muestra "Página no encontrada".

use domain::{Node, Product, Size, Widget, WIDGET_TYPES};
use leptos::prelude::*;
use widgets::{node_style, render_widget, RenderCtx};

/// Datos de una tienda de ejemplo, para ver el contacto del pie y del
/// bloque Contacto.
fn provide_sample_store() {
    provide_context(domain::StoreInfo {
        name: "La Huerta".to_string(),
        logo_url: String::new(),
        whatsapp: "11 5555-1234".to_string(),
        instagram: "lahuerta".to_string(),
        email: "hola@lahuerta.com.ar".to_string(),
        tagline: "Plantas y macetas para tu casa.".to_string(),
        hours: "Lun a Vie de 10 a 18 h".to_string(),
        offers: domain::PriceOffers {
            installments: 3,
            transfer_discount: 10,
            coordinate: true,
        },
        delivery: domain::DeliveryBrief::default(),
        category_order: Vec::new(),
    });
}

fn sample_products() -> Vec<Product> {
    let names = [
        "Auriculares inalámbricos",
        "Mochila urbana",
        "Lámpara de escritorio",
        "Taza de cerámica",
        "Zapatillas running",
        "Reloj analógico",
        "Cuaderno de tapa dura",
        "Parlante portátil",
    ];
    names
        .iter()
        .enumerate()
        .map(|(i, name)| Product {
            id: format!("p{i}"),
            name: (*name).to_string(),
            price_cents: 1_234_500 + i as i64 * 250_050,
            image_url: format!("/img/product-{}.webp", i + 1),
            description: format!("{name} de ejemplo, con envío a todo el país."),
            compare_at_cents: if i % 3 == 0 {
                1_234_500 + i as i64 * 250_050 + 300_000
            } else {
                0
            },
            in_stock: i != 2,
            ..Product::default()
        })
        .collect()
}

/// Fuera del modo de desarrollo estas páginas no existen: 404 y sin guardar
/// en Google.
fn hidden_page() -> AnyView {
    crate::not_found_status();
    view! {
        <leptos_meta::Meta name="robots" content="noindex"/>
        "Página no encontrada."
    }
    .into_any()
}

#[component]
pub fn DevWidgetsPage() -> impl IntoView {
    if !cfg!(debug_assertions) {
        return hidden_page();
    }
    provide_sample_store();
    let products = sample_products();
    let ctx = RenderCtx {
        products: products.clone(),
        editing: false,
        product: Some(products[0].clone()),
    };

    // `?anim=wave&extra=...` dibuja todos los widgets con esa animación de
    // texto (Letras › Animación); `?only=banner,stats` deja solo esos tipos.
    let query = leptos_router::hooks::use_query_map();
    let anim = query.with_untracked(|q| q.get("anim")).unwrap_or_default();
    let anim_text = query.with_untracked(|q| q.get("extra")).unwrap_or_default();
    let only = query.with_untracked(|q| q.get("only"));

    let cases: Vec<(String, Node)> = WIDGET_TYPES
        .iter()
        .filter(|(t, _)| {
            only.as_deref()
                .is_none_or(|o| o.split(',').any(|o| o == *t))
        })
        .flat_map(|(type_name, label)| {
            let widget = Widget::defaults(type_name).expect("tipo conocido");
            let (anim, anim_text) = (anim.clone(), anim_text.clone());
            let l = widget.limits();
            [
                (
                    "mínimo",
                    Size {
                        w: l.min_w,
                        h: l.min_h,
                    },
                ),
                ("por defecto", l.default),
                (
                    "máximo",
                    Size {
                        w: l.max_w,
                        h: l.max_h,
                    },
                ),
            ]
            .into_iter()
            .map(|(name, size)| {
                let mut node = Node::new(format!("{type_name}-{name}"), widget.clone());
                node.size = size;
                node.style.animation = anim.clone();
                node.style.anim_text = anim_text.clone();
                (format!("{label} · {name} ({}×{})", size.w, size.h), node)
            })
            .collect::<Vec<_>>()
        })
        .collect();

    view! {
        <div data-theme="light" class="min-h-screen bg-base-200 p-6 text-base-content">
            <h1 class="text-2xl font-bold mb-6">"Widgets: " {cases.len()} " combinaciones"</h1>
            {cases
                .into_iter()
                .map(|(title, node)| {
                    let style = node_style(&node);
                    let content = render_widget(&node, &ctx);
                    view! {
                        <section class="mb-10">
                            <h2 class="text-lg font-semibold mb-2">{title}</h2>
                            <div class="mk-grid rounded-box bg-base-100 p-4">
                                <div class="mk-node outline outline-1 outline-dashed outline-base-300" style=style>
                                    {content}
                                </div>
                            </div>
                        </section>
                    }
                })
                .collect_view()}
        </div>
    }
    .into_any()
}

/// Ruta de desarrollo `/dev/designs`: cada widget en sus cinco diseños, cada
/// uno con otro color. `?theme=dark` (o cualquier tema) lo dibuja en ese tema.
#[component]
pub fn DevDesignsPage() -> impl IntoView {
    if !cfg!(debug_assertions) {
        return hidden_page();
    }
    provide_sample_store();
    let theme = leptos_router::hooks::use_query_map()
        .with_untracked(|q| q.get("theme"))
        .filter(|t| domain::THEMES.contains(&t.as_str()))
        .unwrap_or_else(|| "light".to_string());
    let only = leptos_router::hooks::use_query_map().with_untracked(|q| q.get("only"));
    let products = sample_products();
    let ctx = RenderCtx {
        products: products.clone(),
        editing: false,
        product: Some(products[0].clone()),
    };
    let colors = ["", "secondary", "accent", "neutral", "#e85d04"];
    let rows: Vec<(String, Vec<(String, Node)>)> = WIDGET_TYPES
        .iter()
        .filter(|(t, _)| {
            only.as_deref()
                .is_none_or(|o| o.split(',').any(|o| o == *t))
        })
        .map(|(type_name, label)| {
            let widget = Widget::defaults(type_name).expect("tipo conocido");
            let cells = domain::DESIGNS
                .iter()
                .zip(colors)
                .map(|((n, name, _), color)| {
                    let mut node = Node::new(format!("{type_name}-{n}"), widget.clone());
                    node.size.w = node.size.w.min(48);
                    node.look = domain::Look {
                        design: *n,
                        color: color.to_string(),
                        ..domain::Look::default()
                    };
                    let shown = if color.is_empty() { "principal" } else { color };
                    (format!("{n} · {name} · {shown}"), node)
                })
                .collect();
            ((*label).to_string(), cells)
        })
        .collect();

    view! {
        <div data-theme=theme class="mk-store min-h-screen bg-base-200 p-6 text-base-content">
            {rows
                .into_iter()
                .map(|(label, cells)| view! {
                    <section class="mb-10">
                        <h2 class="mb-3 text-xl font-bold">{label}</h2>
                        {cells
                            .into_iter()
                            .map(|(title, mut node)| {
                                node.pos = domain::Pos { x: 0, y: 0 };
                                let style = node_style(&node);
                                let content = render_widget(&node, &ctx);
                                view! {
                                    <h3 class="mt-3 mb-1 text-sm font-semibold opacity-75">{title}</h3>
                                    <div class="mk-grid" style="width:1136px">
                                        <div class="mk-node" style=style>{content}</div>
                                    </div>
                                }
                            })
                            .collect_view()}
                    </section>
                })
                .collect_view()}
        </div>
    }
    .into_any()
}

/// Ruta de desarrollo `/dev/menus`: los estilos del menú (con la portada
/// debajo cuando flota), el desplegable en columnas y el anuncio «Cupón».
#[component]
pub fn DevMenusPage() -> impl IntoView {
    if !cfg!(debug_assertions) {
        return hidden_page();
    }
    provide_sample_store();
    let account = widgets::Account::new();
    account
        .state
        .set(widgets::AccountState::In(domain::BuyerMe {
            email: "fran@example.com".to_string(),
            name: "Francisco Sevillano".to_string(),
            ..Default::default()
        }));
    provide_context(account);
    widgets::ProductFilter::provide();
    let ctx = RenderCtx {
        products: sample_products(),
        editing: false,
        product: None,
    };
    let leaf = |l: &str| domain::LinkItem {
        label: l.to_string(),
        href: "/".to_string(),
        ..Default::default()
    };
    let col = |t: &str, items: &[&str]| domain::LinkItem {
        children: items.iter().map(|l| leaf(l)).collect(),
        ..leaf(t)
    };
    let mega = domain::LinkItem {
        children: vec![
            col("Destacados", &["Lo nuevo", "Más vendidos", "Ofertas"]),
            col("Zapatillas", &["Running", "Urbanas", "Training", "Básquet"]),
            col("Ropa", &["Remeras", "Buzos", "Shorts"]),
            col("Accesorios", &["Medias", "Mochilas", "Gorras"]),
        ],
        image_url: "/img/product-5.webp".to_string(),
        ..leaf("Hombre")
    };
    let links = vec![leaf("Ofertas"), mega, leaf("Mujer"), leaf("Niños")];
    let nav =
        |_variant: &str, _tone: &str, upper: bool, search: bool, menu: &str, _menu_color: bool| {
            Widget::Navbar(domain::NavbarProps {
                menu: menu.to_string(),
                brand: "Casa Luna".to_string(),
                logo_url: "/img/logo.svg".to_string(),
                links: links.clone(),
                button_label: String::new(),
                button_href: String::new(),
                upper,
                search,
                size: 26,
                bg: String::new(),
                ink: String::new(),
            })
        };
    // (título, menú, color del bloque, con portada debajo)
    let cases = vec![
        (
            "Flotante · claro",
            nav("b", "", true, false, "list", false),
            "",
            true,
        ),
        (
            "Flotante · vidrio",
            nav("b", "glass", true, false, "list", false),
            "",
            true,
        ),
        (
            "Flotante · oscuro",
            nav("b", "dark", true, false, "list", false),
            "",
            true,
        ),
        (
            "Flotante · color del bloque",
            nav("b", "color", true, false, "list", false),
            "#e85d04",
            true,
        ),
        (
            "Logo al centro · claro con buscador",
            nav("c", "", false, true, "columns", false),
            "",
            false,
        ),
        (
            "Logo al centro · oscuro en mayúsculas",
            nav("c", "dark", true, true, "list", false),
            "",
            false,
        ),
        (
            "Logo al centro · suave, sin buscador",
            nav("c", "soft", false, false, "list", false),
            "secondary",
            false,
        ),
        (
            "Clásico · desplegable en columnas",
            nav("a", "", false, true, "columns", false),
            "",
            false,
        ),
        (
            "Clásico · columnas con fondo de color",
            nav("a", "", false, false, "columns", true),
            "#e3001b",
            false,
        ),
        (
            "Clásico · columnas con fondo de color (azul noche)",
            nav("a", "color", false, false, "columns", true),
            "#1e1b4b",
            false,
        ),
    ];
    let menus = cases
        .into_iter()
        .enumerate()
        .map(|(i, (title, widget, color, cover))| {
            let mut n = Node::new(format!("nav{i}"), widget);
            n.size = Size { w: 48, h: 11 };
            n.look.color = color.to_string();
            let mut nodes = vec![n];
            if cover {
                let mut b = Node::new(
                    format!("ban{i}"),
                    Widget::defaults("Banner").expect("tipo conocido"),
                );
                if let Widget::Banner(p) = &mut b.widget {
                    p.title = "Zapatillas para todos los días".to_string();
                    p.subtitle = "Nueva temporada".to_string();
                    p.image_url = "/img/hero.webp".to_string();
                }
                b.pos.y = 11;
                b.size = Size { w: 48, h: 44 };
                nodes.push(b);
            }
            let grid = widgets::page_nodes(&nodes)
                .into_iter()
                .zip(nodes)
                .map(|((class, style), node)| {
                    let content = render_widget(&node, &ctx);
                    view! { <div class=class style=style>{content}</div> }
                })
                .collect_view();
            view! {
                <section class="mb-8" data-case=format!("nav{i}")>
                    <h2 class="mb-2 text-sm font-semibold opacity-75">{title}</h2>
                    <div class="mk-grid" style="width:min(1136px,100%)">{grid}</div>
                </section>
            }
        })
        .collect_view();
    view! {
        <div data-theme="light" class="mk-store min-h-screen bg-base-200 p-6 text-base-content max-md:p-2">
            {menus}
        </div>
    }
    .into_any()
}

/// Ruta de desarrollo `/dev/bloque`: un solo widget, aislado, para medirlo y
/// revisarlo con el puente de agentes (`window.agent`). Se elige por la dirección:
/// `?tipo=Banner&diseno=2&tema=noche&color=secondary&ancho=360&filas=30`.
/// `tipo` es uno de `WIDGET_TYPES` (por defecto Banner); `ancho` (px) limita el
/// ancho del bloque, si no ocupa todo el de la pantalla; `filas` cambia el
/// alto mínimo (filas de 8 px). Sin parámetros usa el diseño 1, el tema light
/// y el tamaño por defecto del widget.
#[component]
pub fn DevBlockPage() -> impl IntoView {
    if !cfg!(debug_assertions) {
        return hidden_page();
    }
    provide_sample_store();
    let query = leptos_router::hooks::use_query_map();
    let get = |k: &str| query.with_untracked(|q| q.get(k)).unwrap_or_default();
    let kind = get("tipo");
    let kind = WIDGET_TYPES
        .iter()
        .map(|(t, _)| *t)
        .find(|t| t.eq_ignore_ascii_case(&kind))
        .unwrap_or("Banner");
    let theme = Some(get("tema"))
        .filter(|t| domain::THEMES.contains(&t.as_str()))
        .unwrap_or_else(|| "light".to_string());
    let design = get("diseno")
        .parse::<u8>()
        .ok()
        .filter(|d| domain::DESIGNS.iter().any(|(n, _, _)| n == d))
        .unwrap_or(1);
    let width = get("ancho").parse::<u32>().ok().map(|w| w.clamp(200, 1600));
    let rows = get("filas").parse::<u8>().ok().filter(|r| (2..=200).contains(r));

    let products = sample_products();
    let ctx = RenderCtx {
        products: products.clone(),
        editing: false,
        product: Some(products[0].clone()),
    };
    let widget = Widget::defaults(kind).expect("tipo conocido");
    let mut node = Node::new(format!("{kind}-{design}"), widget.clone());
    node.size = Size {
        w: 48,
        h: rows.unwrap_or(widget.limits().default.h),
    };
    node.pos = domain::Pos { x: 0, y: 0 };
    node.look = domain::Look {
        design,
        color: get("color"),
        ..domain::Look::default()
    };
    let style = node_style(&node);
    let content = render_widget(&node, &ctx);
    let frame = width.map(|w| format!("max-width:{w}px")).unwrap_or_default();
    view! {
        <div data-theme=theme.clone() class="mk-store min-h-screen bg-base-200 p-4 text-base-content" data-dev-bloque=kind data-diseno=design.to_string()>
            <div class="mk-grid" style=frame>
                <div class="mk-node" data-bloque=kind style=style>{content}</div>
            </div>
        </div>
    }
    .into_any()
}

/// Ruta de desarrollo `/dev/skeleton`: un skeleton de carga solo, para
/// compararlo con la pantalla real con el puente de agentes.
/// `?pantalla=pagina|editor|checkout|reportes|equipo|comprador` o
/// `?pantalla=panel-inicio|panel-lista|panel-pedidos|panel-cobros|panel-fotos|panel-ficha|panel-cupones|panel-datos|panel-cuenta`.
#[component]
pub fn DevSkeletonPage() -> impl IntoView {
    if !cfg!(debug_assertions) {
        return hidden_page();
    }
    use ui::PanelSkeletonKind as K;
    let screen = leptos_router::hooks::use_query_map()
        .with_untracked(|q| q.get("pantalla"))
        .unwrap_or_default();
    let panel = |kind| view! { <ui::PanelSkeleton kind=kind/> }.into_any();
    let body = match screen.as_str() {
        "editor" => view! { <ui::EditorSkeleton/> }.into_any(),
        "checkout" => view! { <ui::CheckoutSkeleton/> }.into_any(),
        "reportes" => view! { <ui::ReportsSkeleton/> }.into_any(),
        "equipo" => view! { <ui::TeamSkeleton/> }.into_any(),
        "comprador" => view! { <ui::BuyerDrawerSkeleton/> }.into_any(),
        "panel-inicio" => panel(K::Home),
        "panel-lista" => panel(K::List),
        "panel-pedidos" => panel(K::Board),
        "panel-cobros" => panel(K::Payments),
        "panel-entregas" => panel(K::Delivery),
        "panel-fotos" => panel(K::Photos),
        "panel-ficha" => panel(K::Product),
        "panel-cupones" => panel(K::Coupons),
        "panel-datos" => panel(K::StoreInfo),
        "panel-cuenta" => panel(K::Account),
        _ => view! { <ui::PageSkeleton/> }.into_any(),
    };
    view! { <div data-theme="light" class="min-h-screen bg-base-100 text-base-content" data-dev-skeleton=screen>{body}</div> }.into_any()
}
