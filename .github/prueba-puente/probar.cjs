// Recorre la app real con el puente window.agent: crea cuenta y tienda, visita
// cada pantalla y cada panel del editor, y anota controles sin nombre o repetidos.
const { chromium } = require('playwright');
const fs = require('fs');
const BASE = 'http://127.0.0.1:3000';
const OUT = 'prueba-salida';
fs.mkdirSync(OUT, { recursive: true });
const log = (k, v) => { const t = typeof v === 'string' ? v : JSON.stringify(v); console.log(k, t); fs.appendFileSync(OUT + '/log.txt', k + ' ' + t + '\n'); };

(async () => {
  const b = await chromium.launch();
  const ctx = await b.newContext({ viewport: { width: 1440, height: 900 } });
  // Por defecto el puente se carga desde la propia app (localStorage.mkAgent).
  await ctx.addInitScript(() => { try { localStorage.mkAgent = '1'; } catch (e) {} });
  const p = await ctx.newPage();
  let pase = null;
  p.on('framenavigated', (f) => { if (f === p.mainFrame()) log('nav', f.url()); });
  p.on('requestfailed', (r) => { if (/\/entrar\/pase/.test(r.url())) pase = r.url(); });
  p.on('pageerror', (e) => log('pageerror', { url: p.url(), msg: e.message.slice(0, 200) }));

  const ready = async () => {
    await p.waitForLoadState('networkidle').catch(() => {});
    await p.waitForFunction(() => window.agent, null, { timeout: 15000 }).catch(() => log('SIN-PUENTE', p.url()));
    await p.waitForTimeout(1500);
  };
  const audit = async (name) => {
    await ready();
    const r = await p.evaluate(() => (window.agent ? window.agent.audit() : { error: 'sin puente' })).catch((e) => ({ error: e.message }));
    const huella = await p.evaluate(() => {
      const el = document.querySelector('main') || document.body;
      const r = el.getBoundingClientRect();
      return { w: Math.round(r.width), h: Math.round(el.scrollHeight), hijos: [...(el.firstElementChild || el).children].slice(0, 12).map((c) => { const k = c.getBoundingClientRect(); return `${Math.round(k.width)}x${Math.round(k.height)}`; }) };
    }).catch(() => null);
    log('REAL ' + name, huella);
    log('AUDIT ' + name, { url: p.url(), controles: r.controles, sinNombre: (r.sinNombre || []).slice(0, 25), nSinNombre: (r.sinNombre || []).length, repetidos: r.repetidos, error: r.error });
  };
  const act = async (steps, m) => {
    try { return await p.evaluate(([st, mm]) => agent.act({ steps: st, measure: mm }), [steps, m]); }
    catch (e) { await p.waitForLoadState('networkidle').catch(() => {}); return { navegó: true, msg: e.message.slice(0, 80) }; }
  };
  const go = async (path, name) => { await p.goto(BASE + path, { waitUntil: 'networkidle' }).catch((e) => log('goto-error ' + path, e.message.slice(0, 120))); await audit(name || path); };

  try {
    // ---- Entrar y registro ----
    await go('/entrar', 'entrar');
    await go('/entrar?crear', 'entrar-crear');
    await p.getByLabel('Email').fill('prueba@example.com');
    await p.getByRole('button', { name: 'Mandarme el enlace' }).click();
    await p.waitForTimeout(2500);
    await audit('enlace-enviado');
    const m = fs.readFileSync('server.log', 'utf8').match(/Enlace para elegir contraseña de \S+: (\S+)/);
    await p.goto(m[1].replace(/^https?:\/\/[^/]+/, BASE), { waitUntil: 'networkidle' });
    await audit('elegir-clave');
    await act([{ ref: 'Tu nombre', value: 'Prueba' }, { ref: 'Contraseña nueva', value: 'Clave-de-prueba-123' }, { ref: 'Crear cuenta y entrar', action: 'click' }]);
    await p.waitForTimeout(4000);
    await audit('crear-tienda');
    await act([{ ref: 'Nombre de la tienda', value: 'Tienda Prueba' }, { ref: 'Dirección web', value: 'prueba' }, { ref: 'Crear mi tienda', action: 'click' }]);
    await p.waitForTimeout(7000);
    await ready();
    await act([{ ref: 'Saltar', action: 'click' }]);
    await p.waitForTimeout(1500);

    // ---- Panel de la tienda ----
    for (const s of ['', '/productos', '/pedidos', '/cobros', '/cupones', '/ventas', '/datos']) await go('/tienda/prueba' + s, 'panel' + (s || '/inicio'));
    await go('/cuenta', 'cuenta');
    await go('/mis-fotos', 'mis-fotos');
    await go('/terminos', 'terminos');
    await go('/comprar', 'comprar');
    await go('/mi-cuenta/entrar', 'mi-cuenta-entrar');

    // ---- Editor (vive en el subdominio de la tienda) ----
    await go('/tienda/prueba', 'volver-al-panel');
    await act([{ ref: 'DiseñoAbre el editor', action: 'click' }]);
    await p.waitForTimeout(4000);
    if (pase) await p.goto(pase.replace('https://', 'http://'), { waitUntil: 'networkidle' }).catch((e) => log('goto-pase-error', e.message));
    await p.waitForTimeout(12000);
    await audit('editor-inicio');
    // El asistente de página abre solo y tapa el editor: el puente debe negarse a clickear detrás.
    log('clic-con-asistente-abierto', await act([{ ref: 'Estilo', action: 'click' }]));
    log('cerrar-asistente', await act([{ ref: 'Cerrar asistente', action: 'click' }]));
    await p.waitForTimeout(1500);
    await audit('editor-sin-asistente');
    const bloques = await p.evaluate(() => agent.snapshot().filter((c) => /^Ajustes rápidos de/.test(c.name)).map((c) => c.name));
    log('bloques', bloques);
    for (const tab of ['Páginas', 'Bloques', 'Agregar', 'Estilo']) {
      const r = await act([{ ref: tab, action: 'click', nth: 1 }]);
      if (!r.ok) log('tab-no-abre ' + tab, r);
      await p.waitForTimeout(1500);
      await audit('editor-' + tab);
    }
    // Ajustes rápidos de cada bloque y su panel completo
    for (const n of bloques) {
      const r = await act([{ ref: n, action: 'click' }]);
      await p.waitForTimeout(1500);
      await audit('bloque ' + n);
      if (!r.ok) log('bloque-no-abre ' + n, r);
    }
    // Vista previa, celular
    await act([{ ref: 'Celular', action: 'click' }]); await p.waitForTimeout(1000); await audit('editor-celular');
    await act([{ ref: 'Computadora', action: 'click' }]); await p.waitForTimeout(500);
    await act([{ ref: 'Vista previa', action: 'click' }]); await p.waitForTimeout(1500); await audit('editor-vista-previa');
    await act([{ ref: 'Editar', action: 'click' }]); await p.waitForTimeout(1000);

    // ---- Medición en el panel Estilo ----
    await act([{ ref: 'Estilo', action: 'click', nth: 1 }]); await p.waitForTimeout(1500);
    const antes = await p.evaluate(() => agent.measure());
    log('MEDIDAS-antes', { tema: antes.tema, variables: antes.variables, marco: antes.marco, grilla: antes.grilla, bloques: antes.bloques.map((x) => `${x.kind || x.id} ${x.x},${x.y} ${x.w}x${x.h} r=${x.radius} hueco=${x.huecoArriba}`) });
    const resB = await act([
      { ref: 'Espacio entre widgets', value: 30 }, { ref: 'Esquinas', value: 16 },
      { ref: 'Margen izquierda en píxeles', value: 60 }, { ref: 'Margen derecha en píxeles', value: 60 },
      { ref: 'Relieve sutil', action: 'check', value: false }]);
    await p.waitForTimeout(500);
    const despues = await p.evaluate(() => agent.measure());
    log('MEDIDAS-despues', { resultado: resB, variables: despues.variables, marco: despues.marco, grilla: despues.grilla, bloques: despues.bloques.map((x) => `${x.kind || x.id} ${x.x},${x.y} ${x.w}x${x.h} r=${x.radius} hueco=${x.huecoArriba}`) });
    const cambio = {};
    for (const k of new Set([...Object.keys(antes.variables), ...Object.keys(despues.variables)])) if (antes.variables[k] !== despues.variables[k]) cambio[k] = [antes.variables[k], despues.variables[k]];
    log('MEDIDAS-cambiaron', { variables: cambio, marcoAntes: antes.marco.padding, marcoDespues: despues.marco.padding });
    // Textos de la página en este ancho
    log('TEXTOS-editor', (await p.evaluate(() => agent.textIssues())).slice(0, 40));
    // Clic normal (sin forzar) en el interruptor, para ver por qué falló antes
    try { await p.getByRole('switch', { name: 'Relieve sutil' }).click({ timeout: 6000 }); log('switch-clic-normal', 'ok'); }
    catch (e) { log('switch-clic-normal', 'FALLÓ: ' + e.message.slice(0, 700)); }
  } catch (e) { log('error', e.message.slice(0, 400)); }
  await b.close();
})();
