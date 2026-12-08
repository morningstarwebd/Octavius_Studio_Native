// Stage 3: timeline edit ops with the correct {type, payload} wire shape.
const PORT = 9223;
const targets = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
const page = targets.find((t) => t.type === 'page' && t.url.includes('localhost:3000'));
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
let seq = 0; const pending = new Map();
ws.onmessage = (ev) => { const m = JSON.parse(ev.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } };
const send = (method, params = {}) => new Promise((resolve) => { const id = ++seq; pending.set(id, resolve); ws.send(JSON.stringify({ id, method, params })); });
const js = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (r.result?.exceptionDetails) throw new Error('JS exception: ' + (r.result.exceptionDetails.exception?.description ?? JSON.stringify(r.result.exceptionDetails)));
  return r.result?.result?.value;
};
const invoke = (cmd, args = {}) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
await send('Runtime.enable');
const out = { steps: [] };
const step = async (name, fn) => {
  const t0 = Date.now();
  try { const value = await fn(); out.steps.push({ name, ok: true, ms: Date.now() - t0, value }); return value; }
  catch (e) { out.steps.push({ name, ok: false, ms: Date.now() - t0, error: String(e?.message ?? e) }); return undefined; }
};
const brief = (p) => p && ({
  clips: Object.values(p.clips || {}).map((c) => `${c.id}:${c.display?.from}-${c.display?.to} trim ${c.trim?.from}-${c.trim?.to}`),
  v1: Object.values(p.tracks || {}).find((t) => t.type === 'video')?.clipIds,
});
const dispatch = (command) => invoke('octavius_dispatch', { command });
const project = await invoke('octavius_get_project');
const clip = Object.values(project.clips || {})[0];
if (!clip) throw new Error('expected the hydrated clip from the previous stage');
const clipId = clip.id;

await step('MOVE_CLIP -> 500', () => dispatch({ type: 'MOVE_CLIP', payload: { clipId, newStart: 500 } }).then(() => invoke('octavius_get_project')).then(brief));
await step('TRIM_CLIP -> 500..1500', () => dispatch({ type: 'TRIM_CLIP', payload: { clipId, display: { from: 500, to: 1500 }, trim: { from: 500, to: 1500 } } }).then(() => invoke('octavius_get_project')).then(brief));
await step('SPLIT_CLIP at 1000', () => dispatch({ type: 'SPLIT_CLIP', payload: { clipId, splitTimeMs: 1000 } }).then(() => invoke('octavius_get_project')).then(brief));
await step('UNDO -> one clip', () => invoke('octavius_undo').then(() => invoke('octavius_get_project')).then(brief));
await step('REDO -> two clips', () => invoke('octavius_redo').then(() => invoke('octavius_get_project')).then(brief));
await step('undo_redo_state', () => invoke('octavius_undo_redo_state'));
const ids = Object.keys((await invoke('octavius_get_project')).clips || {});
await step('DELETE_CLIP all', () => dispatch({ type: 'DELETE_CLIP', payload: { clipIds: ids } }).then(() => invoke('octavius_get_project')).then(brief));
await step('UNDO delete -> restored', () => invoke('octavius_undo').then(() => invoke('octavius_get_project')).then(brief));

await step('transport: seek 0', () => invoke('octavius_playback_seek', { timeMs: 0, origin: 'fourpanel-audit' }));
await step('transport: play', () => invoke('octavius_playback_play'));
const samples = [];
for (let i = 0; i < 6; i++) {
  await new Promise((r) => setTimeout(r, 250));
  const [t, diag] = await Promise.all([invoke('octavius_playback_get_transport'), invoke('octavius_preview_diag')]);
  const c = diag?.counters || {};
  samples.push({ i, playhead: t?.playhead_ms, playing: t?.playing, published: c['diag.ring.published'], dropped: c['diag.ring.dropped'], underruns: c['diag.render_underrun_total'] });
}
out.playback = samples;
await step('transport: pause', () => invoke('octavius_playback_pause'));
await step('transport: stop', () => invoke('octavius_playback_stop'));

console.log('RESULTS=' + JSON.stringify(out));
ws.close();
