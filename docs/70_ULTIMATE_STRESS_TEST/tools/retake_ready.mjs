const t=await (await fetch('http://127.0.0.1:9222/json')).json();
const p=t.find(x=>x.type==='page'&&x.url.includes('3000'));
if(!p){console.log('NO_PAGE');process.exit(2)}
const ws=new WebSocket(p.webSocketDebuggerUrl);
await new Promise((o,b)=>{ws.onopen=o;ws.onerror=b});
let i=0;const m=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&m.has(x.id)){m.get(x.id)(x);m.delete(x.id)}};
const send=(method,params={})=>new Promise(r=>{const n=++i;m.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
await new Promise(r=>setTimeout(r,8000));
const r=await send('Runtime.evaluate',{expression:`(()=>({title:document.title,native:!!(window.__TAURI_INTERNALS__&&window.__TAURI_INTERNALS__.invoke),timeline:!!document.querySelector('[data-timeline-content]'),tracks:document.querySelectorAll('[data-track-id]').length,clips:document.querySelectorAll('.clip').length,nodes:document.querySelectorAll('*').length}))()`,returnByValue:true});
console.log(JSON.stringify(r.result?.result?.value));
ws.close();
