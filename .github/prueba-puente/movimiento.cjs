// Las animaciones no pueden cambiar el diseño. Cada pantalla y cada estado se
// abre dos veces, con movimiento y con «menos movimiento», y se compara con el
// puente: cajas, líneas de texto, cortes, barras de desplazamiento y aspecto
// (`agent.layout`), textos con problemas (`agent.textIssues`) y animaciones que
// tocan medidas (`agent.motion`). Además, con las animaciones en cámara lenta,
// nada puede cambiar de tamaño ni de renglones a mitad de camino.
// Corre después de probar.cjs (crea la tienda "prueba"). Con DEV=1 revisa los
// widgets sueltos en /dev/bloque (compilación de desarrollo, sin cuenta).
const { chromium } = require(process.env.PLAYWRIGHT || 'playwright');
const { execFileSync } = require('child_process');
const fs = require('fs');

const PORT = process.env.PORT || 3000;
const PANEL = `http://localhost:${PORT}`;
const STORE = `http://prueba.localhost:${PORT}`;
const OUT = process.env.OUT || 'prueba-salida';
const ONLY = process.env.ONLY ? new RegExp(process.env.ONLY) : null;
fs.mkdirSync(OUT, { recursive: true });
const problems = [];
let checked = 0;
const skipped = [];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const add = (screen, kind, el, detail) => problems.push({ screen, kind, el, detail });

// Lo que no es diseño: relojes, esqueletos, y lo que se mueve solo.
// El estado de guardado del editor depende de cuándo se guardó, no del movimiento.
const SKIP = /skeleton|loading|mk-anim|mk-a\b|mk-load|^source\.|«(Guardad|Guardando|Sin guardar)|max-\[899px\]:sr-only/;
// Las únicas medidas que se pueden animar: cosas flotantes o vacías, que no
// empujan nada ni parten un texto. Sumar acá pide decir por qué.
const ALLOWED = [
  [/mk-anode|mk-slot/, /^(left|top)( (left|top))?$/], // el bloque del lienzo se desliza sin cambiar de tamaño
  [/toggle|radio|checkbox/, /grid-template-columns|inset-inline-start|padding/], // la perilla, dentro de un control de tamaño fijo (daisyUI)
  [/^aside\./, /^width$/], // cajón del panel (daisyUI): su ancho no cambia
  [/mk-help|^button\.$|^span\.$/, /all|padding|max-width|margin/], // botones flotantes de Ayuda y Reportar: se estiran al pasar el mouse
  [/mk-wiz-/, /top|height|width/], // marco y puntos del asistente, vacíos
  [/pointer-events-none|^div\.fixed\./, /all/], // foco del recorrido de bienvenida, flotante
  [/bg-primary\.transition-\[width\]/, /^width$/], // barra de envío gratis, vacía
];
const allowed = (m) => ALLOWED.some(([el, props]) => el.test(m.el) && props.test(m.props));
const BOX = ['w', 'h', 'lines', 'scrollX', 'scrollY', 'cut'];

const diff = (screen, still, moving, fields, label) => {
  let n = 0;
  for (const [key, a] of Object.entries(still)) {
    const b = moving[key];
    if (!b || SKIP.test(a.name)) continue;
    for (const f of fields || Object.keys(a)) {
      // Una foto no tiene texto: su color no se ve.
      if (f === 'name' || (a.name.startsWith('img.') && /color/.test(f))) continue;
      const off = typeof a[f] === 'number' ? Math.abs(a[f] - b[f]) > 1 : a[f] !== b[f];
      if (off && n++ < 40) add(screen, label, a.name, `${f}: ${a[f]} → ${b[f]}`);
    }
  }
};

