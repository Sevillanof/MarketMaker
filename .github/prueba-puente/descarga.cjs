// Mide lo que baja el navegador en cada pantalla: pedidos, bytes (comprimidos) y
// cuánto tarda en quedar andando. Red tipo 4G lenta (1,6 Mbps, 150 ms) y
// procesador 4 veces más lento. Cada medida empieza con el navegador vacío.
const { chromium } = require('playwright');
const fs = require('fs');
// Dos nombres de la misma familia (mkr.test y prueba.mkr.test) para que el navegador
// los trate como el mismo sitio, igual que mkr.com.ar y tienda.mkr.com.ar.
const BASE = 'http://mkr.test:3000';
const STORE = 'http://prueba.mkr.test:3000';
const LAUNCH = { args: ['--host-resolver-rules=MAP mkr.test 127.0.0.1, MAP *.mkr.test 127.0.0.1'] };
const OUT = 'prueba-salida';
fs.mkdirSync(OUT, { recursive: true });
const rows = [];
const log = (s) => { console.log(s); fs.appendFileSync(OUT + '/descarga.txt', s + '\n'); };

async function slow(ctx, page) {
  const c = await ctx.newCDPSession(page);
  await c.send('Network.enable');
  await c.send('Network.emulateNetworkConditions', { offline: false, latency: 150, downloadThroughput: 200000, uploadThroughput: 93750 });
  await c.send('Emulation.setCPUThrottlingRate', { rate: 4 });
  return c;
}
// Cuenta lo que baja desde `t0`.
function counter(ctx) {
  const st = { n: 0, bytes: 0, wasm: 0, urls: [] };
  ctx.on('requestfinished', async (r) => {
    try {
      const s = await r.sizes();
      st.n++; st.bytes += s.responseBodySize + s.responseHeadersSize;
      if (/\.wasm$/.test(r.url())) st.wasm += s.responseBodySize;
      st.urls.push([r.url(), s.responseBodySize]);
    } catch (e) {}
  });
  return st;
}
async function medir(browser, nombre, url, { espera = '__mkReady', celular = false } = {}) {
  const ctx = await browser.newContext(celular ? { viewport: { width: 390, height: 844 }, isMobile: true } : { viewport: { width: 1440, height: 900 } });
  const p = await ctx.newPage();
  await slow(ctx, p);
  const st = counter(ctx);
  const t0 = Date.now();
  await p.goto(url, { waitUntil: 'commit', timeout: 120000 });
  await p.waitForFunction(() => window.__mkReady === true, null, { timeout: 120000 }).catch(() => {});
  const listo = Date.now() - t0;
  // Se espera a que no lleguen más pedidos (4 s seguidos, máximo 60 s): lo que se
  // baja aparte (compra, cuenta…) llega después de que el programa arranca.
  let quieto = 0, vistos = st.n;
  for (let i = 0; i < 60 && quieto < 4; i++) { await p.waitForTimeout(1000); if (st.n === vistos) quieto++; else { quieto = 0; vistos = st.n; } }
  rows.push({ nombre, pedidos: st.n, kb: Math.round(st.bytes / 1024), wasmKb: Math.round(st.wasm / 1024), segundos: +(listo / 1000).toFixed(1) });
  log(`${nombre}: ${st.n} pedidos, ${Math.round(st.bytes / 1024)} KB, andando a los ${(listo / 1000).toFixed(1)} s`);
  fs.writeFileSync(`${OUT}/descarga-${nombre.replace(/\W+/g, '_')}.json`, JSON.stringify(st.urls, null, 1));
  log('PEDIDOS-' + nombre + ' ' + JSON.stringify(st.urls.map(([u, n]) => u.replace(/^https?:\/\/[^/]+/, '').replace(/\.[A-Za-z0-9_-]{22}\./, '.') + ' ' + n)));
  await ctx.close();
}

