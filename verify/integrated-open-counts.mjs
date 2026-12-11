const CDP = 'http://127.0.0.1:9222';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const targets = await (await fetch(`${CDP}/json`)).json();
const page = targets.find((t) => t.type === 'page');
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
const js = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, timeout: 90000 });
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 900));
  return r.result.result.value;
};
await send('Runtime.enable');
const counts = await js(`(() => {
  const raw = localStorage.getItem('acs_project_v1');
  const p = JSON.parse(raw);
  const countOf = (v) => Array.isArray(v) ? v.length : (v && typeof v === 'object' ? Object.keys(v).length : 0);
  const seqIds = p.sequences ? Object.keys(p.sequences) : [];
  return {
    id: p.id, name: p.name,
    rootSequenceId: p.rootSequenceId,
    sequenceIds: seqIds.slice(0, 5),
    rootSeqExists: !!(p.rootSequenceId && p.sequences && p.sequences[p.rootSequenceId]),
    clips: countOf(p.clips), tracks: countOf(p.tracks),
    assets: countOf(p.assets), mediaAssets: countOf(p.mediaAssets),
    uploads: countOf(p.uploads), effects: countOf(p.effects),
  };
})()`);
console.log('LS_COUNTS', JSON.stringify(counts));
const native = await js(`window.__TAURI_INTERNALS__.invoke('octavius_get_project').then(p => ({
  id: p?.id || null, name: p?.name || null,
  clips: p?.clips ? Object.keys(p.clips).length : -1,
  tracks: p?.tracks ? Object.keys(p.tracks).length : -1,
  sequences: p?.sequences ? Object.keys(p.sequences).length : -1,
})).catch(e => ({ error: String(e).slice(0, 200) }))`);
console.log('NATIVE_GET', JSON.stringify(native));
ws.close();
console.log('COUNTS_DONE');
