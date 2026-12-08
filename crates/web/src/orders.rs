//! Pedidos de una tienda, en la plataforma (`/tienda/:slug/pedidos`): un
//! tablero con una columna por estado. Se mueven arrastrando o con "Mover a…"
//! (que también anda con teclado), y al tocar uno se abre su detalle.

use crate::products::{error_text, slug_param, SignInFirst};
use domain::{ColumnPage, Delivery, Order, OrderColumn, OrderFilter, OrderStatus, OrdersBoard};
use leptos::prelude::*;
use ui::{format_price, Image};

/// Nombre de la tienda `slug` y la primera página de cada columna de sus
/// pedidos. `None` si no entró.
#[server]
pub async fn store_orders(slug: String) -> Result<Option<(String, OrdersBoard)>, ServerFnError> {
    use crate::server::{internal, pool};
    let Some(tenant) = crate::products::server::owned_store_min(&slug, "admin").await? else {
        return Ok(None);
    };
    let board = db::orders::board(&pool()?, tenant.id, &OrderFilter::default())
        .await
        .map_err(internal)?;
    Ok(Some((tenant.name, board)))
}

/// El tablero con el buscador y las fechas ya aplicados (los resuelve la base).
#[server(input = leptos::server_fn::codec::Json)]
pub async fn filter_orders(
    slug: String,
    filter: OrderFilter,
) -> Result<OrdersBoard, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = crate::products::server::require_store_min(&slug, "admin").await?;
    db::orders::board(&pool()?, tenant.id, &filter)
        .await
        .map_err(internal)
}

/// «Ver más» de una columna (`None`: cancelados): los pedidos anteriores a `after`.
#[server(input = leptos::server_fn::codec::Json)]
pub async fn orders_more(
    slug: String,
    filter: OrderFilter,
    column: Option<OrderColumn>,
    after: domain::OrderCursor,
) -> Result<ColumnPage, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = crate::products::server::require_store_min(&slug, "admin").await?;
    db::orders::column_page(
        &pool()?,
        tenant.id,
        column,
        &filter,
        Some(&after),
        domain::ORDERS_PER_COLUMN,
    )
    .await
    .map_err(internal)
}

/// Todos los pedidos que cumplen el filtro, para «Exportar planilla».
#[server(input = leptos::server_fn::codec::Json)]
pub async fn export_orders(slug: String, filter: OrderFilter) -> Result<Vec<Order>, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = crate::products::server::require_store_min(&slug, "admin").await?;
    db::orders::export(&pool()?, tenant.id, &filter)
        .await
        .map_err(internal)
}

/// El pedido con ese número (al abrirlo desde la campana si no está en la primera página).
#[server]
pub async fn order_by_number(slug: String, number: i32) -> Result<Option<Order>, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = crate::products::server::require_store_min(&slug, "admin").await?;
    db::orders::by_number(&pool()?, tenant.id, number)
        .await
        .map_err(internal)
}

/// Mueve un pedido. Si queda pagado y va por Andreani, crea el envío y
/// devuelve el pedido como quedó.
#[server(input = leptos::server_fn::codec::Json)]
pub async fn move_order(
    slug: String,
    id: String,
    status: OrderStatus,
) -> Result<Option<Order>, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = crate::products::server::require_store_min(&slug, "admin").await?;
    let id = uuid::Uuid::parse_str(&id).map_err(|_| ServerFnError::new("Ese pedido no existe."))?;
    let pool = pool()?;
    let before = db::orders::get(&pool, tenant.id, id)
        .await
        .map_err(internal)?;
    if !db::orders::set_status(&pool, tenant.id, id, status)
        .await
        .map_err(internal)?
    {
        return Err(ServerFnError::new("Ese pedido no existe."));
    }
    if let Some(o) = before {
        tell_buyer(&pool, tenant.id, &tenant.name, &slug, o, status).await;
    }
    if status == OrderStatus::Paid {
        return Ok(crate::shipments::ship_order(&pool, tenant.id, id).await);
    }
    Ok(None)
}

/// Le avisa al comprador cuando su pedido avanza: pago confirmado, enviado o
/// listo para retirar. Solo hacia adelante, y nunca dos veces por lo mismo
/// (si el dueño lo vuelve atrás y lo adelanta, no se repite). Los envíos de
/// Andreani mandan su propio email con el seguimiento.
#[cfg(feature = "ssr")]
async fn tell_buyer(
    pool: &db::Pool,
    tenant: uuid::Uuid,
    store_name: &str,
    slug: &str,
    o: Order,
    to: OrderStatus,
) {
    use crate::email::BuyerUpdate;
    let from = o.status;
    // Lo canceló la tienda: el comprador se entera con el motivo y cómo
    // escribirle (antes no le llegaba nada).
    if to == OrderStatus::Cancelled {
        if from != OrderStatus::Cancelled {
            crate::email::tell_cancelled(
                pool,
                tenant,
                o,
                crate::email::BuyerNotice::CancelledByStore,
            )
            .await;
        }
        return;
    }
    let unpaid = matches!(from, OrderStatus::New | OrderStatus::PendingPayment);
    let what = match to {
        OrderStatus::Paid if unpaid => BuyerUpdate::Paid,
        OrderStatus::Shipped if from != OrderStatus::Delivered && from != OrderStatus::Shipped => {
            match o.delivery {
                Delivery::Pickup => BuyerUpdate::ReadyForPickup,
                Delivery::Shipping => BuyerUpdate::Shipped,
                Delivery::Andreani(_) => return,
            }
        }
        _ => return,
    };
    if !db::orders::note_buyer_update(pool, tenant, &o.id, what.key())
        .await
        .unwrap_or(false)
    {
        return;
    }
    let d = db::orders::delivery(pool, tenant).await.unwrap_or_default();
    let whatsapp = db::auth::store_info(pool, tenant)
        .await
        .map(|i| i.whatsapp)
        .unwrap_or_default();
    crate::email::send_for_store(
        pool,
        tenant,
        crate::email::update_to_buyer(what, store_name, slug, &o, &d, &whatsapp),
    );
}

/// "Reintentar": vuelve a crear en Andreani el envío que falló.
#[server]
pub async fn retry_shipment(slug: String, id: String) -> Result<Option<Order>, ServerFnError> {
    let tenant = crate::products::server::require_store_min(&slug, "admin").await?;
    let id = uuid::Uuid::parse_str(&id).map_err(|_| ServerFnError::new("Ese pedido no existe."))?;
    Ok(crate::shipments::ship_order(&crate::server::pool()?, tenant.id, id).await)
}

