//! Los productos que conoce la página de la tienda.
//!
//! Una tienda puede tener miles de productos: la página baja solo el comienzo
//! (lo primero que se ve) y [`Catalog`] pide el resto cuando hace falta: otra
//! página de una cuadrícula, una búsqueda, un producto del carrito o de un
//! enlace. Quien necesita un producto (el carrito, la ficha, las tarjetas)
//! lo busca acá y no sabe si ya estaba o vino del servidor.
//!
//! Sin los números de la tienda (el editor, las pruebas) el catálogo es la
//! tienda entera, en memoria, y no pide nada.

use domain::{BuyerPage, BuyerQuery, Product, StoreCatalog};
use leptos::prelude::*;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

/// Lo que viene del servidor, a la espera de su respuesta.
pub type Fetch<T> = Pin<Box<dyn Future<Output = Result<T, String>>>>;

/// Cómo pedirle productos al servidor. La app lo deja en el contexto: este
/// crate no conoce las funciones del servidor.
#[derive(Clone, Copy)]
pub struct CatalogApi {
    /// Una página de la tienda (búsqueda, etiquetas, categoría).
    pub page: fn(BuyerQuery) -> Fetch<BuyerPage>,
    /// Estos productos, por su id.
    pub by_ids: fn(Vec<String>) -> Fetch<Vec<Product>>,
}

#[derive(Clone, Copy)]
pub struct Catalog {
    /// Los productos tal como están en la tienda, por id.
    base: StoredValue<HashMap<String, Product>>,
    /// Lo que se vende: el producto, o cada color y talle como renglón propio.
    lines: StoredValue<HashMap<String, Product>>,
    /// Sube cuando llega un producto nuevo, para que se vuelvan a dibujar
    /// el carrito y las fichas que lo estaban esperando.
    rev: RwSignal<u32>,
    info: StoredValue<Option<StoreCatalog>>,
    api: Option<CatalogApi>,
}

impl Catalog {
    /// El catálogo con `products` ya conocidos. Con `info`, son solo el
    /// comienzo de la tienda y el resto se pide al servidor.
    pub fn new(products: &[Product], info: Option<StoreCatalog>) -> Self {
        let api = info.as_ref().and_then(|_| use_context::<CatalogApi>());
        let catalog = Self {
            base: StoredValue::new(HashMap::new()),
            lines: StoredValue::new(HashMap::new()),
            rev: RwSignal::new(0),
            // Sin cómo pedir, la tienda es lo que hay.
            info: StoredValue::new(info.filter(|_| api.is_some())),
            api,
        };
        catalog.insert(products);
        catalog
    }

    /// Lo mismo que [`Catalog::new`], y queda en el contexto de la página.
    pub fn provide(products: &[Product], info: Option<StoreCatalog>) -> Self {
        let catalog = Self::new(products, info);
        provide_context(catalog);
        catalog
    }

    /// Los números de toda la tienda; `None` si el catálogo es la tienda
    /// entera.
    pub fn info(&self) -> Option<StoreCatalog> {
        self.info.get_value()
    }

    /// Hay más productos en el servidor que los que se ven acá.
    pub fn remote(&self) -> bool {
        self.info.with_value(Option::is_some)
    }

    /// El producto `id`, si ya se conoce.
    pub fn product(&self, id: &str) -> Option<Product> {
        self.rev.track();
        self.base.with_value(|m| m.get(id).cloned())
    }

    /// Lo que se vende con el id de un renglón del carrito (ver
    /// [`domain::line_id`]), si ya se conoce.
    pub fn line(&self, id: &str) -> Option<Product> {
        self.rev.track();
        self.lines.with_value(|m| m.get(id).cloned())
    }

    /// Suma productos que llegaron del servidor (o se cambiaron).
    pub fn remember(&self, products: &[Product]) {
        if self.insert(products) {
            self.rev.update(|r| *r = r.wrapping_add(1));
        }
    }

    fn insert(&self, products: &[Product]) -> bool {
        let mut changed = false;
        for p in products {
            if self.base.with_value(|m| m.get(&p.id) == Some(p)) {
                continue;
            }
            changed = true;
            for line in p.sellable() {
                self.lines.update_value(|m| _ = m.insert(line.id.clone(), line));
            }
            self.base.update_value(|m| _ = m.insert(p.id.clone(), p.clone()));
        }
        changed
    }

    /// Pide los productos que todavía no se conocen (`ids` pueden ser
    /// renglones del carrito) y, cuando están, llama a `then`. Si no hay
    /// nada que pedir, lo llama enseguida.
    pub fn ensure(&self, ids: &[String], then: impl FnOnce() + 'static) {
        let mut missing: Vec<String> = ids
            .iter()
            .map(|i| domain::parse_line_id(i).0.to_string())
            .filter(|id| !self.base.with_value(|m| m.contains_key(id)))
            .collect();
        missing.sort();
        missing.dedup();
        match self.api.filter(|_| !missing.is_empty()) {
            None => then(),
            Some(api) => {
                let this = *self;
                leptos::task::spawn_local(async move {
                    // Si falla, los productos quedan como no encontrados.
                    if let Ok(found) = (api.by_ids)(missing).await {
                        this.remember(&found);
                    }
                    then();
                });
            }
        }
    }

    /// Una página de la tienda del servidor; `None` si el catálogo es la
    /// tienda entera.
    pub fn fetch_page(&self, q: BuyerQuery) -> Option<Fetch<BuyerPage>> {
        self.api.map(|api| (api.page)(q))
    }
}
