// Probe 17: perf snapshot + preview diag counter keys (sync discovery).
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
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 900));
  return r.result.result.value;
};
await send('Runtime.enable');
await sleep(5000); // let boot settle
const perf = await js(`window.__TAURI_INTERNALS__.invoke('octavius_perf_snapshot')`);
console.log('PERF_KEYS', JSON.stringify(Object.keys(perf || {}).sort(), null, 1));
const diag = await js(`window.__TAURI_INTERNALS__.invoke('octavius_preview_diag')`);
const counters = diag?.counters || {};
const interesting = Object.fromEntries(Object.entries(counters).filter(([k]) => /sync|audio|offset|drift|av/i.test(k)));
console.log('DIAG_SYNC_KEYS', JSON.stringify(interesting, null, 1));
console.log('DIAG_ALL_KEYS', JSON.stringify(Object.keys(counters).sort(), null, 1));
ws.close();
