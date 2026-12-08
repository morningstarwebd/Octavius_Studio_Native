// Runtime integration driver for the four-panel audit.
// Connects to the Tauri shell's WebView2 CDP endpoint and drives the real
// application through window.__TAURI_INTERNALS__.invoke.
const PORT = 9223;

const targets = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
const page = targets.find((t) => t.type === 'page' && t.url.includes('localhost:3000'));
if (!page) throw new Error('editor page not found on CDP');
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
  if (r.result?.exceptionDetails) {
    throw new Error('JS exception: ' + JSON.stringify(r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails));
  }
  return r.result?.result?.value;
};
const invoke = (cmd, args = {}) =>
  js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
await send('Runtime.enable');

const out = { steps: [] };
const step = async (name, fn) => {
  const t0 = Date.now();
  try {
    const value = await fn();
    out.steps.push({ name, ok: true, ms: Date.now() - t0, value });
    return value;
  } catch (e) {
    out.steps.push({ name, ok: false, ms: Date.now() - t0, error: String(e?.message ?? e) });
    return undefined;
  }
};

// ── 1. Boot ────────────────────────────────────────────────────────────────
await step('boot: tauri internals present', () =>
  js(`Boolean(window.__TAURI_INTERNALS__ && typeof window.__TAURI_INTERNALS__.invoke === 'function')`));
await step('boot: ping', () => invoke('octavius_ping'));

// ── 2. Project lifecycle ─────────────────────────────────────────────────
const created = await step('project: new_project', () => invoke('octavius_new_project', { name: 'fourpanel-audit' }));
const rev0 = await step('project: revision after new', () => invoke('octavius_store_revision'));
const base = await step('project: get_project baseline', () => invoke('octavius_get_project'));
out.baseline = base && {
  id: base.id, name: base.name,
  tracks: Object.values(base.tracks || {}).map((t) => ({ id: t.id, type: t.type, name: t.name, order: t.order })),
  clips: Object.keys(base.clips || {}).length,
  sequences: Object.keys(base.sequences || {}).length,
  rootSequenceId: base.rootSequenceId,
  playhead: base.ui?.playheadTime,
};

// ── 3. Media import (Project Media path) ─────────────────────────────────
const imported = await step('media: import clip.mp4', () =>
  invoke('octavius_import_media', { path: 'D:\\Octavius_Studio_Native\\verify\\parity\\media\\clip.mp4' }));
out.imported = imported;
const afterImport = await step('media: project after import', () => invoke('octavius_get_project'));
out.afterImport = afterImport && {
  mediaAssets: (afterImport.mediaAssets || []).map((a) => ({
    id: a.id, name: a.name, kind: a.kind, nativePath: a.nativePath, duration: a.duration,
    width: a.width, height: a.height, fps: a.fps, storageMode: a.storageMode, sizeBytes: a.sizeBytes,
  })),
  uploads: (afterImport.uploads || []).map((u) => ({ id: u.id, fileName: u.fileName, nativePath: u.nativePath, duration: u.duration })),
};

console.log('RESULTS=' + JSON.stringify(out));
ws.close();
