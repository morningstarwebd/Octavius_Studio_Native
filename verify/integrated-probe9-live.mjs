// Probe 9: clip pointer-events + strip state + hit stack.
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
  const clips = [...document.querySelectorAll('div.clip')].slice(0,3).map(e => {
    const b = e.getBoundingClientRect();
    const cs = getComputedStyle(e);
    const hit = document.elementFromPoint(b.x + b.width/2, b.y + b.height/2);
    return { x: Math.round(b.x), y: Math.round(b.y), pe: cs.pointerEvents, peParents: (()=>{let n=e.parentElement,out=[];while(n&&out.length<3){out.push(getComputedStyle(n).pointerEvents);n=n.parentElement;}return out;})(),
      hitCls: hit ? (hit.className.baseVal??hit.className??'').toString().slice(0,50) : null, hitIsClip: hit?.classList.contains('clip') };
  });
  return { diamonds: document.querySelectorAll('[data-kf-diamond]').length, clips };
})()`);
console.log(JSON.stringify(out, null, 1));
ws.close();
