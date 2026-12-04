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
      await p.goto(BASE + '/editor', { waitUntil: 'networkidle' });
      await p.waitForTimeout(6000);
      await snap('5-editor');
      const names = await p.evaluate(() => agent.snapshot().map((c) => c.name));
      const est = names.find((n) => /estilo/i.test(n));
      log('boton-estilo', est || 'NO HAY');
      if (est) {
        await p.evaluate((n) => agent.act({ steps: [{ ref: n, action: 'click' }] }), est);
        await snap('6-estilo');
      }
    }
  } catch (e) { log('error', e.message); }
  log('server-log-cola', fs.readFileSync('server.log', 'utf8').slice(-1500));
  await b.close();
})();
