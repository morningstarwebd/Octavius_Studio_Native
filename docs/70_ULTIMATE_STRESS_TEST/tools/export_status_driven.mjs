// Event-subscribing export runner with a native-status terminal fallback.
// The editor UI may reload when an export starts, wiping window.__EV__;
// octavius_export_status is authoritative and survives that reload.
import fs from 'node:fs'; import path from 'node:path'; import crypto from 'node:crypto';
const ROOT='D:\\Octavius_Studio_Native',RUN='ULT-20261126-UI-INTEGRATED';
const RAW=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST','07_RAW',RUN);
const OUT=path.join(RAW,'exports'),STEPS=path.join(RAW,'steps');
for(const d of [OUT,STEPS])fs.mkdirSync(d,{recursive:true});
const outputFile=process.env.EXPORT_FILE||'status_export.mp4';
const rangeOutMs=Number(process.env.RANGE_OUT_MS||2000);
const full=path.join(OUT,outputFile).replace(/\\/g,'/');
const t=await(await fetch('http://127.0.0.1:9222/json')).json();
const p=t.find(x=>x.type==='page'&&/3000/.test(x.url))||t.find(x=>x.type==='page');
const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);
let i=0;const m=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&m.has(x.id)){m.get(x.id)(x);m.delete(x.id)}};
const send=(method,params={})=>new Promise(r=>{const n=++i;m.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});if(r.result?.exceptionDetails)throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0,300));return r.result?.result?.value};
// Subscribe BEFORE starting (best-effort; events may be lost on UI reload).
await js(`(async()=>{const I=window.__TAURI_INTERNALS__;window.__EV__=[];const sub=async ev=>{const cb=I.transformCallback(d=>window.__EV__.push({at:Date.now(),ev,payload:d&&d.payload}));await I.invoke('plugin:event|listen',{event:ev,target:{kind:'Any'},handler:cb})};await sub('octavius://export-progress');await sub('octavius://export-done');return true})()`).catch(()=>{});
const job=await js(`(async()=>{const inv=window.__TAURI_INTERNALS__.invoke;return await inv('octavius_export_start',{outputPath:${JSON.stringify(full)},assetDir:'',fps:30,width:1280,height:720,container:'',codec:'',audioCodec:'',quality:'',rangeInMs:0,rangeOutMs:${rangeOutMs},config:null})})()`);
console.log('JOB',job,'RANGE_MS',rangeOutMs);
const t0=Date.now(),samples=[];let terminal=null;
const MAX=Number(process.env.MAX_MS||10800000);
while(Date.now()-t0<MAX){
  await new Promise(r=>setTimeout(r,3000));
  const jobs=await js(`window.__TAURI_INTERNALS__.invoke('octavius_export_status')`)||[];
  const j=jobs.find(x=>x.id===job);
  if(!j){console.log('JOB MISSING');break}
  const last={at:Date.now(),frame:Math.round(j.progress_0_1*1000),stage:j.status,message:String(j.status)};
  if(!samples.length||samples[samples.length-1].frame!==last.frame)samples.push(last);
  if(samples.length%5===0||samples.length===1)console.log('PROGRESS',JSON.stringify(j));
  if(j.status!=='Running'){terminal={ok:j.status==='Done'&&!j.error,error:j.error,status:j.status,output:j.output};break}
}
const elapsedMs=Date.now()-t0;
let fps=null;if(samples.length>=2){const a=samples[0],b=samples[samples.length-1],d=b.at-a.at;if(d>0&&b.frame>a.frame)fps=+((b.frame-a.frame)/(d/1000)/10).toFixed(2)}
const f=path.join(OUT,outputFile);const bytes=fs.existsSync(f)?fs.statSync(f).size:0;
const sha=bytes>0?crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex').toUpperCase():null;
const rec={step_id:'EXPORT-STATUS-'+(process.env.STEP_TAG||'run'),utc:new Date().toISOString(),job,rangeOutMs,terminal,terminalSeen:!!terminal,elapsedMs,measuredFramesPerSec:fps,progressSamples:samples.length,first:samples[0]||null,last:samples[samples.length-1]||null,bytes,sha256:sha,output:full};
fs.writeFileSync(path.join(STEPS,rec.step_id+'.json'),JSON.stringify(rec,null,2));
console.log('RESULT',JSON.stringify({terminalSeen:!!terminal,ok:terminal&&terminal.ok,error:terminal&&terminal.error,elapsedMs,measuredFramesPerSec:fps,bytes}));
ws.close();
