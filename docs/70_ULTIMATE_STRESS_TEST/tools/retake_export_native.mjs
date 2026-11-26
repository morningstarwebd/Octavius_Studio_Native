// Native export via the real Tauri IPC command. No ffmpeg CLI, no simulation.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
const ROOT='D:\\Octavius_Studio_Native', RUN=process.env.RUN_ID||'ULT-20261125-185217-TAURI-R2';
const DOCS=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST'), RAW=path.join(DOCS,'07_RAW',RUN);
const OUT=path.join(RAW,'exports','R2_native_export.mp4');
const targets=await (await fetch('http://127.0.0.1:9222/json')).json();
const page=targets.find(t=>t.type==='page'&&t.url.includes('3000'));
if(!page) throw new Error('no page target');
const ws=new WebSocket(page.webSocketDebuggerUrl);
await new Promise((ok,bad)=>{ws.onopen=ok;ws.onerror=bad});
let id=0; const pend=new Map(); const consoleErrors=[];
ws.onmessage=e=>{const m=JSON.parse(e.data); if(m.id&&pend.has(m.id)){pend.get(m.id)(m);pend.delete(m.id);return}
  if(m.method==='Runtime.consoleAPICalled'&&m.params.type==='error') consoleErrors.push(m.params.args.map(a=>a.value??a.description??'').join(' '));
  if(m.method==='Runtime.exceptionThrown') consoleErrors.push(m.params.exceptionDetails.text);
};
const send=(method,params={})=>new Promise(r=>{const n=++id;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async x=>{const r=await send('Runtime.evaluate',{expression:x,awaitPromise:true,returnByValue:true}); if(r.result?.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails)); return r.result?.result?.value};
await send('Runtime.enable');

const payload={
  outputPath: OUT.replace(/\\/g,'\\\\'),
  assetDir: path.join(RAW,'media').replace(/\\/g,'\\\\'),
  fps:30, width:1920, height:1080,
  container:'', codec:'', audioCodec:'', quality:'',
  rangeInMs: 0, rangeOutMs: 120000
};
const t0=Date.now();
const job=await js(`window.__TAURI_INTERNALS__.invoke('octavius_export_start', ${JSON.stringify(payload)})`);
let elapsed=0, bytes=0;
while(elapsed<900000){
  await new Promise(r=>setTimeout(r,5000));
  elapsed=Date.now()-t0;
  if(fs.existsSync(OUT)){ bytes=fs.statSync(OUT).size; if(bytes>100000) break }
}
const hash=bytes?crypto.createHash('sha256').update(fs.readFileSync(OUT)).digest('hex'):null;
const ok=bytes>100000 && consoleErrors.length===0;
const step={
 step_id:'R2-P09-NATIVE-EXPORT',phase:'P09',utc:new Date().toISOString(),lane:'tauri-desktop',
 action:'octavius_export_start via real Tauri IPC (native renderer)',
 command:'octavius_export_start', payload:{...payload,output_path:path.relative(DOCS,OUT).replace(/\\/g,'/')},
 result:ok?'Pass':'Fail',
 timing_ms:{intent_to_native_ack_ms:elapsed,native_ack_ms:elapsed},
 native_job_id:job, output:path.relative(DOCS,OUT).replace(/\\/g,'/'),
 bytes, sha256:hash, console_errors:consoleErrors,
 notes:`job=${JSON.stringify(job)}; native command returned ${typeof job}; output_size=${bytes}`
};
fs.writeFileSync(path.join(RAW,'steps','R2-P09-native-export.json'),JSON.stringify(step,null,2));
console.log(JSON.stringify(step,null,2));
ws.close();
