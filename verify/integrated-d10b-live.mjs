// D10 follow-up: drag existing leftmost keyframe, one undo, one redo.
import fs from 'node:fs';
import path from 'node:path';
const CDP = 'http://127.0.0.1:9222';
const OUT = path.resolve('D:/Octavius_Studio_Native/verify/integrated-d10');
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
const click = async (x, y) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
};
const keyCombo = async (keyText, code, vk, modifiers) => {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: keyText, code, windowsVirtualKeyCode: vk, modifiers });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: keyText, code, windowsVirtualKeyCode: vk, modifiers });
};
const kfTimes = () => js(`(() => {
  const p = JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  const out = [];
  for (const [clipId, tracks] of Object.entries(p.keyframesByClip||{})) {
    for (const [prop, track] of Object.entries(tracks)) {
      for (const k of track.keyframes||[]) out.push({clipId, prop, id:k.id, time:k.time});
    }
  }
  return out.sort((a,b)=>a.time-b.time);
})()`);
await send('Page.enable');
await send('Runtime.enable');
await sleep(1000);
// Pause transport: continuous playback re-renders can cancel pointer drags.
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await sleep(600);

// ensure editor strip open (only toggle when no diamond present)
let diamonds = await js(`[...document.querySelectorAll('[data-kf-diamond]')].map(d=>{const b=d.getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2};})`);
if (!diamonds.length) {
  const openBtn = await js(`(() => { const b=document.querySelector('button[aria-label="Open Keyframe Editor"]'); if(!b) return null; const r=b.getBoundingClientRect(); return {x:r.x+r.width/2,y:r.y+r.height/2}; })()`);
  if (openBtn) { await click(openBtn.x, openBtn.y); await sleep(1500); }
  diamonds = await js(`[...document.querySelectorAll('[data-kf-diamond]')].map(d=>{const b=d.getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2};})`);
}
console.log('DIAMONDS', JSON.stringify(diamonds));
if (!diamonds.length) throw new Error('no diamonds');
diamonds.sort((a, b) => a.x - b.x);
// Hit-test: a diamond whose center is covered (e.g. by the track header)
// cannot receive the pointerdown. Use the first hit-testable one; diamond
// order by x matches keyframe order by time.
let chosen = null;
for (const cand of diamonds) {
  const hit = await js(`(() => { const el = document.elementFromPoint(${cand.x}, ${cand.y}); return el ? (el.closest('[data-kf-diamond]') ? 'diamond' : el.tagName + '.' + (el.className.baseVal ?? el.className ?? '').toString().slice(0,40)) : 'none'; })()`);
  console.log('HIT', cand.x, hit);
  if (hit === 'diamond') { chosen = cand; break; }
}
if (!chosen) throw new Error('no hit-testable diamond');
const d = chosen;
const before = await kfTimes();
console.log('BEFORE', JSON.stringify(before));
const target = before[diamonds.indexOf(chosen)] || before[0];
const t0 = target.time;

await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: d.x, y: d.y, button: 'left', clickCount: 1 });
for (let i = 1; i <= 8; i++) {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: d.x + i * 10, y: d.y, button: 'left' });
  await sleep(90);
}
await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: d.x + 80, y: d.y, button: 'left', clickCount: 1 });
await sleep(2500);
const afterDrag = await kfTimes();
const t1 = afterDrag.find((k) => k.id === target.id)?.time;
console.log('AFTER_DRAG', JSON.stringify(afterDrag));

await keyCombo('z', 'KeyZ', 90, 2);
await sleep(1500);
const tUndo = (await kfTimes()).find((k) => k.id === target.id)?.time;
console.log('T_UNDO', tUndo);

await keyCombo('z', 'KeyZ', 90, 10);
await sleep(1500);
const tRedo = (await kfTimes()).find((k) => k.id === target.id)?.time;
console.log('T_REDO', tRedo);

const shot = await send('Page.captureScreenshot', { format: 'png' });
fs.writeFileSync(path.join(OUT, 'd10b-after.png'), Buffer.from(shot.result.data, 'base64'));
const report = { t0, t1, tUndo, tRedo, pass: Boolean(t1 !== t0 && t1 !== undefined && tUndo === t0 && tRedo === t1) };
fs.writeFileSync(path.join(OUT, 'report2.json'), JSON.stringify(report, null, 2));
console.log('RESULT', JSON.stringify(report));
if (!report.pass) process.exitCode = 1;
ws.close();
