// Page-side interaction + observation library for the React session.
// Every action returns structured data; failure to find a control is reported
// explicitly rather than treated as success.
export const HELPERS = String.raw`(() => {
  const sleep = (ms) => new Promise(r => setTimeout(r, ms));
  window.__LT = [];
  try { new PerformanceObserver(l => { for (const e of l.getEntries())
    window.__LT.push({ start: +e.startTime.toFixed(1), duration: +e.duration.toFixed(1), name: e.name });
  }).observe({ entryTypes: ['longtask'] }); } catch (e) {}
  window.__R = (e) => { if (!e) return null; const b = e.getBoundingClientRect();
    return { x: +b.x.toFixed(1), y: +b.y.toFixed(1), w: +b.width.toFixed(1), h: +b.height.toFixed(1) }; };
  window.__CLK = (el) => { if (!el) return false; const r = el.getBoundingClientRect();
    const x = r.x + Math.min(8, r.width / 2), y = r.y + Math.min(8, r.height / 2);
    const o = { bubbles: true, cancelable: true, clientX: x, clientY: y };
    el.dispatchEvent(new PointerEvent('pointerdown', { ...o, pointerId: 1, isPrimary: true, button: 0 }));
    el.dispatchEvent(new MouseEvent('mousedown', { ...o, button: 0 }));
    el.dispatchEvent(new MouseEvent('mouseup', { ...o, button: 0 }));
    el.dispatchEvent(new PointerEvent('pointerup', { ...o, pointerId: 1, isPrimary: true, button: 0 }));
    el.dispatchEvent(new MouseEvent('click', { ...o, button: 0 })); return true; };
  window.__DBL = (el) => { if (!el) return false; const r = el.getBoundingClientRect();
    const o = { bubbles: true, cancelable: true, clientX: r.x + 20, clientY: r.y + 20 };
    for (let i = 0; i < 2; i++) {
      el.dispatchEvent(new PointerEvent('pointerdown', { ...o, pointerId: 1, isPrimary: true, button: 0, detail: i + 1 }));
      el.dispatchEvent(new MouseEvent('mousedown', { ...o, button: 0, detail: i + 1 }));
      el.dispatchEvent(new MouseEvent('mouseup', { ...o, button: 0, detail: i + 1 }));
      el.dispatchEvent(new PointerEvent('pointerup', { ...o, pointerId: 1, isPrimary: true, button: 0, detail: i + 1 }));
      el.dispatchEvent(new MouseEvent('click', { ...o, button: 0, detail: i + 1 }));
    }
    el.dispatchEvent(new MouseEvent('dblclick', { ...o, button: 0, detail: 2 })); return true; };
  window.__T = (text, scope) => [...(scope || document).querySelectorAll('[role="tab"],button,[role="menuitem"],div,span')]
    .filter(e => e.children.length === 0 && (e.textContent || '').trim() === text)
    .sort((a, b) => a.querySelectorAll('*').length - b.querySelectorAll('*').length)[0] || null;
  window.__ANIM = () => (document.getAnimations ? document.getAnimations() : []).map(a => {
    const t = a.effect && a.effect.target;
    let kf = [];
    try { kf = (a.effect && a.effect.getKeyframes ? a.effect.getKeyframes() : []).slice(0, 4)
      .map(k => ({ offset: k.offset, easing: k.easing,
        props: Object.keys(k).filter(x => !['offset', 'computedOffset', 'easing', 'composite'].includes(x)) })); } catch (e) {}
    return { currentTime: a.currentTime == null ? null : +Number(a.currentTime).toFixed(1),
      playState: a.playState, timing: a.effect && a.effect.getTiming ? a.effect.getTiming() : null,
      target: t ? (t.tagName + '.' + String(t.className || '').slice(0, 100)) : null, keyframes: kf };
  });
  window.__STATE = () => { let j = {}; try { j = JSON.parse(localStorage.getItem('acs_project_v1') || '{}'); } catch (e) {}
    return { selection: j.ui && j.ui.selection, playheadTime: j.ui && j.ui.playheadTime,
      clips: Object.keys(j.clips || {}).length, tracks: Object.keys(j.tracks || {}).length,
      markers: (j.timelineMarkers || []).length }; };
  window.__SNAP = () => {
    const panels = {}; document.querySelectorAll('[data-panel-id]').forEach(e =>
      panels[e.getAttribute('data-panel-id')] = { ...window.__R(e),
        cls: String(e.className || '').slice(0, 160), flight: e.getAttribute('data-expand-flight') });
    const tabs = [...document.querySelectorAll('[role="tab"]')].map(e => ({
      t: (e.textContent || '').trim().slice(0, 40), r: window.__R(e), sel: e.getAttribute('aria-selected') }));
    const videos = [...document.querySelectorAll('video')].map(v => ({ currentTime: +v.currentTime.toFixed(3),
      paused: v.paused, readyState: v.readyState, src: (v.currentSrc || v.src || '').slice(0, 120) }));
    const timeline = document.querySelector('[data-panel-id="timeline"]');
    return { ts: performance.now(), url: location.href, domNodes: document.querySelectorAll('*').length,
      panels, tabs, videos, animations: window.__ANIM(), state: window.__STATE(),
      longTasks: window.__LT.length, longTaskTail: window.__LT.slice(-6),
      memoryMB: performance.memory ? +(performance.memory.usedJSHeapSize / 1048576).toFixed(1) : null,
      panelText: timeline ? (timeline.innerText || '').trim().slice(0, 300) : null };
  };
  return true;
})()`;

