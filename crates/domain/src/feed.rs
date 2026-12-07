//! Lo que avisa la campana del panel: cosas que pasaron en la tienda
//! (un pedido nuevo, un pago, un producto que se agotó) y adónde lleva
//! tocarlas.

use serde::{Deserialize, Serialize};

/// Qué pasó, para elegir el ícono.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FeedKind {
    /// Pedido nuevo que espera el pago.
    NewOrder,
    /// Pedido pagado, listo para preparar.
    Paid,
    /// Producto sin stock.
    OutOfStock,
}

/// Un aviso de la campana.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeedEvent {
    /// Identifica el aviso (por ejemplo `paid-1004`).
    pub key: String,
    pub kind: FeedKind,
    pub title: String,
    pub body: String,
    /// Cuándo pasó, en milisegundos desde 1970.
    pub at_ms: f64,
    /// Adónde lleva al tocarlo.
    pub href: String,
}

/// El pedido `number` de la tienda `slug`: abre Pedidos con ese pedido a la vista.
pub fn order_link(slug: &str, number: i32) -> String {
    format!("/tienda/{slug}/pedidos?pedido={number}")
}

/// La ficha del producto `id` de la tienda `slug`.
pub fn product_link(slug: &str, id: &str) -> String {
    format!("/tienda/{slug}/productos/{id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_point_to_the_thing() {
        assert_eq!(order_link("ana", 1004), "/tienda/ana/pedidos?pedido=1004");
        assert_eq!(product_link("ana", "abc"), "/tienda/ana/productos/abc");
    }
}
