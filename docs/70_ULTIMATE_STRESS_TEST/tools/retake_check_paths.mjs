const t=await (await fetch('http://127.0.0.1:9222/json')).json();
const p=t.find(x=>x.type==='page'&&x.url.includes('3000'));
if(!p){console.log('NO_PAGE');process.exit(1)}
const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise((o,b)=>{ws.onopen=o;ws.onerror=b});
let i=0;const pend=new Map();
ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&pend.has(x.id)){pend.get(x.id)(x);pend.delete(x.id)}};
const send=(method,params={})=>new Promise(r=>{const n=++i;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
await send('Runtime.enable');
const expr="(()=>{const s=localStorage.getItem('acs_project_v1')||'';return {old:(s.match(/Octavius_Studio_Native\\/07_RAW\\//g)||[]).length,good:(s.match(/docs\\/70_ULTIMATE_STRESS_TEST\\/07_RAW\\//g)||[]).length,length:s.length}})()";
const r=await send('Runtime.evaluate',{expression:expr,returnByValue:true});
console.log('PATHS',JSON.stringify(r.result?.result?.value||r.result?.exceptionDetails?.text));
ws.close();
