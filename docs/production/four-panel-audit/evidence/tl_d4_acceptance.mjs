// TL-D4 runtime acceptance: locks are enforced by the authoritative Rust store.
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
const out = {};
const dispatch = (command) => invoke('octavius_dispatch', { command });

await invoke('octavius_new_project', { name: 'fourpanel-lock-acceptance' });
const project = await invoke('octavius_get_project');
const v1 = Object.values(project.tracks).find((t) => t.type === 'video').id;
const clipId = 'lock-clip-1';
const hydrated = JSON.parse(JSON.stringify(project));
hydrated.clips[clipId] = {
  id: clipId, type: 'video', trackId: v1, name: 'lock-clip',
  display: { from: 0, to: 1000 }, trim: { from: 0, to: 1000 }, details: {},
};
hydrated.tracks[v1].clipIds = [clipId];
await invoke('octavius_project_hydrate', { project: hydrated });

out.lockApplied = await dispatch({ type: 'UPDATE_TRACK', payload: { trackId: v1, locked: true } });
out.blocked = {
  move: await dispatch({ type: 'MOVE_CLIP', payload: { clipId, newStart: 500 } }),
  split: await dispatch({ type: 'SPLIT_CLIP', payload: { clipId, splitTimeMs: 500 } }),
  trim: await dispatch({ type: 'TRIM_CLIP', payload: { clipId, display: { from: 0, to: 500 } } }),
  delete: await dispatch({ type: 'DELETE_CLIP', payload: { clipIds: [clipId] } }),
  effect: await dispatch({ type: 'APPLY_EFFECT', payload: { clipId, effect: { id: 'e1', kind: 'brightness', params: {}, enabled: true } } }),
  removeTrack: await dispatch({ type: 'REMOVE_TRACK', payload: { trackId: v1 } }),
};
const afterBlocked = await invoke('octavius_get_project');
out.stateAfterBlocked = {
  clips: Object.keys(afterBlocked.clips).length,
  trackStillThere: Boolean(afterBlocked.tracks[v1]),
  display: Object.values(afterBlocked.clips)[0]?.display,
};

out.unlockApplied = await dispatch({ type: 'UPDATE_TRACK', payload: { trackId: v1, locked: false } });
out.allowedAfterUnlock = {
  move: await dispatch({ type: 'MOVE_CLIP', payload: { clipId, newStart: 400 } }),
  split: await dispatch({ type: 'SPLIT_CLIP', payload: { clipId, splitTimeMs: 700 } }),
};
const final = await invoke('octavius_get_project');
out.final = {
  clips: Object.values(final.clips).map((c) => `${c.id}:${c.display.from}-${c.display.to}`),
};

console.log('RESULTS=' + JSON.stringify(out));
ws.close();
