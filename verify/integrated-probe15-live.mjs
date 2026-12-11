// Probe 15: where does the dangling caption clip reference originate?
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
  setTimeout(() => { if (pending.has(id)) { pending.delete(id); reject(new ThemeError()); } }, 60000);
  function ThemeError() { return new Error(`CDP timeout: ${method}`); }
});
const js = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, timeout: 60000 });
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 600));
  return r.result.result.value;
};
await send('Runtime.enable');
await sleep(700);
const out = await js(`(async () => {
  const T = 'xT-ohUe5dmIHpCu_nHBLg';
  const ls = JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  const native = await window.__TAURI_INTERNALS__.invoke('octavius_get_project');
  const scan = (p, label) => ({
    label,
    clipsHas: !!p?.clips?.[T],
    clipCount: Object.keys(p?.clips||{}).length,
    trackRefs: Object.entries(p?.tracks||{}).filter(([,t]) => (t.clipIds||[]).includes(T)).map(([id,t]) => id + ':' + t.name),
    dangling: Object.entries(p?.tracks||{}).flatMap(([id,t]) => (t.clipIds||[]).filter(cid => !p.clips?.[cid]).map(cid => id + '->' + cid)),
  });
  return [scan(ls, 'localStorage'), scan(native, 'native')];
})()`);
console.log(JSON.stringify(out, null, 1));
ws.close();