/// Pregunta a Andreani cómo va el envío de un pedido (al abrirlo).
#[server]
pub async fn refresh_shipment(slug: String, id: String) -> Result<Option<Order>, ServerFnError> {
    use crate::server::{internal, pool};
    let tenant = crate::products::server::require_store_min(&slug, "admin").await?;
    let id = uuid::Uuid::parse_str(&id).map_err(|_| ServerFnError::new("Ese pedido no existe."))?;
    let pool = pool()?;
    let Some(o) = db::orders::get(&pool, tenant.id, id)
        .await
        .map_err(internal)?
    else {
        return Ok(None);
    };
    if crate::shipments::refresh(&pool, tenant.id, std::slice::from_ref(&o)).await == 0 {
        return Ok(None);
    }
    db::orders::get(&pool, tenant.id, id)
        .await
        .map_err(internal)
}

/// `/tienda/:slug/pedidos`.
#[component]
pub fn OrdersPage() -> impl IntoView {
    if matches!(crate::site::current_site(), domain::Site::Store(_)) {
        return view! { <crate::Home/> }.into_any();
    }
    let slug = slug_param();
    let data = Resource::new(move || slug.get(), store_orders);
    view! {
        <leptos_meta::Title text="Pedidos · MarketMaker"/>
            <div class="flex w-full max-w-[1440px] flex-col gap-5 px-8 py-8 max-sm:gap-4 max-sm:px-4 max-sm:py-5">
                <Suspense fallback=|| view! { <ui::PanelSkeleton kind=ui::PanelSkeletonKind::Board/> }>
                    {move || Suspend::new(async move {
                        match data.await {
                            Ok(Some((_, board))) => view! { <Board slug=slug.get_untracked() board/> }.into_any(),
                            Ok(None) => view! { <SignInFirst back=format!("/tienda/{}/pedidos", slug.get_untracked())/> }.into_any(),
                            Err(e) => view! { <div role="alert" class="alert alert-error">{error_text(&e)}</div> }.into_any(),
                        }
                    })}
                </Suspense>
            </div>
    }
    .into_any()
}

/// Lo que comparten las piezas del tablero.
#[derive(Clone, Copy)]
struct BoardCtx {
    orders: RwSignal<Vec<Order>>,
    /// El pedido abierto en el costado.
    open: RwSignal<Option<String>>,
    /// El que se está arrastrando.
    dragging: RwSignal<Option<String>>,
    problem: RwSignal<Option<String>>,
    slug: StoredValue<String>,
    /// Pedidos cuyo envío ya se preguntó a Andreani en esta visita.
    refreshed: StoredValue<Vec<String>>,
    /// Movida que espera confirmación (arrastrar o "Mover a…").
    asking: RwSignal<Option<(String, OrderStatus)>>,
    /// Buscador: número, nombre, email o teléfono (lo resuelve el servidor).
    query: RwSignal<String>,
    /// Solo los de los últimos N días (`None`: todos).
    days: RwSignal<Option<u32>>,
    /// Cuántos pedidos hay en cada columna (ver [`col_idx`]), con el buscador y las fechas.
    totals: RwSignal<[usize; 5]>,
    /// Dónde seguir con «Ver más» en cada columna: el último que mandó el servidor.
    cursors: StoredValue<[Option<domain::OrderCursor>; 5]>,
    /// Columnas que están pidiendo más pedidos.
    loading_more: RwSignal<[bool; 5]>,
    /// Sube con cada pedido al servidor para descartar respuestas viejas.
    seq: StoredValue<u32>,
}

/// Lugar de cada columna en `totals` y `cursors`; los cancelados van al final.
fn col_idx(c: Option<OrderColumn>) -> usize {
    match c {
        Some(OrderColumn::AwaitingPayment) => 0,
        Some(OrderColumn::ToPrepare) => 1,
        Some(OrderColumn::Shipped) => 2,
        Some(OrderColumn::Delivered) => 3,
        None => 4,
    }
}

impl BoardCtx {
    /// El buscador y las fechas de ahora.
    fn filter(&self) -> OrderFilter {
        OrderFilter {
            query: self.query.get_untracked(),
            days: self.days.get_untracked(),
        }
    }

    /// Reemplaza lo que se ve por un tablero nuevo del servidor (sin perder el
    /// pedido abierto a un costado).
    fn load(self, board: OrdersBoard) {
        let open = self.open.get_untracked();
        let kept = open.and_then(|id| {
            self.orders
                .with_untracked(|os| os.iter().find(|o| o.id == id).cloned())
        });
        let mut all = Vec::new();
        let mut totals = [0; 5];
        let mut cursors: [Option<domain::OrderCursor>; 5] = Default::default();
        for page in board.columns {
            let i = col_idx(page.column);
            totals[i] = page.total;
            cursors[i] = page.orders.last().map(|o| (o.created_at.clone(), o.number));
            all.extend(page.orders);
        }
        if let Some(o) = kept.filter(|k| all.iter().all(|o| o.id != k.id)) {
            all.push(o);
        }
        self.orders.set(all);
        self.totals.set(totals);
        self.cursors.set_value(cursors);
    }

    /// Suma la página que llegó con «Ver más» (sin repetir pedidos).
    fn append(self, page: ColumnPage) {
        let i = col_idx(page.column);
        self.totals.update(|t| t[i] = page.total);
        if let Some(last) = page.orders.last() {
            let cursor = (last.created_at.clone(), last.number);
            self.cursors.update_value(|c| c[i] = Some(cursor));
        }
        self.orders.update(|os| {
            for o in page.orders {
                if os.iter().all(|x| x.id != o.id) {
                    os.push(o);
                }
            }
        });
    }

    /// Un pedido pasó de `from` a `to`: corre el número de cada columna.
    fn shift(self, from: OrderStatus, to: OrderStatus) {
        let (a, b) = (col_idx(OrderColumn::of(from)), col_idx(OrderColumn::of(to)));
        if a != b {
            self.totals.update(|t| {
                t[a] = t[a].saturating_sub(1);
                t[b] += 1;
            });
        }
    }

    /// Pide al servidor el tablero con el buscador y las fechas de ahora.
    /// `wait` espera un instante (al escribir) para no pedir una vez por letra.
    fn refilter(self, wait: bool) {
        self.seq.update_value(|n| *n += 1);
        let mine = self.seq.get_value();
        let run = move || {
            if self.seq.get_value() != mine {
                return;
            }
            let slug = self.slug.get_value();
            let filter = self.filter();
            leptos::task::spawn_local(async move {
                if let Ok(board) = filter_orders(slug, filter).await {
                    if self.seq.get_value() == mine {
                        self.load(board);
                    }
                }
            });
        };
        if wait {
            set_timeout(run, std::time::Duration::from_millis(250));
        } else {
            run();
        }
    }

