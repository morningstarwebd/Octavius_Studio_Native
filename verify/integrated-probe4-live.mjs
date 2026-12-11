// Probe 4: find keyframe lane expander/containers after creation.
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

const dump = () => js(`(() => {
  const q = (sel) => [...document.querySelectorAll(sel)].slice(0,6).map((e) => {
    const b = e.getBoundingClientRect();
    return { cls:(e.className.baseVal ?? e.className ?? '').toString().slice(0,70),
      x:Math.round(b.x), y:Math.round(b.y), w:Math.round(b.width), h:Math.round(b.height),
      text:(e.innerText||'').trim().slice(0,24) };
  });
  return {
    diamonds: q('[data-kf-diamond]'),
    timelineLabel: q('div').filter((e)=>false),
    allKf: q('[class*="keyframe" i]'),
  };
})()`);
console.log('BEFORE_EXPAND', JSON.stringify(await dump(), null, 1));

// click TIMELINE expander in keyframes panel
const exp = await js(`(() => {
  const els = [...document.querySelectorAll('div, button, span')].filter(e => (e.innerText||'').trim() === 'TIMELINE');
  if (!els.length) return null;
  const b = els[0].getBoundingClientRect();
  return { x: b.x + 10, y: b.y + b.height/2 };
})()`);
console.log('EXPANDER', JSON.stringify(exp));
if (exp) { await click(exp.x, exp.y); await sleep(1000); }
console.log('AFTER_EXPAND', JSON.stringify(await dump(), null, 1));

// also select the Position X property row (lane may bind to selected property)
const pos = await js(`(() => {
  const els = [...document.querySelectorAll('div, button, span')].filter(e => (e.innerText||'').trim() === 'Position X');
  if (!els.length) return null;
  const b = els[0].getBoundingClientRect();
  return { x: b.x + 30, y: b.y + b.height/2 };
})()`);
console.log('POSROW', JSON.stringify(pos));
if (pos) { await click(pos.x, pos.y); await sleep(1000); }
console.log('AFTER_POS', JSON.stringify(await dump(), null, 1));
const shot = await send('Page.captureScreenshot', { format: 'png' });
fs.writeFileSync('D:/Octavius_Studio_Native/verify/integrated-d10/probe4.png', Buffer.from(shot.result.data, 'base64'));
ws.close();
