//! Imprime cada tipo de widget con su nodo por defecto, límites de tamaño y
//! diseños, en JSON. Lo usan las pruebas del navegador
//! (`.github/prueba-puente/tamanos.cjs`) para armar páginas de prueba.
//!
//! `cargo run -q -p domain --example widgets_json > widgets.json`

fn main() {
    let mut out = serde_json::Map::new();
    for (t, label) in domain::WIDGET_TYPES {
        let w = domain::Widget::defaults(t).expect("tipo conocido");
        let l = w.limits();
        let designs: Vec<_> = w
            .designs()
            .iter()
            .map(|d| serde_json::json!([d.0, d.1]))
            .collect();
        out.insert(
            (*t).to_string(),
            serde_json::json!({
                "label": label,
                "node": domain::Node::new("x", w.clone()),
                "limits": [l.min_w, l.max_w, l.min_h, l.max_h, l.default.w, l.default.h],
                "designs": designs,
                "modal_only": domain::PRODUCT_MODAL_ONLY.contains(t),
            }),
        );
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&out).expect("se puede escribir")
    );
}
