// Probe 8: hit-test at grab point + JS synthetic drag sanity.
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
  const p = JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  const ppms = (p.ui?.zoom||0)/10;
  const c = Object.values(p.clips||{}).find(c=>c.display.from===30000);
  let s = document.querySelector('[data-timeline-content]');
  while (s && !['auto','scroll','overlay'].includes(getComputedStyle(s).overflowX)) s = s.parentElement;
  const sl = s?.scrollLeft ?? 0;
  const expectedX = 573 + 30000*ppms - sl;
  const els = [...document.querySelectorAll('div.clip')].map(e=>({e,b:e.getBoundingClientRect()})).filter(o=>Math.abs(o.b.width-31.7)<3);
  els.sort((a,b)=>Math.abs(a.b.x-expectedX)-Math.abs(b.b.x-expectedX));
  const o = els[0];
  if (!o) return { err: 'no el', sl, expectedX };
  const cx = o.b.x + o.b.width/2, cy = o.b.y + o.b.height/2;
  const hit = document.elementFromPoint(cx, cy);
  return {
    clipId: c?.id, sl, expectedX, rect: {x:o.b.x,y:o.b.y,w:o.b.width,h:o.b.height},
    center: {cx, cy},
    hit: hit ? { tag: hit.tagName, cls: (hit.className.baseVal??hit.className??'').toString().slice(0,70), inClip: !!hit.closest('div.clip'), isClip: hit.classList.contains('clip') } : null,
    viewport: { w: innerWidth, h: innerHeight },
  };
})()`);
console.log(JSON.stringify(out, null, 1));
ws.close();
