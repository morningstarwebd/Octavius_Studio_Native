const targets = await (await fetch('http://127.0.0.1:9222/json')).json();
const page = targets.find((t) => t.type === 'page' && t.url.includes('localhost:3000'));
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
let seq = 0;
const pending = new Map();
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
};
const send = (method, params = {}) => new Promise((resolve) => {
  const id = ++seq;
  pending.set(id, resolve);
  ws.send(JSON.stringify({ id, method, params }));
});
const js = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  return r.result?.result?.value;
};
const invoke = (cmd, args = {}) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
await send('Runtime.enable');
const diag = await invoke('octavius_preview_diag');
const perf = await invoke('octavius_perf_snapshot');
const stream = await invoke('octavius_preview_decode_diagnosis', { enabled: true });
const transport = await invoke('octavius_playback_get_transport');
console.log(JSON.stringify({
  transport,
  gstCounters: Object.fromEntries(Object.entries(diag?.counters || {}).filter(([k]) => /gstreamer|decode|render|ring|underrun/i.test(k))),
  gstEvents: (diag?.events || []).filter((e) => /gstreamer|underrun/i.test(JSON.stringify(e))).slice(-12),
  perfGst: Object.fromEntries(Object.entries(perf || {}).filter(([k]) => /decode|underrun|ring|render|fps/i.test(k))),
  stream,
}, null, 2));
ws.close();
