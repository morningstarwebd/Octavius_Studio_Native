// Integrated qualification: fresh-process persistence restore.
//
// Phase "seed": ensure media is imported + on the timeline, wait for the
// autosave debounce, snapshot clip identities/paths/ranges/tracks to disk.
// Phase "verify": in a FRESH shell process, re-read the boot-restored state
// and compare against the snapshot, then prove playback + seek still work.
//
// Usage: node verify/integrated-persist-live.mjs seed|verify
// Requires: shell running with CDP on 9222 (see integrated-qual-live.mjs).
import fs from 'node:fs';
import path from 'node:path';

const CDP = 'http://127.0.0.1:9222';
const OUT = path.resolve('D:/Octavius_Studio_Native/verify/integrated-persist');
const SNAP = path.join(OUT, 'snapshot.json');
const MEDIA = 'D:/Octavius_Studio_Native/verify/parity/media/clip663.mp4';
const phase = process.argv[2] || 'verify';
fs.mkdirSync(OUT, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const targets = await (await fetch(`${CDP}/json`)).json();
const page = targets.find(
  (t) => t.type === 'page' && (t.url.includes('localhost:3000') || t.url.startsWith('tauri://localhost')),
);
if (!page) throw new Error(`no editor page target: ${JSON.stringify(targets.map((t) => t.url))}`);
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
let seq = 0;
const pending = new Map();
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && pending.has(m.id)) {
    pending.get(m.id)(m);
    pending.delete(m.id);
  }
};
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const id = ++seq;
    pending.set(id, (m) => (m.error ? reject(new Error(JSON.stringify(m.error))) : resolve(m)));
    ws.send(JSON.stringify({ id, method, params }));
    setTimeout(() => {
      if (pending.has(id)) { pending.delete(id); reject(new Error(`CDP timeout: ${method}`)); }
    }, 60000);
  });
const js = async (expression, awaitPromise = true) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise, returnByValue: true, timeout: 60000 });
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 800));
  return r.result.result.value;
};
const invoke = (cmd, args = {}) =>
  js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
const shot = async (name) => {
  const r = await send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync(path.join(OUT, `${name}.png`), Buffer.from(r.result.data, 'base64'));
};
const snapshotState = () =>
  js(`(() => { const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}'); return {
    clips:Object.values(p.clips||{}).map(c=>({id:c.id,trackId:c.trackId,from:c.display?.from,to:c.display?.to,
      trimFrom:c.trim?.from,trimTo:c.trim?.to,nativePath:c.details?.nativePath||null})),
    trackCount:Object.keys(p.tracks||{}).length,
    keyframeClips:Object.keys(p.keyframesByClip||{}).length }; })()`);
const waitFor = async (expr, label, timeout = 90000) => {
  const t0 = Date.now();
  while (Date.now() - t0 < timeout) {
    if (await js(expr)) return true;
    await sleep(500);
  }
  console.log(`WAIT TIMEOUT: ${label}`);
  return false;
};

await send('Page.enable');
await send('Runtime.enable');

const gate = await js(`(()=>({native:!!window.__TAURI_INTERNALS__,timeline:!!document.querySelector('[data-timeline-content]')}))()`);
console.log(`GATE native=${gate.native} timeline=${gate.timeline}`);
if (!(gate.native && gate.timeline)) throw new Error('gate failed');

if (phase === 'seed') {
  let st = await snapshotState();
  console.log(`before: clips=${st.clips.length}`);
  if (st.clips.length === 0) {
    const doc = await send('DOM.getDocument');
    let q = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector: '#file-input' });
    if (!q.result?.nodeId) {
      q = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector: 'input[type="file"]' });
    }
    if (!q.result?.nodeId) throw new Error('no file input');
    await send('DOM.setFileInputFiles', { files: [MEDIA], nodeId: q.result.nodeId });
    const ok = await waitFor(`document.body.innerText.includes('clip663.mp4')`, 'imported');
    console.log(`imported=${ok}`);
    // double-click the media row to insert
    const row = await js(`(()=>{const d=[...document.querySelectorAll('div[data-no-panel-toggle]')].find(e=>(e.innerText||'').includes('clip663.mp4'));if(!d)return null;const b=d.getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2};})()`);
    if (row) {
      await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: row.x, y: row.y, button: 'left', clickCount: 1 });
      await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: row.x, y: row.y, button: 'left', clickCount: 1 });
      await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: row.x, y: row.y, button: 'left', clickCount: 2 });
      await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: row.x, y: row.y, button: 'left', clickCount: 2 });
    }
    await waitFor(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return Object.keys(p.clips||{}).length>0;})()`, 'clip on timeline', 30000);
  }
  // let the autosave debounce flush to localStorage
  await sleep(5000);
  st = await snapshotState();
  fs.writeFileSync(SNAP, JSON.stringify({ at: new Date().toISOString(), ...st }, null, 2));
  console.log(`SEED clips=${st.clips.length} tracks=${st.trackCount} snapshot=${SNAP}`);
} else {
  const snap = JSON.parse(fs.readFileSync(SNAP, 'utf8'));
  const st = await snapshotState();
  const byId = new Map(st.clips.map((c) => [c.id, c]));
  const missing = snap.clips.filter((c) => !byId.has(c.id));
  const drift = snap.clips.filter((c) => {
    const n = byId.get(c.id);
    return n && (n.nativePath !== c.nativePath || n.from !== c.from || n.to !== c.to || n.trimFrom !== c.trimFrom || n.trimTo !== c.trimTo || n.trackId !== c.trackId);
  });
  const pass = missing.length === 0 && drift.length === 0 && st.clips.length >= snap.clips.length;
  console.log(`VERIFY clips saved=${snap.clips.length} now=${st.clips.length} missing=${missing.length} drift=${drift.length} PASS=${pass}`);
  // transport still works after restore
  await invoke('octavius_playback_seek', { timeMs: 0, origin: 'persist-verify' });
  const t = await invoke('octavius_playback_play');
  await sleep(2500);
  const fin = await invoke('octavius_playback_get_transport');
  const played = Boolean(fin?.playing && fin.playhead_ms > (t?.playhead_ms ?? 0) + 100);
  const seeked = await invoke('octavius_playback_seek', { timeMs: 45000, origin: 'persist-verify-scrub' });
  const seekOk = Math.abs((seeked?.playhead_ms ?? 0) - 45000) < 500;
  console.log(`TRANSPORT played=${played} seekOk=${seekOk}`);
  await shot(`verify-${Date.now()}`);
  const report = { at: new Date().toISOString(), pass, played, seekOk, missing: missing.length, drift: drift.length };
  fs.writeFileSync(path.join(OUT, `verify-${path.basename(SNAP)}`), JSON.stringify(report, null, 2));
  console.log(`RESULT ${JSON.stringify(report)}`);
  if (!pass || !played || !seekOk) process.exitCode = 1;
}
ws.close();
