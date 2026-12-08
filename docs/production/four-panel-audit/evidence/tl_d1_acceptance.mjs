// TL-D1 runtime acceptance.
// 1. CLEAR_ALL via IPC -> root sequence survives, tracks cleared.
// 2. ADD_TRACK / SET_CANVAS / SET_FPS apply afterwards (previously bailed).
// 3. Restart acceptance: the FIXED post-Clear-All project shape is written to
//    autosave, the page reloads, and the project must be restored (not empty).
//    The real autosave bytes are backed up to disk and restored afterwards.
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
const out = {};
let { ws, js } = await connect();
const invoke = (cmd, args = {}) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);

// 1. Clear All
out.clearAllApplied = await invoke('octavius_dispatch', { command: { type: 'CLEAR_ALL' } });
let p = await invoke('octavius_get_project');
out.afterClear = { tracks: Object.keys(p.tracks || {}).length, sequences: Object.keys(p.sequences || {}).length, rootKept: Boolean(p.sequences?.[p.rootSequenceId]) };
// 2. Configure afterwards
const track = { id: 'audit-track-v2', type: 'video', group: 'video', name: 'V2', order: 1, locked: false, muted: false, hidden: false, clipIds: [], pairedTrackId: null, solo: false, appliedEffects: [] };
out.addTrackApplied = await invoke('octavius_dispatch', { command: { type: 'ADD_TRACK', payload: { track } } });
out.setCanvasApplied = await invoke('octavius_dispatch', { command: { type: 'SET_CANVAS', payload: { width: 640, height: 480 } } });
out.setFpsApplied = await invoke('octavius_dispatch', { command: { type: 'SET_FPS', payload: { fps: 24 } } });
p = await invoke('octavius_get_project');
out.afterConfigure = { tracks: Object.keys(p.tracks || {}).length, canvas: p.sequences[p.rootSequenceId]?.canvas, fps: p.sequences[p.rootSequenceId]?.fps };

// 3. Restart acceptance with the fixed shape in autosave
const raw = fs.readFileSync(BACKUP, 'utf8');
const fixed = JSON.parse(raw);
const root = fixed.rootSequenceId;
fixed.clips = {}; fixed.tracks = {};
if (fixed.sequences[root]) fixed.sequences[root].trackIds = [];
await js(`localStorage.setItem('acs_project_v1', ${JSON.stringify(JSON.stringify(fixed))})`);
out.injected = { rootKept: Boolean(fixed.sequences[root]), sequences: Object.keys(fixed.sequences).length };
await js(`location.reload()`).catch(() => {});
ws.close();
await new Promise((r) => setTimeout(r, 4000));
({ ws, js } = await connect());
await new Promise((r) => setTimeout(r, 1500));
out.afterRestart = await js(`(() => { const a = localStorage.getItem('acs_project_v1'); const p = a ? JSON.parse(a) : null; return p && { name: p.name, sequences: Object.keys(p.sequences || {}).length, rootKept: Boolean(p.sequences?.[p.rootSequenceId]), clips: Object.keys(p.clips || {}).length }; })()`);
const native = await js(`window.__TAURI_INTERNALS__.invoke('octavius_get_project', {})`);
out.nativeAfterRestart = { sequences: Object.keys(native.sequences || {}).length, rootKept: Boolean(native.sequences?.[native.rootSequenceId]), tracks: Object.keys(native.tracks || {}).length };
// restore the real autosave
await js(`localStorage.setItem('acs_project_v1', ${JSON.stringify(raw)})`);
out.restored = await js(`(() => { const a = localStorage.getItem('acs_project_v1'); const p = JSON.parse(a); return { bytes: a.length, name: p.name, clips: Object.keys(p.clips || {}).length }; })()`);

console.log('RESULTS=' + JSON.stringify(out));
ws.close();
