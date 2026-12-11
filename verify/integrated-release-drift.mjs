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
const perf = () => js(`window.__TAURI_INTERNALS__.invoke('octavius_perf_snapshot')`);
await send('Runtime.enable');
for (let i = 0; i < 3; i++) {
  const s = await perf();
  console.log('DRIFT_SAMPLE', JSON.stringify({
    n: i, playing: s?.['audio.playing'], playheadMs: s?.['audio.playhead_ms'],
    driftAbsUs: s?.['av.drift_abs_us'], driftNegative: s?.['av.drift_negative'],
    audioMaster: s?.['av.audio_master'], clockValid: s?.['audio.clock_valid'],
    published: s?.['ring.published'],
  }));
  await sleep(1500);
}
ws.close();
console.log('DRIFT_DONE');
