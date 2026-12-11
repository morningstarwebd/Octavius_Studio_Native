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
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, timeout: 60000 });
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 900));
  return r.result.result.value;
};
await send('Runtime.enable');
// Settle until full UI.
let ui = null;
for (let i = 0; i < 25; i++) {
  ui = await js(`(() => ({
    title: document.title, url: location.href,
    bodyLen: document.body ? document.body.innerText.length : 0,
  }))()`).catch(() => null);
  if (ui && ui.bodyLen > 1000) break;
  await sleep(2000);
}
console.log('UI_SETTLED', JSON.stringify(ui));
const ls = await js(`(() => {
  const raw = localStorage.getItem('acs_project_v1');
  if (!raw) return { exists: false };
  let parsed = null, parseErr = null;
  try { parsed = JSON.parse(raw); } catch (e) { parseErr = String(e); }
  const proj = parsed && (parsed.project || parsed);
  let clips = 0, tracks = 0, media = 0;
  try {
    const seqs = proj?.sequences || proj?.timeline?.sequences || [];
    const firstTracks = (Array.isArray(seqs) && seqs[0]?.tracks) || proj?.tracks || [];
    tracks = Array.isArray(firstTracks) ? firstTracks.length : 0;
    for (const t of (Array.isArray(firstTracks) ? firstTracks : [])) clips += (t.clips || []).length;
    media = (proj?.mediaAssets || proj?.assets || []).length || 0;
  } catch {}
  return {
    exists: true, len: raw.length, parseErr,
    keys: parsed ? Object.keys(parsed).slice(0, 12) : [],
    projectId: proj?.id || proj?.projectId || null,
    projectName: proj?.name || proj?.title || null,
    tracks, clips, media,
  };
})()`);
console.log('LOCALSTORAGE', JSON.stringify(ls));
const s = await js(`window.__TAURI_INTERNALS__.invoke('octavius_perf_snapshot')`);
console.log('NATIVE_BEFORE', JSON.stringify({
  providers: s?.['decode.stream.providers'], durationMs: s?.['content.duration_ms'],
  gpuFrames: s?.['render.frames.gpu'], published: s?.['ring.published'],
}));
const body = await js(`document.body ? document.body.innerText.slice(0, 900).replace(/\\n/g, ' | ') : ''`);
console.log('BODY_HEAD', body);
ws.close();
console.log('BASELINE_DONE');