(async () => {
  const b = await chromium.launch(LAUNCH);
  // ---- Preparación: cuenta y tienda (sin medir) ----
  const ctx = await b.newContext({ viewport: { width: 1440, height: 900 } });
  const p = await ctx.newPage();
  let pase = null;
  p.on('requestfailed', (r) => { if (/\/entrar\/pase/.test(r.url())) pase = r.url(); });
  const act = async (steps) => { try { return await p.evaluate((st) => agent.act({ steps: st }), steps); } catch (e) { await p.waitForLoadState('networkidle').catch(() => {}); } };
  await ctx.addInitScript(() => { try { localStorage.mkAgent = '1'; } catch (e) {} });
  await p.goto(BASE + '/entrar?crear', { waitUntil: 'networkidle' });
  await p.getByLabel('Email').fill('prueba@example.com');
  await p.getByRole('button', { name: 'Mandarme el enlace' }).click();
  await p.waitForTimeout(2500);
  const m = fs.readFileSync('server.log', 'utf8').match(/Enlace para elegir contraseña de \S+: (\S+)/);
  await p.goto(m[1].replace(/^https?:\/\/[^/]+/, BASE), { waitUntil: 'networkidle' });
  await p.waitForFunction(() => window.agent, null, { timeout: 15000 });
  await act([{ ref: 'Tu nombre', value: 'Prueba' }, { ref: 'Contraseña nueva', value: 'Clave-de-prueba-123' }, { ref: 'Crear cuenta y entrar', action: 'click' }]);
  await p.waitForTimeout(4000);
  await act([{ ref: 'Nombre de la tienda', value: 'Tienda Prueba' }, { ref: 'Dirección web', value: 'prueba' }, { ref: 'Crear mi tienda', action: 'click' }]);
  await p.waitForTimeout(7000);
  await p.waitForFunction(() => window.agent, null, { timeout: 15000 }).catch(() => {});
  await act([{ ref: 'Saltar', action: 'click' }]);
  await p.waitForTimeout(1500);
  const cookies = await ctx.cookies();

  // ---- Medidas con el navegador vacío ----
  await medir(b, 'tienda inicio (celular)', STORE + '/', { celular: true });
  await medir(b, 'tienda inicio (compu)', STORE + '/');
  await medir(b, 'comprar', STORE + '/comprar', { celular: true });
  await medir(b, 'terminos', STORE + '/terminos', { celular: true });
  await medir(b, 'entrar', BASE + '/entrar');

  // ---- Panel y de ahí al editor, con sesión ----
  const c2 = await b.newContext({ viewport: { width: 1440, height: 900 } });
  await c2.addCookies(cookies);
  await c2.addInitScript(() => { try { localStorage.mkAgent = '1'; } catch (e) {} });
  const q = await c2.newPage();
  await slow(c2, q);
  let pase2 = null;
  q.on('requestfailed', (r) => { if (/\/entrar\/pase/.test(r.url())) pase2 = r.url(); });
  const st = counter(c2);
  let t0 = Date.now();
  await q.goto(BASE + '/tienda/prueba', { waitUntil: 'commit', timeout: 120000 });
  await q.waitForFunction(() => window.__mkReady === true && window.agent && document.body.innerText.includes('Diseño'), null, { timeout: 120000 }).catch(() => {});
  log(`panel inicio: ${st.n} pedidos, ${Math.round(st.bytes / 1024)} KB, a los ${((Date.now() - t0) / 1000).toFixed(1)} s`);
  rows.push({ nombre: 'panel inicio', pedidos: st.n, kb: Math.round(st.bytes / 1024), wasmKb: Math.round(st.wasm / 1024), segundos: +((Date.now() - t0) / 1000).toFixed(1) });
  // Alguien mira el panel un rato: se espera a que el navegador termine de bajar
  // lo que haya pedido por adelantado (hasta 4 s sin pedidos nuevos, máximo 90 s).
  const panelN = st.n, panelKb = st.bytes;
  for (let i = 0; i < 150 && !st.urls.some(([u]) => /prueba\.mkr\.test.*split___editor/.test(u)); i++) await q.waitForTimeout(1000);
  await q.waitForTimeout(4000);
  log('DIAG prefetch ' + JSON.stringify(await q.evaluate(() => ({ links: [...document.querySelectorAll('link[rel=prefetch]')].length, tipo: navigator.connection && navigator.connection.effectiveType, saveData: navigator.connection && navigator.connection.saveData, ancho: innerWidth })).catch((e) => e.message)));
  rows.push({ nombre: 'panel: bajado por adelantado', pedidos: st.n - panelN, kb: Math.round((st.bytes - panelKb) / 1024), wasmKb: 0, segundos: 0 });
  log(`panel: bajado por adelantado ${st.n - panelN} pedidos, ${Math.round((st.bytes - panelKb) / 1024)} KB`);
  const antes = { n: st.n, bytes: st.bytes, wasm: st.wasm };
  t0 = Date.now();
  await q.evaluate(() => agent.act({ steps: [{ ref: 'DiseñoAbre el editor', action: 'click' }] })).catch(() => {});
  await q.waitForTimeout(3000);
  if (pase2) await q.goto(pase2.replace('https://', 'http://'), { waitUntil: 'commit' }).catch(() => {});
  log('pase: ' + pase2);
  await q.waitForFunction(() => window.agent && window.agent.snapshot().some((c) => /Cerrar asistente/.test(c.name)), null, { timeout: 150000, polling: 500 }).catch((e) => log('editor no apareció: ' + e.message.slice(0, 100)));
  const seg = +((Date.now() - t0) / 1000).toFixed(1);
  rows.push({ nombre: 'panel → editor listo', pedidos: st.n - antes.n, kb: Math.round((st.bytes - antes.bytes) / 1024), wasmKb: Math.round((st.wasm - antes.wasm) / 1024), segundos: seg });
  log(`panel → editor listo: ${st.n - antes.n} pedidos, ${Math.round((st.bytes - antes.bytes) / 1024)} KB, ${seg} s desde el clic`);
  fs.writeFileSync(`${OUT}/descarga-editor.json`, JSON.stringify(st.urls, null, 1));
  log('PEDIDOS-editor ' + JSON.stringify(st.urls.slice(antes.n).map(([u, n]) => u.replace(/^https?:\/\/[^/]+/, '').replace(/\.[A-Za-z0-9_-]{22}\./, '.') + ' ' + n)));
  await b.close();

  const md = ['| Pantalla | Pedidos | KB bajados | de eso, programa (.wasm) | Segundos |', '|---|--:|--:|--:|--:|']
    .concat(rows.map((r) => `| ${r.nombre} | ${r.pedidos} | ${r.kb} | ${r.wasmKb} | ${r.segundos} |`)).join('\n');
  fs.writeFileSync(OUT + '/descarga.md', md + '\n');
  if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, '### Lo que baja el navegador (4G lenta, compu 4× más lenta)\n' + md + '\n');
})();
