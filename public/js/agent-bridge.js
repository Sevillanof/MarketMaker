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
  const find = (ref) => {
    const all = controls();
    const r = ref.toLowerCase();
    const hit = all.filter((c) => c.name.toLowerCase() === r);
    const part = hit.length ? hit : all.filter((c) => c.name.toLowerCase().includes(r));
    if (part.length !== 1) throw new Error(part.length ? `"${ref}" es ambiguo (${part.length})` : `no hay control "${ref}"`);
    return part[0].el;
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
          const el = find(s.ref);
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