    /// «Ver más» de una columna.
    fn more(self, column: Option<OrderColumn>) {
        let i = col_idx(column);
        let Some(after) = self.cursors.with_value(|c| c[i].clone()) else {
            return;
        };
        if self.loading_more.with_untracked(|l| l[i]) {
            return;
        }
        self.loading_more.update(|l| l[i] = true);
        let slug = self.slug.get_value();
        let filter = self.filter();
        let mine = self.seq.get_value();
        leptos::task::spawn_local(async move {
            let r = orders_more(slug, filter, column, after).await;
            self.loading_more.update(|l| l[i] = false);
            match r {
                Ok(page) if self.seq.get_value() == mine => self.append(page),
                Ok(_) => {}
                Err(e) => self.problem.set(Some(error_text(&e))),
            }
        });
    }

    /// Los pedidos cargados de una columna, el más nuevo primero.
    fn in_column(&self, column: Option<OrderColumn>) -> Vec<Order> {
        let mut v = self.orders.with(|os| {
            os.iter()
                .filter(|o| OrderColumn::of(o.status) == column)
                .cloned()
                .collect::<Vec<_>>()
        });
        v.sort_by(|a, b| (b.created_at.as_str(), b.number).cmp(&(a.created_at.as_str(), a.number)));
        v
    }

    /// Reemplaza un pedido por cómo quedó en el servidor.
    fn replace(self, o: Order) {
        self.orders.update(|os| {
            if let Some(x) = os.iter_mut().find(|x| x.id == o.id) {
                *x = o;
            }
        });
    }

    fn status_of(&self, id: &str) -> Option<OrderStatus> {
        self.orders
            .with_untracked(|os| os.iter().find(|o| o.id == id).map(|o| o.status))
    }

    /// Arrastrar o "Mover a…": antes pregunta, porque mover un pedido puede
    /// mandarle un email al comprador (un arrastre por error no se deshace).
    fn ask_status(self, id: String, status: OrderStatus) {
        let Some(before) = self.status_of(&id) else {
            return;
        };
        if before == status
            || (OrderColumn::of(before).is_some()
                && OrderColumn::of(before) == OrderColumn::of(status))
        {
            return;
        }
        self.asking.set(Some((id, status)));
    }

    /// Mueve el pedido enseguida en pantalla y lo guarda; si falla, vuelve.
    fn set_status(self, id: String, status: OrderStatus) {
        let Some(before) = self.status_of(&id) else {
            return;
        };
        if before == status
            || (OrderColumn::of(before).is_some()
                && OrderColumn::of(before) == OrderColumn::of(status))
        {
            return;
        }
        let id_set = id.clone();
        let set = move |s: OrderStatus| {
            let old = self
                .orders
                .with_untracked(|os| os.iter().find(|o| o.id == id_set).map(|o| o.status));
            self.orders.update(|os| {
                if let Some(o) = os.iter_mut().find(|o| o.id == id_set) {
                    o.status = s;
                }
            });
            if let Some(old) = old {
                self.shift(old, s);
            }
        };
        set(status);
        self.problem.set(None);
        let number = self
            .orders
            .with_untracked(|os| os.iter().find(|o| o.id == id).map(|o| o.number))
            .unwrap_or_default();
        let place = match OrderColumn::of(status) {
            Some(c) => c.title().to_string(),
            None => "Cancelados".to_string(),
        };
        let notifier = ui::use_notifier();
        let notice = notifier.success(format!("Pedido #{number} movido a {place}"), "");
        let id2 = id.clone();
        let slug = self.slug.get_value();
        leptos::task::spawn_local(async move {
            match move_order(slug, id2, status).await {
                Ok(Some(o)) => self.replace(o),
                Ok(None) => {}
                Err(e) => {
                    set(before);
                    notifier.dismiss_now(notice);
                    self.problem.set(Some(format!(
                        "No pudimos mover el pedido #{number}. {}",
                        error_text(&e)
                    )));
                }
            }
        });
    }
}

