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
  for (const [name, url] of [['entrar', '/entrar?crear'], ['editor', '/editor']]) {
    await p.goto(BASE + url, { waitUntil: 'networkidle' }).catch((e) => log('goto-error', e.message));
    await p.waitForTimeout(2500);
    log(name + '-url', p.url());
    log(name + '-snapshot', await p.evaluate(() => window.agent && window.agent.snapshot()).catch((e) => e.message));
    await p.screenshot({ path: `${OUT}/${name}.png` });
  }
  await b.close();
})();
