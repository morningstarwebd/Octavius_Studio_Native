// DOM probe for pointer-qualification selectors (D10/D24 exploration).
import path from 'node:path';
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
await send('Runtime.enable');
await sleep(1500);
const probe = await js(`(() => {
  const out = {};
  const q = (sel) => [...document.querySelectorAll(sel)].slice(0, 3).map((e) => {
    const b = e.getBoundingClientRect();
    return { tag: e.tagName, cls: (e.className.baseVal ?? e.className ?? '').toString().slice(0, 60),
      data: [...e.attributes].filter(a => a.name.startsWith('data-')).map(a => a.name + '=' + a.value.slice(0, 40)).join(' '),
      x: Math.round(b.x), y: Math.round(b.y), w: Math.round(b.width), h: Math.round(b.height) };
  });
  out.clipLike = q('[data-clip-id], [data-clip], div[class*="clip"]');
  out.timeline = q('[data-timeline-content]');
  out.keyframeLike = q('[data-keyframe], [data-kf-id], div[class*="keyframe"], svg [data-keyframe-id]');
  out.curveGraph = q('svg[class*="curve"], [data-curve-graph]');
  out.playhead = q('div[class*="playhead"]');
  return out;
})()`);
console.log(JSON.stringify(probe, null, 2));
const shot = await send('Page.captureScreenshot', { format: 'png' }).catch(() => null);
if (shot) {
  const fs = await import('node:fs');
  fs.mkdirSync(path.resolve('D:/Octavius_Studio_Native/verify/integrated-persist'), { recursive: true });
  fs.writeFileSync('D:/Octavius_Studio_Native/verify/integrated-persist/probe.png', Buffer.from(shot.result.data, 'base64'));
}
ws.close();
