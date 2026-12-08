// Capturas reales de Productos y Pedidos con muchos datos (antes/después de paginar).
// Crea cuenta y tienda «prueba», carga datos con paginacion.sql y saca las capturas en capturas-pag/.
const { chromium } = require('playwright');
const { execFileSync } = require('child_process');
const fs = require('fs');
const BASE = 'http://127.0.0.1:3000';
const OUT = 'capturas-pag';
fs.mkdirSync(OUT, { recursive: true });
(async () => {
  const b = await chromium.launch();
  const ctx = await b.newContext({ viewport: { width: 1440, height: 900 } });
  ctx.setDefaultTimeout(60000);
  // El puente avisa cuando la página terminó de cargar y de activarse.
  await ctx.addInitScript(() => { try { localStorage.mkAgent = '1'; } catch (e) {} });
  const p = await ctx.newPage();
  p.on('pageerror', (e) => console.log('pageerror', e.message.slice(0, 200)));
  p.on('console', (c) => { if (c.type() === 'error') console.log('consola', c.text().slice(0, 200)); });
  const go = async (url) => { await p.goto(url, { waitUntil: 'load', timeout: 120000 }); await p.waitForLoadState('networkidle', { timeout: 45000 }).catch(() => console.log('red no quieta', url)); await p.waitForFunction(() => window.agent, null, { timeout: 30000 }).catch(() => console.log('sin puente', url)); await p.waitForTimeout(1500); };
  const shot = async (name) => { await p.waitForTimeout(1500); await p.screenshot({ path: `${OUT}/${name}.png` }); console.log('captura', name); };
  // Igual que probar.cjs: primero /entrar (calienta el programa) y después /entrar?crear.
  // Si el formulario se manda antes de activarse la página (queda en /entrar?email=…), se vuelve a intentar.
  await go(BASE + '/entrar');
  let m = null;
  for (let intento = 1; intento <= 5 && !m; intento++) {
    await go(BASE + '/entrar?crear');
    await p.waitForTimeout(3000 * intento);
    await p.getByLabel('Email').fill('prueba@example.com');
    await p.getByRole('button', { name: 'Mandarme el enlace' }).click();
    for (let i = 0; i < 12 && !m; i++) {
      await p.waitForTimeout(1000);
      m = fs.readFileSync('server.log', 'utf8').match(/Enlace para elegir contraseña de \S+: (\S+)/);
    }
    console.log('intento', intento, m ? 'ok' : 'sin enlace', p.url());
  }
  if (!m) { console.log('TEXTO', (await p.locator('body').innerText()).slice(0, 800)); await p.screenshot({ path: `${OUT}/error.png` }); throw new Error('no llegó el enlace'); }
  await go(m[1].replace(/^https?:\/\/[^/]+/, BASE));
  await p.getByLabel('Tu nombre').fill('Prueba');
  await p.getByLabel('Contraseña nueva').fill('Clave-de-prueba-123');
  await p.getByRole('button', { name: 'Crear cuenta y entrar' }).click();
  await p.waitForTimeout(4000);
  await p.getByLabel('Nombre de la tienda').fill('Tienda Prueba');
  await p.getByLabel('Dirección web').fill('prueba');
  await p.getByRole('button', { name: 'Crear mi tienda' }).click();
  await p.waitForTimeout(7000);
  await p.getByRole('button', { name: 'Saltar' }).click().catch(() => {});
  execFileSync('psql', [process.env.DATABASE_URL, '-v', 'ON_ERROR_STOP=1', '-f', '.github/prueba-puente/paginacion.sql'], { stdio: 'inherit' });
  await go(BASE + '/tienda/prueba/productos');
  await shot('productos');
  // Buscar «taza» (después: la resuelve el servidor).
  await p.getByPlaceholder('Buscar producto').fill('taza');
  await p.waitForTimeout(1200);
  await shot('productos-buscar');
  await go(BASE + '/tienda/prueba/pedidos');
  await shot('pedidos');
  // Cuántos datos llegaron al abrir cada pantalla (bytes de las respuestas del servidor).
  for (const ruta of ['productos', 'pedidos']) {
    let bytes = 0;
    const q = await ctx.newPage();
    q.on('response', async (r) => { if (/\/api\//.test(r.url())) bytes += (await r.body().catch(() => Buffer.alloc(0))).length; });
    await q.goto(BASE + '/tienda/prueba/' + ruta, { waitUntil: 'load', timeout: 90000 });
    await q.waitForLoadState('networkidle', { timeout: 150000 }).catch(() => {});
    await q.close();
    console.log('BYTES', ruta, bytes);
  }
  await b.close();
})();
