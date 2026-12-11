// Probe 12: source in/out state trace (video time + tc labels per step).
const CDP = 'http://127.0.0.1:9222';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const targets = await (await fetch(`${CDP}/json`)).json();
const page = targets.find((t) => t.type === 'page' && (t.url.includes('localhost:3000') || t.url.startsWith('tauri://localhost')));
if (!page) throw new Error('no page target');
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
let seq = 0;
const pending = new Map();
ws.onmessage = (ev) => { const m = JSON.parse(ev.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } };
const send = (method, params = {}) => new Promise((resolve, reject) => {
  const id = ++seq;
  pending.set(id, (m) => (m.error ? reject(new Error(JSON.stringify(m.error))) : resolve(m)));
  ws.send(JSON.stringify({ id, method, params }));
  setTimeout(() => { if (pending.has(id)) { pending.delete(id); reject(new Error(`CDP timeout: ${method}`)); } }, 60000);
});
const js = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, timeout: 60000 });
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 600));
  return r.result.result.value;
};
const SRCROOT_JS = `(() => {
  let el = [...document.querySelectorAll('button')].find(e => (e.getAttribute('aria-label')||'') === 'Set In Point (I)');
  if (!el) return null;
  for (let i = 0; i < 8 && el.parentElement; i++) {
    const p = el.parentElement; const b = p.getBoundingClientRect(); el = p;
    if (b.height >= 300 && b.width <= 760) break;
  }
  return el;
})()`;
const click = async (x, y) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
};
const clickLabel = async (re) => {
  const b = await js(`(() => {
    const root = ${SRCROOT_JS}; const scope = root || document;
    const btn = [...scope.querySelectorAll('button')].find(e => new RegExp(${JSON.stringify(re)}, 'i').test((e.getAttribute('aria-label')||'') + ' ' + (e.title||'')));
    if (!btn) return null;
    const r = btn.getBoundingClientRect();
    return { x: r.x + r.width/2, y: r.y + r.height/2, label: btn.getAttribute('aria-label')||btn.title };
  })()`);
  if (!b) throw new Error(`button not found: ${re}`);
  await click(b.x, b.y);
  await sleep(500);
  return b.label;
};
const state = () => js(`(() => {
  const root = ${SRCROOT_JS};
  const v = root?.querySelector('video') || document.querySelector('video');
  const texts = root ? [...root.querySelectorAll('div, span')].map(e=>(e.innerText||'').trim()).filter(t=>t.length<40) : [];
  return { vt: v ? v.currentTime : null, texts: texts.filter(t=>/\\d\\d:\\d\\d:\\d\\d:\\d\\d|--:--:--:--/.test(t) || /in|out/i.test(t)).slice(0,14) };
})()`);

await send('Page.enable');
await send('Runtime.enable');
await sleep(1000);
console.log('INIT', JSON.stringify(await state()));
await clickLabel('Set In Point');
console.log('AFTER_IN', JSON.stringify(await state()));
for (let i = 0; i < 10; i++) await clickLabel('Next Frame');
console.log('AFTER_10_STEPS', JSON.stringify(await state()));
await clickLabel('Set Out Point');
console.log('AFTER_OUT', JSON.stringify(await state()));
for (let i = 0; i < 30; i++) await clickLabel('Next Frame');
console.log('AFTER_30_MORE', JSON.stringify(await state()));
ws.close();
