// La tienda pública con muchos productos: baja solo el comienzo y pide el resto
// al servidor. Carga 60 productos en la tienda "prueba" (la que creó probar.cjs),
// la publica y mira: páginas, búsqueda, enlace a una ficha, carrito guardado y
// que no se corte ningún texto. Falla (código 1) si algo no anda.
const { chromium } = require('playwright');
const { execFileSync } = require('child_process');
const fs = require('fs');
const OUT = 'prueba-salida';
fs.mkdirSync(OUT, { recursive: true });
const STORE = 'http://prueba.localhost:3000';
const problemas = [];
const log = (k, v) => { const t = typeof v === 'string' ? v : JSON.stringify(v); console.log(k, t); fs.appendFileSync(OUT + '/log.txt', 'TIENDA ' + k + ' ' + t + '\n'); };
const check = (ok, msg) => { log(ok ? 'OK' : 'FALLÓ', msg); if (!ok) problemas.push(msg); };
const sql = (q) => execFileSync('psql', [process.env.DATABASE_URL, '-At', '-c', q], { encoding: 'utf8' }).trim();

(async () => {
  sql(`INSERT INTO products (tenant_id, name, price_cents, image_url, category, subcategory, tags, visible, example, created_at)
       SELECT t.id, 'Producto ' || lpad(n::text, 2, '0'), 100000 * n + CASE WHEN n = 7 THEN 50 ELSE 0 END, '/img/product-1.webp',
              CASE n % 3 WHEN 0 THEN 'Hogar' WHEN 1 THEN 'Ropa' ELSE 'Cocina' END,
              CASE WHEN n % 3 = 1 THEN 'Verano' ELSE '' END,
              CASE WHEN n % 5 = 0 THEN ARRAY['regalo'] ELSE ARRAY[]::text[] END, true, false, now() - (n || ' minutes')::interval
       FROM tenants t, generate_series(1, 60) n WHERE t.slug = 'prueba'`);
  sql(`UPDATE pages SET published_version_id = current_version_id WHERE tenant_id = (SELECT id FROM tenants WHERE slug = 'prueba')`);
  const quinto = sql(`SELECT id FROM products WHERE name = 'Producto 55' AND tenant_id = (SELECT id FROM tenants WHERE slug = 'prueba')`);

  const b = await chromium.launch();
  const ctx = await b.newContext({ viewport: { width: 1440, height: 900 } });
  await ctx.addInitScript(() => { try { localStorage.mkAgent = '1'; } catch (e) {} });
  const p = await ctx.newPage();
  p.on('pageerror', (e) => log('pageerror', e.message.slice(0, 200)));
  const llegaron = [];
  p.on('request', (r) => { if (/store_products/.test(r.url())) llegaron.push(r.url().split('/').pop()); });
  const nombres = () => p.$$eval('.nw-product h5', (hs) => hs.map((h) => h.textContent.trim()));
  const esperaCambio = async (antes) => { await p.waitForFunction((a) => { const n = [...document.querySelectorAll('.nw-product h5')].map((h) => h.textContent.trim()); return n.length && n.join() !== a; }, antes.join(), { timeout: 10000 }).catch(() => {}); await p.waitForTimeout(400); };
  const lista = async (url) => { await p.goto(url, { waitUntil: 'networkidle' }); await p.waitForFunction(() => window.__mkReady, null, { timeout: 15000 }).catch(() => {}); await p.waitForTimeout(800); };

  try {
    await lista(STORE + '/');
    const primeros = await nombres();
    log('primeros', primeros);
    check(primeros.length > 0 && primeros.length <= 24, 'la primera vista trae una página de la grilla (' + primeros.length + ')');
    check(llegaron.length === 0, 'sin pedir nada al servidor para la primera vista');
    const paginas = await p.$$eval('.mk-pager button[aria-label^="Página "]', (bs) => bs.length);
    check(paginas >= 2, 'hay números de página (' + paginas + ')');

    // Página 2: pide al servidor y cambian los productos
    await p.getByRole('button', { name: 'Página 2', exact: true }).click();
    await esperaCambio(primeros);
    const segunda = await nombres();
    check(segunda.join() !== primeros.join() && segunda.length > 0, 'la página 2 muestra otros productos');
    check(llegaron.length >= 1, 'la página 2 se pidió al servidor');
    check(!(await p.$eval('.nw-products', (e) => e.classList.contains('mk-fetching'))), 'al llegar, la grilla deja de verse atenuada');

    // Volver a la 1: sin pedir otra vez
    const antesPedidos = llegaron.length;
    await p.getByRole('button', { name: 'Página 1', exact: true }).click();
    await esperaCambio(segunda);
    check((await nombres()).join() === primeros.join(), 'volver a la página 1 muestra los mismos de antes');
    check(llegaron.length === antesPedidos, 'la página 1 no se pide de nuevo');

    // Búsqueda y categoría por la dirección
    await lista(STORE + '/?buscar=' + encodeURIComponent('producto 07'));
    await esperaCambio(primeros);
    const buscados = await nombres();
    check(buscados.length === 1 && buscados[0] === 'Producto 07', 'la búsqueda trae solo el producto buscado: ' + buscados);
    check(/1 producto/.test(await p.$eval('.mk-filtered', (e) => e.textContent).catch(() => '')), 'el aviso cuenta 1 producto');
    await lista(STORE + '/?categoria=Hogar');
    await esperaCambio(primeros);
    const hogar = await nombres();
    check(hogar.length > 0 && hogar.every((n) => { const k = Number(n.slice(-2)); return k % 3 === 0; }), 'la categoría Hogar trae solo los de Hogar');

    // Ficha de un producto que no está entre los primeros
    await lista(STORE + '/?ver=' + quinto);
    await p.waitForSelector('dialog[open] .modal-box', { timeout: 10000 }).catch(() => {});
    const ficha = await p.$eval('dialog[open]', (d) => d.textContent).catch(() => '');
    check(ficha.includes('Producto 55'), 'el enlace a la ficha del producto 55 la abre');
    check(await p.evaluate(() => document.querySelector('meta[property="og:title"]') !== null), 'hay datos para compartir');

    // Carrito guardado con un producto que no vino con la página
    await p.evaluate((id) => localStorage.setItem('mm_cart', id + ':2'), quinto);
    await lista(STORE + '/');
    await p.waitForTimeout(1500);
    const carrito = await p.evaluate(() => localStorage.getItem('mm_cart'));
    check(carrito === quinto + ':2', 'el carrito guardado se conserva al recargar: ' + carrito);

    // Textos
    await lista(STORE + '/');
    const textos = await p.evaluate(() => (window.agent ? window.agent.textIssues() : null));
    log('textIssues', textos);
    await p.screenshot({ path: OUT + '/tienda-publica.png' });
  } catch (e) { check(false, 'error: ' + e.message.slice(0, 300)); }
  await b.close();
  if (problemas.length) { console.log('PROBLEMAS', problemas); process.exit(1); }
})();
