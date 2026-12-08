-- Los productos de una tienda se buscan siempre por tienda: sin este índice
-- la base recorría los de todas las tiendas.
CREATE INDEX IF NOT EXISTS products_tenant_idx ON products (tenant_id);