export const ACTIONS = {
  baseline: `async () => window.__SNAP()`,

  timeline_dataset: `async () => {
    const t = document.querySelector('[data-panel-id="timeline"]');
    if (!t) return { ok: false, reason: 'timeline panel not found' };
    const cs = getComputedStyle(t);
    return { ok: true, panel: window.__R(t), bg: cs.backgroundColor,
      buttons: [...t.querySelectorAll('button')].map(e => ({ ...window.__R(e),
        title: e.getAttribute('title') || '', aria: e.getAttribute('aria-label') || '',
        text: (e.textContent || '').trim().slice(0, 40) })),
      clips: [...t.querySelectorAll('.clip')].map(e => ({ ...window.__R(e),
        id: e.getAttribute('data-clip-id'), title: e.getAttribute('title') || '',
        cls: String(e.className || '').slice(0, 120) })),
      lanes: [...t.querySelectorAll('[data-track-id]')].map(e => ({ ...window.__R(e),
        id: e.getAttribute('data-track-id') })),
      markers: [...t.querySelectorAll('[data-marker-id],[data-testid*="marker"]')].length,
      text: (t.innerText || '').trim().slice(0, 500) }; }`,

  play_pause: `async () => {
    const s = ms => new Promise(r => setTimeout(r, ms));
    const cands = [...document.querySelectorAll('button,[role="button"],[aria-label]')]
      .filter(e => /play/i.test((e.getAttribute('aria-label') || '') + ' ' + (e.getAttribute('title') || '') + ' ' + (e.textContent || '')));
    const b = cands.sort((a, c) => a.querySelectorAll('*').length - c.querySelectorAll('*').length)[0] || null;
    const before = window.__SNAP();
    const clicked = b ? window.__CLK(b) : false;
    await s(700);
    const during = window.__SNAP();
    if (b) window.__CLK(b);
    await s(250);
    const after = window.__SNAP();
    return { candidates: cands.length, clicked, label: b ? (b.getAttribute('aria-label') || b.textContent || '').trim().slice(0, 60) : null,
      before, during, after }; }`,

  select_clip: `async () => {
    const s = ms => new Promise(r => setTimeout(r, ms));
    const c = [...document.querySelectorAll('[data-panel-id="timeline"] .clip')].find(e => { const r = e.getBoundingClientRect(); return r.width > 2 && r.height > 2; }) || null;
    const before = window.__STATE();
    if (c) window.__CLK(c);
    await s(300);
    const el = c;
    return { found: !!c, id: c && (c.getAttribute('title') || c.getAttribute('data-clip-id')), rect: window.__R(c),
      cls: el ? String(el.className || '').slice(0, 200) : null, before, after: window.__STATE() }; }`,

  expand_timeline: `async () => {
    const s = ms => new Promise(r => setTimeout(r, ms));
    const p = document.querySelector('[data-panel-id="timeline"]');
    if (!p) return { ok: false, reason: 'no timeline panel' };
    const samples = [];
    const sample = async (label) => samples.push({ label, t: +performance.now().toFixed(1),
      panel: window.__R(p), flight: p.getAttribute('data-expand-flight'),
      cls: String(p.className || '').slice(0, 200),
      scrim: window.__R(document.querySelector('[data-expand-flight],[data-scrim],.panel-scrim')),
      anims: window.__ANIM() });
    await sample('t0');
    window.__DBL(p);
    await sample('dispatch');
    for (const [label, ms] of [['60ms', 60], ['120ms', 60], ['260ms', 140], ['420ms', 160], ['650ms', 230]]) {
      await s(ms); await sample(label); }
    return { ok: true, samples, state: window.__STATE() }; }`,

  tab_tour: `async () => {
    const s = ms => new Promise(r => setTimeout(r, ms));
    const labels = ['Effects', 'Text', 'Subtitle', 'Animations', 'Presets', 'Keyframes', 'Curve', 'Transitions', 'Recording', 'Video Scopes'];
    const out = [];
    for (const label of labels) {
      const el = window.__T(label);
      const before = window.__SNAP();
      if (el) window.__CLK(el);
      await s(320);
      const after = window.__SNAP();
      out.push({ label, found: !!el, rect: window.__R(el),
        tabsAfter: after.tabs.filter(x => x.sel === 'true').map(x => x.t),
        anims: after.animations.length, domDelta: after.domNodes - before.domNodes,
        panelText: after.panelText });
    }
    return out; }`,

  context_menu: `async () => {
    const s = ms => new Promise(r => setTimeout(r, ms));
    const c = [...document.querySelectorAll('[data-panel-id="timeline"] .clip')].find(e => e.getBoundingClientRect().width > 2) || null;
    if (!c) return { ok: false, reason: 'no .clip element in timeline' };
    const r = c.getBoundingClientRect();
    c.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true,
      clientX: r.x + 8, clientY: r.y + 8 }));
    await s(350);
    const items = [...document.querySelectorAll('[role="menuitem"]')].map(e => ({
      text: (e.textContent || '').trim().slice(0, 60), r: window.__R(e) }));
    return { ok: true, clipId: c.getAttribute('title') || c.getAttribute('data-clip-id'), items, anims: window.__ANIM() }; }`,

  effect_toggle: `async () => {
    const s = ms => new Promise(r => setTimeout(r, ms));
    const boxes = [...document.querySelectorAll('input[type="checkbox"]')].filter(e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; });
    const b = boxes[0] || null;
    const before = window.__STATE();
    if (b) window.__CLK(b);
    await s(250);
    return { found: !!b, checked: b ? b.checked : null, count: boxes.length, before, after: window.__STATE(),
      anims: window.__ANIM() }; }`,

  subtitle_edit: `async () => {
    const s = ms => new Promise(r => setTimeout(r, ms));
    const fields = [...document.querySelectorAll('input[type="text"],textarea,[contenteditable="true"]')]
      .filter(e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; });
    const f = fields[0] || null;
    const before = f ? (f.value !== undefined ? f.value : f.textContent) : null;
    if (f) { const set = Object.getOwnPropertyDescriptor(
      f.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype, 'value')?.set;
      if (set && f.value !== undefined) { set.call(f, 'Behavioral probe caption'); f.dispatchEvent(new Event('input', { bubbles: true })); }
      else if (f.isContentEditable) { f.textContent = 'Behavioral probe caption'; f.dispatchEvent(new Event('input', { bubbles: true })); } }
    await s(300);
    return { found: !!f, count: fields.length, before,
      after: f ? (f.value !== undefined ? f.value : f.textContent) : null, state: window.__STATE() }; }`,

  transition_apply: `async () => {
    const s = ms => new Promise(r => setTimeout(r, ms));
    const cards = [...document.querySelectorAll('button,[role="button"],div')]
      .filter(e => /cross dissolve|dip to black|fade/i.test((e.textContent || '') + ' ' + (e.getAttribute('title') || '')) && e.getBoundingClientRect().width > 10)
      .sort((a, b) => a.querySelectorAll('*').length - b.querySelectorAll('*').length);
    const c = cards[0] || null;
    const before = window.__STATE();
    if (c) window.__CLK(c);
    await s(350);
    return { found: !!c, text: c ? (c.textContent || '').trim().slice(0, 60) : null,
      candidates: cards.length, before, after: window.__STATE(), anims: window.__ANIM() }; }`,

  stress: `async () => {
    const s = ms => new Promise(r => setTimeout(r, ms));
    const t = document.querySelector('[data-panel-id="timeline"]');
    if (!t) return { ok: false };
    const r = t.getBoundingClientRect();
    const t0 = performance.now();
    let seeks = 0;
    for (let i = 0; i < 40; i++) {
      const x = r.x + 40 + (i % 20) * ((r.width - 80) / 20), y = r.y + 12;
      const el = document.elementFromPoint(x, y);
      if (el) { el.dispatchEvent(new MouseEvent('pointerdown', { bubbles: true, clientX: x, clientY: y, button: 0 }));
        el.dispatchEvent(new MouseEvent('pointerup', { bubbles: true, clientX: x, clientY: y, button: 0 }));
        el.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: x, clientY: y, button: 0 })); seeks++; }
      if (i % 8 === 0) await s(20);
    }
    const elapsed = +(performance.now() - t0).toFixed(1);
    const snap = window.__SNAP();
    return { ok: true, seeks, elapsedMs: elapsed, perSeekMs: +(elapsed / Math.max(seeks, 1)).toFixed(2),
      longTasks: snap.longTasks, longTaskTail: snap.longTaskTail, domNodes: snap.domNodes,
      memoryMB: snap.memoryMB, playheadTime: snap.state.playheadTime }; }`,

  final: `async () => window.__SNAP()`,
};
