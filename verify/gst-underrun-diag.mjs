// Focused diagnosis of the held-underrun / displaying-stale preview freeze.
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
await invoke('octavius_preview_decode_diagnosis', { enabled: true });
await invoke('octavius_playback_seek', { timeMs: 0, origin: 'underrun-diag' });
const armed = await invoke('octavius_playback_play');
console.log('ARMED=' + JSON.stringify(armed));
const samples = [];
for (let i = 0; i < 12; i++) {
  await new Promise((r) => setTimeout(r, 1000));
  const [transport, perf, diag, present] = await Promise.all([
    invoke('octavius_playback_get_transport'),
    invoke('octavius_perf_snapshot'),
    invoke('octavius_preview_diag'),
    invoke('octavius_preview_presentation_status'),
  ]);
  samples.push({
    t: i,
    playhead: transport?.playhead_ms,
    playing: transport?.playing,
    decode: Object.fromEntries(Object.entries(perf || {}).filter(([k]) => /decode|underrun|stall|provider/i.test(k))),
    ring: Object.fromEntries(Object.entries(perf || {}).filter(([k]) => /ring\.|fps|render\.frames/i.test(k))),
    diagDecode: Object.fromEntries(Object.entries(diag?.counters || {}).filter(([k]) => /decode|render|ring|gstreamer|gst\.|preroll|clock|worker/i.test(k))),
    lastError: diag?.counters?.['diag.last_error'] || '',
    gstReason: diag?.counters?.['diag.gstreamer_reason'] || '',
    monitor: present?.monitor,
  });
}
console.log(JSON.stringify(samples, null, 2));
ws.close();
