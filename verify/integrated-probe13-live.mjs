// Probe 13: can the source video seek at all? hit-test next-frame button.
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
await send('Runtime.enable');
await sleep(800);
const out = await js(`(() => {
  const vids = [...document.querySelectorAll('video')].map(v=>({ct:v.currentTime, dur:v.duration, rs:v.readyState, paused:v.paused, src:(v.src||'').slice(0,60)}));
  const btn = [...document.querySelectorAll('button')].find(e => (e.getAttribute('aria-label')||'') === 'Next Frame (Right)');
  let hit = null, rect = null;
  if (btn) {
    const r = btn.getBoundingClientRect();
    rect = { x: r.x, y: r.y, w: r.width, h: r.height };
    const el = document.elementFromPoint(r.x + r.width/2, r.y + r.height/2);
    hit = el ? { tag: el.tagName, aria: el.getAttribute('aria-label'), cls: (el.className.baseVal??el.className??'').toString().slice(0,50), isBtn: el === btn || !!el.closest('button') } : null;
  }
  return { vids, btnRect: rect, hit };
})()`);
console.log('STATE', JSON.stringify(out, null, 1));
// direct seek test on first video
const seekRes = await js(`(() => {
  const v = document.querySelector('video');
  if (!v) return 'no video';
  const before = v.currentTime;
  v.currentTime = before + 3;
  return { before, afterSet: v.currentTime };
})()`);
console.log('SEEK_SET', JSON.stringify(seekRes));
await sleep(900);
const after = await js(`(() => { const v=document.querySelector('video'); return v ? { ct: v.currentTime, rs: v.readyState, paused: v.paused } : null; })()`);
console.log('SEEK_AFTER', JSON.stringify(after));
ws.close();
