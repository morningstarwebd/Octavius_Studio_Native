// Stage 4: localStorage autosave presence + hydrate fail-closed integrity.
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

await step('autosave: localStorage keys', () => js(`Object.keys(localStorage).filter(k => k.startsWith('acs_project'))`));
await step('autosave: stored project readable', () => js(`(() => { const raw = localStorage.getItem('acs_project_v1'); if (!raw) return null; const p = JSON.parse(raw); return { name: p.name, clips: Object.keys(p.clips || {}).length, tracks: Object.keys(p.tracks || {}).length, bytes: raw.length }; })()`));
await step('autosave: recovery backup key', () => js(`localStorage.getItem('acs_project_v1_recovery') === null ? 'absent' : 'present'`));

const before = await invoke('octavius_get_project');
out.clipsBefore = Object.keys(before.clips || {}).length;
await step('hydrate: garbage must be rejected', () => invoke('octavius_project_hydrate', { project: {} }));
const after = await invoke('octavius_get_project');
out.clipsAfterRejectedHydrate = Object.keys(after.clips || {}).length;
out.projectIdBefore = before.id; out.projectIdAfter = after.id;

console.log('RESULTS=' + JSON.stringify(out));
ws.close();
