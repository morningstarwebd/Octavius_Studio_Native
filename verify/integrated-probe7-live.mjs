// Probe 7: track locks + hit test at clip centers.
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
  const tracks = Object.values(p.tracks||{}).map(t=>({id:t.id,name:t.name,type:t.type,locked:!!t.locked,clips:(t.clipIds||[]).length}));
  const c30000 = Object.values(p.clips||{}).find(c=>c.display.from===30000);
  const els = [...document.querySelectorAll('div.clip')].map(e=>{const b=e.getBoundingClientRect();return {x:b.x,y:b.y,w:b.width,h:b.height};});
  const ppms = (p.ui?.zoom||0)/10;
  const near = els.filter(e=>Math.abs(e.w-31.7)<3).sort((a,b)=>Math.abs(a.x-(573+30000*ppms-(3867)))-Math.abs(b.x-(573+30000*ppms-3867))).slice(0,3);
  const hit = near[0] ? (()=>{ const el=document.elementFromPoint(near[0].x+near[0].w/2, near[0].y+near[0].h/2); return el?{tag:el.tagName,cls:(el.className.baseVal??el.className??'').toString().slice(0,60),inClip:!!el.closest('div.clip')}:null; })() : null;
  return { tracks, c30000: c30000?{id:c30000.id,trackId:c30000.trackId}:null, hit };
})()`);
console.log(JSON.stringify(out, null, 1));
ws.close();
