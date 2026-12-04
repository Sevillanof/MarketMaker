// Capturas reales (HOY) de los casos con problemas, en /dev/bloque. Salen en capturas/<nombre>.png
const { chromium } = require('playwright');
const fs = require('fs');
const BASE = 'http://127.0.0.1:3000';
fs.mkdirSync('capturas', { recursive: true });
const CASOS = [
  ['ficha-d3-1100', 'ProductSheet', 3, 'light', 1100],
  ['ficha-d4-1100', 'ProductSheet', 4, 'light', 1100],
  ['ficha-d5-1100', 'ProductSheet', 5, 'light', 1100],
  ['ficha-d2-1100', 'ProductSheet', 2, 'light', 1100],
  ['ficha-d2-360', 'ProductSheet', 2, 'light', 360],
  ['grilla-d3-1100', 'ProductGrid', 3, 'light', 1100],
  ['grilla-d2-770', 'ProductGrid', 2, 'light', 770],
  ['banner-d1-1100', 'Banner', 1, 'light', 1100],
  ['tarjeta-d1-dark', 'Card', 1, 'dark', 1100],
  ['contacto-d1-dark', 'Contact', 1, 'dark', 1100],
  ['contacto-d1-280', 'Contact', 1, 'light', 280],
  ['navbar-d1-360', 'Navbar', 1, 'light', 360],
  ['beneficios-d2-770', 'Benefits', 2, 'light', 770],
  ['faq-d3-1100', 'Faq', 3, 'light', 1100],
  ['testimonios-d2-dark', 'Testimonials', 2, 'dark', 1100],
];
(async () => {
  const b = await chromium.launch();
  const ctx = await b.newContext({ deviceScaleFactor: 1 });
  await ctx.route(/\/pkg\/.*\.(wasm|js)(\?.*)?$/, (r) => r.abort());
  const p = await ctx.newPage();
  for (const [n, tipo, d, tema, ancho] of CASOS) {
    await p.setViewportSize({ width: ancho, height: 700 });
    await p.goto(`${BASE}/dev/bloque?tipo=${tipo}&diseno=${d}&tema=${tema}`, { waitUntil: 'domcontentloaded' });
    await p.waitForTimeout(500);
    await p.screenshot({ path: `capturas/${n}.png`, fullPage: true });
    console.log('captura', n);
  }
  await b.close();
})();