#[component]
fn Board(slug: String, board: OrdersBoard) -> impl IntoView {
    // Desde la campana: `?pedido=1004` abre ese pedido y su columna.
    let wanted_number = leptos_router::hooks::use_query_map()
        .with_untracked(|q| q.get("pedido"))
        .and_then(|v| v.parse::<i32>().ok());
    let wanted = wanted_number
        .and_then(|n| {
            board
                .columns
                .iter()
                .flat_map(|c| &c.orders)
                .find(|o| o.number == n)
        })
        .map(|o| (o.id.clone(), OrderColumn::of(o.status)));
    let empty = board.total() == 0;
    let wanted_missing = wanted.is_none();
    let ctx = BoardCtx {
        orders: RwSignal::new(Vec::new()),
        open: RwSignal::new(wanted.as_ref().map(|(id, _)| id.clone())),
        dragging: RwSignal::new(None),
        problem: RwSignal::new(None),
        slug: StoredValue::new(slug.clone()),
        refreshed: StoredValue::new(Vec::new()),
        asking: RwSignal::new(None),
        query: RwSignal::new(String::new()),
        days: RwSignal::new(None),
        totals: RwSignal::new([0; 5]),
        cursors: StoredValue::new(Default::default()),
        loading_more: RwSignal::new([false; 5]),
        seq: StoredValue::new(0),
    };
    ctx.load(board);
    let show_cancelled = RwSignal::new(false);
    // Teléfono: se ve una columna por vez, elegida arriba (por defecto, lo que
    // hay que preparar).
    let tab = RwSignal::new(
        wanted
            .and_then(|(_, c)| c)
            .unwrap_or(OrderColumn::ToPrepare),
    );
    // El pedido de la campana puede no estar en la primera página: se pide aparte.
    if let (Some(n), true) = (wanted_number, wanted_missing) {
        Effect::new(move |done: Option<()>| {
            if done.is_some() {
                return;
            }
            leptos::task::spawn_local(async move {
                if let Ok(Some(o)) = order_by_number(ctx.slug.get_value(), n).await {
                    tab.set(OrderColumn::of(o.status).unwrap_or(OrderColumn::ToPrepare));
                    ctx.open.set(Some(o.id.clone()));
                    ctx.orders.update(|os| {
                        if os.iter().all(|x| x.id != o.id) {
                            os.push(o);
                        }
                    });
                }
            });
        });
    }
    // Buscador y fechas: el servidor devuelve el tablero ya filtrado.
    Effect::new(move |prev: Option<(String, Option<u32>)>| {
        let now = (ctx.query.get(), ctx.days.get());
        match prev {
            None => {}
            Some(before) if before != now => ctx.refilter(before.0 != now.0),
            Some(_) => {}
        }
        now
    });
    let cancelled = Memo::new(move |_| ctx.in_column(None));
    view! {
        <div class="flex flex-wrap items-center gap-3">
            <div class="grow">
                <h1 class="text-3xl font-bold max-sm:text-2xl">"Pedidos"</h1>
                <p class="text-sm text-base-content/70 max-sm:hidden">"Arrastrá un pedido a otra columna o usá \"Mover a…\"."</p>
                <p class="text-sm text-base-content/70 sm:hidden">"Tocá un pedido para ver el detalle."</p>
            </div>
        </div>
        {(!empty).then(|| view! { <BoardTools ctx/> })}
        {move || ctx.problem.get().map(|e| view! { <div role="alert" class="alert alert-error text-sm">{e}</div> })}
        {empty.then(|| view! {
            <div class="card bg-base-100 shadow-sm"><div class="card-body items-start">
                <h2 class="card-title">"Todavía no tenés pedidos"</h2>
                <p>"Con Mercado Pago, el pedido aparece acá, en \"Para preparar\", cuando se aprueba el pago. Con transferencia o a coordinar, aparece en \"Esperando pago\" hasta que toques \"Ya me pagó\"."</p>
            </div></div>
        })}
        <div class="-mx-4 flex gap-2 overflow-x-auto px-4 pb-1 sm:hidden" role="group" aria-label="Estado de los pedidos">
            {OrderColumn::ALL.into_iter().map(|c| {
                let n = Memo::new(move |_| ctx.totals.with(|t| t[col_idx(Some(c))]));
                view! {
                    <button type="button" class="btn btn-sm h-10 shrink-0 rounded-full px-4"
                        class:btn-primary=move || tab.get() == c
                        aria-pressed=move || (tab.get() == c).to_string()
                        on:click=move |_| tab.set(c)>
                        {c.title()}" "{move || n.get()}
                    </button>
                }
            }).collect_view()}
        </div>
        <div class="grid grid-cols-2 items-start gap-4 max-sm:grid-cols-1 min-[1180px]:grid-cols-4">
            {OrderColumn::ALL.into_iter().map(|c| view! { <Column ctx column=c tab/> }).collect_view()}
        </div>
        {move || (ctx.totals.with(|t| t[4]) > 0).then(|| view! {
            <div>
                <button class="btn btn-ghost btn-sm" aria-expanded=move || show_cancelled.get().to_string()
                    on:click=move |_| show_cancelled.update(|v| *v = !*v)>
                    {move || format!("{} cancelados ({})", if show_cancelled.get() { "Ocultar" } else { "Ver" }, ctx.totals.with(|t| t[4]))}
                </button>
                <Show when=move || show_cancelled.get()>
                    <ul class="mt-2 grid grid-cols-4 gap-3 max-sm:grid-cols-1" aria-label="Pedidos cancelados">
                        <For each=move || cancelled.get() key=|o| o.id.clone() let:o>
                            <li><OrderCard ctx order=o/></li>
                        </For>
                    </ul>
                    <MoreButton ctx column=None/>
                </Show>
            </div>
        })}
        <OrderDrawer ctx/>
        <ConfirmMove ctx/>
    }
}

/// Buscador y menú ⋯ (fechas y exportar) arriba del tablero.
#[component]
fn BoardTools(ctx: BoardCtx) -> impl IntoView {
    let close = move |ev: leptos::ev::MouseEvent| {
        use leptos::wasm_bindgen::JsCast;
        if let Some(d) = ev
            .target()
            .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
            .and_then(|e| e.closest("details").ok().flatten())
        {
            _ = d.remove_attribute("open");
        }
    };
    let ranges: [(Option<u32>, &'static str); 4] = [
        (None, "Todas las fechas"),
        (Some(7), "Últimos 7 días"),
        (Some(30), "Últimos 30 días"),
        (Some(90), "Últimos 3 meses"),
    ];
    view! {
        <div class="flex items-center gap-2">
            <label class="input grow sm:max-w-md max-sm:h-12">
                <span class="text-base-content/50" aria-hidden="true">"⌕"</span>
                <input type="search" placeholder="Número, nombre o email" aria-label="Buscar pedido"
                    prop:value=move || ctx.query.get()
                    on:input=move |ev| ctx.query.set(event_target_value(&ev))/>
            </label>
            {move || ctx.days.get().map(|n| view! {
                <button type="button" class="badge badge-soft badge-primary gap-1 max-sm:hidden" on:click=move |_| ctx.days.set(None)
                    aria-label="Quitar el filtro de fechas">
                    {format!("Últimos {n} días")}" ✕"
                </button>
            })}
            <details class="dropdown dropdown-end">
                <summary class="btn btn-square list-none max-sm:size-12" aria-label="Fechas y exportar">
                    <svg class="h-4 w-4" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="19" cy="12" r="1.8"/></svg>
                </summary>
                <ul class="menu dropdown-content z-20 w-56 rounded-box bg-base-100 p-2 shadow-lg">
                    <li class="menu-title !text-base-content/70">"Fechas"</li>
                    {ranges.into_iter().map(|(n, label)| view! {
                        <li><button type="button" class:menu-active=move || ctx.days.get() == n
                            on:click=move |ev| { close(ev); ctx.days.set(n); }>{label}</button></li>
                    }).collect_view()}
                    <li class="mt-1 border-t border-base-200 pt-1"><button type="button"
                        on:click=move |ev| { close(ev); export_csv(ctx); }>"Exportar planilla"</button></li>
                </ul>
            </details>
        </div>
    }
}

/// Baja una planilla (CSV que abre Excel) con los pedidos que se ven.
fn export_csv(ctx: BoardCtx) {
    let slug = ctx.slug.get_value();
    let filter = ctx.filter();
    leptos::task::spawn_local(async move {
        match export_orders(slug, filter).await {
            Ok(rows) => download_csv(&rows),
            Err(e) => ctx.problem.set(Some(error_text(&e))),
        }
    });
}

/// Arma la planilla con `rows` y la baja.
fn download_csv(rows: &[Order]) {
    let cell = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut csv = String::from(
        "\u{feff}Pedido;Fecha;Estado;Cliente;Email;Teléfono;Entrega;Dirección;Productos;Total\r\n",
    );
    for o in rows {
        let items = o
            .items
            .iter()
            .map(|i| format!("{} × {}", i.qty, i.name))
            .collect::<Vec<_>>()
            .join(", ");
        let place = OrderColumn::of(o.status).map_or("Cancelado", OrderColumn::title);
        let total = format!("{},{:02}", o.total_cents / 100, o.total_cents % 100);
        csv.push_str(
            &[
                o.number.to_string(),
                domain::order_time_ar(&o.created_at),
                place.to_string(),
                o.customer_name.clone(),
                o.email.clone(),
                o.phone.clone(),
                where_short(o),
                o.destination().unwrap_or_default(),
                items,
                total,
            ]
            .iter()
            .map(|c| cell(c))
            .collect::<Vec<_>>()
            .join(";"),
        );
        csv.push_str("\r\n");
    }
    #[cfg(feature = "hydrate")]
    {
        use leptos::wasm_bindgen::JsCast;
        let href = format!(
            "data:text/csv;charset=utf-8,{}",
            String::from(js_sys::encode_uri_component(&csv))
        );
        if let Some(a) = leptos::web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.create_element("a").ok())
            .and_then(|a| a.dyn_into::<leptos::web_sys::HtmlElement>().ok())
        {
            _ = a.set_attribute("href", &href);
            _ = a.set_attribute("download", "pedidos.csv");
            a.click();
        }
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = csv;
}

/// Qué le pasa al comprador si el pedido pasa de `from` a `to` (lo mismo que
/// decide `tell_buyer` en el servidor).
fn move_effect(o: &Order, to: OrderStatus) -> Option<&'static str> {
    let from = o.status;
    let unpaid = matches!(from, OrderStatus::New | OrderStatus::PendingPayment);
    match to {
        OrderStatus::Paid if unpaid => Some("Le avisamos por email que recibiste el pago."),
        OrderStatus::Shipped if from != OrderStatus::Delivered && from != OrderStatus::Shipped => {
            match o.delivery {
                Delivery::Pickup => Some("Le avisamos por email que puede pasar a retirarlo."),
                Delivery::Shipping => Some("Le avisamos por email que está en camino."),
                Delivery::Andreani(_) => None,
            }
        }
        OrderStatus::New if !unpaid => Some("Vuelve a figurar como no pagado."),
        _ => None,
    }
}

