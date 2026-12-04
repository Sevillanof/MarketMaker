//! Las unidades y los usos de cupón de los pedidos: el único lugar donde se
//! descuentan y se devuelven. `orders` solo decide *cuándo* (al crear, al
//! cobrar, al cancelar); acá está *cómo* (productos simples o con color y
//! talle, con la fila bloqueada hasta el final de la transacción).

use crate::orders::ShortItem;
use domain::OrderItem;
use sqlx::PgConnection;
use uuid::Uuid;

/// Un producto al que no le alcanzan las unidades que se piden.
pub(crate) struct Short {
    pub name: String,
    pub left: u32,
}

/// El cupón cuenta un uso al guardar el pedido; un intento de pago online
/// (`attempt`) solo revisa que siga sirviendo. `false` si ya no sirve.
pub(crate) async fn coupon_reserve(
    tx: &mut PgConnection,
    tenant: Uuid,
    code: &str,
    attempt: bool,
) -> sqlx::Result<bool> {
    let sql = if attempt {
        "SELECT 1 FROM coupons WHERE tenant_id = $1 AND code = $2 AND active
         AND (max_uses IS NULL OR uses < max_uses)"
    } else {
        "UPDATE coupons SET uses = uses + 1 WHERE tenant_id = $1 AND code = $2 AND active
         AND (max_uses IS NULL OR uses < max_uses)"
    };
    let r = sqlx::query(sql)
        .bind(tenant)
        .bind(code)
        .execute(&mut *tx)
        .await?;
    Ok(r.rows_affected() > 0)
}

/// Cuenta el uso del cupón de un pedido que recién se pagó (aunque justo se
/// haya acabado: el pago ya está hecho).
pub(crate) async fn coupon_use_of_order(
    tx: &mut PgConnection,
    tenant: Uuid,
    order: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE coupons SET uses = uses + 1
         WHERE tenant_id = $1 AND code = (SELECT coupon_code FROM orders WHERE tenant_id = $1 AND id = $2)",
    )
    .bind(tenant)
    .bind(order)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Devuelve (`back`) o vuelve a tomar el uso de un cupón al cancelar o reabrir.
pub(crate) async fn coupon_give_back(
    tx: &mut PgConnection,
    tenant: Uuid,
    code: &str,
    back: bool,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE coupons SET uses = GREATEST(uses + $3, 0) WHERE tenant_id = $1 AND code = $2")
        .bind(tenant)
        .bind(code)
        .bind(if back { -1 } else { 1 })
        .execute(&mut *tx)
        .await?;
    Ok(())
}

/// Reserva las unidades de `item` al crear el pedido: solo baja si alcanza.
/// Con `attempt` (pago online sin aprobar) solo revisa. La fila queda
/// bloqueada hasta el final, así dos compras a la vez no se llevan la misma
/// unidad.
pub(crate) async fn reserve(
    tx: &mut PgConnection,
    tenant: Uuid,
    item: &OrderItem,
    attempt: bool,
) -> sqlx::Result<Result<(), Short>> {
    let Ok(product) = Uuid::parse_str(&item.product_id) else {
        return Ok(Ok(()));
    };
    if item.is_variant() {
        return Ok(
            match move_variant(tx, tenant, product, item, -i64::from(item.qty), true, attempt)
                .await?
            {
                Ok(()) => Ok(()),
                Err(left) => Err(Short {
                    name: item.name.clone(),
                    left,
                }),
            },
        );
    }
    let done = if attempt {
        sqlx::query(
            "SELECT 1 FROM products
             WHERE tenant_id = $1 AND id = $2 AND (stock IS NULL OR stock >= $3)",
        )
    } else {
        sqlx::query(
            "UPDATE products SET stock = stock - $3
             WHERE tenant_id = $1 AND id = $2 AND stock IS NOT NULL AND stock >= $3",
        )
    }
    .bind(tenant)
    .bind(product)
    .bind(item.qty as i32)
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() == 0 {
        let left: Option<Option<i32>> =
            sqlx::query_scalar("SELECT stock FROM products WHERE tenant_id = $1 AND id = $2")
                .bind(tenant)
                .bind(product)
                .fetch_optional(&mut *tx)
                .await?;
        if let Some(Some(left)) = left {
            return Ok(Err(Short {
                name: item.name.clone(),
                left: left.max(0) as u32,
            }));
        }
    }
    Ok(Ok(()))
}

