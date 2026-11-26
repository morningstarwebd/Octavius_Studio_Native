const t=await (await fetch('http://127.0.0.1:9222/json')).json();
const p=t.find(x=>x.type==='page'&&x.url.includes('3000'));
const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise((o,b)=>{ws.onopen=o;ws.onerror=b});
let i=0;const m=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&m.has(x.id)){m.get(x.id)(x);m.delete(x.id)}};
const send=(method,params={})=>new Promise(r=>{const n=++i;m.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async e=>{const r=await send('Runtime.evaluate',{expression:e,returnByValue:true});if(r.result?.exceptionDetails)throw new Error(JSON.stringify(r.result.exceptionDetails));return r.result?.result?.value};
const LIMIT=120000;
const out=await js(`(()=>{
 const LIMIT=${LIMIT}, k='acs_project_v1';
 const j=JSON.parse(localStorage.getItem(k)||'null'); if(!j) return {error:'no project'};
 const beforeClips=Object.keys(j.clips||{}).length;
 const keep=new Set();
 for(const [id,c] of Object.entries(j.clips||{})){
   const from=Number(c.display?.from||0), to=Number(c.display?.to||0);
   if(from>=LIMIT || to<=0) continue;
   c.display.to=Math.min(to,LIMIT);
   const tr=c.trim||{}; if(tr.to!==undefined) tr.to=Math.min(Number(tr.to), c.display.to-from);
   keep.add(id);
 }
 for(const t of Object.values(j.tracks||{})) t.clipIds=(t.clipIds||[]).filter(id=>keep.has(id));
 for(const s of Object.values(j.sequences||{})) s.duration=LIMIT;
 if(Array.isArray(j.timelineMarkers)) j.timelineMarkers=j.timelineMarkers.filter(x=>Number(x.time??x.position??0)<LIMIT);
 if(Array.isArray(j.markers)) j.markers=j.markers.filter(x=>Number(x.time??x.position??0)<LIMIT);
 localStorage.setItem(k,JSON.stringify(j));
 return {beforeClips,afterClips:keep.size,duration:LIMIT};
})()`);
console.log(JSON.stringify(out));
ws.close();
