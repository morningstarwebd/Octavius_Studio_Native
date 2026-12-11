const CDP = 'http://127.0.0.1:9222';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
await sleep(15000);
const targets = await (await fetch(`${CDP}/json`)).json();
const page = targets.find((t) => t.type === 'page');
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
const st = await js(`(() => ({
  url: location.href,
  lsKeys: Object.keys(localStorage),
  projLen: (localStorage.getItem('acs_project_v1') || '').length,
  bodyHead: document.body ? document.body.innerText.slice(0, 220).replace(/\\n/g, ' | ') : '',
}))()`);
console.log('STATE', JSON.stringify(st));
const s = await js(`window.__TAURI_INTERNALS__.invoke('octavius_perf_snapshot')`);
console.log('PERF', JSON.stringify({
  providers: s?.['decode.stream.providers'], durationMs: s?.['content.duration_ms'],
  gpuFrames: s?.['render.frames.gpu'], published: s?.['ring.published'],
}));
ws.close();
console.log('STATE_DONE');
