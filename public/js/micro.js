/* Microinteracciones: los números marcados con data-mk-roll hacen rodar solo los
   dígitos que cambian. Una capa por encima muestra el cambio y el texto real no
   se mueve: la caja mide igual en todo momento. Con «reducir movimiento» no hace nada. */
(function () {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  var EASE = 'cubic-bezier(0.2, 0.8, 0.2, 1)';
  var DUR = 300;
  function col(next, prev) {
    var c = document.createElement('span');
    c.style.cssText = 'position:relative;display:inline-block;overflow:hidden;height:1.2em;line-height:1.2em';
    var roll = /\d/.test(next) && prev && /\d/.test(prev) && next !== prev;
    if (!roll) { c.textContent = next; return c; }
    var up = +next > +prev;
    [[prev, 0, up ? -100 : 100], [next, up ? 100 : -100, 0]].forEach(function (s, i) {
      var t = document.createElement('span');
      t.textContent = s[0];
      t.style.cssText = 'position:' + (i ? 'relative' : 'absolute') + ';left:0;top:0;display:block';
      t.animate([{ translate: '0 ' + s[1] + '%', opacity: i ? 0 : 1 }, { translate: '0 ' + s[2] + '%', opacity: i ? 1 : 0 }],
        { duration: DUR, easing: EASE, fill: 'both' });
      c.append(t);
    });
    return c;
  }
  function play(el, prev, next) {
    var cs = getComputedStyle(el);
    var old = el.querySelector(':scope > [data-mk-roll-layer]');
    if (old) old.remove();
    var layer = document.createElement('span');
    layer.setAttribute('data-mk-roll-layer', '');
    layer.setAttribute('aria-hidden', 'true');
    layer.style.cssText = 'position:absolute;inset:0;display:flex;justify-content:flex-end;align-items:center;pointer-events:none;white-space:pre;color:' + cs.color;
    var a = Array.from(next), b = Array.from(prev);
    a.forEach(function (ch, i) { layer.append(col(ch, b[b.length - a.length + i])); });
    el.style.color = 'transparent';
    el.append(layer);
    setTimeout(function () { layer.remove(); el.style.color = ''; }, DUR + 60);
  }
  function watch(el) {
    if (el.__mkRoll) return;
    el.__mkRoll = 1;
    var prev = el.firstChild ? el.firstChild.nodeValue || '' : '';
    new MutationObserver(function () {
      var t = el.firstChild;
      var next = t && t.nodeType === 3 ? t.nodeValue : '';
      if (next === prev) return;
      var was = prev; prev = next;
      if (was && next) play(el, was, next);
    }).observe(el, { characterData: true, childList: true, subtree: false });
  }
  function scan() { document.querySelectorAll('[data-mk-roll]').forEach(watch); }
  new MutationObserver(scan).observe(document.documentElement, { childList: true, subtree: true });
  scan();
})();