/// Descuenta las unidades de `item` de un pedido que se acaba de cobrar, sin
/// bajar de 0 (el pago ya está hecho). Si no alcanzaban, lo anota en `short`.
pub(crate) async fn take_paid(
    tx: &mut PgConnection,
    tenant: Uuid,
    item: &OrderItem,
    short: &mut Vec<ShortItem>,
) -> sqlx::Result<()> {
    let Ok(product) = Uuid::parse_str(&item.product_id) else {
        return Ok(());
    };
    if item.is_variant() {
        // Primero mira si alcanza (sin tocar nada) y después descuenta.
        if let Err(left) =
            move_variant(tx, tenant, product, item, -i64::from(item.qty), true, true).await?
        {
            short.push(ShortItem {
                name: item.name.clone(),
                sold: item.qty,
                had: left,
            });
        }
        _ = move_variant(tx, tenant, product, item, -i64::from(item.qty), false, false).await?;
        return Ok(());
    }
    let had: Option<Option<i32>> = sqlx::query_scalar(
        "SELECT stock FROM products WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant)
    .bind(product)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(Some(had)) = had {
        let had = had.max(0) as u32;
        if had < item.qty {
            short.push(ShortItem {
                name: item.name.clone(),
                sold: item.qty,
                had,
            });
        }
    }
    sqlx::query(
        "UPDATE products SET stock = GREATEST(stock - $3, 0)
         WHERE tenant_id = $1 AND id = $2 AND stock IS NOT NULL",
    )
    .bind(tenant)
    .bind(product)
    .bind(item.qty as i32)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Devuelve (`back`) o vuelve a descontar las unidades de `item` al cancelar
/// o reabrir un pedido.
pub(crate) async fn give_back(
    tx: &mut PgConnection,
    tenant: Uuid,
    item: &OrderItem,
    back: bool,
) -> sqlx::Result<()> {
    let Ok(product) = Uuid::parse_str(&item.product_id) else {
        return Ok(());
    };
    let sign: i32 = if back { 1 } else { -1 };
    if item.is_variant() {
        let delta = i64::from(sign) * i64::from(item.qty);
        _ = move_variant(tx, tenant, product, item, delta, false, false).await?;
        return Ok(());
    }
    sqlx::query(
        "UPDATE products SET stock = GREATEST(stock + $3, 0)
         WHERE tenant_id = $1 AND id = $2 AND stock IS NOT NULL",
    )
    .bind(tenant)
    .bind(product)
    .bind(sign * item.qty as i32)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// Suma `delta` unidades (negativo: resta) a la combinación de color y
/// talle de `item`, y deja el stock del producto en la suma. Con `strict`,
/// si no alcanzan no cambia nada y devuelve las que quedan; con `check`,
/// solo revisa. Una combinación que el dueño ya borró se ignora. La fila
/// queda bloqueada hasta el final de la transacción.
async fn move_variant(
    tx: &mut sqlx::PgConnection,
    tenant: Uuid,
    product: Uuid,
    item: &OrderItem,
    delta: i64,
    strict: bool,
    check: bool,
) -> sqlx::Result<Result<(), u32>> {
    let row: Option<sqlx::types::Json<domain::Variants>> = sqlx::query_scalar(
        "SELECT variants FROM products WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant)
    .bind(product)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(sqlx::types::Json(mut v)) = row else {
        return Ok(Ok(()));
    };
    if !v.has(&item.color, &item.size) {
        return Ok(Ok(()));
    }
    let left = v.qty(&item.color, &item.size);
    if strict && i64::from(left) + delta < 0 {
        return Ok(Err(left));
    }
    if check {
        return Ok(Ok(()));
    }
    let now = (i64::from(left) + delta).clamp(0, i64::from(u32::MAX)) as u32;
    v.set_qty(&item.color, &item.size, now);
    sqlx::query("UPDATE products SET variants = $3, stock = $4 WHERE tenant_id = $1 AND id = $2")
        .bind(tenant)
        .bind(product)
        .bind(sqlx::types::Json(&v))
        .bind(v.total() as i32)
        .execute(&mut *tx)
        .await?;
    Ok(Ok(()))
}