/// "¿Pasar #1004 a Enviados?": confirma una movida antes de guardarla.
#[component]
fn ConfirmMove(ctx: BoardCtx) -> impl IntoView {
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let info = Memo::new(move |_| {
        let (id, to) = ctx.asking.get()?;
        let o = ctx
            .orders
            .with_untracked(|os| os.iter().find(|o| o.id == id).cloned())?;
        let place = OrderColumn::of(to).map_or("Cancelados", OrderColumn::title);
        let first = o
            .customer_name
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string();
        let effect = move_effect(&o, to).map(|e| {
            if first.is_empty() || !e.starts_with("Le avisamos") {
                e.to_string()
            } else {
                e.replacen("Le avisamos", &format!("Le avisamos a {first}"), 1)
            }
        });
        Some((format!("¿Pasar #{} a {place}?", o.number), effect))
    });
    Effect::new(move |_| {
        let Some(d) = dialog.get() else { return };
        if info.with(Option::is_some) {
            if !d.open() {
                _ = d.show_modal();
            }
        } else if d.open() {
            d.close();
        }
    });
    let confirm = move |_| {
        if let Some((id, to)) = ctx.asking.get_untracked() {
            ctx.asking.set(None);
            ctx.set_status(id, to);
        }
    };
    view! {
        <dialog node_ref=dialog class="modal" aria-labelledby="mover-titulo"
            on:close=move |_| ctx.asking.set(None)>
            <div class="modal-box max-w-sm">
                {move || info.get().map(|(title, effect)| view! {
                    <h2 id="mover-titulo" class="text-lg font-bold">{title}</h2>
                    {effect.map(|e| view! { <p class="mt-1 text-sm text-base-content/70">{e}</p> })}
                })}
                <form method="dialog" class="mt-5 flex justify-end gap-2">
                    <button class="btn btn-ghost" autofocus>"No"</button>
                    <button type="button" class="btn btn-primary" on:click=confirm>"Sí, mover"</button>
                </form>
            </div>
            <form method="dialog" class="modal-backdrop"><button aria-label="Cerrar">"cerrar"</button></form>
        </dialog>
    }
}

#[component]
fn Column(ctx: BoardCtx, column: OrderColumn, tab: RwSignal<OrderColumn>) -> impl IntoView {
    let over = RwSignal::new(false);
    let mine = Memo::new(move |_| ctx.in_column(Some(column)));
    let heading = format!("col-{}", column.status().as_str());
    let labelled = heading.clone();
    view! {
        <section class="flex min-h-64 flex-col gap-2 rounded-box bg-base-300/50 p-3 transition-colors max-sm:min-h-0 max-sm:bg-transparent max-sm:p-0"
            class=("max-sm:hidden", move || tab.get() != column)
            class:outline-2=move || over.get() class:outline-dashed=move || over.get() class:outline-primary=move || over.get()
            aria-labelledby=labelled
            on:dragover=move |ev| {
                if ctx.dragging.with_untracked(Option::is_some) {
                    ev.prevent_default();
                    over.set(true);
                }
            }
            on:dragleave=move |_| over.set(false)
            on:drop=move |ev| {
                ev.prevent_default();
                over.set(false);
                if let Some(id) = ctx.dragging.get_untracked() {
                    ctx.dragging.set(None);
                    ctx.ask_status(id, column.status());
                }
            }>
            <h2 id=heading class="flex items-center justify-between px-1 font-semibold max-sm:sr-only">
                {column.title()}
                <span class="badge badge-ghost badge-sm"><ui::Bump value=Signal::derive(move || ctx.totals.with(|t| t[col_idx(Some(column))]).to_string())/></span>
            </h2>
            <ul class="flex flex-col gap-2">
                <For each=move || mine.get() key=|o| (o.id.clone(), o.status) let:o>
                    <li class="mk-row"><OrderCard ctx order=o/></li>
                </For>
            </ul>
            {move || mine.with(Vec::is_empty).then(|| view! {
                <p class="px-1 py-6 text-center text-sm text-base-content/70">"Ninguno"</p>
            })}
            <MoreButton ctx column=Some(column)/>
        </section>
    }
}

