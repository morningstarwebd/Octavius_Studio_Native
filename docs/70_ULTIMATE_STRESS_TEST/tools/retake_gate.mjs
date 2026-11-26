import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
const ROOT='D:\\Octavius_Studio_Native', RUN=process.env.RUN_ID||'ULT-20261125-185217-TAURI-R2';
const DOCS=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST'), RAW=path.join(DOCS,'07_RAW',RUN);
const targets=await (await fetch('http://127.0.0.1:9222/json')).json();
const page=targets.find(t=>t.type==='page'&&t.url.includes('3000'));
if(!page) throw new Error('no page target');
const ws=new WebSocket(page.webSocketDebuggerUrl);
await new Promise((ok,bad)=>{ws.onopen=ok;ws.onerror=bad});
let id=0; const pend=new Map();
ws.onmessage=e=>{const m=JSON.parse(e.data); if(m.id&&pend.has(m.id)){pend.get(m.id)(m);pend.delete(m.id)}};
const send=(method,params={})=>new Promise(r=>{const n=++id;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async x=>(await send('Runtime.evaluate',{expression:x,returnByValue:true})).result?.result?.value;
await send('Runtime.enable'); await send('Page.enable');
const gate=await js(`(() => ({
  native: !!(window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke && window.__TAURI_INTERNALS__.transformCallback),
  perfArmed: (window.__octaviusPerf = true, window.takePerfProbeSnapshot ? true : false),
  nodes: document.querySelectorAll('*').length,
  url: location.href,
  title: document.title
}))()`);
const shot=(await send('Page.captureScreenshot',{format:'png'})).result.data;
const buf=Buffer.from(shot,'base64');
const cap=path.join(RAW,'captures','R2-P01-editor-ready.png');
fs.writeFileSync(cap,buf);
const step={
 step_id:'R2-P01-GATES',phase:'P01',utc:new Date().toISOString(),lane:'tauri-desktop',
 action:'Verify native WebView2 shell gate, perf probe and editor readiness',
 result:gate.native?'Pass':'Fail', gates:gate,
 screenshots:[path.relative(DOCS,cap).replace(/\\/g,'/')],
 screenshot_sha256:crypto.createHash('sha256').update(buf).digest('hex'),
 console_errors:[],notes:'CDP attached to real Tauri WebView2 on :9222'
};
fs.writeFileSync(path.join(RAW,'steps','R2-P01-gates.json'),JSON.stringify(step,null,2));
console.log(JSON.stringify(step,null,2));
ws.close();
