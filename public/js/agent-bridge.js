// Puente para agentes: window.agent.snapshot() / act() / audit().
// Usa los nombres accesibles que ya tienen los controles (label, aria-label),
// sin atributos extra. Se carga con ?agent=1 o localStorage.mkAgent=1 (ver el
// cargador en la cabecera de la página); los visitantes comunes no lo cargan.
(() => {
  const SEL = 'input:not([type=hidden]),select,textarea,button,summary,a[href],[contenteditable=true],[role=switch],[role=tab],[role=slider],[role=button],[role=menuitem],[role=option],[role=checkbox],[role=radio]';
  const norm = (s) => (s || '').replace(/\s+/g, ' ').trim();
  const nameOf = (el) => {
    const al = el.getAttribute('aria-label');
    if (al) return norm(al);
    const by = el.getAttribute('aria-labelledby');
    if (by) return norm(by.split(' ').map((i) => document.getElementById(i)?.textContent).join(' '));
    if (el.labels?.length) {
      const l = el.labels[0].cloneNode(true);
      l.querySelectorAll('output,input,select').forEach((n) => n.remove());
      return norm(l.textContent);
    }
    return norm(el.textContent) || norm(el.getAttribute('title')) || norm(el.getAttribute('placeholder')) || norm(el.querySelector('img[alt]')?.getAttribute('alt')) || '';
  };
  const valueOf = (el) => {
    if (el.type === 'checkbox' || el.getAttribute('role') === 'switch')
      return el.checked ?? el.getAttribute('aria-checked') === 'true';
    if (el.tagName === 'BUTTON') return undefined;
    return el.getAttribute('aria-valuetext') || el.value;
  };
  const visible = (el) => !!(el.offsetWidth || el.offsetHeight || el.getClientRects().length)
    && !el.closest('dialog:not([open]),[inert],[aria-hidden=true],[hidden]');
  const all = () => [...document.querySelectorAll(SEL)].filter(visible).map((el) => ({ el, name: nameOf(el) }));
  const controls = () => all().filter((c) => c.name);
  // `ref` es el nombre del control. Si hay varios con el mismo nombre, se elige
  // con `nth` (1, 2, …) o con "Nombre#2".
  const find = (ref, nth) => {
    const m = /^(.*)#(\d+)$/.exec(ref);
    if (m) { ref = m[1]; nth = Number(m[2]); }
    const list = controls();
    const r = ref.toLowerCase();
    const hit = list.filter((c) => c.name.toLowerCase() === r);
    const part = hit.length ? hit : list.filter((c) => c.name.toLowerCase().includes(r));
    if (nth) {
      if (!part[nth - 1]) throw new Error(`"${ref}" no tiene un número ${nth} (hay ${part.length})`);
      return part[nth - 1].el;
    }
    if (part.length !== 1) throw new Error(part.length ? `"${ref}" es ambiguo (${part.length}): usá "${ref}#2"` : `no hay control "${ref}"`);
    return part[0].el;
  };
  // Como una persona: si otra cosa tapa el control (un diálogo abierto, por
  // ejemplo), el paso falla en vez de saltarse la tapa.
  const covered = (el) => {
    el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    const r = el.getBoundingClientRect();
    if (!r.width || !r.height) return null;
    const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    if (!top || el === top || el.contains(top) || top.contains(el) || el.labels?.[0]?.contains(top)) return null;
    // Dentro del mismo diálogo (por ejemplo el fondo que lo cierra) no es una tapa.
    if (top.closest('dialog')?.contains(el)) return null;
    return norm(top.getAttribute?.('aria-label') || top.closest?.('dialog,[role=dialog]')?.getAttribute('aria-labelledby') || top.tagName.toLowerCase());
  };
  const state = () => Object.fromEntries(controls().map((c) => [c.name, valueOf(c.el)]));
  const setNative = (el, v) => {
    const proto = el.tagName === 'SELECT' ? HTMLSelectElement : el.tagName === 'TEXTAREA' ? HTMLTextAreaElement : HTMLInputElement;
    Object.getOwnPropertyDescriptor(proto.prototype, 'value').set.call(el, String(v));
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  };
  const measureStyles = (m) => Object.fromEntries(Object.entries(m || {}).map(([sel, props]) => {
    const el = document.querySelector(sel);
    const cs = el && getComputedStyle(el);
    return [sel, cs ? Object.fromEntries(props.map((p) => [p, cs.getPropertyValue(p)])) : null];
  }));
  const audit = () => {
    const list = all();
    const sinNombre = list.filter((c) => !c.name).map((c) => c.el.outerHTML.replace(/\s+/g, ' ').slice(0, 140));
    const cuenta = {};
    list.filter((c) => c.name).forEach((c) => { cuenta[c.name] = (cuenta[c.name] || 0) + 1; });
    const repetidos = Object.fromEntries(Object.entries(cuenta).filter(([, n]) => n > 1));
    return { controles: list.length, sinNombre, repetidos };
  };

  // ---- Medir la página y revisar textos ----
  const rnd = Math.round;
  const root = () => document.querySelector('#mk-canvas .mk-store') || document.querySelector('.mk-store') || document.body;
  const rel = (r, o) => ({ x: rnd(r.left - o.left), y: rnd(r.top - o.top), w: rnd(r.width), h: rnd(r.height) });
  // Medidas de la página (el lienzo del editor o la tienda): tema, variables de
  // estilo, marco, y cada bloque con su posición, esquinas, sombra y si recorta.
  const measure = () => {
    const rootEl = root();
    const frame = rootEl.querySelector('.mk-page-frame') || rootEl.querySelector('.mk-wrap') || rootEl;
    const fr = frame.getBoundingClientRect();
    const fcs = getComputedStyle(frame);
    const vars = {};
    for (const m of (rootEl.getAttribute('style') || '').matchAll(/(--[\w-]+)\s*:\s*([^;]+)/g)) vars[m[1]] = m[2].trim();
    const grid = rootEl.querySelector('.mk-grid');
    const gcs = grid && getComputedStyle(grid);
    const nodes = [...rootEl.querySelectorAll('.mk-anode[data-node-id], .mk-grid > .mk-node')].filter(visible);
    const blocks = nodes.map((el) => {
      const inner = el.querySelector(':scope > *:not(.mk-anode-box)') || el.firstElementChild || el;
      const ics = getComputedStyle(inner);
      const kind = [...el.querySelectorAll('[class*="mk-"]')].map((e) => [...e.classList].find((c) => /^mk-(?!anode|node)/.test(c))).find(Boolean) || '';
      const r = el.getBoundingClientRect();
      return {
        id: el.getAttribute('data-node-id') || el.getAttribute('data-bloque') || '', kind,
        ...rel(r, fr), radius: ics.borderRadius, shadow: ics.boxShadow === 'none' ? '' : 'sí',
        recorta: inner.scrollHeight > el.clientHeight + 1 || inner.scrollWidth > el.clientWidth + 1,
        _top: r.top, _bottom: r.bottom, _left: r.left, _right: r.right,
      };
    }).sort((a, b) => a.y - b.y || a.x - b.x);
    blocks.forEach((b, i) => {
      const prev = blocks.slice(0, i).filter((p) => p._left < b._right - 1 && p._right > b._left + 1).pop();
      b.huecoArriba = prev ? rnd(b._top - prev._bottom) : null;
      delete b._top; delete b._bottom; delete b._left; delete b._right;
    });
    return {
      tema: rootEl.getAttribute('data-theme') || '', modo: rootEl.getAttribute('data-mode') || '',
      viewport: { w: innerWidth, h: innerHeight }, variables: vars,
      marco: { w: rnd(fr.width), h: rnd(fr.height), padding: fcs.padding },
      grilla: grid ? { w: rnd(grid.getBoundingClientRect().width), margen: gcs.margin } : null,
      bloques: blocks,
    };
  };

  // Color de cualquier sintaxis CSS (oklch incluido) a [r,g,b,a] con un canvas.
  let cx;
  const rgba = (c) => {
    cx = cx || document.createElement('canvas').getContext('2d', { willReadFrequently: true });
    cx.canvas.width = cx.canvas.height = 1;
    cx.clearRect(0, 0, 1, 1); cx.fillStyle = '#000'; cx.fillStyle = c; cx.fillRect(0, 0, 1, 1);
    const d = cx.getImageData(0, 0, 1, 1).data;
    return [d[0], d[1], d[2], d[3] / 255];
  };
  const over = (top, bottom) => top.slice(0, 3).map((v, i) => v * top[3] + bottom[i] * (1 - top[3]));
  const lum = (c) => { const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]); };
  const contrastOf = (el) => {
    const layers = [];
    let hasImage = false;
    for (let e = el; e; e = e.parentElement) {
      const cs = getComputedStyle(e);
      if (cs.backgroundImage !== 'none') { hasImage = true; break; }
      const bg = rgba(cs.backgroundColor);
      if (bg[3] > 0) { layers.push(bg); if (bg[3] >= 0.99) break; }
    }
    if (hasImage) return null;
    let base = [255, 255, 255];
    for (const l of layers.reverse()) base = over(l, base);
    const fg = rgba(getComputedStyle(el).color);
    const text = over(fg, base);
    const [a, b] = [lum(text), lum(base)];
    return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
  };
  // Textos cortos que se parten en varias líneas, se cortan o se leen mal.
  // `max` es el largo máximo de lo que se considera un texto corto (precio,
  // botón, título, etiqueta).
  const textIssues = (opts = {}) => {
    const max = opts.max || 40;
    const out = [];
    const scope = opts.selector ? document.querySelector(opts.selector) : root();
    for (const el of scope.querySelectorAll('*')) {
      if (['SCRIPT', 'STYLE', 'NOSCRIPT', 'SVG', 'PATH'].includes(el.tagName.toUpperCase()) || !visible(el)) continue;
      const own = [...el.childNodes].filter((n) => n.nodeType === 3 && n.nodeValue.trim());
      if (!own.length) continue;
      const text = norm(own.map((n) => n.nodeValue).join(' '));
      if (text.length > max) continue;
      const cs = getComputedStyle(el);
      const er = el.getBoundingClientRect();
      if (er.width < 2 || er.height < 2 || cs.visibility === 'hidden' || cs.opacity === '0') continue;
      const tops = new Set();
      let right = -Infinity, bottom = -Infinity;
      for (const n of own) {
        const rg = document.createRange(); rg.selectNodeContents(n);
        for (const r of rg.getClientRects()) { if (r.width) { tops.add(rnd(r.top / 3)); right = Math.max(right, r.right); bottom = Math.max(bottom, r.bottom); } }
      }
      const kind = el.closest('button,.btn,a.btn') ? 'botón' : /price|precio/i.test(el.className) || /^\$\s?[\d.,]+/.test(text) ? 'precio' : /^H[1-6]$/.test(el.tagName) ? 'título' : 'texto';
      const found = [];
      if (tops.size > 1 && cs.whiteSpace !== 'pre-line') found.push({ problema: 'varias líneas', lineas: tops.size });
      // Cortado: el texto sale del recuadro de un ancestro que recorta.
      for (let a = el; a && a !== document.body; a = a.parentElement) {
        const acs = getComputedStyle(a);
        if (/hidden|clip|auto|scroll/.test(acs.overflowX + acs.overflowY)) {
          const ar = a.getBoundingClientRect();
          if (right > ar.right + 1 || bottom > ar.bottom + 1) { found.push({ problema: 'cortado', por: a.className.toString().slice(0, 40) }); break; }
        }
      }
      if (cs.textOverflow === 'ellipsis' && el.scrollWidth > el.clientWidth + 1) found.push({ problema: 'puntos suspensivos' });
      const ratio = contrastOf(el);
      const big = parseFloat(cs.fontSize) >= 24 || (parseFloat(cs.fontSize) >= 18.66 && Number(cs.fontWeight) >= 700);
      if (ratio !== null && ratio < (big ? 3 : 4.5)) found.push({ problema: 'contraste bajo', ratio: Math.round(ratio * 10) / 10 });
      for (const f of found) out.push({ texto: text, tipo: kind, ancho: rnd(er.width), ...f });
    }
    return out;
  };

  // ---- Diseño y movimiento ----
  // Una foto de cada caja de la página, para comparar con y sin animaciones.
  // Usa offset*/scroll*, que no cuentan translate ni scale: lo que difiera acá
  // no es el movimiento sino el diseño. `paint` suma el aspecto (en reposo).
  const PAINT = ['display', 'position', 'z-index', 'overflow-x', 'overflow-y', 'border-radius', 'border-width', 'border-color',
    'box-shadow', 'color', 'background-color', 'font-size', 'line-height', 'white-space', 'opacity', 'translate', 'scale', 'transform',
    'contain', 'align-items', 'justify-content', 'min-height', 'view-transition-name'];
  const pathOf = (el) => {
    const parts = [];
    for (let e = el; e && e !== document.body; e = e.parentElement) {
      parts.unshift(e.tagName.toLowerCase() + ':' + [...e.parentElement.children].filter((c) => !/^(SCRIPT|STYLE)$/.test(c.tagName)).indexOf(e));
    }
    return parts.join('>');
  };
  const lines = (el) => {
    const tops = new Set();
    for (const n of el.childNodes) {
      if (n.nodeType !== 3 || !n.nodeValue.trim()) continue;
      const rg = document.createRange(); rg.selectNodeContents(n);
      for (const r of rg.getClientRects()) if (r.width) tops.add(rnd((r.top - el.getBoundingClientRect().top) / 6));
    }
    return tops.size;
  };
  const layout = (opts = {}) => {
    const de = document.documentElement;
    const out = { page: { w: de.scrollWidth, h: de.scrollHeight, name: 'la página' } };
    for (const el of document.body.querySelectorAll('*')) {
      if (!(el instanceof HTMLElement) || /^(SCRIPT|STYLE|NOSCRIPT|TEMPLATE|OPTION)$/.test(el.tagName)) continue;
      // Lo cerrado (una sección o un menú plegado) no cuenta.
      if (!el.getClientRects().length || !el.checkVisibility({ visibilityProperty: true }) || el.closest('[data-leaving]')) continue;
      const cs = getComputedStyle(el);
      const e = { w: el.offsetWidth, h: el.offsetHeight, x: el.offsetLeft, y: el.offsetTop, lines: lines(el), scrollX: false, scrollY: false, cut: false };
      if (/auto|scroll/.test(cs.overflowX) && el.scrollWidth > el.clientWidth + 1) e.scrollX = true;
      if (/auto|scroll/.test(cs.overflowY) && el.scrollHeight > el.clientHeight + 1) e.scrollY = true;
      if (cs.textOverflow === 'ellipsis' && el.scrollWidth > el.clientWidth + 1) e.cut = true;
      if (opts.paint !== false) for (const p of PAINT) e[p] = cs.getPropertyValue(p);
      e.name = el.tagName.toLowerCase() + '.' + (el.getAttribute('class') || '').slice(0, 60) + ' «' + norm(el.textContent).slice(0, 30) + '»';
      out[pathOf(el)] = e;
    }
    return out;
  };
  // Transiciones y animaciones que cambian el diseño mientras se mueven (ancho,
  // alto, relleno, letra…): el texto se parte o la caja salta a mitad de camino.
  const RISKY = /^(all|width|height|(min|max)-(width|height|inline-size|block-size)|block-size|inline-size|padding.*|margin.*|font.*|letter-spacing|line-height|(row-|column-)?gap|flex.*|grid.*|border.*width|top|left|right|bottom|inset.*)$/;
  const kebab = (k) => k.replace(/[A-Z]/g, (c) => '-' + c.toLowerCase());
  const tag = (el) => (el.tagName.toLowerCase() + '.' + (el.getAttribute('class') || '').trim().split(/\s+/).slice(0, 8).join('.')).slice(0, 110);
  const motion = () => {
    const out = [];
    for (const el of [document.documentElement, ...document.body.querySelectorAll('*')]) {
      if (!(el instanceof HTMLElement) || !el.getClientRects().length) continue;
      for (const pseudo of ['', '::before', '::after', ...(el.tagName === 'DETAILS' ? ['::details-content'] : [])]) {
        const cs = getComputedStyle(el, pseudo || null);
        const dur = cs.transitionDuration.split(',').map(parseFloat);
        const bad = cs.transitionProperty.split(',').map((p) => p.trim()).filter((p, i) => RISKY.test(p) && dur[i % dur.length] > 0);
        if (bad.length) out.push({ how: 'transición', props: bad.join(' '), pseudo, el: tag(el) });
      }
    }
    for (const a of document.getAnimations()) {
      const t = a.effect?.target;
      if (!t || a instanceof CSSTransition) continue;
      const frames = a.effect.getKeyframes();
      const props = [...new Set(frames.flatMap((f) => Object.keys(f)))]
        .filter((k) => RISKY.test(kebab(k)) && new Set(frames.map((f) => f[k])).size > 1);
      if (props.length) out.push({ how: 'animación ' + (a.animationName || ''), props: props.map(kebab).join(' '), pseudo: a.effect.pseudoElement || '', el: tag(t) });
    }
    return out;
  };

  window.agent = {
    audit, measure, textIssues, layout, motion,
    snapshot: () => controls().map((c) => ({ name: c.name, role: c.el.getAttribute('role') || c.el.type || c.el.tagName.toLowerCase(), value: valueOf(c.el) })),
    async act({ steps, measure: m }) {
      const before = state();
      for (const [i, s] of steps.entries()) {
        try {
          const el = find(s.ref, s.nth);
          const tapa = covered(el);
          if (tapa) throw new Error(`"${s.ref}" está tapado por ${tapa}`);
          if (s.action === 'click') el.click();
          else if (s.action === 'check') { if (el.checked !== (s.value ?? true)) el.click(); }
          else setNative(el, s.value);
          await new Promise((r) => requestAnimationFrame(r));
        } catch (e) { return { ok: false, error: { step: i + 1, message: e.message } }; }
      }
      const after = state();
      const changed = Object.fromEntries(Object.entries(after).filter(([k, v]) => before[k] !== v));
      return { ok: true, changed, measure: measureStyles(m) };
    },
  };
})();