/// «Ver más (N)» al pie de una columna (`None`: los cancelados): pide los
/// siguientes pedidos. No aparece si ya están todos a la vista.
#[component]
fn MoreButton(ctx: BoardCtx, column: Option<OrderColumn>) -> impl IntoView {
    let i = col_idx(column);
    let left = Memo::new(move |_| {
        let shown = ctx.in_column(column).len();
        ctx.totals.with(|t| t[i]).saturating_sub(shown)
    });
    view! {
        <Show when=move || left.get() != 0>
            <button type="button" class="btn btn-ghost btn-sm mx-auto"
                disabled=move || ctx.loading_more.with(|l| l[i])
                on:click=move |_| ctx.more(column)>
                {move || if ctx.loading_more.with(|l| l[i]) { "Cargando…".to_string() } else { format!("Ver más ({})", left.get()) }}
            </button>
        </Show>
    }
}

fn where_short(o: &Order) -> String {
    match o.delivery {
        Delivery::Pickup => "Retiro".to_string(),
        Delivery::Shipping if o.city.is_empty() => "Envío".to_string(),
        Delivery::Shipping => format!("Envío {}", o.city),
        Delivery::Andreani(_) if o.city.is_empty() => "Andreani".to_string(),
        Delivery::Andreani(_) => format!("Andreani {}", o.city),
    }
}

#[component]
fn OrderCard(ctx: BoardCtx, order: Order) -> impl IntoView {
    let id = order.id.clone();
    let id_drag = id.clone();
    let id_open = id.clone();
    let is_open = Memo::new(move |_| ctx.open.with(|o| o.as_deref() == Some(id_open.as_str())));
    let id_click = id.clone();
    // Teléfono: el paso siguiente a un toque, sin abrir el pedido ni arrastrar.
    let next = OrderColumn::of(order.status)
        .and_then(OrderColumn::next)
        .filter(|_| order.status != OrderStatus::New && order.status != OrderStatus::PendingPayment)
        .map(|n| (n.status(), n.action(order.delivery)));
    let id_next = id.clone();
    let thumbs = order
        .items
        .iter()
        .map(|i| i.image_url.clone())
        .filter(|u| !u.is_empty())
        .take(4)
        .collect::<Vec<_>>();
    let units: u32 = order.items.iter().map(|i| i.qty).sum();
    view! {
        <div class="group relative rounded-field bg-base-100 shadow-sm transition-shadow hover:shadow-md"
            class:outline-2=move || is_open.get() class:outline-primary=move || is_open.get()
            class:opacity-40=move || ctx.dragging.with(|d| d.as_deref() == Some(id.as_str()))
            draggable="true"
            on:dragstart=move |ev| {
                if let Some(dt) = ev.data_transfer() {
                    _ = dt.set_data("text/plain", &id_drag);
                    dt.set_effect_allowed("move");
                }
                ctx.dragging.set(Some(id_drag.clone()));
            }
            on:dragend=move |_| ctx.dragging.set(None)>
            <button type="button" class="block w-full cursor-pointer rounded-field p-3 pr-10 text-left max-sm:pr-14"
                aria-haspopup="dialog"
                on:click=move |_| ctx.open.set(Some(id_click.clone()))>
                <span class="block truncate"><b>{format!("#{}", order.number)}</b>" · "{order.customer_name.clone()}</span>
                <span class="block text-sm text-base-content/70">{format!("{} · {}", format_price(order.total_cents), where_short(&order))}</span>
                {(!order.regret_code.is_empty()).then(|| view! {
                    <span class="mt-1 block text-sm font-semibold text-red-700">"Pidió arrepentirse de la compra"</span>
                })}
                <span class="mt-2 flex items-center gap-1">
                    {thumbs.into_iter().map(|src| view! {
                        <span class="block h-7 w-7 overflow-hidden rounded-sm"><Image src alt=""/></span>
                    }).collect_view()}
                    <span class="ml-auto text-xs text-base-content/60">
                        {format!("{} · {}", if units == 1 { "1 unidad".to_string() } else { format!("{units} unidades") }, domain::order_time_ar(&order.created_at))}
                    </span>
                </span>
            </button>
            <MoveMenu ctx id=order.id.clone() number=order.number status=order.status/>
            {next.map(|(to, label)| view! {
                <div class="px-3 pb-3 sm:hidden">
                    <button type="button" class="btn btn-primary min-h-11 w-full"
                        on:click=move |_| ctx.set_status(id_next.clone(), to)>{label}</button>
                </div>
            })}
        </div>
    }
}

/// "Mover a…": el camino con teclado (y sin arrastrar) para cambiar de columna.
#[component]
fn MoveMenu(ctx: BoardCtx, id: String, number: i32, status: OrderStatus) -> impl IntoView {
    let here = OrderColumn::of(status);
    let id = StoredValue::new(id);
    let close = move |ev: leptos::ev::MouseEvent| {
        use leptos::wasm_bindgen::JsCast;
        if let Some(d) = ev
            .target()
            .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
            .and_then(|e| e.closest("details").ok().flatten())
        {
            _ = d.remove_attribute("open");
        }
    };
    view! {
        <details class="dropdown dropdown-end absolute top-2 right-2 max-sm:top-1 max-sm:right-1">
            <summary class="btn btn-ghost btn-xs btn-square list-none max-sm:size-11" title="Mover a…"
                aria-label=format!("Mover pedido #{number} a…")>
                <svg class="h-4 w-4" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="19" cy="12" r="1.8"/></svg>
            </summary>
            <ul class="menu dropdown-content z-10 w-52 rounded-box bg-base-100 p-2 shadow-lg">
                <li class="menu-title !text-base-content/70">"Mover a…"</li>
                {OrderColumn::ALL.into_iter().filter(|c| Some(*c) != here).map(|c| view! {
                    <li><button type="button" on:click=move |ev| { close(ev); ctx.ask_status(id.get_value(), c.status()); }>{c.title()}</button></li>
                }).collect_view()}
                {(status != OrderStatus::Cancelled).then(|| view! {
                    <li><button type="button" class="text-[color-mix(in_oklab,var(--color-error)_65%,#000)]" on:click=move |ev| { close(ev); ctx.open.set(Some(id.get_value())); }>"Cancelar…"</button></li>
                })}
            </ul>
        </details>
    }
}

