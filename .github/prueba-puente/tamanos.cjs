// Prueba de tamaños en el editor real (después de probar.cjs, que crea la
// tienda "prueba"): cada widget × diseño en su tamaño por defecto, mínimo y a
// media pantalla. Revisa que ningún bloque del lienzo recorte su contenido
// (el editor tiene que mostrar el mismo alto que la tienda) y arrastra la
// esquina de cada bloque para achicarlo y agrandarlo al máximo.
const { chromium } = require('playwright');
const { execFileSync } = require('child_process');
const fs = require('fs');
const BASE = 'http://127.0.0.1:3000';
const DB = process.env.DATABASE_URL;
const OUT = 'prueba-salida';
const FOTOS = ['Banner', 'Testimonials', 'Card', 'CategoryPage'];
fs.mkdirSync(OUT, { recursive: true });
const W = JSON.parse(fs.readFileSync(process.env.WIDGETS_JSON, 'utf8'));
const log = (k, v) => { const t = typeof v === 'string' ? v : JSON.stringify(v); console.log(k, t); fs.appendFileSync(OUT + '/tamanos.txt', k + ' ' + t + '\n'); };
const sql = (q) => execFileSync('psql', [DB, '-At', '-c', q]).toString().trim();
const PAGE = () => sql("select p.id from pages p join tenants t on t.id=p.tenant_id where t.slug='prueba' and p.slug='home'");
const save = (doc) => {
  const page = PAGE();
  const js = JSON.stringify(doc).replace(/'/g, "''");
  const vid = sql(`insert into page_versions(page_id, tenant_id, number, doc) select '${page}', tenant_id, (select coalesce(max(number),0)+1 from page_versions where page_id='${page}'), '${js}'::jsonb from pages where id='${page}' returning id`).split('\n')[0];
  sql(`update pages set current_version_id='${vid}' where id='${page}'`);
};
const current = () => JSON.parse(sql(`select v.doc from pages p join page_versions v on v.id=p.current_version_id where p.id='${PAGE()}'`));
// Filas de prueba: [ancho, alto] en celdas.
const rowsFor = (l) => {
  const [minW, , minH, , , defH] = l;
  const rows = [[[48, defH]], [[48, minH]]];
  if (minW <= 24) rows.push([[24, minH], [24, defH]]);
  if (minW <= 16) rows.push([[16, minH], [16, minH], [16, minH]]);
  if (minW < 16) rows.push(Array(Math.floor(48 / minW)).fill([minW, minH]));
  return rows;
};
const build = (t, design) => {
  const nodes = []; let y = 0; let i = 0;
  for (const row of rowsFor(W[t].limits)) {
    let x = 0;
    for (const [w, h] of row) {
      const n = JSON.parse(JSON.stringify(W[t].node));
      n.id = `b${++i}`; n.pos = { x, y }; n.size = { w, h }; n.look = { design, color: '' };
      nodes.push(n); x += w;
    }
    y += Math.max(...row.map((r) => r[1]));
  }
  return { nodes, theme: 'light', schema: 3 };
};
// En el lienzo: alto natural del contenido (como la tienda) contra el alto del bloque.
const crops = () => [...document.querySelectorAll('#mk-canvas .mk-anode[data-node-id]')].map((el) => {
  const c = el.querySelector('.mk-content');
  const now = c.offsetHeight;
  c.style.height = 'auto';
  const natural = Math.max(c.offsetHeight, c.firstElementChild ? c.firstElementChild.scrollHeight : 0);
  c.style.removeProperty('height');
  return { id: el.dataset.nodeId, now, natural };
}).filter((r) => r.natural > r.now + 2);

(async () => {
  const b = await chromium.launch();
  const ctx = await b.newContext({ viewport: { width: 1440, height: 900 } });
  await ctx.addInitScript(() => { try { localStorage.mkAgent = '1'; } catch (e) {} });
  const p = await ctx.newPage();
  let pase = null;
  p.on('requestfailed', (r) => { if (/\/entrar\/pase/.test(r.url())) pase = r.url(); });
  const errs = []; p.on('pageerror', (e) => errs.push(e.message.slice(0, 160)));
  const act = (steps) => p.evaluate((st) => agent.act({ steps: st }), steps).catch((e) => ({ error: e.message.slice(0, 80) }));
  const ready = async () => { await p.waitForLoadState('networkidle').catch(() => {}); await p.waitForFunction(() => window.agent, null, { timeout: 15000 }).catch(() => {}); await p.waitForTimeout(800); };
  try {
    await p.goto(BASE + '/entrar'); await ready();
    await act([{ ref: 'Email', value: 'prueba@example.com' }, { ref: 'Contraseña', value: 'Clave-de-prueba-123' }, { ref: 'Entrar', action: 'click' }]);
    await p.waitForTimeout(3000);
    await p.goto(BASE + '/tienda/prueba'); await ready();
    await act([{ ref: 'DiseñoAbre el editor', action: 'click' }]);
    await p.waitForTimeout(4000);
    if (pase) await p.goto(pase.replace('https://', 'http://')).catch(() => {});
    await p.waitForTimeout(6000);
    const editor = p.url();
    log('editor', editor);
    const open = async () => {
      await p.goto(editor); await ready(); await p.waitForTimeout(2500);
      await act([{ ref: 'Entendido', action: 'click' }, { ref: 'Cerrar asistente', action: 'click' }]);
      await p.waitForTimeout(800);
    };
    let total = 0, conRecorte = 0;
    for (const t of Object.keys(W).filter((k) => !W[k].modal_only)) {
      for (const [design, name] of W[t].designs) {
        save(build(t, design));
        await open();
        const r = await p.evaluate(crops);
        const sizes = current().nodes.map((n) => `${n.id}:${n.size.w}x${n.size.h}`).join(' ');
        total++;
        // Capturas de los que se recortaban antes del PR #249, para comparar.
        if (FOTOS.includes(t)) {
          for (const n of current().nodes) {
            const el = p.locator(`#mk-canvas .mk-anode[data-node-id="${n.id}"]`);
            await el.screenshot({ path: `${OUT}/editor-${t}-${design}-${n.id}-${n.size.w}x${n.size.h}.png` }).catch(() => {});
          }
        }
        if (r.length) { conRecorte++; log('RECORTA', { t, design: name, bloques: r, tamaños: sizes }); }
        else log('ok', { t, design: name, tamaños: sizes });
      }
      // Arrastrar la esquina del primer bloque: al mínimo y al máximo.
      save(build(t, W[t].designs[0][0]));
      await open();
      const box = async () => p.evaluate(() => { const e = document.querySelector('#mk-canvas .mk-anode[data-node-id="b1"]'); e.scrollIntoView({ block: 'start' }); const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; });
      const drag = async (dx, dy) => {
        const h = await p.$('#mk-canvas .mk-anode[data-node-id="b1"] .mk-handle-se');
        if (!h) return false;
        await h.scrollIntoViewIfNeeded(); await p.waitForTimeout(200);
        const hb = await h.boundingBox();
        const x0 = hb.x + hb.width / 2, y0 = hb.y + hb.height / 2;
        await p.mouse.move(x0, y0); await p.mouse.down();
        for (let i = 1; i <= 12; i++) await p.mouse.move(x0 + dx * i / 12, y0 + dy * i / 12);
        await p.mouse.up(); await p.waitForTimeout(2500);
        return true;
      };
      const r0 = await box();
      await p.mouse.click(r0[0] + r0[2] / 2, r0[1] + Math.min(40, r0[3] / 2)); await p.waitForTimeout(400);
      const okMin = await drag(-2500, -2500);
      const n1 = current().nodes.find((n) => n.id === 'b1');
      const cropMin = await p.evaluate(crops);
      const okMax = okMin && await drag(2500, 1600);
      const n2 = current().nodes.find((n) => n.id === 'b1');
      log('ARRASTRE', { t, limites: W[t].limits, alMinimo: `${n1.size.w}x${n1.size.h}`, recortaAlMinimo: cropMin.filter((c) => c.id === 'b1').length > 0, alMaximo: `${n2.size.w}x${n2.size.h}`, manija: okMin });
    }
    log('RESUMEN', { casos: total, conRecorte, errores: errs.slice(0, 10) });
  } catch (e) { log('error', e.message.slice(0, 300)); }
  await b.close();
})();
