// Event-driven export runner: subscribe FIRST, start job, measure real
// frames/sec from live progress, and wait for a terminal export-done event.
// No arbitrary "stalled" verdict and no hardcoded timing.
import fs from 'node:fs'; import path from 'node:path';
const ROOT='D:\\Octavius_Studio_Native',RUN='ULT-20261126-UI-INTEGRATED';
const DOCS=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST'),RAW=path.join(DOCS,'07_RAW',RUN);
const LOGS=path.join(RAW,'logs'),STEPS=path.join(RAW,'steps');
for(const d of [LOGS,STEPS]) fs.mkdirSync(d,{recursive:true});
const OUT=path.join(RAW,'exports');
const outputFile=process.env.EXPORT_FILE||'event_export.mp4';
const rangeOutMs=Number(process.env.RANGE_OUT_MS||2000);
const full=path.join(OUT,outputFile).replace(/\\/g,'/');
const t=await(await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000/.test(x.url));const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const m=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&m.has(x.id)){m.get(x.id)(x);m.delete(x.id)}};
const send=(method,params={})=>new Promise(r=>{const n=++i;m.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});if(r.result?.exceptionDetails)throw new Error(JSON.stringify(r.result.exceptionDetails));return r.result?.result?.value};
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
// 1. Subscribe BEFORE starting.
await js(`(async()=>{const I=window.__TAURI_INTERNALS__;window.__EV__=[];const sub=async ev=>{const cb=I.transformCallback(d=>window.__EV__.push({at:Date.now(),ev,payload:d&&d.payload}));await I.invoke('plugin:event|listen',{event:ev,target:{kind:'Any'},handler:cb})};await sub('octavius://export-progress');await sub('octavius://export-done');return true})()`);
// 2. Start job.
const job=await js(`(async()=>{const inv=window.__TAURI_INTERNALS__.invoke;return await inv('octavius_export_start',{outputPath:${JSON.stringify(full)},assetDir:'',fps:30,width:1280,height:720,container:'',codec:'',audioCodec:'',quality:'',rangeInMs:0,rangeOutMs:${rangeOutMs},config:null})})()`);
console.log('JOB',job,'RANGE_MS',rangeOutMs);
// 3. Poll live events; derive frames/sec from real progress deltas; wait for terminal event.
const t0=Date.now();let done=null;const samples=[];
const MAX_MS=Number(process.env.MAX_MS||7200000); // 2h safety ceiling, reported honestly
while(Date.now()-t0<MAX_MS){
  await sleep(3000);
  const ev=await js(`window.__EV__.filter(x=>!x.payload||!x.payload.job_id||x.payload.job_id===${JSON.stringify(job)})`);
  const prog=(ev||[]).filter(x=>x.ev.includes('progress'));
  const dn=(ev||[]).filter(x=>x.ev.includes('done'));
  if(prog.length){const last=prog[prog.length-1].payload;samples.push({at:last.at||Date.now(),frame:last.done_frames,total:last.total_frames,stage:last.stage,message:last.message});if(samples.length%5===0||samples.length===1)console.log('PROGRESS',JSON.stringify(last).slice(0,300))}
  if(dn.length){done=dn[dn.length-1].payload;console.log('TERMINAL',JSON.stringify(done).slice(0,900));break}
}
const elapsedMs=Date.now()-t0;
let fps=null;
if(samples.length>=2){const a=samples[0],b=samples[samples.length-1];const dFrames=b.frame-a.frame,dMs=b.at-a.at;if(dMs>0&&dFrames>0)fps=+(dFrames/(dMs/1000)).toFixed(2)}
const f=path.join(OUT,outputFile);const bytes=fs.existsSync(f)?fs.statSync(f).size:0;
let sha=null;if(bytes>0){const crypto=await import('node:crypto');sha=crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex').toUpperCase()}
const rec={step_id:'EXPORT-EVENT-'+(process.env.STEP_TAG||'run'),utc:new Date().toISOString(),job,rangeOutMs,terminal:done,terminalSeen:!!done,elapsedMs,measuredFramesPerSec:fps,progressSamples:samples.length,first:samples[0]||null,last:samples[samples.length-1]||null,bytes,sha256:sha,output:full};
fs.writeFileSync(path.join(STEPS,rec.step_id+'.json'),JSON.stringify(rec,null,2));
console.log('RESULT',JSON.stringify({terminalSeen:rec.terminalSeen,ok:done&&done.ok,error:done&&done.error,elapsedMs,measuredFramesPerSec:fps,bytes}));
ws.close();
