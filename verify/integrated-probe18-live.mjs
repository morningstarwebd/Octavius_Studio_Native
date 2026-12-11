// Probe 18: full perf snapshot dump during 3-decoder playback (t=20s region).
import fs from 'node:fs';
const CDP = 'http://127.0.0.1:9222';
const OUT = 'D:/Octavius_Studio_Native/verify/integrated-stress/perf-dump.json';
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
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 900));
  return r.result.result.value;
};
const invoke = (cmd, args = {}) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
await send('Runtime.enable');
await sleep(5000);
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await invoke('octavius_playback_seek', { timeMs: 20000, origin: 'perf-dump' });
// UI play path (arms audio too): click Program Monitor + Space
const pm = await js(`(() => {
  const labels = [...document.querySelectorAll('div, span')].find(e => (e.innerText||'').trim() === 'Program Monitor');
  let el = labels;
  for (let i = 0; i < 4 && el?.parentElement; i++) el = el.parentElement;
  if (!el) return null;
  const b = el.getBoundingClientRect();
  return { x: b.x + b.width/2, y: b.y + b.height/2 };
})()`);
if (pm) {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: pm.x, y: pm.y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pm.x, y: pm.y, button: 'left', clickCount: 1 });
  await sleep(500);
}
await send('Input.dispatchKeyEvent', { type: 'keyDown', key: ' ', code: 'Space', windowsVirtualKeyCode: 32 });
await send('Input.dispatchKeyEvent', { type: 'keyUp', key: ' ', code: 'Space', windowsVirtualKeyCode: 32 });
await sleep(6000);
const perf = await invoke('octavius_perf_snapshot');
fs.writeFileSync(OUT, JSON.stringify(perf, null, 1));
const keys = Object.keys(perf || {}).sort();
console.log(`PERF_KEYS(${keys.length})`);
for (const k of keys) console.log(`  ${k} = ${perf[k]}`);
await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`).catch(() => {});
ws.close();
