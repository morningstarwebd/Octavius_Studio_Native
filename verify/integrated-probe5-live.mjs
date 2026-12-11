// Probe 5: open full Keyframe Editor, find diamonds.
import fs from 'node:fs';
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
const click = async (x, y) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
};
await send('Page.enable');
await send('Runtime.enable');
await sleep(1000);
const btn = await js(`(() => {
  const b = document.querySelector('button[aria-label="Open Keyframe Editor"]');
  if (!b) return null;
  const r = b.getBoundingClientRect();
  return { x: r.x + r.width/2, y: r.y + r.height/2 };
})()`);
console.log('OPEN_BTN', JSON.stringify(btn));
if (btn) { await click(btn.x, btn.y); await sleep(1500); }
const probe = await js(`(() => {
  const q = (sel) => [...document.querySelectorAll(sel)].slice(0,6).map((e) => {
    const b = e.getBoundingClientRect();
    return { cls:(e.className.baseVal ?? e.className ?? '').toString().slice(0,70),
      x:Math.round(b.x), y:Math.round(b.y), w:Math.round(b.width), h:Math.round(b.height) };
  });
  return { diamonds: q('[data-kf-diamond]'), kfEls: q('[class*="keyframe" i]') };
})()`);
console.log('PROBE5', JSON.stringify(probe, null, 1));
const shot = await send('Page.captureScreenshot', { format: 'png' });
fs.writeFileSync('D:/Octavius_Studio_Native/verify/integrated-d10/probe5.png', Buffer.from(shot.result.data, 'base64'));
ws.close();
