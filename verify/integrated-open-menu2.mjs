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
const pt = await js(`(() => {
  const els = [...document.querySelectorAll('div, span, button')].filter(e => (e.innerText||'').trim() === 'File');
  const vis = els.map(e => { const b = e.getBoundingClientRect(); return { x: b.x + b.width/2, y: b.y + b.height/2, w: b.width }; }).filter(v => v.w > 0);
  return vis[0] || null;
})()`);
console.log('FILE_PT', JSON.stringify(pt));
if (pt) {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: pt.x, y: pt.y });
  await sleep(900);
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pt.x, y: pt.y, button: 'left', clickCount: 1 });
  await sleep(900);
}
const hits = await js(`(() => [...document.querySelectorAll('div, span, button, li, a')]
  .filter(e => {
    const t = (e.innerText||'').trim();
    const b = e.getBoundingClientRect();
    return /open|save|new project|import/i.test(t) && t.length < 60 && b.width > 0 && b.height > 0;
  })
  .map(e => { const b = e.getBoundingClientRect(); return { t: (e.innerText||'').trim().replace(/\\n/g,' '), x: b.x + b.width/2, y: b.y + b.height/2 }; })
  .slice(0, 30))()`);
console.log('HITS', JSON.stringify(hits));
ws.close();
console.log('HOVER_DONE');
