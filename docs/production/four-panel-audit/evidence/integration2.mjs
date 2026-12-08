// Stage 2: hydrated edit -> timeline ops -> undo/redo -> VCS -> recovery -> playback.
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
  clips: Object.values(p.clips || {}).map((c) => ({ id: c.id, type: c.type, track: c.trackId, from: c.display?.from, to: c.display?.to, trim: c.trim })),
  v1: Object.values(p.tracks || {}).find((t) => t.type === 'video')?.clipIds,
  playhead: p.ui?.playheadTime,
});

const project = await invoke('octavius_get_project');
const asset = (project.mediaAssets || [])[0];
if (!asset) throw new Error('no imported asset from stage 1');
const v1 = Object.values(project.tracks || {}).find((t) => t.type === 'video');
const clipId = 'audit-clip-1';
const hydrated = JSON.parse(JSON.stringify(project));
hydrated.clips[clipId] = {
  id: clipId, type: 'video', trackId: v1.id, assetId: asset.id, name: asset.name,
  display: { from: 0, to: 2000 }, trim: { from: 0, to: 2000 },
  details: { src: asset.nativePath, nativePath: asset.nativePath },
};
hydrated.tracks[v1.id].clipIds = [clipId];

await step('hydrate: one video clip on V1', () => invoke('octavius_project_hydrate', { project: hydrated }).then(() => invoke('octavius_get_project')).then(brief));
await step('revision after hydrate', () => invoke('octavius_store_revision'));

await step('dispatch: MOVE_CLIP to 500', () => invoke('octavius_dispatch', { command: { type: 'MOVE_CLIP', clipId, newStart: 500 } }).then((ok) => invoke('octavius_get_project')).then(brief));
await step('dispatch: TRIM_CLIP display 500..1500', () => invoke('octavius_dispatch', { command: { type: 'TRIM_CLIP', clipId, display: { from: 500, to: 1500 }, trim: { from: 500, to: 1500 } } }).then((ok) => invoke('octavius_get_project')).then(brief));
const splitResult = await step('dispatch: SPLIT_CLIP at 1000', () => invoke('octavius_dispatch', { command: { type: 'SPLIT_CLIP', clipId, splitTimeMs: 1000 } }).then((ok) => invoke('octavius_get_project')).then(brief));
await step('undo: back to one clip', () => invoke('octavius_undo').then(() => invoke('octavius_get_project')).then(brief));
await step('redo: split restored', () => invoke('octavius_redo').then(() => invoke('octavius_get_project')).then(brief));
await step('undo_redo_state', () => invoke('octavius_undo_redo_state'));

await step('vcs: save version', () => invoke('octavius_vcs_save_version', { message: 'four-panel audit runtime checkpoint' }));
await step('vcs: current state', () => invoke('octavius_vcs_current_state'));
await step('recovery: trigger snapshot after edit', async () => {
  await invoke('octavius_dispatch', { command: { type: 'MOVE_CLIP', clipId, newStart: 800 } });
  return invoke('octavius_vcs_trigger_recovery_snapshot');
});
await step('recovery: scan candidates', () => invoke('octavius_vcs_scan_recovery'));

await step('transport: seek 1000', () => invoke('octavius_playback_seek', { timeMs: 1000, origin: 'fourpanel-audit' }));
await step('transport: play', () => invoke('octavius_playback_play'));
const samples = [];
for (let i = 0; i < 8; i++) {
  await new Promise((r) => setTimeout(r, 500));
  const [t, diag, present] = await Promise.all([
    invoke('octavius_playback_get_transport'),
    invoke('octavius_preview_diag'),
    invoke('octavius_preview_presentation_status'),
  ]);
  const c = diag?.counters || {};
  samples.push({
    i, playhead: t?.playhead_ms, playing: t?.playing,
    published: c['diag.ring.published'], dropped: c['diag.ring.dropped'],
    underruns: c['diag.render_underrun_total'], skips: c['diag.render_skipped_stale'],
    presented: present?.monitor?.presentation_label,
  });
}
out.playback = samples;
await step('transport: pause', () => invoke('octavius_playback_pause'));
await step('preview: evaluate scene at playhead', () => invoke('octavius_evaluate_scene_at_playhead'));
await step('transport: stop', () => invoke('octavius_playback_stop'));

console.log('RESULTS=' + JSON.stringify(out));
ws.close();
