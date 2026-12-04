// Prueba del puente window.agent contra la app real (corre en GitHub Actions).
const { chromium } = require('playwright');
const fs = require('fs');
const BASE = 'http://127.0.0.1:3000';
const OUT = 'prueba-salida';
fs.mkdirSync(OUT, { recursive: true });
const BRIDGE = fs.readFileSync('public/js/agent-bridge.js', 'utf8');
(async () => {
  const b = await chromium.launch();
  const ctx = await b.newContext({ viewport: { width: 1440, height: 900 } });
  await ctx.addInitScript(BRIDGE);
  const p = await ctx.newPage();
  const log = (k, v) => { console.log(k, typeof v === 'string' ? v : JSON.stringify(v)); fs.appendFileSync(OUT + '/log.txt', k + ' ' + JSON.stringify(v) + '\n'); };
  p.on('framenavigated', (f) => { if (f === p.mainFrame()) log('nav', f.url()); });
  let pase = null;
  p.on('requestfailed', (r) => { log('reqfail', r.url().slice(0, 200)); if (/\/entrar\/pase/.test(r.url())) pase = r.url(); });
  const snap = async (name) => {
    await p.waitForTimeout(2000);
    log(name + '-url', p.url());
    log(name + '-snapshot', await p.evaluate(() => window.agent && window.agent.snapshot()).catch((e) => e.message));
    await p.screenshot({ path: `${OUT}/${name}.png` });
  };
  const EMAIL = 'prueba@example.com';
  try {
    await p.goto(BASE + '/entrar?crear', { waitUntil: 'networkidle' });
    await p.getByLabel('Email').fill(EMAIL);
    await p.getByRole('button', { name: 'Mandarme el enlace' }).click();
    await p.waitForTimeout(2500);
    await snap('1-enlace-pedido');
    const sl = fs.readFileSync('server.log', 'utf8');
    const m = sl.match(/Enlace para elegir contraseña de \S+: (\S+)/);
    log('enlace', m ? m[1] : 'NO ENCONTRADO');
    if (m) {
      await p.goto(m[1].replace(/^https?:\/\/[^/]+/, BASE), { waitUntil: 'networkidle' });
      await snap('2-elegir-clave');
      await p.evaluate(() => agent.act({ steps: [{ ref: 'Tu nombre', value: 'Prueba' }, { ref: 'Contraseña nueva', value: 'Clave-de-prueba-123' }, { ref: 'Crear cuenta y entrar', action: 'click' }] })).then((r) => log('act-registro', r));
      await p.waitForTimeout(4000);
      await snap('3-despues-de-crear');
      await p.evaluate(() => agent.act({ steps: [{ ref: 'Nombre de la tienda', value: 'Tienda Prueba' }, { ref: 'Dirección web', value: 'prueba' }, { ref: 'Crear mi tienda', action: 'click' }] })).then((r) => log('act-tienda', r));
      await p.waitForTimeout(6000);
      await snap('4-despues-de-tienda');
      const act = async (steps, m) => {
        try { return await p.evaluate(([st, mm]) => agent.act({ steps: st, measure: mm }), [steps, m]); }
        catch (e) { await p.waitForLoadState('networkidle').catch(() => {}); return { navegó: true, msg: e.message.slice(0, 80) }; }
      };
      await act([{ ref: 'Saltar', action: 'click' }]).then((r) => log('act-saltar', r));
      await p.waitForTimeout(3000);
      log('url-tras-saltar', p.url());
      await act([{ ref: 'DiseñoAbre el editor', action: 'click' }]).then((r) => log('act-editar', r));
      await p.waitForTimeout(4000);
      if (pase) {
        await p.goto(pase.replace('https://', 'http://'), { waitUntil: 'networkidle' }).catch((e) => log('goto-pase-error', e.message));
        await p.waitForTimeout(12000);
      }
      await snap('5-editor');
      const names = await p.evaluate(() => agent.snapshot().map((c) => c.name));
      for (const re of [/estilo/i, /tienda/i, /tema/i]) {
        const n = names.find((x) => re.test(x));
        log('candidato ' + re, n || 'NO HAY');
      }
      const est = names.find((n) => /estilo/i.test(n)) || names.find((n) => /mi tienda/i.test(n));
      if (est) {
        await act([{ ref: est, action: 'click' }]).then((r) => log('act-estilo', r));
        await p.waitForTimeout(1500);
        await snap('6-estilo');
      }
    }
  } catch (e) { log('error', e.message); }
  log('server-log-cola', fs.readFileSync('server.log', 'utf8').slice(-1500));
  await b.close();
})();
