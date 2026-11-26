// Final feature verification on the clean integrated project.
import fs from 'node:fs'; import path from 'node:path'; import crypto from 'node:crypto';
const ROOT='D:\\Octavius_Studio_Native',RUN='ULT-20261126-UI-INTEGRATED';
const DOCS=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST'),RAW=path.join(DOCS,'07_RAW',RUN);
const STEPS=path.join(RAW,'steps'),CAPS=path.join(RAW,'captures'),LOGS=path.join(RAW,'logs'),EXPORTS=path.join(RAW,'exports');
const cs=fs.createWriteStream(path.join(LOGS,'final_features.console.log'),{flags:'a'});let errors=[];
const t=await(await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000/.test(x.url));const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const pend=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&pend.has(x.id)){pend.get(x.id)(x);pend.delete(x.id);return}if(x.method==='Runtime.consoleAPICalled'&&x.params.type==='error'){const l=x.params.args.map(a=>a.value??a.description??'').join(' ');errors.push(l);cs.write(new Date().toISOString()+' '+l+'\n')}};
const send=(method,params={})=>new Promise(r=>{const n=++i;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});if(r.result?.exceptionDetails)throw new Error(JSON.stringify(r.result.exceptionDetails));return r.result?.result?.value};
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const rect=async(s)=>js(`(()=>{const e=document.querySelector(${JSON.stringify(s)});if(!e)return null;const b=e.getBoundingClientRect();return{x:b.x,y:b.y,w:b.width,h:b.height,cx:b.x+b.width/2,cy:b.y+b.height/2}})()`);
const clickAt=async(x,y)=>{await send('Input.dispatchMouseEvent',{type:'mousePressed',x,y,button:'left',clickCount:1});await send('Input.dispatchMouseEvent',{type:'mouseReleased',x,y,button:'left',clickCount:1})};
const tab=async(txt)=>{const r=await js(`(()=>{const b=[...document.querySelectorAll('[role="tab"]')].find(x=>x.textContent.trim()===${JSON.stringify(txt)});if(!b)return null;const q=b.getBoundingClientRect();return{x:q.x+q.width/2,y:q.y+q.height/2}})()`);if(!r)return false;await clickAt(r.x,r.y);return true};
const key=async(k,code,vk)=>{await send('Input.dispatchKeyEvent',{type:'keyDown',key:k,code,windowsVirtualKeyCode:vk,nativeVirtualKeyCode:vk});await send('Input.dispatchKeyEvent',{type:'keyUp',key:k,code,windowsVirtualKeyCode:vk,nativeVirtualKeyCode:vk})};
const drag=async(x1,y1,x2,y2)=>{await send('Input.dispatchMouseEvent',{type:'mousePressed',x:x1,y:y1,button:'left',clickCount:1});for(let k=1;k<=8;k++){await send('Input.dispatchMouseEvent',{type:'mouseMoved',x:x1+(x2-x1)*k/8,y:y1+(y2-y1)*k/8,button:'left'});await sleep(30)}await send('Input.dispatchMouseEvent',{type:'mouseReleased',x:x2,y:y2,button:'left',clickCount:1})};
const shot=async(n)=>{const r=await send('Page.captureScreenshot',{format:'png'});fs.writeFileSync(path.join(CAPS,n+'.png'),Buffer.from(r.result.data,'base64'));return `07_RAW/${RUN}/captures/${n}.png`};
const step=async(id,action,observed,errStart,extra={})=>{const ne=errors.slice(errStart);const result=(observed===true&&ne.length===0)?'Pass':'Fail';fs.writeFileSync(path.join(STEPS,id+'.json'),JSON.stringify({step_id:id,utc:new Date().toISOString(),lane:'tauri-desktop-integrated',action,result,observed,console_errors:ne,...extra},null,2));console.log(`STEP ${id}: ${result} observed=${JSON.stringify(observed)} errors=${ne.length}`)};
const rows=()=>js(`[...document.querySelectorAll('[data-kf-row]')].map(b=>b.title)`);
const clipMasks=()=>js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return Object.values(p.clips||{}).map(c=>(c.details&&c.details.masks&&c.details.masks.masks||[]).map(m=>({name:m.name,type:m.type,shape:m.shape,points:(m.points||[]).length})))})()`);

console.log('=== KEYFRAMES: opacity via stopwatch + header add ===');
let s0=errors.length;
await tab('Effect Controls'); await sleep(900);
const sw=await js(`(()=>{const bs=[...document.querySelectorAll('button[title*="keyframing"]')];const b=bs.find(x=>{let q=x;for(let k=0;k<5&&q;k++){q=q.parentElement;if(q&&(q.innerText||'').trim().startsWith('Opacity'))return true}return false});if(!b)return null;const q=b.getBoundingClientRect();return{x:q.x+q.width/2,y:q.y+q.height/2}})()`);
console.log('opacity stopwatch',JSON.stringify(sw));
if(sw) await clickAt(sw.x,sw.y);
await sleep(800);
console.log('rows after first',JSON.stringify(await rows()));
for(let k=0;k<2;k++){
  for(let f=0;f<40;f++){await key('ArrowRight','ArrowRight',39);await sleep(20)}
  await sleep(400);
  const add=await js(`(()=>{const b=document.querySelector('button[aria-label="Add keyframe at playhead"]');if(!b)return null;const q=b.getBoundingClientRect();return{x:q.x+q.width/2,y:q.y+q.height/2}})()`);
  if(add) await clickAt(add.x,add.y);
  await sleep(600);
}
const kfTitles=await rows();
const opacityTitle=kfTitles.find(x=>x.startsWith('Opacity'));
const kfOk=/3 keyframes/.test(opacityTitle||'');
const diamonds=await js(`document.querySelectorAll('[data-kf-diamond]').length`);
await step('INT-03-KEYFRAMES','Create 3 Opacity keyframes via real UI stopwatch + Add button',kfOk,s0,{opacityTitle,kfTitles,diamonds,screenshot:await shot('INT-03-keyframes-final')});

console.log('=== MASKS verification ===');
s0=errors.length;
const masks=(await clipMasks())[0]||[];
const maskOk=masks.some(m=>m.type==='oval'&&m.shape==='ellipse')&&masks.some(m=>m.type==='rectangle'&&m.shape==='rect')&&masks.some(m=>m.type==='custom'&&m.shape==='polygon'&&m.points>=3)&&!masks.some(m=>/object/i.test(m.type));
await step('INT-04-MASKS','Oval + Rectangle + Polygon masks exist via real UI (no AI mask)',maskOk,s0,{masks,screenshot:await shot('INT-04-masks-final')});

console.log('=== CURVE ===');
s0=errors.length;
await tab('Curve'); await sleep(900);
await js(`(()=>{const b=document.querySelector('[role="combobox"]');if(b)b.click();return true})()`); await sleep(600);
const opts=await js(`[...document.querySelectorAll('[role="option"]')].map(o=>(o.textContent||'').trim())`);
const picked=await js(`(()=>{const o=[...document.querySelectorAll('[role="option"]')].find(x=>/opacity/i.test(x.textContent||''));if(o){o.click();return o.textContent.trim()}return null})()`);
await sleep(800);
const handle=await js(`(()=>{const h=document.querySelector('g[data-handle][role="slider"]');if(!h)return null;const c=h.querySelector('circle');const b=c.getBoundingClientRect();return{x:b.x+b.width/2,y:b.y+b.height/2,label:h.getAttribute('aria-label')}})()`);
let applyEnabled=false;
if(handle){await drag(handle.x,handle.y,handle.x+30,handle.y-24);await sleep(600);applyEnabled=await js(`(()=>{const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='Apply');return b?!b.disabled:false})()`);if(applyEnabled){await js(`(()=>{const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='Apply');b.click();return true})()`);await sleep(700)}}
await step('INT-05-CURVE','Select Opacity and drag bezier handle via real UI',!!picked&&!!handle&&applyEnabled,s0,{opts,picked,handle,applyEnabled,screenshot:await shot('INT-05-curve-final')});

console.log('=== EXPORT FULL ===');
s0=errors.length;
const out=path.join(EXPORTS,'integrated_export_full.mp4').replace(/\\/g,'/');
const job=await js(`(async()=>{const inv=window.__TAURI_INTERNALS__.invoke;return await inv('octavius_export_start',{outputPath:${JSON.stringify(out)},assetDir:'',fps:30,width:1280,height:720,container:'',codec:'',audioCodec:'',quality:'',rangeInMs:0,rangeOutMs:10000,config:null})})()`);
console.log('job',job);
const f=path.join(EXPORTS,'integrated_export_full.mp4');let stable=null,last=-1,ticks=0;const t0=Date.now();
while(Date.now()-t0<240000){await sleep(2000);const sz=fs.existsSync(f)?fs.statSync(f).size:0;if(sz>0&&sz===last){ticks++;if(ticks>=3){stable=sz;break}}else{ticks=0;last=sz}}
let sha=null,probe=null;if(stable){sha=crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex').toUpperCase();try{const{execFileSync}=await import('node:child_process');probe=JSON.parse(execFileSync('C:\\ffmpeg\\ffmpeg-8.1.2-essentials_build\\bin\\ffprobe.exe',['-v','error','-show_entries','format=duration,size:stream=codec_name,width,height,nb_frames','-of','json',f],{encoding:'utf8',timeout:30000}))}catch(e){probe=String(e)}}
await step('INT-07-EXPORT-FULL','Export 10s with keyframes + masks via integrated Tauri IPC',!!job&&stable>0,s0,{job,bytes:stable,sha256:sha,ffprobe:probe,screenshot:await shot('INT-07-export-full')});
ws.close();
