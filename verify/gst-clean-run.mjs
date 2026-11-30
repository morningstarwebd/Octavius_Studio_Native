// Freeze diagnosis on the existing project: play from a known clip's own
// start, then report the decoder's own window/backpressure snapshot.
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

const project = await invoke('octavius_get_project');
const clips = Object.values(project?.clips || {});
const target = clips.find((c) => (c.details?.nativePath || '').includes('8eeedcff156500e9'))
  || clips.find((c) => c.type === 'video');
const start = (target?.display?.from ?? 0) + 1000;
const seek = await invoke('octavius_playback_seek', { timeMs: start, origin: 'gst-clean-run' });
const armed = await invoke('octavius_playback_play');
const pdiag = await invoke('octavius_preview_diagnostics');
console.log('SETUP=' + JSON.stringify({
  clips: clips.map((c) => ({ id: c.id, type: c.type, from: c.display?.from, to: c.display?.to, native: c.details?.nativePath })),
  target: target?.id,
  start,
  seek,
  armed,
  pdiag,
}));

const samples = [];
for (let i = 0; i < 20; i++) {
  await new Promise((r) => setTimeout(r, 1000));
  const [transport, diag, present, perf] = await Promise.all([
    invoke('octavius_playback_get_transport'),
    invoke('octavius_preview_diag'),
    invoke('octavius_preview_presentation_status'),
    invoke('octavius_perf_snapshot'),
  ]);
  const counters = diag?.counters || {};
  samples.push({
    t: i,
    playhead: transport?.playhead_ms,
    playing: transport?.playing,
    published: perf['ring.published'] ?? null,
    dropped: perf['ring.dropped'] ?? null,
    monitor: present?.monitor?.presentation_label,
    underruns: counters['diag.render_underrun_total'],
    gst: {
      windows: counters['diag.gst.live_windows'],
      dead: counters['diag.gst.dead_windows'],
      error: counters['diag.gst.window_error'],
      deferrals: counters['diag.gst.capacity_deferrals'],
      recycled: counters['diag.gst.recycled_windows'],
      hits: counters['diag.gst.try_hits'],
      misses: counters['diag.gst.try_misses'],
      last_miss: counters['diag.gst.last_miss_reason'],
      pushed: counters['diag.gst.frames_pushed'],
      consumed: counters['diag.gst.frames_consumed'],
      depth: counters['diag.gst.buffer_depth'],
      capacity: counters['diag.gst.buffer_capacity'],
    },
    gstFailure: counters['diag.gstreamer_reason'] || '',
  });
}
console.log('SAMPLES=' + JSON.stringify(samples));
ws.close();
