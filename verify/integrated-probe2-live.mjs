// Probe 2: select a clip, open Keyframes tab, look for keyframe lane/diamonds.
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
const click = async (x, y, count = 1) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: count });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: count });
};
await send('Page.enable');
await send('Runtime.enable');
await sleep(1200);

// zoom state + first clip geometry
const info = await js(`(() => {
  const p = JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  const clips = Object.values(p.clips||{}).sort((a,b)=>a.display.from-b.display.from);
  const first = clips.find(c=>c.display.to>c.display.from);
  const els = [...document.querySelectorAll('div.clip')].map(e=>{const b=e.getBoundingClientRect();return {x:b.x,y:b.y,w:b.width,h:b.height};}).sort((a,b)=>a.x-b.x||a.y-b.y);
  return { zoom: p.ui?.zoom, playhead: p.ui?.playheadTime, clipCount: clips.length,
    first: first ? {id:first.id,from:first.display.from,to:first.display.to,trackId:first.trackId} : null,
    elCount: els.length, firstEls: els.slice(0,3) };
})()`);
console.log('INFO', JSON.stringify(info));

// click first clip element
const el = info.firstEls?.[0];
if (el) {
  await click(el.x + el.w / 2, el.y + el.h / 2, 1);
  await sleep(800);
}
// find Keyframes tab by text and click
const tab = await js(`(() => {
  const els = [...document.querySelectorAll('button, div, span')].filter(e => (e.innerText||'').trim() === 'Keyframes' || (e.innerText||'').trim() === 'Curve');
  return els.slice(0,4).map(e=>{const b=e.getBoundingClientRect();return {t:(e.innerText||'').trim().slice(0,20),x:b.x+b.width/2,y:b.y+b.height/2,w:b.width,h:b.height};});
})()`);
console.log('TABS', JSON.stringify(tab));
const kfTab = tab.find((t) => t.t === 'Keyframes') || tab[0];
if (kfTab) {
  await click(kfTab.x, kfTab.y, 1);
  await sleep(1200);
}
const probe = await js(`(() => {
  const q = (sel) => [...document.querySelectorAll(sel)].slice(0,5).map((e) => {
    const b = e.getBoundingClientRect();
    return { tag:e.tagName, cls:(e.className.baseVal ?? e.className ?? '').toString().slice(0,70),
      x:Math.round(b.x), y:Math.round(b.y), w:Math.round(b.width), h:Math.round(b.height) };
  });
  return {
    keyframeLike: q('[class*="keyframe" i], [data-kf], [data-keyframe]'),
    diamonds: q('svg [class*="keyframe" i], [style*="rotate(45deg)"]'),
    svgs: q('svg'),
    lanes: q('[class*="lane" i]'),
  };
})()`);
console.log('PROBE2', JSON.stringify(probe, null, 1));
const shot = await send('Page.captureScreenshot', { format: 'png' });
fs.writeFileSync('D:/Octavius_Studio_Native/verify/integrated-persist/probe2.png', Buffer.from(shot.result.data, 'base64'));
ws.close();
