const CDP = 'http://127.0.0.1:9222';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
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
await sleep(5000);
const ui = await js(`(() => ({
  title: document.title, url: location.href,
  bodyLen: document.body ? document.body.innerText.length : 0,
  head: document.body ? document.body.innerText.slice(0, 200).replace(/\\n/g, ' | ') : '',
}))()`);
console.log('UI', JSON.stringify(ui));
const s = await js(`window.__TAURI_INTERNALS__.invoke('octavius_perf_snapshot')`);
console.log('PERF', JSON.stringify({
  gpuFrames: s?.['render.frames.gpu'], backendPresent: s?.['render.frames.gpu'] !== undefined,
  decodeProviders: s?.['decode.stream.providers'], contentDurationMs: s?.['content.duration_ms'],
  rasterW: s?.['render.raster.width.p50'], rasterH: s?.['render.raster.height.p50'],
}));
await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_seek', { timeMs: 20000, origin: 'packaged-probe' })`);
await sleep(1500);
const s2 = await js(`window.__TAURI_INTERNALS__.invoke('octavius_perf_snapshot')`);
console.log('AFTER_SEEK', JSON.stringify({
  gpuFrames: s2?.['render.frames.gpu'], published: s2?.['ring.published'],
  decodeP50: s2?.['render.scene.decode.p50'], frameTotalP50: s2?.['render.frame.total.p50'],
}));
ws.close();
console.log('PACKAGED_PROBE_DONE');
