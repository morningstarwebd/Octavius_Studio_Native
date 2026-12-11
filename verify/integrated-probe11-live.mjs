// Probe 11: Source Monitor panel after selecting a media asset.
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
await sleep(1200);
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}

// close keyframe strip if open
if (await js(`!!document.querySelector('[data-kf-diamond]')`)) {
  const cb = await js(`(() => { const b=document.querySelector('button[aria-label="Close Keyframe Editor"]'); if(!b) return null; const r=b.getBoundingClientRect(); return {x:r.x+r.width/2,y:r.y+r.height/2}; })()`);
  if (cb) { await click(cb.x, cb.y); await sleep(800); }
}

// single-click the clip663 media row to load it in Source
const row = await js(`(() => {
  const d = [...document.querySelectorAll('div[data-no-panel-toggle]')].find(e => (e.innerText||'').includes('clip663.mp4'));
  if (!d) return null;
  const b = d.getBoundingClientRect();
  return { x: b.x + b.width/2, y: b.y + b.height/2 };
})()`);
console.log('ROW', JSON.stringify(row));
if (row) { await click(row.x, row.y); await sleep(1500); }

const src = await js(`(() => {
  const all = [...document.querySelectorAll('div, span')];
  const label = all.map(e=>(e.innerText||'').trim()).find(t=>t.startsWith('Source:'));
  const timecodes = all.map(e=>(e.innerText||'').trim()).filter(t=>/^--:--:--:--$|^\d\d:\d\d:\d\d:\d\d$/.test(t)).slice(0,8);
  const btns = [...document.querySelectorAll('button')].map(e=>{const b=e.getBoundingClientRect();return {label:e.getAttribute('aria-label')||e.title||(e.innerText||'').trim().slice(0,20),x:Math.round(b.x),y:Math.round(b.y)};}).filter(b=>b.y>60&&b.y<620&&b.x<480&&b.label);
  return { label, timecodes, btns: btns.slice(0,20) };
})()`);
console.log('SOURCE', JSON.stringify(src, null, 1));
const shot = await send('Page.captureScreenshot', { format: 'png' });
fs.mkdirSync('D:/Octavius_Studio_Native/verify/integrated-source', { recursive: true });
fs.writeFileSync('D:/Octavius_Studio_Native/verify/integrated-source/probe11.png', Buffer.from(shot.result.data, 'base64'));
ws.close();
