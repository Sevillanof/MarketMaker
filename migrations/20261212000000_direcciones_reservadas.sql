-- Una dirección de tienda borrada o cambiada queda reservada 90 días, para
-- que otra persona no la tome y los enlaces viejos (emails de pedidos) no
-- lleven a una tienda ajena. Solo quien la tenía puede volver a usarla.
CREATE TABLE reserved_slugs (
    slug text PRIMARY KEY,
    owner_id uuid,
    until timestamptz NOT NULL
);
