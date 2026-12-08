// Clear All closure verification.
// Stage A: native store brick proof via IPC (CLEAR_ALL -> ADD_TRACK no-op).
// Stage B: what a restart does when the post-Clear-All state is in autosave.
//   The real localStorage project is backed up to disk BEFORE any change and
//   restored byte-for-byte afterwards.
import fs from 'node:fs';
const PORT = 9223;
const BACKUP = process.env.TEMP + '/opencode/fourpanel/acs_project_v1.backup.json';

const connect = async () => {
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
  await send('Runtime.enable');
  return { ws, js };
};
const invokeOf = (js) => (cmd, args = {}) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);

const out = {};
let { ws, js } = await connect();
let invoke = invokeOf(js);

// ── Stage A: native store brick ───────────────────────────────────────────
out.stageA = {};
out.stageA.revisionBefore = await invoke('octavius_store_revision');
out.stageA.clearAllApplied = await invoke('octavius_dispatch', { command: { type: 'CLEAR_ALL' } });
const afterClear = await invoke('octavius_get_project');
out.stageA.afterClear = { tracks: Object.keys(afterClear.tracks || {}).length, sequences: Object.keys(afterClear.sequences || {}).length, rootSequenceId: afterClear.rootSequenceId };
const track = { id: 'audit-track-v2', type: 'video', group: 'video', name: 'V2', order: 1, locked: false, muted: false, hidden: false, clipIds: [], pairedTrackId: null, solo: false, appliedEffects: [] };
out.stageA.addTrackApplied = await invoke('octavius_dispatch', { command: { type: 'ADD_TRACK', payload: { track } } });
out.stageA.setFpsApplied = await invoke('octavius_dispatch', { command: { type: 'SET_FPS', payload: { fps: 24 } } });
const afterAdd = await invoke('octavius_get_project');
out.stageA.afterAddTrack = { tracks: Object.keys(afterAdd.tracks || {}).length, sequences: Object.keys(afterAdd.sequences || {}).length, rootSequenceId: afterAdd.rootSequenceId };

// ── Stage B: restart with the post-Clear-All state in autosave ───────────
out.stageB = {};
const raw = await js(`localStorage.getItem('acs_project_v1')`);
if (!raw) throw new Error('no acs_project_v1 to back up - aborting stage B');
fs.writeFileSync(BACKUP, raw, 'utf8');
out.stageB.backup = { bytes: raw.length, path: BACKUP };
out.stageB.recoveryBefore = await js(`localStorage.getItem('acs_project_v1_recovery') === null ? 'absent' : 'present'`);

// The exact shape TS CLEAR_ALL produces: sequences emptied, rootSequenceId kept.
const malformed = JSON.parse(raw);
malformed.sequences = {};
await js(`localStorage.setItem('acs_project_v1', ${JSON.stringify(JSON.stringify(malformed))})`);
out.stageB.injected = { bytes: JSON.stringify(malformed).length, sequences: 0, rootSequenceIdKept: Boolean(malformed.rootSequenceId) };

await js(`location.reload()`).catch(() => {});
ws.close();
// Reconnect after reload.
await new Promise((r) => setTimeout(r, 4000));
({ ws, js } = await connect());
invoke = invokeOf(js);
await new Promise((r) => setTimeout(r, 1500));

const after = await js(`(() => { const a = localStorage.getItem('acs_project_v1'); const b = localStorage.getItem('acs_project_v1_recovery'); const pa = a ? JSON.parse(a) : null; const pb = b ? JSON.parse(b) : null; return { activeBytes: a ? a.length : 0, active: pa && { name: pa.name, clips: Object.keys(pa.clips || {}).length, sequences: Object.keys(pa.sequences || {}).length, rootSequenceId: pa.rootSequenceId }, recoveryBytes: b ? b.length : 0, recovery: pb && { name: pb.name, clips: Object.keys(pb.clips || {}).length, sequences: Object.keys(pb.sequences || {}).length, rootSequenceIdKept: Boolean(pb.rootSequenceId) } }; })()`);
out.stageB.afterRestart = after;
const p = await invoke('octavius_get_project');
out.stageB.nativeAfterRestart = { tracks: Object.keys(p.tracks || {}).length, sequences: Object.keys(p.sequences || {}).length, rootSequenceId: p.rootSequenceId };

// ── Restore the original autosave bytes ──────────────────────────────────
await js(`localStorage.setItem('acs_project_v1', ${JSON.stringify(raw)})`);
await js(`localStorage.removeItem('acs_project_v1_recovery')`);
out.stageB.restored = await js(`(() => { const a = localStorage.getItem('acs_project_v1'); const p = JSON.parse(a); return { bytes: a.length, name: p.name, clips: Object.keys(p.clips || {}).length, recovery: localStorage.getItem('acs_project_v1_recovery') === null ? 'absent' : 'present' }; })()`);

console.log('RESULTS=' + JSON.stringify(out));
ws.close();