const settle = async (p) => {
  await p.waitForLoadState('networkidle', { timeout: 3000 }).catch(() => {});
  await p.waitForFunction(() => window.agent, null, { timeout: 15000 });
  // Sin contar las que no terminan: en bucle, atadas al scroll o dentro de algo cerrado.
  await p.waitForFunction(() => !document.getAnimations().some((a) => a.playState === 'running' && a.timeline === document.timeline
    && a.effect.getTiming().iterations !== Infinity && a.effect.target?.checkVisibility()), null, { timeout: 4000 }).catch(() => {});
  await p.evaluate(() => document.fonts.ready);
  await wait(500);
};
const snap = (p, paint = true) => p.evaluate((paint) => ({
  layout: agent.layout({ paint }),
  text: agent.textIssues({ selector: 'body' }).map((i) => `${i.problema} · "${i.texto}"`).sort(),
}), paint);

// Un caso: dirección, ancho y, si hace falta, el paso que abre el estado.
async function run(open, c) {
  if (ONLY && !ONLY.test(c.name)) return;
  const results = {};
  const failed = {};
  for (const mode of ['still', 'moving']) {
    const ctx = await open(mode, c.size);
    const p = await ctx.newPage();
    p.setDefaultTimeout(8000);
    try {
      await p.goto(c.url, { waitUntil: 'load', timeout: 30000 });
      await settle(p);
      if (c.before) { await c.before(p); await settle(p); }
      const r = {};
      if (c.open) {
        let cdp = null;
        if (mode === 'moving') {
          cdp = await p.context().newCDPSession(p);
          await cdp.send('Animation.enable');
          await cdp.send('Animation.setPlaybackRate', { playbackRate: 0.04 });
        }
        await c.open(p);
        // Las dos veces en los mismos momentos: lo que cambia por reloj (un
        // aviso que se va solo) cambia igual en ambas.
        r.mid = []; r.motion = [];
        for (const ms of [450, 700, 1100]) {
          await wait(ms);
          r.mid.push((await snap(p, false)).layout);
          if (cdp) r.motion.push(...await p.evaluate(() => agent.motion()));
        }
        if (cdp) await cdp.send('Animation.setPlaybackRate', { playbackRate: 20 });
        // `rest` deja que se vayan solos los avisos con reloj antes de la foto.
        await wait(c.rest || 500);
        await settle(p);
      }
      Object.assign(r, await snap(p));
      if (mode === 'moving') r.motion = [...(r.motion || []), ...await p.evaluate(() => agent.motion())];
      results[mode] = r;
    } catch (e) {
      failed[mode] = e.message.split('\n')[0].slice(0, 160);
    }
    await ctx.close();
  }
  const { still, moving } = results;
  // Si falla de las dos formas el paso no existe en esta pantalla; si falla
  // solo con movimiento (o solo sin él), la animación cambió algo.
  if (!still || !moving) {
    if (still || moving) add(c.name, 'se puede hacer solo de una forma', Object.keys(failed)[0], Object.values(failed)[0]);
    else skipped.push(`${c.name}: ${failed.still}`);
    return;
  }
  checked++;
  diff(c.name, still.layout, moving.layout, null, 'diseño distinto');
  for (const [i, mid] of (moving.mid || []).entries()) diff(c.name, still.mid[i], mid, BOX, `a mitad de la animación (${i + 1})`);
  const had = new Set(still.text);
  for (const t of moving.text) if (!had.has(t)) add(c.name, 'texto nuevo con problema', t, '');
  const seen = new Set();
  for (const m of moving.motion.filter((m) => !allowed(m))) {
    const k = m.el + m.pseudo + m.props;
    if (!seen.has(k)) { seen.add(k); add(c.name, 'anima medidas', m.el + m.pseudo, `${m.how}: ${m.props}`); }
  }
}

const byName = (p, role, name) => p.getByRole(role, { name }).first();
const click = (role, name) => async (p) => { await byName(p, role, name).click({ timeout: 8000 }); };
const addToCart = async (p) => { await click('button', /al carrito/)(p); };

