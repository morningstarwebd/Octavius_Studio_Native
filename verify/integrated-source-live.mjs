// Integrated qualification: Source Monitor interactive workflow.
// Drag media row -> Source panel, play, frame-step, set In/Out, Insert,
// Overwrite. Verifies the source-to-timeline handoff in project state.
// Requires: shell running with CDP on 9222 (transport paused by script).
import fs from 'node:fs';
import path from 'node:path';

const CDP = 'http://127.0.0.1:9222';
const OUT = path.resolve('D:/Octavius_Studio_Native/verify/integrated-source');
fs.mkdirSync(OUT, { recursive: true });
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
const js = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, timeout: 60000 });
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 600));
  return r.result.result.value;
};
const invoke = (cmd, args = {}) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
const click = async (x, y) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
};
// Smallest container holding the Source label (the panel root).
const SRCROOT_JS = `(() => {
  let el = [...document.querySelectorAll('button')].find(e => (e.getAttribute('aria-label')||'') === 'Set In Point (I)');
  if (!el) return null;
  for (let i = 0; i < 8 && el.parentElement; i++) {
    const p = el.parentElement;
    const b = p.getBoundingClientRect();
    el = p;
    if (b.height >= 300 && b.width <= 760) break;
  }
  return el;
})()`;
const btnByLabel = (re) => js(`(() => {
  const root = ${SRCROOT_JS};
  const scope = root || document;
  const bs = [...scope.querySelectorAll('button')];
  const b = bs.find(e => new RegExp(${JSON.stringify(re)}, 'i').test((e.getAttribute('aria-label')||'') + ' ' + (e.title||'')));
  if (!b) return null;
  const r = b.getBoundingClientRect();
  return { x: r.x + r.width/2, y: r.y + r.height/2, label: b.getAttribute('aria-label')||b.title };
})()`);
const clickLabel = async (re) => {
  const b = await btnByLabel(re);
  if (!b) throw new Error(`button not found: ${re}`);
  await click(b.x, b.y);
  await sleep(450);
  return b.label;
};
const sourceTc = () => js(`(() => {
  const root = ${SRCROOT_JS};
  if (!root) return { tcs: [], loaded: false };
  const labels = [...root.querySelectorAll('div, span')].map(e=>(e.innerText||'').trim());
  const tcs = labels.filter(t=>/^--:--:--:--$|^\\d\\d:\\d\\d:\\d\\d:\\d\\d$/.test(t));
  const header = labels.find(t=>t.startsWith('Source:') && t.length < 90) || '';
  return { tcs, loaded: header.includes('clip663'), header };
})()`);
const videoTime = () => js(`(() => { const v = document.querySelector('video'); return v ? v.currentTime : null; })()`);
const tcToSec = (tc) => {
  if (!tc || tc.startsWith('--')) return null;
  const [h, m, s, f] = tc.split(':').map(Number);
  return h * 3600 + m * 60 + s + f / 30;
};
const clipsState = () => js(`(() => {
  const p = JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  return Object.values(p.clips||{}).map(c=>({id:c.id,from:c.display?.from,to:c.display?.to,trimFrom:c.trim?.from,trimTo:c.trim?.to,trackId:c.trackId}));
})()`);
const playheadMs = async () => {
  const t = await invoke('octavius_playback_get_transport');
  return t?.playhead_ms ?? null;
};

await send('Page.enable');
await send('Runtime.enable');
await send('Page.reload');
await sleep(4500);
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await sleep(400);
// close keyframe strip if open (overlays bottom; source panel is top-left, but keep clicks clean)
if (await js(`!!document.querySelector('[data-kf-diamond]')`)) {
  const cb = await js(`(() => { const b=document.querySelector('button[aria-label="Close Keyframe Editor"]'); if(!b) return null; const r=b.getBoundingClientRect(); return {x:r.x+r.width/2,y:r.y+r.height/2}; })()`);
  if (cb) { await click(cb.x, cb.y); await sleep(800); }
}

// --- 1. Drag the media row onto the Source panel ---------------------------
const row = await js(`(() => {
  const cands = [...document.querySelectorAll('div[data-no-panel-toggle]')]
    .filter(e => (e.innerText||'').includes('clip663.mp4'))
    .map(e => ({ e, b: e.getBoundingClientRect() }))
    .filter(o => o.b.width > 80 && o.b.width < 460 && o.b.height < 70);
  if (!cands.length) return null;
  const b = cands[0].b;
  return { x: b.x + 40, y: b.y + b.height/2 };
})()`);
const srcPanel = await js(`(() => {
  const root = ${SRCROOT_JS};
  if (!root) return null;
  const b = root.getBoundingClientRect();
  return { x: b.x + b.width/2, y: b.y + b.height/2, w: b.width, h: b.height };
})()`);
console.log('ROW', JSON.stringify(row), 'SRC_PANEL', JSON.stringify(srcPanel));
if (!row || !srcPanel) throw new Error('row or source panel not found');