/// El detalle del pedido abierto, en un costado.
#[component]
fn OrderDrawer(ctx: BoardCtx) -> impl IntoView {
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let order = Memo::new(move |_| {
        let id = ctx.open.get()?;
        ctx.orders
            .with(|os| os.iter().find(|o| o.id == id).cloned())
    });
    let confirm_cancel = RwSignal::new(false);
    Effect::new(move |_| {
        let Some(d) = dialog.get() else { return };
        if ctx.open.get().is_some() {
            if !d.open() {
                _ = d.show_modal();
            }
        } else if d.open() {
            d.close();
        }
    });
    Effect::new(move |_| {
        ctx.open.track();
        confirm_cancel.set(false);
    });
    // El detalle se queda mientras el cajón sale.
    let held = ui::lingering(move || order.get());
    let shown = Memo::new(move |_| held.get().map(|(o, _)| o));
    view! {
        <dialog node_ref=dialog class="mk-cart" aria-labelledby="order-title"
            on:close=move |_| ctx.open.set(None)
            on:click=move |ev| {
                // Tocar el fondo oscuro cierra.
                use leptos::wasm_bindgen::JsCast;
                if ev.target().and_then(|t| t.dyn_into::<leptos::web_sys::HtmlDialogElement>().ok()).is_some() {
                    ctx.open.set(None);
                }
            }>
            {move || shown.get().map(|o| view! { <OrderDetail ctx order=o confirm_cancel/> })}
        </dialog>
    }
}

#[component]
fn OrderDetail(ctx: BoardCtx, order: Order, confirm_cancel: RwSignal<bool>) -> impl IntoView {
    let id = StoredValue::new(order.id.clone());
    let column = OrderColumn::of(order.status);
    let digits = domain::phone_digits(&order.phone);
    // Números argentinos: 54 9 + área + número para WhatsApp.
    let wa = if digits.starts_with("54") {
        digits.clone()
    } else {
        format!("549{}", digits.trim_start_matches('0'))
    };
    let where_ = order
        .destination()
        .unwrap_or_else(|| "Lo retira en el local".to_string());
    let shipping_text = order.shipping_text(format_price);
    let delivery = order.delivery;
    // Qué pasa al cancelar: lo justo para no sorprender al dueño.
    let paid = matches!(
        order.status,
        OrderStatus::Paid | OrderStatus::Shipped | OrderStatus::Delivered
    );
    let cancel_note = {
        let mut t = "Las unidades vuelven a tu stock y al comprador le llega un email avisando que se canceló.".to_string();
        if paid {
            t.push_str(if order.pay == domain::PayMethod::MercadoPago {
                " Ya pagó: la devolución la hacés vos desde Mercado Pago."
            } else {
                " Ya pagó: acordá la devolución con el comprador."
            });
        }
        if order
            .shipment
            .as_ref()
            .is_some_and(|s| !s.pedido_id.is_empty() || !s.tracking.is_empty())
        {
            t.push_str(
                " El envío de Andreani sigue creado: cancelalo desde tu cuenta de Andreani.",
            );
        }
        t
    };
    view! {
        <div class="flex h-full flex-col">
            <header class="flex items-start gap-3 border-b border-base-200 p-6">
                <div class="grow">
                    <h2 id="order-title" class="text-2xl font-bold">{format!("Pedido #{}", order.number)}</h2>
                    <p class="text-sm text-base-content/70">{format!("{} · {} · {}", order.status.label_for(order.delivery), order.pay.label(), domain::order_time_ar(&order.created_at))}</p>
                    {(!order.regret_code.is_empty()).then(|| view! {
                        <p class="mt-1 text-sm text-red-700">{format!(
                            "Usó el botón de arrepentimiento (código {}). Comunicate para coordinar la devolución y el reintegro.",
                            order.regret_code
                        )}</p>
                    })}
                </div>
                <button type="button" class="btn btn-ghost btn-sm btn-square max-sm:size-11" aria-label="Cerrar" on:click=move |_| ctx.open.set(None)>"✕"</button>
            </header>
            <div class="grow overflow-y-auto p-6">
                <h3 class="font-semibold">{order.customer_name.clone()}</h3>
                <p class="text-sm text-base-content/75">{order.email.clone()}</p>
                <p class="text-sm text-base-content/75">{order.phone.clone()}</p>
                <div class="mt-3 flex gap-2 max-sm:[&_.btn]:min-h-11">
                    <a class="btn btn-sm btn-success" href=format!("https://wa.me/{wa}?text={}", urlencode(&format!("Hola {}! Te escribo por tu pedido #{}.", order.customer_name.split_whitespace().next().unwrap_or(""), order.number))) target="_blank" rel="noopener">"Escribir por WhatsApp"</a>
                    <a class="btn btn-sm btn-ghost" href=format!("mailto:{}?subject={}", order.email, urlencode(&format!("Tu pedido #{}", order.number)))>"Email"</a>
                </div>
                <h3 class="mt-5 font-semibold">{order.delivery.label()}</h3>
                <p class="text-sm text-base-content/75">{where_}</p>
                {order.shipment.clone().map(|sh| view! { <ShipmentBox ctx id=order.id.clone() sh paid=order.status != OrderStatus::PendingPayment && order.status != OrderStatus::New && order.status != OrderStatus::Cancelled/> })}
                {(!order.notes.is_empty()).then(|| view! {
                    <div class="mt-3 rounded-field bg-base-200 p-3 text-sm"><b>"Nota: "</b>{order.notes.clone()}</div>
                })}
                <ul class="mt-4">
                    {order.items.iter().map(|i| view! {
                        <li class="flex items-center gap-3 border-b border-base-200 py-3">
                            <div class="h-11 w-11 shrink-0 overflow-hidden rounded-field"><Image src=i.image_url.clone() alt=""/></div>
                            <div class="min-w-0 flex-1">
                                <widgets::ItemName name=i.name.clone() color=i.color.clone() size=i.size.clone()/>
                                <p class="text-xs text-base-content/70">{format!("{} × {}", i.qty, format_price(i.unit_cents))}</p>
                            </div>
                            <span class="text-sm font-semibold tabular-nums">{format_price(i.total_cents())}</span>
                        </li>
                    }).collect_view()}
                </ul>
                <div class="mt-3 flex justify-between text-sm text-base-content/75"><span>"Subtotal"</span><span>{format_price(order.subtotal_cents)}</span></div>
                {(order.coupon_cents > 0).then(|| view! { <div class="mt-1 flex justify-between text-sm text-success"><span>{format!("Cupón {}", order.coupon_code)}</span><span>{format!("−{}", format_price(order.coupon_cents))}</span></div> })}
                {(order.discount_cents > 0).then(|| view! { <div class="mt-1 flex justify-between text-sm text-success"><span>"Descuento por transferencia"</span><span>{format!("−{}", format_price(order.discount_cents))}</span></div> })}
                <div class="mt-1 flex justify-between text-sm text-base-content/75"><span>"Envío"</span><span>{shipping_text}</span></div>
                <div class="mt-2 flex justify-between text-lg font-bold"><span>"Total"</span><span>{format_price(order.total_cents)}</span></div>
            </div>
            <footer class="flex flex-col gap-2 border-t border-base-200 p-6 max-sm:p-4 max-sm:pb-[max(1rem,env(safe-area-inset-bottom))] max-sm:[&_.btn]:min-h-11 max-sm:[&_.select]:min-h-11">
                {match column {
                    Some(c) => view! {
                        {c.next().map(|n| view! {
                            <button type="button" class="btn btn-primary btn-block"
                                on:click=move |_| ctx.set_status(id.get_value(), n.status())>{n.action(delivery)}</button>
                        })}
                        <div class="flex flex-wrap gap-2">
                            <label class="select select-sm grow">
                                <span class="label">"Mover a"</span>
                                <select aria-label="Mover a otra columna"
                                    on:change=move |ev| {
                                        let v = event_target_value(&ev);
                                        if let Some(c) = OrderColumn::ALL.into_iter().find(|c| c.status().as_str() == v) {
                                            ctx.ask_status(id.get_value(), c.status());
                                        }
                                        // Hasta que confirme, sigue mostrando dónde está.
                                        if let (Some(here), Some(sel)) = (column, ev.target().and_then(|t| leptos::wasm_bindgen::JsCast::dyn_into::<leptos::web_sys::HtmlSelectElement>(t).ok())) {
                                            sel.set_value(here.status().as_str());
                                        }
                                    }>
                                    {OrderColumn::ALL.into_iter().map(|o| view! {
                                        <option value=o.status().as_str() selected=Some(o) == column>{o.title()}</option>
                                    }).collect_view()}
                                </select>
                            </label>
                            {move || if confirm_cancel.get() {
                                view! {
                                    <p class="w-full text-sm text-base-content/75">{cancel_note.clone()}</p>
                                    <button type="button" class="btn btn-error btn-sm"
                                        on:click=move |_| ctx.set_status(id.get_value(), OrderStatus::Cancelled)>"Sí, cancelar el pedido"</button>
                                    <button type="button" class="btn btn-ghost btn-sm" on:click=move |_| confirm_cancel.set(false)>"No, dejarlo"</button>
                                }.into_any()
                            } else {
                                view! {
                                    <button type="button" class="btn btn-ghost btn-sm text-[color-mix(in_oklab,var(--color-error)_65%,#000)]" on:click=move |_| confirm_cancel.set(true)>"Cancelar pedido…"</button>
                                }.into_any()
                            }}
                        </div>
                    }.into_any(),
                    None => view! {
                        <p class="text-sm text-base-content/70">"Este pedido está cancelado."</p>
                        <button type="button" class="btn btn-outline btn-block"
                            on:click=move |_| ctx.set_status(id.get_value(), OrderColumn::ToPrepare.status())>"Recuperar a Para preparar"</button>
                    }.into_any(),
                }}
            </footer>
        </div>
    }
}

