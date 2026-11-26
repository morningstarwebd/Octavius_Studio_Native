const t=await (await fetch('http://127.0.0.1:9222/json')).json();
const p=t.find(x=>x.type==='page');
if(!p) throw new Error('no page');
const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise((o,b)=>{ws.onopen=o;ws.onerror=b});
let i=0;const m=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&m.has(x.id)){m.get(x.id)(x);m.delete(x.id)}};
const send=(method,params={})=>new Promise(r=>{const n=++i;m.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
await send('Page.enable');
console.log('NAV',JSON.stringify((await send('Page.navigate',{url:'http://localhost:3000/'})).result));
for(let k=0;k<90;k++){await new Promise(r=>setTimeout(r,1000));try{const r=await send('Runtime.evaluate',{expression:`(()=>({t:document.title,y:!!document.querySelector('[data-timeline-content]')}))()`,returnByValue:true});const v=r.result?.result?.value;if(v?.y){console.log('READY',JSON.stringify(v));break}}catch{}}
ws.close();
