// Integrated qualification D24: snap hysteresis must not leak across drags.
// Drag 1 snaps a clip's left edge to the playhead (lock engages).
// Playhead moves. Drag 2 approaches a different snap point: with the leak
// the stale lock (drag 1's target) would win; fixed, the new point wins.
// Requires: shell running with CDP on 9222.
import fs from 'node:fs';
import path from 'node:path';

const CDP = 'http://127.0.0.1:9222';
const OUT = path.resolve('D:/Octavius_Studio_Native/verify/integrated-d24');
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
const clipFrom = (id) => js(`(() => { const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}'); const c=(p.clips||{})[${JSON.stringify(id)}]; return c ? c.display.from : null; })()`);
const dragBy = async (x, y, dx) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  const steps = 10;
  for (let i = 1; i <= steps; i++) {
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: x + (dx * i) / steps, y, button: 'left' });
    await sleep(80);
  }
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: x + dx, y, button: 'left', clickCount: 1 });
  await sleep(1500);
};
const clipRect = (fromMs) => js(`(() => {
  const p = JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  const ppms = (p.ui?.zoom ?? 0) / 10;
  const c = Object.values(p.clips||{}).find(c => Math.abs(c.display.from - ${fromMs}) < 1);
  if (!c) return null;
  const content = document.querySelector('[data-timeline-content]');
  let scroller = content;
  while (scroller && !['auto','scroll','overlay'].includes(getComputedStyle(scroller).overflowX)) scroller = scroller.parentElement;
  const scrollLeft = scroller?.scrollLeft ?? 0;
  const originX = (content?.getBoundingClientRect().x ?? 573) - scrollLeft + (scroller ? (scroller.getBoundingClientRect().x - (content?.getBoundingClientRect().x ?? 573)) + scrollLeft*0 : 0);
  const expectedX = 573 + c.display.from * ppms - scrollLeft;
  const wExp = (c.display.to - c.display.from) * ppms;
  const els = [...document.querySelectorAll('div.clip')].map(e=>{const b=e.getBoundingClientRect();return {x:b.x,y:b.y,w:b.width,h:b.height};})
    .filter(e => Math.abs(e.w - wExp) < 3 && Math.abs(e.x - expectedX) < 40);
  els.sort((a,b)=>Math.abs(a.x-expectedX)-Math.abs(b.x-expectedX));
  return { id: c.id, from: c.display.from, ppms, scrollLeft, expectedX, el: els[0] || null };
})()`);

await send('Page.enable');
await send('Runtime.enable');
await sleep(1000);
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await sleep(500);
// Close the Keyframe Editor strip if open: it overlays the timeline clip
// rows, so pointer events would hit the strip instead of the clips.
const stripOpen = await js(`!!document.querySelector('[data-kf-diamond]')`);
if (stripOpen) {
  const closeBtn = await js(`(() => {
    const b = document.querySelector('button[aria-label="Close Keyframe Editor"]');
    if (!b) return null;
    const r = b.getBoundingClientRect();
    return { x: r.x + r.width/2, y: r.y + r.height/2 };
  })()`);
  if (closeBtn) {
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: closeBtn.x, y: closeBtn.y, button: 'left', clickCount: 1 });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: closeBtn.x, y: closeBtn.y, button: 'left', clickCount: 1 });
  }
  await sleep(900);
}
// Seek near the target region first (scroll-sync follows the playhead),
// then scroll the timeline so the 30s clip is onscreen.
await invoke('octavius_playback_seek', { timeMs: 34000, origin: 'd24-pre' });
await sleep(800);
await js(`(() => {
  let s = document.querySelector('[data-timeline-content]');
  while (s && !['auto','scroll','overlay'].includes(getComputedStyle(s).overflowX)) s = s.parentElement;
  if (s) s.scrollLeft = 150;
  return s ? s.scrollLeft : null;
})()`);
await sleep(900);

// Reset target clip to 30000 first (idempotent reruns): playhead far away so
// no snap target interferes with the free placement.
const TARGET_ID = '507be308968d32ea64ac';
await invoke('octavius_playback_seek', { timeMs: 900000, origin: 'd24-reset' });
await sleep(600);
const curFrom = await clipFrom(TARGET_ID);
if (curFrom !== null && Math.abs(curFrom - 30000) > 1) {
  const r = (await clipRect(curFrom)).el;
  if (r) await dragBy(r.x + r.w / 2, r.y + r.h / 2, (30000 - curFrom) * ((await clipRect(curFrom)).ppms));
  console.log('RESET from', curFrom, 'to', await clipFrom(TARGET_ID));
}
// Work on the segment starting at 30000 (2s segments in the qual project).
const P1 = 34000;
const P2 = 36000;
const info = await clipRect(30000);
console.log('INFO', JSON.stringify(info));
if (!info?.el) throw new Error('target clip not found');
const { id, ppms } = info;

// ensure playhead at P1, then drag clip (grab near left edge) so its left
// edge lands 3px SHORT of P1 — free position would be P1-3/ppms; snap (8px)
// must pull it to exactly P1.
await invoke('octavius_playback_seek', { timeMs: P1, origin: 'd24' });
await sleep(600);
let rect = (await clipRect(30000)).el;
const grabX = rect.x + rect.w / 2;
const grabY = rect.y + rect.h / 2;
const dx1 = (P1 - 30000) * ppms - 3;
await dragBy(grabX, grabY, dx1);
const from1 = await clipFrom(id);
console.log(`DRAG1 dx=${dx1.toFixed(1)} from=${from1} (snap expects ${P1})`);

// Move playhead far away; drag 2 approaches P2. Stale lock at P1 must not win.
await invoke('octavius_playback_seek', { timeMs: P2, origin: 'd24b' });
await sleep(600);
rect = (await clipRect(from1)).el;
const dx2 = (P2 - from1) * ppms;
await dragBy(rect.x + rect.w / 2, rect.y + rect.h / 2, dx2);
const from2 = await clipFrom(id);
console.log(`DRAG2 dx=${dx2.toFixed(1)} from=${from2} (new snap expects ${P2}, stale lock would give ${P1})`);

const shot = await send('Page.captureScreenshot', { format: 'png' });
fs.writeFileSync(path.join(OUT, 'd24-after.png'), Buffer.from(shot.result.data, 'base64'));

const tol = 60; // frame quantum 33.3ms + subpixel grab (<1px ≈ 63ms at this zoom)
const snap1 = Math.abs(from1 - P1) <= tol;
const snap2 = Math.abs(from2 - P2) <= tol && Math.abs(from2 - P1) > 500;
const report = { id, ppms, from1, from2, snap1, snap2, pass: Boolean(snap1 && snap2) };
fs.writeFileSync(path.join(OUT, 'report.json'), JSON.stringify(report, null, 2));
console.log('RESULT', JSON.stringify(report));
if (!report.pass) process.exitCode = 1;
ws.close();