/// El envío con Andreani de un pedido: en qué está y qué hacer.
#[component]
fn ShipmentBox(ctx: BoardCtx, id: String, sh: domain::Shipment, paid: bool) -> impl IntoView {
    use domain::ShipmentState as S;
    let id = StoredValue::new(id);
    let busy = RwSignal::new(false);
    let problem = RwSignal::new(None::<String>);
    // Al abrirlo, pregunta a Andreani si hay novedades.
    let first_look = ctx.refreshed.try_update_value(|v| {
        let new = !v.contains(&id.get_value());
        if new {
            v.push(id.get_value());
        }
        new
    });
    if sh.state == S::Created
        && !domain::tracking_is_delivered(&sh.status)
        && first_look == Some(true)
    {
        Effect::new(move |_| {
            let slug = ctx.slug.get_value();
            leptos::task::spawn_local(async move {
                if let Ok(Some(o)) = refresh_shipment(slug, id.get_value()).await {
                    ctx.replace(o);
                }
            });
        });
    }
    let retry = move |_| {
        busy.set(true);
        problem.set(None);
        let slug = ctx.slug.get_value();
        leptos::task::spawn_local(async move {
            match retry_shipment(slug, id.get_value()).await {
                Ok(Some(o)) => ctx.replace(o),
                Ok(None) => {}
                Err(e) => problem.set(Some(error_text(&e))),
            }
            busy.set(false);
        });
    };
    let body = match sh.state {
        S::Waiting if !paid => view! {
            <p>"El envío se crea en Andreani cuando el pedido esté pagado."</p>
        }.into_any(),
        S::Waiting | S::Creating => view! {
            <p class="flex items-center gap-2"><span class="loading loading-spinner loading-xs"></span>"Creando el envío en Andreani…"</p>
        }.into_any(),
        S::Failed => view! {
            <p class="text-error">{format!("No se pudo crear el envío. {}", sh.error)}</p>
            <button type="button" class="btn btn-sm btn-outline mt-2" disabled=move || busy.get() on:click=retry>
                {move || if busy.get() { "Reintentando…" } else { "Reintentar" }}
            </button>
        }.into_any(),
        S::Created if sh.tracking.is_empty() => view! {
            <p>{format!("Envío creado en Andreani (n.º {}).", sh.pedido_id)}</p>
            <p class="mt-1"><b>"Falta pagarlo en Andreani"</b>" para que lo retiren. Después aparecen la etiqueta y el seguimiento."</p>
            <a class="btn btn-sm btn-primary mt-2" href=domain::ANDREANI_PAY_URL target="_blank" rel="noopener noreferrer">"Pagar el envío en Andreani ↗"</a>
        }.into_any(),
        S::Created => {
            let status = if sh.status.is_empty() { "pendiente de ingreso".to_string() } else { sh.status.clone() };
            view! {
                <p>"Seguimiento: " <a class="link" href=domain::tracking_url(&sh.tracking) target="_blank" rel="noopener noreferrer">{sh.tracking.clone()}</a>
                    {format!(" · {status}")}</p>
                <a class="btn btn-sm btn-primary mt-2" href=format!("/andreani/etiqueta/{}", id.get_value()) download>"Descargar etiqueta"</a>
            }.into_any()
        }
    };
    view! {
        <div class="mt-3 rounded-field border border-base-300 p-3 text-sm">
            <p class="mb-1 font-semibold">"Envío con Andreani"</p>
            {body}
            {move || problem.get().map(|m| view! { <p role="alert" class="mt-1 text-error">{m}</p> })}
            {(!sh.dni.is_empty()).then(|| view! { <p class="mt-2 text-base-content/70">{format!("DNI de quien recibe: {}", sh.dni)}</p> })}
        </div>
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
