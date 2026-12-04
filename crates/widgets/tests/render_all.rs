//! Dibuja cada widget en cada uno de sus diseños (y en cada diseño de
//! celular) y revisa que no falle ni quede vacío. Es la red de seguridad
//! contra "arreglé un botón y se rompió otra cosa": si un cambio rompe un
//! diseño, esta prueba dice cuál.

use domain::{Look, Node, Product, Widget, WIDGET_TYPES};
use leptos::prelude::*;
use leptos::tachys::view::RenderHtml;
use widgets::{render_widget, RenderCtx};

fn products() -> Vec<Product> {
    let base = |id: &str, name: &str| Product {
        id: id.into(),
        name: name.into(),
        price_cents: 1_999_900,
        image_url: "/img/product-1.webp".into(),
        description: "Descripción del producto.".into(),
        visible: true,
        in_stock: true,
        ..Product::default()
    };
    let mut sold_out = base("b", "Agotado con un nombre bastante largo para probar cortes");
    sold_out.in_stock = false;
    let mut discounted = base("c", "Con descuento");
    discounted.compare_at_cents = 2_999_900;
    vec![base("a", "Zapatillas"), sold_out, discounted]
}

fn render(node: &Node, ctx: &RenderCtx) -> String {
    let owner = Owner::new();
    owner.with(|| render_widget(node, ctx).to_html())
}

fn types() -> Vec<&'static str> {
    let mut t: Vec<&str> = WIDGET_TYPES.iter().map(|(t, _)| *t).collect();
    for extra in ["Text", "CategoryPage", "Contact", "ProductSheet"] {
        if !t.contains(&extra) {
            t.push(extra);
        }
    }
    t
}

#[test]
fn every_widget_renders_in_every_design() {
    let ctx = RenderCtx {
        products: products(),
        editing: false,
        product: Some(products().remove(0)),
    };
    let mut drawn = 0;
    for t in types() {
        let widget = Widget::defaults(t).unwrap_or_else(|| panic!("{t} no tiene ejemplo"));
        let designs = widget.designs().len().max(1) as u8;
        for d in 1..=designs {
            // 0 es "igual que en escritorio"; el resto, otro diseño en el celular.
            for m in 0..=designs {
                let mut node = Node::new("n", widget.clone());
                node.look = Look {
                    design: d,
                    design_m: m,
                    color: String::new(),
                };
                let html = render(&node, &ctx);
                let who = format!("{t}, diseño {d}, celular {m}");
                assert!(html.len() > 60, "{who}: salió casi vacío: {html}");
                assert!(html.contains(&format!("mk-d{d}")), "{who}: falta la clase del diseño");
                assert!(
                    html.contains(&format!("mk-m{}", if m == 0 { d } else { m })),
                    "{who}: falta la clase del diseño de celular"
                );
                assert!(!html.contains("NaN"), "{who}: tiene NaN");
                drawn += 1;
            }
        }
    }
    assert!(drawn >= 100, "se dibujaron muy pocos widgets: {drawn}");
}

#[test]
fn product_cards_keep_title_price_and_cart_button() {
    let ctx = RenderCtx {
        products: products(),
        ..RenderCtx::default()
    };
    let widget = Widget::defaults("ProductGrid").unwrap();
    for d in 1..=widget.designs().len() as u8 {
        let mut node = Node::new("n", widget.clone());
        node.look.design = d;
        let html = render(&node, &ctx);
        assert!(html.contains("Zapatillas"), "diseño {d}: falta el título");
        assert!(html.contains("19.999"), "diseño {d}: falta el precio");
        assert!(html.contains("Agregar al carrito"), "diseño {d}: falta el botón");
    }
}
