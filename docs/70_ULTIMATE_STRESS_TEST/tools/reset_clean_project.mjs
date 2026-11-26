// Reset editor + native store to a genuinely clean project for integrated UI verification.
const targets = await (await fetch('http://127.0.0.1:9222/json')).json();
const p = targets.find(t => t.type === 'page' && /3000|octavius/.test(t.url)) || targets.find(t => t.type === 'page');
if (!p) throw new Error('no page');
const ws = new WebSocket(p.webSocketDebuggerUrl);
await new Promise((o,b)=>{ws.onopen=o;ws.onerror=b});
let i=0; const pend=new Map();
ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.id&&pend.has(m.id)){pend.get(m.id)(m);pend.delete(m.id)}};
const send=(method,params={})=>new Promise(r=>{const n=++i;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async(expr)=>{const r=await send('Runtime.evaluate',{expression:expr,awaitPromise:true,returnByValue:true});if(r.result?.exceptionDetails)throw new Error(JSON.stringify(r.result.exceptionDetails));return r.result?.result?.value};

const keys = await js(`Object.keys(localStorage)`);
console.log('LOCALSTORAGE KEYS BEFORE:', JSON.stringify(keys));
const nativeNew = await js(`(async()=>{const inv=window.__TAURI_INTERNALS__.invoke;const p=await inv('octavius_new_project',{name:'Integrated UI Verification'});return {name:p&&p.name,tracks:Object.keys((p&&p.tracks)||{}).length,clips:Object.keys((p&&p.clips)||{}).length};})()`);
console.log('NATIVE NEW PROJECT:', JSON.stringify(nativeNew));
await js(`localStorage.clear(); true`);
await send('Page.reload',{ignoreCache:true});
let ready=false;
for(let k=0;k<90;k++){
  await new Promise(r=>setTimeout(r,1000));
  try{ const v=await js(`(()=>({t:document.title,y:!!document.querySelector('[data-timeline-content]')}))()`); if(v?.y){ready=true;break} }catch{}
}
console.log('READY:',ready);
await new Promise(r=>setTimeout(r,4000));
const st=await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return {tracks:Object.keys(p.tracks||{}).length,clips:Object.keys(p.clips||{}).length,uploads:Object.keys(p.uploads||{}).length,name:p.name||null};})()`);
console.log('LOCAL STATE AFTER RESET:',JSON.stringify(st));
const native=await js(`(async()=>{const inv=window.__TAURI_INTERNALS__.invoke;const p=await inv('octavius_get_project');return {name:p&&p.name,tracks:Object.keys((p&&p.tracks)||{}).length,clips:Object.keys((p&&p.clips)||{}).length};})()`);
console.log('NATIVE STATE AFTER RESET:',JSON.stringify(native));
ws.close();
