// Prueba en una compilación de desarrollo (tiene las páginas /dev/*):
//  1) cada widget × diseño × tema × ancho en /dev/bloque: textos partidos, cortados, bajo contraste y bloques que recortan;
//  2) cada skeleton de carga en /dev/skeleton contra su pantalla real.
const { chromium } = require('playwright');
const fs = require('fs');
const BASE = 'http://127.0.0.1:3000';
const OUT = 'prueba-salida';
fs.mkdirSync(OUT, { recursive: true });
const log = (k, v) => { const t = typeof v === 'string' ? v : JSON.stringify(v); console.log(k, t); fs.appendFileSync(OUT + '/log.txt', k + ' ' + t + '\n'); };

const TIPOS = ['Navbar', 'Banner', 'Categories', 'ProductGrid', 'CategoryPage', 'Benefits', 'Card', 'Text', 'Faq', 'Testimonials', 'Contact', 'Footer', 'Announcement', 'ProductSheet'];
const DISENOS = [1, 2, 3, 4, 5];
const TEMAS = ['light', 'noche', 'dark'];
const ANCHOS = [1100, 770, 360, 280];

(async () => {
  const b = await chromium.launch();

  // ---------- 1) Bloques aislados ----------
  const ctx = await b.newContext({ viewport: { width: 1100, height: 900 } });
  await ctx.addInitScript(() => { try { localStorage.mkAgent = '1'; } catch (e) {} });
  // La página de bloque ya viene dibujada por el servidor: no hace falta bajar el wasm.
  await ctx.route(/\/pkg\/.*\.(wasm|js)(\?.*)?$/, (r) => r.abort());
  const p = await ctx.newPage();
  const problemas = new Map(); // clave -> combinaciones
  let casos = 0, sinPuente = 0;
  const t0 = Date.now();
  for (const ancho of ANCHOS) {
    await p.setViewportSize({ width: ancho, height: 900 });
    for (const tipo of TIPOS) for (const tema of TEMAS) for (const d of DISENOS) {
      casos++;
      await p.goto(`${BASE}/dev/bloque?tipo=${tipo}&diseno=${d}&tema=${tema}`, { waitUntil: 'domcontentloaded' }).catch((e) => log('goto-error', e.message.slice(0, 100)));
      const ok = await p.waitForFunction(() => window.agent, null, { timeout: 8000 }).then(() => true).catch(() => false);
      if (!ok) { sinPuente++; continue; }
      await p.waitForTimeout(120);
      const r = await p.evaluate(() => ({ t: agent.textIssues(), m: agent.measure() })).catch((e) => ({ error: e.message }));
      if (r.error) { log('error-caso', { tipo, d, tema, ancho, e: r.error.slice(0, 120) }); continue; }
      const combo = `d${d}/${tema}/${ancho}`;
      for (const i of r.t) {
        const key = `${tipo} · ${i.problema} · ${i.tipo} · "${i.texto.slice(0, 30)}"`;
        if (!problemas.has(key)) problemas.set(key, []);
        problemas.get(key).push(combo + (i.ratio ? ` (${i.ratio})` : i.lineas ? ` (${i.lineas} líneas)` : ''));
      }
      for (const bl of r.m.bloques) if (bl.recorta) {
        const key = `${tipo} · el bloque recorta su contenido`;
        if (!problemas.has(key)) problemas.set(key, []);
        problemas.get(key).push(combo);
      }
    }
    log('ancho-listo', { ancho, casos, segundos: Math.round((Date.now() - t0) / 1000) });
  }
  log('BLOQUES-resumen', { casos, sinPuente, problemasDistintos: problemas.size });
  const lista = [...problemas.entries()].sort((a, b) => b[1].length - a[1].length);
  for (const [k, combos] of lista.slice(0, 150)) log('PROBLEMA', { que: k, veces: combos.length, ejemplos: combos.slice(0, 8) });
  await ctx.close();

  // ---------- 2) Skeletons contra la pantalla real ----------
  const ctx2 = await b.newContext({ viewport: { width: 1440, height: 900 } });
  await ctx2.addInitScript(() => { try { localStorage.mkAgent = '1'; } catch (e) {} });
  const q = await ctx2.newPage();
  const huella = (sel, nivel) => q.evaluate(([s, n]) => {
    let el = document.querySelector(s);
    if (!el) return null;
    for (let i = 0; i < n && el.firstElementChild; i++) el = el.firstElementChild;
    const r = el.getBoundingClientRect();
    return { w: Math.round(r.width), h: Math.round(el.scrollHeight), hijos: [...el.children].slice(0, 12).map((c) => { const k = c.getBoundingClientRect(); return `${Math.round(k.width)}x${Math.round(k.height)}`; }) };
  }, [sel, nivel]);
  const pantallas = ['pagina', 'editor', 'checkout', 'reportes', 'equipo', 'comprador', 'panel-inicio', 'panel-lista', 'panel-pedidos', 'panel-cobros', 'panel-entregas', 'panel-fotos', 'panel-ficha', 'panel-cupones', 'panel-datos', 'panel-cuenta'];
  for (const s of pantallas) {
    await q.goto(`${BASE}/dev/skeleton?pantalla=${s}`, { waitUntil: 'domcontentloaded' }).catch(() => {});
    await q.waitForTimeout(400);
    const total = await q.evaluate(() => { const r = document.querySelector('[data-dev-skeleton]'); return r ? { bloques: r.querySelectorAll('.skeleton').length, h: r.scrollHeight } : null; }).catch(() => null);
    log('SKELETON ' + s, { skeleton: await huella('[data-dev-skeleton]', 1).catch(() => null), conBloques: total });
  }
  await b.close();
})();
