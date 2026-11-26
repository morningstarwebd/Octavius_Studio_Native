// Reconnect to the live shell and follow an already-running export job by id.
import fs from 'node:fs'; import path from 'node:path'; import crypto from 'node:crypto';
const ROOT='D:\\Octavius_Studio_Native',RUN='ULT-20261126-UI-INTEGRATED';
const RAW=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST','07_RAW',RUN);
const job=process.env.JOB_ID;if(!job)throw new Error('JOB_ID required');
const outFile=process.env.EXPORT_FILE||'full_catalog_export.mp4';
const t=await(await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000/.test(x.url));const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const m=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&m.has(x.id)){m.get(x.id)(x);m.delete(x.id)}};const send=(method,params={})=>new Promise(r=>{const n=++i;m.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});return r.result?.result?.value};const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const t0=Date.now();let done=null;const samples=[];
while(Date.now()-t0<Number(process.env.MAX_MS||10800000)){
  await sleep(5000);
  const ev=await js(`(window.__EV__||[]).filter(x=>x.payload&&x.payload.job_id===${JSON.stringify(job)})`);
  if(!ev||!ev.length){if(samples.length===0)console.log('waiting for events');continue}
  const prog=ev.filter(x=>x.ev.includes('progress'));const dn=ev.filter(x=>x.ev.includes('done'));
  const last=prog[prog.length-1];if(last){const q=last.payload;if(!samples.length||samples[samples.length-1].frame!==q.done_frames)samples.push({at:last.at||Date.now(),frame:q.done_frames,total:q.total_frames,stage:q.stage,message:q.message});if(samples.length%10===0)console.log('PROGRESS',JSON.stringify(q).slice(0,220))}
  if(dn.length){done=dn[dn.length-1].payload;console.log('TERMINAL',JSON.stringify(done).slice(0,1200));break}
}
let fps=null;if(samples.length>=2){const a=samples[0],b=samples[samples.length-1];const dms=b.at-a.at,df=b.frame-a.frame;if(dms>0&&df>0)fps=+(df/(dms/1000)).toFixed(2)}
const f=path.join(RAW,'exports',outFile);const bytes=fs.existsSync(f)?fs.statSync(f).size:0;
let sha=null;if(bytes>0)sha=crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex').toUpperCase();
const rec={step_id:'EXPORT-MONITOR-'+(process.env.TAG||'resume'),utc:new Date().toISOString(),job,terminal:done,terminalSeen:!!done,elapsedMs:Date.now()-t0,measuredFramesPerSec:fps,progressSamples:samples.length,first:samples[0]||null,last:samples[samples.length-1]||null,bytes,sha256:sha};
fs.writeFileSync(path.join(RAW,'steps',rec.step_id+'.json'),JSON.stringify(rec,null,2));
console.log('RESULT',JSON.stringify({terminalSeen:!!done,ok:done&&done.ok,error:done&&done.error,elapsedMs:rec.elapsedMs,fps,bytes}));
ws.close();
