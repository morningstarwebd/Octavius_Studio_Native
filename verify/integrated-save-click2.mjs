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
const press = async (x, y) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
};
const findFile = () => js(`(() => {
  const els = [...document.querySelectorAll('div, span, button')].filter(e => (e.innerText||'').trim() === 'File');
  for (const e of els) { const b = e.getBoundingClientRect(); if (b.width > 0) return { x: b.x + b.width/2, y: b.y + b.height/2 }; }
  return null;
})()`);
const findSave = () => js(`(() => {
  const els = [...document.querySelectorAll('div, span, button, li, a')].filter(e => {
    const t = (e.innerText||'').trim();
    return (t === 'Save' || t.startsWith('Save ')) && !t.startsWith('Save As') && !t.startsWith('Save a') && !t.startsWith('Save All');
  });
  const cands = els.map(e => { const b = e.getBoundingClientRect(); return { x: b.x + b.width/2, y: b.y + b.height/2, w: b.width, t: (e.innerText||'').trim() }; }).filter(v => v.w > 0);
  cands.sort((a, b) => a.w - b.w);
  return cands[0] || null;
})()`);
const filePt = await findFile();
await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: filePt.x, y: filePt.y });
await sleep(900);
await press(filePt.x, filePt.y);
await sleep(900);
let savePt = await findSave();
for (let i = 0; i < 8 && !savePt; i++) { await sleep(700); savePt = await findSave(); }
console.log('SAVE_PT', JSON.stringify(savePt));
if (savePt) {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: savePt.x, y: savePt.y });
  await sleep(500);
  await press(savePt.x, savePt.y);
  console.log('SAVE_CLICKED');
} else {
  console.log('SAVE_NOT_FOUND');
}
await sleep(3000);
ws.close();