await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: row.x, y: row.y, button: 'left', clickCount: 1 });
for (let i = 1; i <= 12; i++) {
  await send('Input.dispatchMouseEvent', {
    type: 'mouseMoved',
    x: row.x + ((srcPanel.x - row.x) * i) / 12,
    y: row.y + ((srcPanel.y - row.y) * i) / 12,
    button: 'left',
  });
  await sleep(90);
}
await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: srcPanel.x, y: srcPanel.y, button: 'left', clickCount: 1 });
await sleep(2000);
let st = await sourceTc();
console.log('AFTER_DROP', JSON.stringify(st));
const loaded = st.loaded && st.tcs.some((t) => !t.startsWith('--'));

// click into the source panel surface (focus for transport keys/buttons)
await click(srcPanel.x, srcPanel.y);
await sleep(600);

// --- 2. Play / pause + frame step ------------------------------------------
const playLabel = await clickLabel('^play').catch((e) => `ERR ${e.message}`);
await sleep(1600);
const tPlay = await videoTime();
await clickLabel('^(play|pause)').catch(() => {});
await sleep(600);
const tPause = await videoTime();
console.log(`PLAY label=${playLabel} tPlay=${tPlay} tPause=${tPause}`);

await clickLabel('Next Frame');
await sleep(300);
await clickLabel('Next Frame');
await sleep(400);
const tStep = await videoTime();
console.log(`STEP t=${tStep}`);

// --- 3. In / Out ------------------------------------------------------------
await clickLabel('Set In Point');
await sleep(400);
const inTc = (await sourceTc()).tcs;
for (let i = 0; i < 60; i++) {
  await clickLabel('Next Frame');
}
await sleep(500);
await clickLabel('Set Out Point');
await sleep(500);
const ioState = await sourceTc();
console.log('IO_STATE', JSON.stringify(ioState));
const inSec = tcToSec(ioState.tcs.find((t, i) => i > 0 && !t.startsWith('--')));
const shot1 = await send('Page.captureScreenshot', { format: 'png' });
fs.writeFileSync(path.join(OUT, 'source-io.png'), Buffer.from(shot1.result.data, 'base64'));

// --- 4. Insert at timeline playhead -----------------------------------------
await invoke('octavius_playback_seek', { timeMs: 200000, origin: 'source-qual' }).catch(() => {});
await sleep(700);
const phBefore = await playheadMs();
const enginePh = await js(`(() => { const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}'); return p.ui?.playheadTime ?? null; })()`);
const clipsBeforeList = await clipsState();
const clipsBefore = clipsBeforeList.length;
const idsBefore = new Set(clipsBeforeList.map((c) => c.id));
await clickLabel('Insert');
await sleep(2500);
const clipsAfterInsert = await clipsState();
const inserted = clipsAfterInsert.find((c) => !idsBefore.has(c.id) && Math.abs(c.from - enginePh) < 2000) || clipsAfterInsert.find((c) => !idsBefore.has(c.id));
console.log(`INSERT nativePh=${phBefore} enginePh=${enginePh} before=${clipsBefore} after=${clipsAfterInsert.length} new=${JSON.stringify(inserted)}`);

// --- 5. Overwrite at a fresh playhead ---------------------------------------
await invoke('octavius_playback_seek', { timeMs: 300000, origin: 'source-qual2' }).catch(() => {});
await sleep(700);
const ph2 = await playheadMs();
const idsBeforeOw = new Set((await clipsState()).map((c) => c.id));
await clickLabel('Overwrite');
await sleep(2500);
const clipsFinal = await clipsState();
const overwritten = clipsFinal.find((c) => !idsBeforeOw.has(c.id) && Math.abs(c.from - ph2) < 2000) || clipsFinal.find((c) => !idsBeforeOw.has(c.id));
console.log(`OVERWRITE ph=${ph2} new=${JSON.stringify(overwritten)}`);

const shot2 = await send('Page.captureScreenshot', { format: 'png' });
fs.writeFileSync(path.join(OUT, 'source-after.png'), Buffer.from(shot2.result.data, 'base64'));

const report = {
  loaded,
  played: tPlay !== null && tPlay > 0.3,
  frameStepped: tStep !== null && tPause !== null && tStep > tPause,
  inOutSet: inSec !== null,
  inserted: Boolean(inserted),
  insertedTrim: inserted ? [inserted.trimFrom, inserted.trimTo] : null,
  // extraction path: trim covers the in/out window (~2s from 60 stepped frames)
  trimMatchesInOut: Boolean(inserted && inserted.trimTo - inserted.trimFrom > 1500 && inserted.trimTo - inserted.trimFrom < 2600),
  overwritten: Boolean(overwritten),
};
report.pass = Boolean(report.loaded && report.played && report.frameStepped && report.inOutSet && report.inserted && report.trimMatchesInOut && report.overwritten);
fs.writeFileSync(path.join(OUT, 'report.json'), JSON.stringify(report, null, 2));
console.log('RESULT', JSON.stringify(report));
if (!report.pass) process.exitCode = 1;
ws.close();
