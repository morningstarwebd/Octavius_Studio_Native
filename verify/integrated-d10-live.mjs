// Integrated qualification D10: one real keyframe drag in the running shell
// must be ONE undo unit (undo reverts the whole gesture, redo restores it).
// Requires: shell running with CDP on 9222.
import fs from 'node:fs';
import path from 'node:path';

const CDP = 'http://127.0.0.1:9222';
const OUT = path.resolve('D:/Octavius_Studio_Native/verify/integrated-d10');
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
const keyCombo = async (keyText, code, vk, modifiers) => {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: keyText, code, windowsVirtualKeyCode: vk, modifiers });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: keyText, code, windowsVirtualKeyCode: vk, modifiers });
};
const kfTimes = () => js(`(() => {
  const p = JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  const out = [];
  for (const [clipId, tracks] of Object.entries(p.keyframesByClip||{})) {
    for (const [prop, track] of Object.entries(tracks)) {
      for (const k of track.keyframes||[]) out.push({clipId, prop, id:k.id, time:k.time, value:k.value});
    }
  }
  return out;
})()`);

await send('Page.enable');
await send('Runtime.enable');
await sleep(1000);

// 1. Select first clip (leftmost div.clip), ensure Keyframes tab open.
const firstClip = await js(`(() => {
  const els = [...document.querySelectorAll('div.clip')].map(e=>{const b=e.getBoundingClientRect();return {x:b.x,y:b.y,w:b.width,h:b.height};}).sort((a,b)=>a.x-b.x||a.y-b.y);
  return els[0] || null;
})()`);
if (!firstClip) throw new Error('no clip elements');
await click(firstClip.x + firstClip.w / 2, firstClip.y + firstClip.h / 2);
await sleep(700);
const kfTab = await js(`(() => {
  const els = [...document.querySelectorAll('button, div, span')].filter(e => (e.innerText||'').trim() === 'Keyframes');
  if (!els.length) return null;
  const b = els[0].getBoundingClientRect();
  return { x: b.x + b.width/2, y: b.y + b.height/2 };
})()`);
if (kfTab) { await click(kfTab.x, kfTab.y); await sleep(700); }

// 2. Playhead inside the selected clip, then Add keyframe at playhead.
await invoke('octavius_playback_seek', { timeMs: 1000, origin: 'd10' });
await sleep(500);
const addBtn = await js(`(() => {
  const b = document.querySelector('button[aria-label="Add keyframe at playhead"]');
  if (!b) return null;
  const r = b.getBoundingClientRect();
  return { x: r.x + r.width/2, y: r.y + r.height/2 };
})()`);
if (!addBtn) throw new Error('add-keyframe button not found');
await click(addBtn.x, addBtn.y);
await sleep(1200);

// 2b. Open the full Keyframe Editor strip (mounts the lane + diamonds).
const openBtn = await js(`(() => {
  const b = document.querySelector('button[aria-label="Open Keyframe Editor"]');
  if (!b) return null;
  const r = b.getBoundingClientRect();
  return { x: r.x + r.width/2, y: r.y + r.height/2 };
})()`);
if (openBtn) { await click(openBtn.x, openBtn.y); await sleep(1500); }

const before = await kfTimes();
console.log('BEFORE', JSON.stringify(before));
if (before.length === 0) throw new Error('no keyframe created');
const t0 = before[0].time;

// 3. Drag the diamond right in serialized steps (like a real pointer drag).
const diamond = await js(`(() => {
  const d = document.querySelector('[data-kf-diamond]');
  if (!d) return null;
  const b = d.getBoundingClientRect();
  return { x: b.x + b.width/2, y: b.y + b.height/2 };
})()`);
if (!diamond) throw new Error('no [data-kf-diamond] element');
console.log('DIAMOND', JSON.stringify(diamond));
await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: diamond.x, y: diamond.y, button: 'left', clickCount: 1 });
for (let i = 1; i <= 10; i++) {
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: diamond.x + i * 12, y: diamond.y, button: 'left' });
  await sleep(90);
}
await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: diamond.x + 120, y: diamond.y, button: 'left', clickCount: 1 });
await sleep(1200);

const afterDrag = await kfTimes();
const t1 = afterDrag.find((k) => k.id === before[0].id)?.time;
console.log('AFTER_DRAG', JSON.stringify(afterDrag));

// 4. ONE undo must revert the whole multi-step drag.
await keyCombo('z', 'KeyZ', 90, 2); // ctrl
await sleep(1500);
const afterUndo = await kfTimes();
const tUndo = afterUndo.find((k) => k.id === before[0].id)?.time;
console.log('AFTER_UNDO', JSON.stringify(afterUndo));

// 5. Redo restores the dragged position.
await keyCombo('z', 'KeyZ', 90, 10); // ctrl+shift (CDP modifiers: ctrl=2, shift=8)
await sleep(1500);
const afterRedo = await kfTimes();
const tRedo = afterRedo.find((k) => k.id === before[0].id)?.time;
console.log('AFTER_REDO', JSON.stringify(afterRedo));

const shot = await send('Page.captureScreenshot', { format: 'png' });
fs.writeFileSync(path.join(OUT, 'd10-after.png'), Buffer.from(shot.result.data, 'base64'));

const dragged = t1 !== undefined && Math.abs(t1 - t0) > 1;
const undoOk = dragged && tUndo === t0;
const redoOk = undoOk && tRedo === t1;
const report = { t0, t1, tUndo, tRedo, dragged, undoOk, redoOk, pass: Boolean(dragged && undoOk && redoOk) };
fs.writeFileSync(path.join(OUT, 'report.json'), JSON.stringify(report, null, 2));
console.log('RESULT', JSON.stringify(report));
if (!report.pass) process.exitCode = 1;
ws.close();