function storeCases() {
  const cases = [];
  for (const [size, label] of [['desk', 'escritorio'], ['phone', 'celular']]) {
    const s = (name, path, extra) => cases.push({ name: `tienda ${label} · ${name}`, url: STORE + path, size, ...extra });
    for (const path of ['/', '/comprar', '/mi-cuenta/entrar', '/terminos', '/arrepentimiento']) s(path, path);
    s('aviso o barra del carrito', '/', { open: addToCart, rest: 8000 });
    s('carrito abierto', '/', { before: async (p) => { await addToCart(p); await wait(8000); }, open: click('button', /^(Carrito|Ver (el )?(carrito|pedido))/) });
    s('quitar del carrito', '/', { rest: 8000, before: async (p) => { await addToCart(p); await wait(8000); await click('button', /^(Carrito|Ver (el )?(carrito|pedido))/)(p); }, open: async (p) => p.locator('dialog[open]').getByRole('button', { name: /^Quitar .* del carrito/ }).first().click() });
    s('ficha del producto', '/', { open: click('button', /^Ver (?!productos|más|el|carrito|pedido)/) });
    s('cuenta del comprador', '/', { open: click('button', /Ingresar a mi cuenta|^Ingresar/) });
    s('modo oscuro', '/', { open: click('button', 'Cambiar a modo oscuro') });
    s('pregunta frecuente abierta', '/', { before: async (p) => p.locator('summary:visible').last().scrollIntoViewIfNeeded(), open: async (p) => p.locator('details:not([open]) > summary:visible').first().click() });
    if (size === 'phone') s('menú abierto', '/', { open: click('button', /Abrir el menú/) });
  }
  return cases;
}

