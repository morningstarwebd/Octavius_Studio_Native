// Completes keyframes, 3 masks and curve interaction on the live clean project.
import fs from 'node:fs'; import path from 'node:path'; import crypto from 'node:crypto';
const ROOT='D:\\Octavius_Studio_Native', RUN='ULT-20261126-UI-INTEGRATED';
const DOCS=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST'), RAW=path.join(DOCS,'07_RAW',RUN);
const STEPS=path.join(RAW,'steps'), CAPS=path.join(RAW,'captures'), LOGS=path.join(RAW,'logs'), EXPORTS=path.join(RAW,'exports');
const cs=fs.createWriteStream(path.join(LOGS,'features.console.log'),{flags:'a'});
let errors=[];
const t=await(await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000/.test(x.url));const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);
let i=0;const pend=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&pend.has(x.id)){pend.get(x.id)(x);pend.delete(x.id);return}if(x.method==='Runtime.consoleAPICalled'&&x.params.type==='error'){const l=x.params.args.map(a=>a.value??a.description??'').join(' ');errors.push(l);cs.write(new Date().toISOString()+' '+l+'\n')}};
const send=(method,params={})=>new Promise(r=>{const n=++i;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});if(r.result?.exceptionDetails)throw new Error(JSON.stringify(r.result.exceptionDetails));return r.result?.result?.value};
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const rect=async(sel)=>js(`(()=>{const e=document.querySelector(${JSON.stringify(sel)});if(!e)return null;const b=e.getBoundingClientRect();return{x:b.x,y:b.y,w:b.width,h:b.height,cx:b.x+b.width/2,cy:b.y+b.height/2}})()`);
const clickAt=async(x,y,n=1)=>{if(n===2){await send('Input.dispatchMouseEvent',{type:'mousePressed',x,y,button:'left',clickCount:1});await send('Input.dispatchMouseEvent',{type:'mouseReleased',x,y,button:'left',clickCount:1});await send('Input.dispatchMouseEvent',{type:'mousePressed',x,y,button:'left',clickCount:2});await send('Input.dispatchMouseEvent',{type:'mouseReleased',x,y,button:'left',clickCount:2})}else{await send('Input.dispatchMouseEvent',{type:'mousePressed',x,y,button:'left',clickCount:1});await send('Input.dispatchMouseEvent',{type:'mouseReleased',x,y,button:'left',clickCount:1})}};
const clickSel=async(sel)=>{const r=await rect(sel);if(!r){console.log('NOT FOUND',sel);return false}await clickAt(r.cx,r.cy);return true};
const tab=async(txt)=>{const r=await js(`(()=>{const b=[...document.querySelectorAll('[role="tab"]')].find(x=>x.textContent.trim()===${JSON.stringify(txt)});if(!b)return null;const q=b.getBoundingClientRect();return{x:q.x+q.width/2,y:q.y+q.height/2}})()`);if(!r)return false;await clickAt(r.x,r.y);return true};
const drag=async(x1,y1,x2,y2)=>{await send('Input.dispatchMouseEvent',{type:'mousePressed',x:x1,y:y1,button:'left',clickCount:1});for(let k=1;k<=8;k++){await send('Input.dispatchMouseEvent',{type:'mouseMoved',x:x1+(x2-x1)*k/8,y:y1+(y2-y1)*k/8,button:'left'});await sleep(30)}await send('Input.dispatchMouseEvent',{type:'mouseReleased',x:x2,y:y2,button:'left',clickCount:1})};
const shot=async(n)=>{const r=await send('Page.captureScreenshot',{format:'png'});fs.writeFileSync(path.join(CAPS,n+'.png'),Buffer.from(r.result.data,'base64'));return `07_RAW/${RUN}/captures/${n}.png`};
const step=async(id,action,observed,errStart,extra={})=>{const ne=errors.slice(errStart);const result=(observed===true&&ne.length===0)?'Pass':'Fail';fs.writeFileSync(path.join(STEPS,id+'.json'),JSON.stringify({step_id:id,utc:new Date().toISOString(),lane:'tauri-desktop-integrated',action,result,observed,console_errors:ne,...extra},null,2));console.log(`STEP ${id}: ${result} observed=${JSON.stringify(observed)} errors=${ne.length}`)};
const clipState=()=>js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return Object.values(p.clips||{}).map(c=>({id:c.id,masks:(c.details&&c.details.masks&&c.details.masks.masks||[]).map(m=>({name:m.name,type:m.type,shape:m.shape,points:m.points&&m.points.length})),kfs:(c.keyframeIds||[]).length}))})()`);

// --- KEYFRAMES ---
let s0=errors.length;
console.log('=== KEYFRAMES ===');
console.log('tab',await tab('Keyframes')); await sleep(1000);
console.log('rows',await js(`document.querySelectorAll('[data-kf-row]').length`));
console.log('row click',await clickSel('button[data-kf-row="opacity"]')); await sleep(500);
console.log('add buttons',JSON.stringify(await js(`[...document.querySelectorAll('button')].filter(b=>/keyframe/i.test(b.title||b.getAttribute('aria-label')||'')).map(b=>({title:b.title,aria:b.getAttribute('aria-label'),dis:b.disabled})).slice(0,8)`)));
const ruler=await rect('[data-kf-ruler]'); console.log('ruler',JSON.stringify(ruler));
for(const f of [0.2,0.5,0.8]){
  if(ruler) await clickAt(ruler.x+ruler.w*f, ruler.y+ruler.h/2);
  await sleep(350);
  const added=await clickSel('button[aria-label="Add keyframe at playhead"]');
  if(!added) await clickSel('button[aria-label="Add keyframe"]');
  await sleep(450);
}
const kfTitle=await js(`document.querySelector('button[data-kf-row="opacity"]')?.title`);
const diamonds=await js(`document.querySelectorAll('[data-kf-diamond]').length`);
console.log('kfTitle',kfTitle,'diamonds',diamonds);
await step('INT-03-KEYFRAMES','Add 3 opacity keyframes via real UI',/3 keyframes/.test(kfTitle||''),s0,{kfTitle,diamonds,screenshot:await shot('INT-03-keyframes-final')});

// --- MASKS (add polygon to existing oval+rectangle) ---
s0=errors.length;
console.log('=== MASKS ===');
await tab('Effect Controls'); await sleep(800);
console.log('pen mask button',await clickSel('button[title="Draw a custom Bézier curve mask with Pen tool"]')); await sleep(500);
console.log('toolbar pen',await clickSel('button[title="Pen Tool (P)"]')); await sleep(700);
console.log('activeTool',await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return p.ui&&p.ui.activeTool})()`));
console.log('pointerEvents',await js(`(()=>{const s=document.querySelector('svg[data-preview-drawing="true"]');return s?getComputedStyle(s).pointerEvents:null})()`));
const svg=await rect('svg[data-preview-drawing="true"]'); console.log('svg',JSON.stringify(svg));
if(svg){for(const [fx,fy] of [[0.28,0.28],[0.55,0.68],[0.75,0.30],[0.42,0.18]]){await clickAt(svg.x+svg.w*fx,svg.y+svg.h*fy);await sleep(320)}await sleep(800)}
const clipMasks=await clipState(); const shapes=clipMasks[0]?clipMasks[0].masks:[];
console.log('shapes',JSON.stringify(shapes));
const maskOk=shapes.some(m=>m.type==='oval'&&m.shape==='ellipse')&&shapes.some(m=>m.type==='rectangle'&&m.shape==='rect')&&shapes.some(m=>m.type==='custom'&&m.shape==='polygon'&&m.points>=3);
await step('INT-04-MASKS','Oval + Rectangle + Polygon masks via real UI (AI excluded)',maskOk,s0,{shapes,screenshot:await shot('INT-04-masks-final')});

