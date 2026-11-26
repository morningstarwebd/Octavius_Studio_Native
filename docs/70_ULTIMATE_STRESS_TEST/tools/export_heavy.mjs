// Export a dense 2-minute work area from the 4h heavy project via integrated Tauri IPC.
import fs from 'node:fs'; import path from 'node:path'; import crypto from 'node:crypto';
const ROOT='D:\\Octavius_Studio_Native',RUN='ULT-20261126-UI-INTEGRATED';
const DOCS=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST'),RAW=path.join(DOCS,'07_RAW',RUN);
const STEPS=path.join(RAW,'steps'),CAPS=path.join(RAW,'captures'),LOGS=path.join(RAW,'logs'),EXPORTS=path.join(RAW,'exports');
const cs=fs.createWriteStream(path.join(LOGS,'heavy_export.console.log'),{flags:'a'});let errors=[];
const t=await(await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000/.test(x.url));const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const pend=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&pend.has(x.id)){pend.get(x.id)(x);pend.delete(x.id);return}if(x.method==='Runtime.consoleAPICalled'&&x.params.type==='error'){const l=x.params.args.map(a=>a.value??a.description??'').join(' ');errors.push(l);cs.write(new Date().toISOString()+' '+l+'\n')}};
const send=(method,params={})=>new Promise(r=>{const n=++i;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});if(r.result?.exceptionDetails)throw new Error(JSON.stringify(r.result.exceptionDetails));return r.result?.result?.value};
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const shot=async(n)=>{const r=await send('Page.captureScreenshot',{format:'png'});fs.writeFileSync(path.join(CAPS,n+'.png'),Buffer.from(r.result.data,'base64'));return `07_RAW/${RUN}/captures/${n}.png`};
const step=async(id,action,observed,errStart,extra={})=>{const ne=errors.slice(errStart);const result=(observed===true&&ne.length===0)?'Pass':'Fail';fs.writeFileSync(path.join(STEPS,id+'.json'),JSON.stringify({step_id:id,utc:new Date().toISOString(),lane:'tauri-desktop-integrated',action,result,observed,console_errors:ne,...extra},null,2));console.log(`STEP ${id}: ${result} observed=${JSON.stringify(observed)} errors=${ne.length}`)};

const s0=errors.length;
const out=path.join(EXPORTS,'heavy_4h_workarea.mp4').replace(/\\/g,'/');
const job=await js(`(async()=>{const inv=window.__TAURI_INTERNALS__.invoke;return await inv('octavius_export_start',{outputPath:${JSON.stringify(out)},assetDir:'',fps:30,width:1280,height:720,container:'',codec:'',audioCodec:'',quality:'',rangeInMs:0,rangeOutMs:120000,config:null})})()`);
console.log('JOB',job);
const f=path.join(EXPORTS,'heavy_4h_workarea.mp4');let stable=null,last=-1,ticks=0;const t0=Date.now();
while(Date.now()-t0<900000){await sleep(3000);const sz=fs.existsSync(f)?fs.statSync(f).size:0;if(sz>0&&sz===last){ticks++;if(ticks>=3){stable=sz;break}}else{ticks=0;last=sz}}
let sha=null,probe=null;if(stable){sha=crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex').toUpperCase();try{const{execFileSync}=await import('node:child_process');probe=JSON.parse(execFileSync('C:\\ffmpeg\\ffmpeg-8.1.2-essentials_build\\bin\\ffprobe.exe',['-v','error','-show_entries','format=duration,size:stream=codec_type,codec_name,width,height,nb_frames','-of','json',f],{encoding:'utf8',timeout:60000}))}catch(e){probe=String(e)}}
const v=probe&&probe.streams?probe.streams.find(x=>x.codec_type==='video'):null;
const ok=!!job&&stable>0&&!!v&&Number(v.nb_frames)>=3599&&Math.abs(Number(probe.format.duration)-120)<1;
await step('HEAVY-03-EXPORT','Export 120s dense work area from 4h/1030-clip project via integrated Tauri IPC',ok,s0,{job,bytes:stable,sha256:sha,ffprobe:probe,elapsedMs:Date.now()-t0,screenshot:await shot('HEAVY-03-export')});
ws.close();
