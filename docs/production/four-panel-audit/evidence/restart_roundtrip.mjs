// Valid autosave round trip: edit the stored project, reload the page, verify
// the app restores it (name + clip count + root sequence), then restore bytes.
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
const original = fs.readFileSync(BACKUP, 'utf8');
const probe = JSON.parse(original);
probe.name = 'Restart-Probe';
await js(`localStorage.setItem('acs_project_v1', ${JSON.stringify(JSON.stringify(probe))})`);
out.injected = { name: probe.name, clips: Object.keys(probe.clips || {}).length, rootSequenceId: probe.rootSequenceId };
await js(`location.reload()`).catch(() => {});
ws.close();
await new Promise((r) => setTimeout(r, 4000));
({ ws, js } = await connect());
await new Promise((r) => setTimeout(r, 1500));
out.afterReload = await js(`(() => { const a = localStorage.getItem('acs_project_v1'); const p = a ? JSON.parse(a) : null; return p && { name: p.name, clips: Object.keys(p.clips || {}).length, rootSequenceId: p.rootSequenceId }; })()`);
const native = await js(`window.__TAURI_INTERNALS__.invoke('octavius_get_project', {})`);
out.native = { name: native.name, clips: Object.keys(native.clips || {}).length, rootSequenceId: native.rootSequenceId };
// restore
await js(`localStorage.setItem('acs_project_v1', ${JSON.stringify(original)})`);
out.restored = await js(`(() => { const a = localStorage.getItem('acs_project_v1'); const p = JSON.parse(a); return { bytes: a.length, name: p.name, clips: Object.keys(p.clips || {}).length }; })()`);
console.log('RESULTS=' + JSON.stringify(out));
ws.close();
