const CDP = 'http://127.0.0.1:9222';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let targets = await (await fetch(`${CDP}/json`)).json();
console.log('TARGETS0', JSON.stringify(targets.map((t) => ({ type: t.type, url: t.url, title: t.title }))));
await sleep(6000);
targets = await (await fetch(`${CDP}/json`)).json();
console.log('TARGETS1', JSON.stringify(targets.map((t) => ({ type: t.type, url: t.url, title: t.title }))));
const page = targets.find((t) => t.type === 'page' && t.url !== 'about:blank') || targets.find((t) => t.type === 'page');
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
const ui = await js(`(() => ({
  title: document.title, url: location.href,
  bodyLen: document.body ? document.body.innerText.length : 0,
  head: document.body ? document.body.innerText.slice(0, 200).replace(/\\n/g, ' | ') : '',
  tauri: typeof window.__TAURI_INTERNALS__,
}))()`);
console.log('UI', JSON.stringify(ui));
if (ui.tauri === 'object') {
  const s = await js(`window.__TAURI_INTERNALS__.invoke('octavius_perf_snapshot')`);
  console.log('PERF', JSON.stringify({
    gpuFrames: s?.['render.frames.gpu'], providers: s?.['decode.stream.providers'],
    durationMs: s?.['content.duration_ms'], raster: `${s?.['render.raster.width.p50']}x${s?.['render.raster.height.p50']}`,
  }));
}
ws.close();
console.log('REPROBE_DONE');
