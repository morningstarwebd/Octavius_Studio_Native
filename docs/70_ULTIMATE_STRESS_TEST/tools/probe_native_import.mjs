// Probe the REAL native import command (the one the UI uses for native-path files).
const t=await (await fetch('http://127.0.0.1:9222/json')).json();
const p=t.find(x=>x.type==='page'&&/3000|octavius/.test(x.url))||t.find(x=>x.type==='page');
const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);
let i=0;const m=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&m.has(x.id)){m.get(x.id)(x);m.delete(x.id)}};
const send=(method,params={})=>new Promise(r=>{const n=++i;m.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});return r.result?.result?.value};
const file='D:/Octavius_Studio_Native/docs/70_ULTIMATE_STRESS_TEST/07_RAW/ULT-20261126-UI-INTEGRATED/media/V1.mp4';
const r=await js(`(async()=>{const inv=window.__TAURI_INTERNALS__.invoke;try{return {ok:true,value:await inv('octavius_import_media',{path:${JSON.stringify(file)}})}}catch(e){return {ok:false,error:String(e)}}})()`);
console.log('IMPORT RESULT:',JSON.stringify(r).slice(0,1200));
const st=await js(`(async()=>{const inv=window.__TAURI_INTERNALS__.invoke;const p=await inv('octavius_get_project');return {uploads:Object.keys((p&&p.uploads)||{}).length,assets:Object.keys((p&&p.assets)||{}).length}})()`);
console.log('NATIVE STATE:',JSON.stringify(st));
const ls=await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return {uploads:Object.keys(p.uploads||{}).length}})()`);
console.log('UI STATE:',JSON.stringify(ls));
ws.close();
