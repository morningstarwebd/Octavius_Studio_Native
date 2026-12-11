// Probe 3: create a keyframe via the panel, then find lane/diamond elements.
import fs from 'node:fs';
const CDP = 'http://127.0.0.1:9222';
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
const centerOfText = async (text) => js(`(() => {
  const els = [...document.querySelectorAll('button, div, span')].filter(e => (e.innerText||'').trim() === ${JSON.stringify(text)});
  if (!els.length) return null;
  const b = els[0].getBoundingClientRect();
  return { x: b.x + b.width/2, y: b.y + b.height/2 };
})()`);
await send('Page.enable');
await send('Runtime.enable');
await sleep(1000);

// seek playhead to a known spot inside first clip (2000ms clip at 0): 1000ms
const invoke = (cmd, args = {}) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
await invoke('octavius_playback_seek', { timeMs: 1000, origin: 'probe3' });
await sleep(600);

const posX = await centerOfText('Position X');
console.log('posX', JSON.stringify(posX));
if (posX) { await click(posX.x, posX.y); await sleep(700); }

// the + button in the Keyframes panel header (near clip name): find buttons with svg plus near panel top
const plus = await js(`(() => {
  const btns = [...document.querySelectorAll('button')].map(e=>{const b=e.getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2,w:b.width,cls:(e.className||'').slice(0,50),label:e.getAttribute('aria-label')||e.title||''};});
  return btns.filter(b=>b.y>100&&b.y<180&&b.x>1200&&b.x<1550).slice(0,8);
})()`);
console.log('PANEL_BTNS', JSON.stringify(plus));
const shot1 = await send('Page.captureScreenshot', { format: 'png' });
fs.writeFileSync('D:/Octavius_Studio_Native/verify/integrated-persist/probe3a.png', Buffer.from(shot1.result.data, 'base64'));

// heuristic: click the diamond outline next to Position X row (left icon) or the row's add control
const diamondRow = await js(`(() => {
  const rows = [...document.querySelectorAll('div')].filter(e => (e.innerText||'').trim().startsWith('Position X'));
  if (!rows.length) return null;
  const b = rows[0].getBoundingClientRect();
  return { x: b.x + 14, y: b.y + b.height/2, rowX: b.x, rowY: b.y };
})()`);
console.log('DIAMOND_ROW', JSON.stringify(diamondRow));
if (diamondRow) { await click(diamondRow.x, diamondRow.y); await sleep(900); }

const state = await js(`(() => { const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  return { kf: p.keyframesByClip||{}, sel: p.ui?.selection }; })()`);
console.log('KF_STATE', JSON.stringify(state).slice(0, 500));

const probe = await js(`(() => {
  const q = (sel) => [...document.querySelectorAll(sel)].slice(0,6).map((e) => {
    const b = e.getBoundingClientRect();
    return { tag:e.tagName, cls:(e.className.baseVal ?? e.className ?? '').toString().slice(0,70),
      x:Math.round(b.x), y:Math.round(b.y), w:Math.round(b.width), h:Math.round(b.height) };
  });
  return {
    kfEls: q('[class*="keyframe" i]'),
    rotated: q('div[style*="rotate"]'),
    laneish: q('[class*="lane" i], [data-lane]'),
  };
})()`);
console.log('PROBE3', JSON.stringify(probe, null, 1));
const shot = await send('Page.captureScreenshot', { format: 'png' });
fs.writeFileSync('D:/Octavius_Studio_Native/verify/integrated-persist/probe3.png', Buffer.from(shot.result.data, 'base64'));
ws.close();
