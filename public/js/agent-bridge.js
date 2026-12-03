// Puente para agentes (solo desarrollo): window.agent.snapshot() / act().
// Usa los nombres accesibles que ya tienen los controles (label, aria-label),
// sin atributos extra. Se carga con ?agent=1 o localStorage.mkAgent=1.
(() => {
  const SEL = 'input,select,textarea,button,[role=switch],[role=tab],[role=slider]';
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
    return norm(el.textContent) || el.getAttribute('title') || el.getAttribute('placeholder') || '';
  };
  const valueOf = (el) => {
    if (el.type === 'checkbox' || el.getAttribute('role') === 'switch')
      return el.checked ?? el.getAttribute('aria-checked') === 'true';
    if (el.tagName === 'BUTTON') return undefined;
    return el.getAttribute('aria-valuetext') || el.value;
  };
  const visible = (el) => !!(el.offsetWidth || el.offsetHeight || el.getClientRects().length);
  const controls = () => [...document.querySelectorAll(SEL)].filter(visible)
    .map((el) => ({ el, name: nameOf(el) })).filter((c) => c.name);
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
  window.agent = {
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
