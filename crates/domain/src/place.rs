//! Las reglas de "Confirmar pedido" que no necesitan base de datos ni red:
//! armar los renglones desde el carrito, el pedido mínimo, la forma de pago
//! cuando no hay nada para cobrar y los avisos cuando falta stock. Así se
//! prueban solas; `web::checkout::send_order` solo las llama.

use crate::{missing_cents, parse_line_id, OrderItem, PayMethod, PlaceOrder, Product};

/// Algo del carrito cambió y no se quita ningún renglón.
pub fn cart_changed(message: impl Into<String>) -> PlaceOrder {
    PlaceOrder::CartChanged {
        message: message.into(),
        remove: Vec::new(),
    }
}

/// El problema es de un renglón del carrito: la compra ofrece quitarlo.
pub fn cart_changed_line(message: impl Into<String>, line: &str) -> PlaceOrder {
    PlaceOrder::CartChanged {
        message: message.into(),
        remove: vec![line.to_string()],
    }
}

/// Los renglones del pedido a partir del carrito, con los precios y el stock
/// de la tienda (nunca los del navegador). Si algo no cierra, el aviso para
/// el comprador.
pub fn items_from_cart(
    lines: &[(String, u32)],
    products: &[Product],
    max_qty: u32,
) -> Result<Vec<OrderItem>, PlaceOrder> {
    let mut items = Vec::new();
    for (line, qty) in lines {
        let (id, color, size) = parse_line_id(line);
        let Some(base) = products
            .iter()
            .find(|p| p.id == id && p.visible && !p.example)
        else {
            return Err(cart_changed(
                "Un producto del carrito ya no está en la tienda. Revisá el carrito.",
            ));
        };
        // Con variantes, el renglón es una combinación de color y talle.
        let variant = base.has_variants() || !color.is_empty() || !size.is_empty();
        let p = if variant {
            match base.for_variant(color, size) {
                Some(p) => p,
                None => {
                    return Err(cart_changed_line(
                        format!(
                            "\"{}\" cambió sus colores o talles. Quitalo y elegilo de nuevo en la tienda.",
                            base.name
                        ),
                        line,
                    ))
                }
            }
        } else {
            base.clone()
        };
        if !p.in_stock {
            return Err(cart_changed_line(
                format!("\"{}\" se agotó mientras comprabas.", p.name),
                line,
            ));
        }
        items.push(OrderItem {
            product_id: base.id.clone(),
            name: p.name.clone(),
            image_url: p.image_url.clone(),
            unit_cents: p.price_cents,
            qty: (*qty).min(max_qty),
            color: color.to_string(),
            size: size.to_string(),
        });
    }
    Ok(items)
}

/// El pedido no llega al mínimo de la tienda (`format` escribe los precios).
pub fn min_order_problem(
    min: Option<i64>,
    items_total: i64,
    format: impl Fn(i64) -> String,
) -> Option<PlaceOrder> {
    let min = min.filter(|m| items_total < *m)?;
    Some(cart_changed(format!(
        "El pedido mínimo es {}. Agregá {} más.",
        format(min),
        format(missing_cents(min, items_total))
    )))
}

/// Un pedido sin nada para pagar (productos gratis y envío sin costo) no pasa
/// por Mercado Pago: queda para coordinar con la tienda.
pub fn pay_for_total(pay: PayMethod, items_total: i64, shipping_cents: i64) -> PayMethod {
    if items_total + shipping_cents == 0 && pay == PayMethod::MercadoPago {
        PayMethod::Coordinate
    } else {
        pay
    }
}