function panelCases() {
  const cases = [];
  const skip = async (p) => { const s = byName(p, 'button', 'Saltar'); if (await s.isVisible().catch(() => false)) await s.click(); };
  const paths = ['', '/productos', '/pedidos', '/cobros', '/cupones', '/ventas', '/datos'].map((s) => '/tienda/prueba' + s).concat('/cuenta', '/mis-fotos');
  for (const [size, label] of [['desk', 'escritorio'], ['phone', 'celular']]) {
    const s = (name, path, extra) => cases.push({ name: `panel ${label} · ${name}`, url: PANEL + path, size, before: skip, ...extra });
    for (const path of paths) {
      s(path, path);
      // Cada sección plegable y cada menú flotante de la pantalla.
      for (let i = 0; i < 4; i++) s(`${path} sección ${i + 1}`, path, { optional: 'details:not([open]):not(.dropdown) > summary:visible', nth: i });
      for (let i = 0; i < 4; i++) s(`${path} menú ${i + 1}`, path, { optional: 'button[popovertarget]:visible', nth: i });
    }
    s('/productos elegir otro', '/tienda/prueba/productos', { open: async (p) => p.locator('.mk-prow').nth(1).click() });
    s('/productos filtrar', '/tienda/prueba/productos', { open: async (p) => p.getByRole('searchbox').first().fill('taza') });
    s('/pedidos cajón', '/tienda/prueba/pedidos', { open: async (p) => p.getByText(/#1001|#1006|#1007/).locator('visible=true').first().click() });
    if (size === 'desk') s('ir a Pedidos', '/tienda/prueba', { open: async (p) => p.locator('aside a[href="/tienda/prueba/pedidos"]').first().click() });
    if (size === 'phone') s('menú del panel', '/tienda/prueba', { open: async (p) => p.locator('label[for="mk-panel-nav"]:visible').first().click() });
  }
  return cases;
}

function editorCases() {
  const cases = [];
  const clean = async (p) => {
    await wait(1500);
    for (const name of ['Descartar', 'Entendido', 'Cerrar asistente']) {
      const b = byName(p, 'button', name);
      if (await b.isVisible().catch(() => false)) { await b.click(); await wait(500); }
    }
  };
  const s = (name, extra) => cases.push({ name: `editor · ${name}`, url: STORE + '/editor', before: clean, ...extra });
  const tool = (t) => async (p) => { await p.getByRole('button', { name: t, exact: true }).first().click(); };
  s('inicio', {});
  for (const t of ['Páginas', 'Agregar', 'Estilo']) s(`panel ${t}`, { open: tool(t) });
  s('ajustes de un bloque', { open: async (p) => p.locator('#mk-canvas .mk-anode').nth(2).click({ position: { x: 20, y: 20 } }) });
  s('menú de un bloque', { before: async (p) => { await clean(p); await p.locator('#mk-canvas .mk-anode').nth(2).click({ position: { x: 20, y: 20 } }); }, optional: '#mk-canvas button[popovertarget]:visible', nth: 0 });
  s('sección de Estilo', { before: async (p) => { await clean(p); await tool('Estilo')(p); }, optional: 'details:not([open]):not(.dropdown) > summary:visible', nth: 0 });
  s('vista previa', { open: click('button', 'Vista previa') });
  s('vista celular', { open: click('button', 'Celular') });
  return cases;
}

function widgetCases() {
  const types = ['Navbar', 'Banner', 'Categories', 'ProductGrid', 'CategoryPage', 'Benefits', 'Card', 'Text', 'Faq', 'Testimonials', 'Contact', 'Footer', 'Announcement', 'ProductSheet'];
  const cases = [];
  for (const t of types) for (const d of [1, 2, 3]) for (const size of ['desk', 'phone']) {
    cases.push({ name: `widget ${t} diseño ${d} ${size}`, url: `${PANEL}/dev/bloque?tipo=${t}&diseno=${d}&tema=light`, size });
  }
  return cases;
}

// La tienda de prueba, con todos los widgets en la portada y algo que mostrar.
function seed() {
  const db = process.env.DATABASE_URL;
  const widgets = JSON.parse(fs.readFileSync(process.env.WIDGETS_JSON, 'utf8'));
  let y = 0;
  const nodes = ['Announcement', 'Navbar', 'Banner', 'Categories', 'ProductGrid', 'Benefits', 'Card', 'Text', 'Faq', 'Testimonials', 'Contact', 'CategoryPage', 'Footer'].map((t, i) => {
    const h = widgets[t].limits[5];
    const node = { ...widgets[t].node, id: `b${i}`, pos: { x: 0, y }, size: { w: 48, h } };
    y += h;
    return node;
  });
  const doc = JSON.stringify({ nodes, theme: 'light', schema: 3 }).replace(/'/g, "''");
  const sql = `
    with p as (select p.id, p.tenant_id from pages p join tenants t on t.id=p.tenant_id where t.slug='prueba' and p.slug='home'),
    v as (insert into page_versions(page_id,tenant_id,number,doc) select id,tenant_id,(select coalesce(max(number),0)+1 from page_versions where page_id=p.id),'${doc}'::jsonb from p returning id,page_id)
    update pages set current_version_id=v.id, published_version_id=v.id from v where pages.id=v.page_id;
    update products set example=false, visible=true where tenant_id=(select id from tenants where slug='prueba');
    update tenants set pay_coordinate=true, delivery_set=true, pickup_enabled=true, pickup_address='Calle Falsa 123' where slug='prueba';
    insert into coupons(tenant_id,code,kind,value) select id,'BIENVENIDA10','percent',10 from tenants where slug='prueba' on conflict do nothing;
    insert into orders(tenant_id,number,status,customer_name,email,phone,delivery,address,postal_code,city,notes,items,subtotal_cents,shipping_cents,total_cents,payment)
    select t.id, 1001+i, (array['new','shipped','delivered'])[1+i%3], 'Cliente de la Fuente', 'cliente@example.test', '11 5555-0000', 'pickup', '', '', '', '',
      jsonb_build_array(jsonb_build_object('product_id',p.id::text,'name',p.name,'image_url',p.image_url,'unit_cents',p.price_cents,'qty',1)), p.price_cents, 0, p.price_cents, 'coordinate'
    from tenants t, generate_series(0,5) i, lateral (select * from products where tenant_id=t.id order by created_at offset i limit 1) p
    where t.slug='prueba' on conflict (tenant_id,number) do nothing;`;
  execFileSync('psql', [db, '-q', '-v', 'ON_ERROR_STOP=1', '-c', sql]);
}

// Entra con la cuenta de prueba y abre el editor una vez, así la sesión sirve
// también en el subdominio de la tienda.
async function signIn(b) {
  if (process.env.STATE) return process.env.STATE;
  const ctx = await b.newContext({ viewport: { width: 1440, height: 900 } });
  const p = await ctx.newPage();
  let pass = null;
  p.on('requestfailed', (r) => { if (/\/entrar\/pase/.test(r.url())) pass = r.url(); });
  await p.goto(PANEL + '/entrar');
  await wait(2500);
  await p.getByLabel('Email').fill('prueba@example.com');
  await p.getByLabel('Contraseña').first().fill('Clave-de-prueba-123');
  await p.getByRole('button', { name: 'Entrar', exact: true }).click();
  await wait(3000);
  await p.goto(PANEL + '/tienda/prueba');
  await wait(2500);
  const skip = p.getByRole('button', { name: 'Saltar' });
  if (await skip.count()) await skip.first().click();
  await p.getByRole('button', { name: /Abre el editor/ }).or(p.getByRole('link', { name: /Abre el editor/ })).first().click();
  await wait(5000);
  if (pass) await p.goto(pass.replace('https://', 'http://'));
  await wait(6000);
  const state = await ctx.storageState();
  await ctx.close();
  return state;
}

(async () => {
  const dev = !!process.env.DEV;
  if (!dev && process.env.WIDGETS_JSON) seed();
  const b = await chromium.launch();
  const storageState = dev ? undefined : await signIn(b);
  const sizes = { desk: { width: 1440, height: 900 }, phone: { width: 390, height: 780 } };
  // Un contexto nuevo por vez: carrito y modo oscuro no pasan de un caso a otro.
  const open = async (mode, size = 'desk') => {
    const ctx = await b.newContext({ viewport: sizes[size], reducedMotion: mode === 'still' ? 'reduce' : 'no-preference', storageState });
    await ctx.addInitScript(() => { try { localStorage.mkAgent = '1'; } catch (e) {} });
    return ctx;
  };
  const cases = dev ? widgetCases() : [...storeCases(), ...panelCases(), ...editorCases()];
  for (const c of cases) {
    if (c.optional) {
      // Solo si la pantalla tiene ese control.
      if (ONLY && !ONLY.test(c.name)) continue;
      const ctx = await open('still', c.size);
      const p = await ctx.newPage();
      await p.goto(c.url);
      await settle(p).catch(() => {});
      if (c.before) await c.before(p).catch(() => {});
      const count = await p.locator(c.optional).count();
      await ctx.close();
      if (count <= c.nth) continue;
      c.open = async (page) => page.locator(c.optional).nth(c.nth).click({ timeout: 8000 });
    }
    await run(open, c);
    console.log(c.name, problems.filter((x) => x.screen === c.name).length);
  }
  await b.close();
  fs.writeFileSync(`${OUT}/movimiento.json`, JSON.stringify(problems, null, 1));
  const groups = new Map();
  for (const x of problems) {
    const k = `${x.kind} | ${x.el} | ${x.detail.replace(/\d+/g, 'N')}`;
    if (!groups.has(k)) groups.set(k, { ...x, screens: new Set() });
    groups.get(k).screens.add(x.screen);
  }
  const report = [...groups.values()].sort((a, b) => b.screens.size - a.screens.size)
    .map((g) => `${g.kind} | ${g.el} | ${g.detail} | ${g.screens.size}: ${[...g.screens].slice(0, 3).join('; ')}`);
  fs.writeFileSync(`${OUT}/movimiento.txt`, report.join('\n') + '\n');
  console.log(`\nCasos: ${checked}. Diferencias: ${problems.length} (${report.length} distintas).`);
  console.log(report.slice(0, 80).join('\n'));
  console.log(`Sin probar (${skipped.length}):\n${skipped.join('\n')}`);
  process.exit(problems.length ? 1 : 0);
})();
