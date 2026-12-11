// Integrated qualification: dialog Save/Open token flow over CDP.
// Phase A (this script): fire octavius_project_io_begin WITHOUT awaiting
// (the native dialog blocks it), poll for the token, then complete
// save (+ save_current) or load and verify against the saved file.
// The OS dialog itself is driven by verify/integrated-dialog-ui.ps1.
//
// Usage: node verify/integrated-dialog-cdp.mjs save|load <result.json>
import fs from 'node:fs';
import path from 'node:path';

const CDP = 'http://127.0.0.1:9222';
const OUT = path.resolve('D:/Octavius_Studio_Native/verify/integrated-dialog');
fs.mkdirSync(OUT, { recursive: true });
const mode = process.argv[2] || 'save';
const resultPath = process.argv[3] || path.join(OUT, `${mode}-result.json`);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const targets = await (await fetch(`${CDP}/json`)).json();
const page = targets.find((t) => t.type === 'page' && (t.url.includes('localhost:3000') || t.url.startsWith('tauri://localhost')));
if (!page) throw new Error('no page target');
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
let seq = 0;
const pending = new Map();
ws.onmessage = (ev) => { const m = JSON.parse(ev.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } };
const send = (method, params = {}) => new Promise((resolve, reject) => {
  const id = ++seq;
  pending.set(id, (m) => (m.error ? reject(new Error(JSON.stringify(m.error))) : resolve(m)));
  ws.send(JSON.stringify({ id, method, params }));
  setTimeout(() => { if (pending.has(id)) { pending.delete(id); reject(new Error(`CDP timeout: ${method}`)); } }, 60000);
});
const js = async (expression, awaitPromise = true) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise, returnByValue: true, timeout: 60000 });
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 600));
  return r.result.result.value;
};
const invoke = (cmd, args = {}) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);

await send('Runtime.enable');
await sleep(800);
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}

// Fire io_begin without awaiting: the native dialog blocks the promise.
await js(`(() => {
  window.__qualToken = null; window.__qualError = null;
  window.__TAURI_INTERNALS__.invoke('octavius_project_io_begin', { operation: ${JSON.stringify(mode === 'save' ? 'save' : 'load')} })
    .then((t) => { window.__qualToken = t; })
    .catch((e) => { window.__qualError = String(e); });
  return 'fired';
})()`, false);
console.log('FIRED io_begin mode=' + mode);

// Poll for token (the PS driver completes the OS dialog meanwhile).
let token = null;
for (let i = 0; i < 480; i++) {
  const st = await js(`({ token: window.__qualToken, error: window.__qualError })`);
  if (st.token) { token = st.token; break; }
  if (st.error) throw new Error('io_begin failed: ' + st.error);
  await sleep(500);
}
if (!token) throw new Error('timeout waiting for dialog token (dialog not completed?)');
console.log('TOKEN display=' + (token.display || ''));

// Complete the flow.
const result = { mode, at: new Date().toISOString(), display: token.display || null };
if (mode === 'save') {
  const before = await invoke('octavius_get_project');
  result.nativeClipCount = Object.keys(before?.clips || {}).length;
  const saved = await invoke('octavius_project_save', { token: token.token });
  result.saved = saved;
  const again = await invoke('octavius_project_save_current');
  result.saveCurrent = again;
  result.pass = Boolean(saved && result.nativeClipCount > 0 && again);
} else {
  const loaded = await invoke('octavius_project_load', { token: token.token });
  result.loadedClipCount = Object.keys(loaded?.clips || {}).length;
  result.loadedTrackCount = Object.keys(loaded?.tracks || {}).length;
  result.pass = Boolean(loaded && result.loadedClipCount > 0);
}
fs.writeFileSync(resultPath, JSON.stringify(result, null, 2));
console.log('RESULT', JSON.stringify(result));
if (!result.pass) process.exitCode = 1;
ws.close();
