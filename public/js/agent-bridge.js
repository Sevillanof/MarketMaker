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
  const measure = (m) => Object.fromEntries(Object.entries(m || {}).map(([sel, props]) => {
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
  window.agent = {
    audit,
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
      return { ok: true, changed, measure: measure(m) };
    },
  };
})();
