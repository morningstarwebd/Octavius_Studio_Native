const CDP = 'http://127.0.0.1:9222';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const targets = await (await fetch(`${CDP}/json`)).json();
const page = targets.find((t) => t.type === 'page');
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
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 900));
  return r.result.result.value;
};
await send('Runtime.enable');
const fileEl = await js(`(() => {
  const els = [...document.querySelectorAll('div, span, button')].filter(e => (e.innerText||'').trim() === 'File');
  if (!els.length) return null;
  const b = els[0].getBoundingClientRect();
  return { x: b.x + b.width/2, y: b.y + b.height/2, w: b.width, h: b.height };
})()`);
console.log('FILE_EL', JSON.stringify(fileEl));
if (fileEl) {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: fileEl.x, y: fileEl.y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: fileEl.x, y: fileEl.y, button: 'left', clickCount: 1 });
  await sleep(1200);
}
const menu = await js(`(() => {
  const items = [...document.querySelectorAll('div, span, button, li')].filter(e => {
    const t = (e.innerText||'').trim();
    return t.length > 0 && t.length < 60 && e.getBoundingClientRect().height > 0;
  }).map(e => {
    const b = e.getBoundingClientRect();
    return { t: (e.innerText||'').trim().replace(/\\n/g,' '), x: b.x + b.width/2, y: b.y + b.height/2 };
  }).filter((v, i, a) => a.findIndex(u => u.t === v.t && Math.abs(u.x - v.x) < 3) === i);
  return items.slice(0, 60);
})()`);
console.log('MENU_ITEMS', JSON.stringify(menu));
ws.close();
console.log('MENU_DONE');
