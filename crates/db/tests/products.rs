//! Tests de Productos: cada tienda ve los suyos, la tienda solo los visibles
//! y las etiquetas sirven para encontrarlos.

use db::products;
use domain::Product;
use sqlx::PgPool;
use uuid::Uuid;

async fn tenant(pool: &PgPool, slug: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO tenants (slug, name) VALUES ($1, $1) RETURNING id")
        .bind(slug)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn taza() -> Product {
    Product {
        name: "Taza".into(),
        price_cents: 500_000,
        compare_at_cents: 650_000,
        photos: vec!["/media/a/960.webp".into(), "/media/b/960.webp".into()],
        image_url: "/media/a/960.webp".into(),
        tags: vec!["cocina".into(), "regalo".into()],
        visible: false,
        photo_fits: [(
            "/media/b/960.webp".to_string(),
            domain::PhotoFit {
                x: 80,
                y: 40,
                zoom: 135,
            },
        )]
        .into(),
        parcel: Some(domain::Parcel {
            weight_g: 350,
            length_mm: 120,
            width_mm: 120,
            height_mm: 105,
        }),
        ..Product::default()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn create_edit_hide_and_delete(pool: PgPool) {
    let ana = tenant(&pool, "ana").await;
    let beto = tenant(&pool, "beto").await;
    let id = products::create(&pool, ana, &taza()).await.unwrap();

    let got = products::get(&pool, ana, id).await.unwrap().unwrap();
    assert_eq!(
        got,
        Product {
            id: id.to_string(),
            ..taza()
        }
    );
    assert!(products::get(&pool, beto, id).await.unwrap().is_none());
    // Oculto: el dueño lo ve, la tienda no.
    assert_eq!(products::list_all(&pool, ana).await.unwrap().len(), 1);
    assert!(db::list_products(&pool, ana).await.unwrap().is_empty());

    assert!(products::set_visible(&pool, ana, id, true).await.unwrap());
    assert_eq!(db::list_products(&pool, ana).await.unwrap().len(), 1);

    let changed = Product {
        name: "Taza grande".into(),
        in_stock: false,
        ..taza()
    };
    assert!(!products::save(&pool, beto, id, &changed).await.unwrap());
    assert!(products::save(&pool, ana, id, &changed).await.unwrap());
    let got = products::get(&pool, ana, id).await.unwrap().unwrap();
    assert_eq!((got.name.as_str(), got.in_stock), ("Taza grande", false));

    assert!(!products::delete(&pool, beto, id).await.unwrap());
    assert!(products::delete(&pool, ana, id).await.unwrap());
    assert_eq!(products::count(&pool, ana).await.unwrap(), 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn tags_list_and_filter(pool: PgPool) {
    let ana = tenant(&pool, "ana").await;
    products::create(&pool, ana, &taza()).await.unwrap();
    let remera = Product {
        name: "Remera".into(),
        tags: vec!["regalo".into(), "ropa".into()],
        ..taza()
    };
    products::create(&pool, ana, &remera).await.unwrap();

    assert_eq!(
        products::tags(&pool, ana).await.unwrap(),
        ["regalo", "cocina", "ropa"]
    );
    let regalos = products::with_tag(&pool, ana, "regalo").await.unwrap();
    assert_eq!(regalos.len(), 2);
    let ropa = products::with_tag(&pool, ana, "ropa").await.unwrap();
    assert_eq!(ropa[0].name, "Remera");
}

#[sqlx::test(migrations = "../../migrations")]
async fn sample_products_come_with_photos_and_tags(pool: PgPool) {
    let demo: Uuid = sqlx::query_scalar("SELECT id FROM tenants WHERE slug = 'demo'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let all = db::list_products(&pool, demo).await.unwrap();
    assert!(!all.is_empty());
    assert!(all
        .iter()
        .all(|p| p.photos == [p.image_url.clone()] && !p.tags.is_empty()));
}

fn item(name: &str, tags: &[&str], category: &str) -> Product {
    Product {
        name: name.into(),
        price_cents: 100,
        image_url: "/media/a/960.webp".into(),
        tags: tags.iter().map(|t| t.to_string()).collect(),
        category: category.into(),
        visible: true,
        ..Product::default()
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn panel_page_searches_filters_and_clamps(pool: PgPool) {
    let t = tenant(&pool, "ana").await;
    let other = tenant(&pool, "beto").await;
    for n in 0..30 {
        products::create(&pool, t, &item(&format!("Remera {n}"), &["verano"], "Ropa"))
            .await
            .unwrap();
    }
    products::create(&pool, t, &item("Café molido", &["cocina"], "Almacén"))
        .await
        .unwrap();
    let mut out = item("Taza", &[], "Cocina");
    out.in_stock = false;
    products::create(&pool, t, &out).await.unwrap();
    let mut few = item("Mate", &[], "Cocina");
    few.in_stock = true;
    few.stock = Some(2);
    products::create(&pool, t, &few).await.unwrap();
    let mut hidden = item("Oculta", &[], "");
    hidden.visible = false;
    products::create(&pool, t, &hidden).await.unwrap();
    products::create(&pool, other, &item("Remera ajena", &[], ""))
        .await
        .unwrap();

    let q = |query: &str, filter, page| domain::ProductQuery {
        query: query.into(),
        filter,
        page,
    };
    let all = domain::ProductFilter::All;
    let p0 = products::page(&pool, t, &q("", all, 0), 24).await.unwrap();
    assert_eq!((p0.products.len(), p0.total, p0.page), (24, 34, 0));
    let p1 = products::page(&pool, t, &q("", all, 1), 24).await.unwrap();
    assert_eq!((p1.products.len(), p1.page), (10, 1));
    // Una página de más: devuelve la última.
    let far = products::page(&pool, t, &q("", all, 99), 24).await.unwrap();
    assert_eq!((far.products.len(), far.page), (10, 1));
    // Sin tildes, sin mayúsculas y en plural, como en el navegador.
    let cafe = products::page(&pool, t, &q("CAFE", all, 0), 24)
        .await
        .unwrap();
    assert_eq!(cafe.total, 1);
    let remeras = products::page(&pool, t, &q("remeras verano", all, 0), 24)
        .await
        .unwrap();
    assert_eq!(remeras.total, 30);
    let cat = products::page(&pool, t, &q("cocina", all, 0), 24)
        .await
        .unwrap();
    assert_eq!(cat.total, 3, "etiqueta o categoría");
    // `%` y `_` se buscan tal cual.
    assert_eq!(
        products::page(&pool, t, &q("%", all, 0), 24)
            .await
            .unwrap()
            .total,
        0
    );
    let out = products::page(&pool, t, &q("", domain::ProductFilter::Out, 0), 24)
        .await
        .unwrap();
    assert_eq!(
        out.products
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["Taza"]
    );
    let few = products::page(&pool, t, &q("", domain::ProductFilter::Few, 0), 24)
        .await
        .unwrap();
    assert_eq!(few.products[0].name, "Mate");
    let hid = products::page(&pool, t, &q("", domain::ProductFilter::Hidden, 0), 24)
        .await
        .unwrap();
    assert_eq!(hid.total, 1);
    // Los números salen de los mínimos.
    let stats = domain::ProductStats::from_picks(&products::picks(&pool, t).await.unwrap());
    assert_eq!((stats.total, stats.hidden, stats.visible), (34, 1, 33));
    assert_eq!(stats.tags[0].tag, "verano");
    assert_eq!(stats.tags[0].products, 30);
}