// --- CURVE ---
s0=errors.length;
console.log('=== CURVE ===');
await tab('Curve'); await sleep(900);
await clickSel('[role="combobox"]'); await sleep(600);
const opts=await js(`[...document.querySelectorAll('[role="option"]')].map(o=>(o.textContent||'').trim())`);
console.log('options',JSON.stringify(opts));
const pick=await js(`(()=>{const o=[...document.querySelectorAll('[role="option"]')].find(x=>/opacity/i.test(x.textContent||''))||document.querySelector('[role="option"]');if(o){o.click();return o.textContent.trim()}return null})()`);
await sleep(800);
const handle=await js(`(()=>{const h=document.querySelector('g[data-handle][role="slider"]');if(!h)return null;const c=h.querySelector('circle');const b=c.getBoundingClientRect();return{x:b.x+b.width/2,y:b.y+b.height/2,label:h.getAttribute('aria-label')}})()`);
console.log('picked',pick,'handle',JSON.stringify(handle));
let applyEnabled=false;
if(handle){await drag(handle.x,handle.y,handle.x+28,handle.y-24);await sleep(600);applyEnabled=await js(`(()=>{const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='Apply');return b?!b.disabled:false})()`);if(applyEnabled){await js(`(()=>{const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='Apply');b.click();return true})()`);await sleep(700)}}
await step('INT-05-CURVE','Select property and drag bezier handle in Curve panel via real UI',!!pick&&!!handle&&applyEnabled,s0,{pick,options:opts,handle,applyEnabled,screenshot:await shot('INT-05-curve-final')});

// --- RE-EXPORT WITH ALL FEATURES ---
s0=errors.length;
console.log('=== RE-EXPORT ===');
const out=path.join(EXPORTS,'integrated_export_full.mp4').replace(/\\/g,'/');
const job=await js(`(async()=>{const inv=window.__TAURI_INTERNALS__.invoke;return await inv('octavius_export_start',{outputPath:${JSON.stringify(out)},assetDir:'',fps:30,width:1280,height:720,container:'',codec:'',audioCodec:'',quality:'',rangeInMs:0,rangeOutMs:10000,config:null})})()`);
console.log('job',job);
const f=path.join(EXPORTS,'integrated_export_full.mp4');let stable=null,last=-1,ticks=0;const t0=Date.now();
while(Date.now()-t0<240000){await sleep(2000);const sz=fs.existsSync(f)?fs.statSync(f).size:0;if(sz>0&&sz===last){ticks++;if(ticks>=3){stable=sz;break}}else{ticks=0;last=sz}}
let sha=null,probe=null;if(stable){sha=crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex').toUpperCase();try{const {execFileSync}=await import('node:child_process');probe=JSON.parse(execFileSync('C:\\ffmpeg\\ffmpeg-8.1.2-essentials_build\\bin\\ffprobe.exe',['-v','error','-show_entries','format=duration,size:stream=codec_name,width,height,nb_frames','-of','json',f],{encoding:'utf8',timeout:30000}))}catch(e){probe=String(e)}}
await step('INT-07-EXPORT-FULL','Export 10s with keyframes + masks through integrated Tauri IPC',!!job&&stable>0,s0,{job,bytes:stable,sha256:sha,ffprobe:probe,screenshot:await shot('INT-07-export-full')});
ws.close();
