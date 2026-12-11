const CDP = 'http://127.0.0.1:9222';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const targets = await (await fetch(`${CDP}/json`)).json();
const page = targets.find((t) => t.type === 'page');
if (!page) throw new Error('no page target');
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
const events = [];
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.method === 'Runtime.consoleAPICalled') {
    const args = (m.params.args || []).map((a) => a.value !== undefined ? String(a.value).slice(0, 300) : (a.description || '').slice(0, 300));
    events.push(`CONSOLE ${m.params.type}: ${args.join(' ')}`);
  } else if (m.method === 'Runtime.exceptionThrown') {
    events.push(`EXCEPTION: ${(m.params.exceptionDetails?.exception?.description || '').slice(0, 300)}`);
  } else if (m.method === 'Log.entryAdded') {
    events.push(`LOG ${m.params.entry.level}: ${m.params.entry.text.slice(0, 250)}`);
  }
  if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
};
let seq = 0;
const pending = new Map();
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
await send('Log.enable');
const press = async (x, y) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
};
const findFile = () => js(`(() => {
  const els = [...document.querySelectorAll('div, span, button')].filter(e => (e.innerText||'').trim() === 'File');
  for (const e of els) { const b = e.getBoundingClientRect(); if (b.width > 0) return { x: b.x + b.width/2, y: b.y + b.height/2 }; }
  return null;
})()`);
const findOpen = () => js(`(() => {
  const els = [...document.querySelectorAll('div, span, button, li, a')].filter(e => (e.innerText||'').trim().startsWith('Open Project'));
  for (const e of els) { const b = e.getBoundingClientRect(); if (b.width > 0 && b.width < 300) return { x: b.x + b.width/2, y: b.y + b.height/2 }; }
  return null;
})()`);
const filePt = await findFile();
await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: filePt.x, y: filePt.y });
await sleep(900);
await press(filePt.x, filePt.y);
await sleep(900);
let openPt = await findOpen();
for (let i = 0; i < 6 && !openPt; i++) { await sleep(700); openPt = await findOpen(); }
console.log('OPEN_PT', JSON.stringify(openPt));
if (openPt) {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: openPt.x, y: openPt.y });
  await sleep(500);
  await press(openPt.x, openPt.y);
}
await sleep(25000);
console.log('EVENTS_BEGIN');
for (const e of events.slice(-40)) console.log(e);
console.log('EVENTS_END count=' + events.length);
ws.close();
