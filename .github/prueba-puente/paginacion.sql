-- Datos para comparar antes/después de paginar: 60 productos y 64 pedidos en la tienda «prueba».
WITH t AS (SELECT id FROM tenants WHERE slug = 'prueba')
INSERT INTO products (tenant_id, name, price_cents, image_url, visible, in_stock, stock, category, tags)
SELECT t.id,
       (ARRAY['Taza','Remera','Mochila','Gorra','Cuaderno','Termo','Mate','Buzo'])[1 + n % 8] || ' modelo ' || n,
       (50 + (n * 37) % 400) * 100, '', n % 11 <> 0, n % 13 <> 0, CASE WHEN n % 7 = 0 THEN 2 ELSE NULL END,
       (ARRAY['Ropa','Hogar','Accesorios'])[1 + n % 3], ARRAY['nuevo']
FROM t, generate_series(1, 60) n;

WITH t AS (SELECT id FROM tenants WHERE slug = 'prueba')
INSERT INTO orders (tenant_id, number, status, customer_name, email, phone, delivery, city, items, subtotal_cents, shipping_cents, total_cents, created_at)
SELECT t.id, 1000 + n,
       CASE WHEN n % 16 = 0 THEN 'cancelled' WHEN n % 16 < 9 THEN 'new' WHEN n % 16 < 14 THEN 'paid' WHEN n % 16 = 14 THEN 'shipped' ELSE 'delivered' END,
       (ARRAY['Lucía Gómez','Martín Pérez','Sofía Ruiz','Diego Sosa'])[1 + n % 4], 'cliente' || n || '@correo.com', '1155' || (100000 + n),
       'pickup', '', jsonb_build_array(jsonb_build_object('product_id', gen_random_uuid()::text, 'name', 'Taza', 'image_url', '', 'unit_cents', 300000, 'qty', 1 + n % 3)),
       300000 * (1 + n % 3), 0, 300000 * (1 + n % 3), now() - (n || ' hours')::interval
FROM t, generate_series(1, 64) n;
