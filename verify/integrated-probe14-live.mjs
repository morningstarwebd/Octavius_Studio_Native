// Probe 14: JS click vs CDP click on Next Frame.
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
const vt = () => js(`document.querySelector('video')?.currentTime ?? null`);
await send('Runtime.enable');
await sleep(800);
console.log('START vt=', await vt());

// JS click
const jsClick = await js(`(() => {
  const b = [...document.querySelectorAll('button')].find(e => (e.getAttribute('aria-label')||'') === 'Next Frame (Right)');
  if (!b) return 'not found';
  b.click();
  return 'clicked';
})()`);
console.log('JSCLICK', jsClick);
await sleep(700);
console.log('AFTER_JS vt=', await vt());

// CDP click at button center
const rect = await js(`(() => {
  const b = [...document.querySelectorAll('button')].find(e => (e.getAttribute('aria-label')||'') === 'Next Frame (Right)');
  if (!b) return null;
  const r = b.getBoundingClientRect();
  return { x: r.x + r.width/2, y: r.y + r.height/2 };
})()`);
console.log('RECT', JSON.stringify(rect));
await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: rect.x, y: rect.y, button: 'left', clickCount: 1 });
await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: rect.x, y: rect.y, button: 'left', clickCount: 1 });
await sleep(700);
console.log('AFTER_CDP vt=', await vt());

// keyboard ArrowRight (surface shortcut path)
await send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 });
await send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'ArrowRight', code: 'ArrowRight', windowsVirtualKeyCode: 39 });
await sleep(700);
console.log('AFTER_KEY vt=', await vt());
ws.close();