/// Al guardar, a `name` le quedan `left` unidades: el aviso, con el renglón
/// del carrito a quitar cuando se agotó del todo.
pub fn short_stock(
    items: &[OrderItem],
    lines: &[(String, u32)],
    name: &str,
    left: u32,
) -> PlaceOrder {
    if left > 0 {
        return cart_changed(format!(
            "De \"{name}\" {} {left}. Bajá la cantidad en el carrito para seguir.",
            if left == 1 { "queda" } else { "quedan" }
        ));
    }
    // El renglón del carrito con ese producto, para ofrecer quitarlo.
    let line = items
        .iter()
        .position(|i| i.name == name)
        .and_then(|i| lines.get(i));
    match line {
        Some((line, _)) => {
            cart_changed_line(format!("\"{name}\" se agotó mientras comprabas."), line)
        }
        None => cart_changed(format!(
            "\"{name}\" se agotó. Sacalo del carrito para seguir."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(id: &str, name: &str, stock: Option<u32>) -> Product {
        Product {
            id: id.into(),
            name: name.into(),
            price_cents: 1000,
            in_stock: stock != Some(0),
            visible: true,
            ..Product::default()
        }
    }

    fn cart(id: &str, qty: u32) -> Vec<(String, u32)> {
        vec![(id.to_string(), qty)]
    }

    fn message(p: PlaceOrder) -> (String, Vec<String>) {
        match p {
            PlaceOrder::CartChanged { message, remove } => (message, remove),
            other => panic!("se esperaba CartChanged: {other:?}"),
        }
    }

    #[test]
    fn items_take_price_from_the_catalog_and_cap_the_quantity() {
        let items = items_from_cart(&cart("a", 500), &[product("a", "Taza", None)], 99).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].unit_cents, 1000);
        assert_eq!(items[0].qty, 99);
    }

    #[test]
    fn a_missing_hidden_or_example_product_is_not_sold() {
        let mut hidden = product("a", "Taza", None);
        hidden.visible = false;
        let mut example = product("b", "Plato", None);
        example.example = true;
        for (id, p) in [
            ("a", hidden),
            ("b", example),
            ("zzz", product("a", "Taza", None)),
        ] {
            let (msg, remove) = message(items_from_cart(&cart(id, 1), &[p], 99).unwrap_err());
            assert!(msg.contains("ya no está en la tienda"));
            assert!(remove.is_empty());
        }
    }

    #[test]
    fn a_sold_out_product_offers_to_remove_its_line() {
        let (msg, remove) = message(
            items_from_cart(&cart("a", 1), &[product("a", "Taza", Some(0))], 99).unwrap_err(),
        );
        assert_eq!(msg, "\"Taza\" se agotó mientras comprabas.");
        assert_eq!(remove, ["a"]);
    }

    #[test]
    fn the_minimum_order_says_how_much_is_missing() {
        let fmt = |c: i64| format!("${}", c / 100);
        assert!(min_order_problem(None, 0, fmt).is_none());
        assert!(min_order_problem(Some(5000), 5000, fmt).is_none());
        let (msg, _) = message(min_order_problem(Some(5000), 3000, fmt).unwrap());
        assert_eq!(msg, "El pedido mínimo es $50. Agregá $20 más.");
    }

    #[test]
    fn nothing_to_pay_skips_mercado_pago() {
        assert_eq!(
            pay_for_total(PayMethod::MercadoPago, 0, 0),
            PayMethod::Coordinate
        );
        assert_eq!(
            pay_for_total(PayMethod::MercadoPago, 100, 0),
            PayMethod::MercadoPago
        );
        assert_eq!(
            pay_for_total(PayMethod::Transfer, 0, 0),
            PayMethod::Transfer
        );
    }

    #[test]
    fn running_short_tells_how_many_are_left() {
        let items = items_from_cart(&cart("a", 3), &[product("a", "Taza", Some(5))], 99).unwrap();
        let lines = cart("a", 3);
        let (msg, remove) = message(short_stock(&items, &lines, "Taza", 1));
        assert_eq!(
            msg,
            "De \"Taza\" queda 1. Bajá la cantidad en el carrito para seguir."
        );
        assert!(remove.is_empty());
        let (msg, _) = message(short_stock(&items, &lines, "Taza", 2));
        assert!(msg.contains("quedan 2"));
        let (msg, remove) = message(short_stock(&items, &lines, "Taza", 0));
        assert_eq!(msg, "\"Taza\" se agotó mientras comprabas.");
        assert_eq!(remove, ["a"]);
        let (msg, remove) = message(short_stock(&items, &lines, "Otro", 0));
        assert!(msg.contains("Sacalo del carrito"));
        assert!(remove.is_empty());
    }
}
