const t=await (await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000|octavius/.test(x.url))||t.find(x=>x.type==='page');const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const pend=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&pend.has(x.id)){pend.get(x.id)(x);pend.delete(x.id)}};const send=(method,params={})=>new Promise(r=>{const n=++i;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});return r.result?.result?.value};const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const rect=async(sel)=>js(`(()=>{const e=document.querySelector(${JSON.stringify(sel)});if(!e)return null;const b=e.getBoundingClientRect();return {x:b.x,y:b.y,w:b.width,h:b.height,cx:b.x+b.width/2,cy:b.y+b.height/2}})()`);
const clickAt=async(x,y)=>{await send('Input.dispatchMouseEvent',{type:'mousePressed',x,y,button:'left',clickCount:1});await send('Input.dispatchMouseEvent',{type:'mouseReleased',x,y,button:'left',clickCount:1})};
const clickText=async(txt)=>{const r=await js(`(()=>{const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()===${JSON.stringify(txt)});if(!b)return null;const q=b.getBoundingClientRect();return{x:q.x+q.width/2,y:q.y+q.height/2}})()`);if(!r)return false;await clickAt(r.x,r.y);return true};
const clickSel=async(sel)=>{const r=await rect(sel);if(!r)return false;await clickAt(r.cx,r.cy);return true};

console.log('--- KEYFRAME PANEL DIAG ---');
await clickText('Keyframes'); await sleep(900);
console.log('TAB STATE',await js(`[...document.querySelectorAll('[role="tab"]')].map(b=>b.textContent.trim()+':'+b.getAttribute('data-state'))`));
console.log('KF BUTTONS',JSON.stringify(await js(`[...document.querySelectorAll('button')].filter(b=>/keyframe|Keyframe/.test(b.title||b.getAttribute('aria-label')||'')).map(b=>({title:b.title,aria:b.getAttribute('aria-label'),disabled:b.disabled,txt:b.textContent.trim().slice(0,20)}))`)));
console.log('KF ROW',JSON.stringify(await js(`(()=>{const b=document.querySelector('button[data-kf-row="opacity"]');return b?{title:b.title,pressed:b.getAttribute('aria-pressed'),rect:b.getBoundingClientRect().toJSON()}:null})()`)));
console.log('SELECTION/PLAYHEAD',JSON.stringify(await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return {selection:p.ui&&p.ui.selection,playhead:p.ui&&p.ui.playhead,clips:Object.keys(p.clips||{}).length}})()`)));
await clickSel('button[data-kf-row="opacity"]'); await sleep(500);
console.log('ROW AFTER SELECT',await js(`document.querySelector('button[data-kf-row="opacity"]')?.getAttribute('aria-pressed')`));
console.log('RULER',JSON.stringify(await rect('[data-kf-ruler]')));
// add using real mouse on header add button
console.log('HEADER ADD?',await js(`!!document.querySelector('button[aria-label="Add keyframe at playhead"]')`));
for(const sel of ['button[aria-label="Add keyframe at playhead"]','button[aria-label="Add keyframe"]']) console.log(sel,await js(`(()=>{const b=document.querySelector(${JSON.stringify(sel)});if(!b)return null;const q=b.getBoundingClientRect();return {x:q.x,y:q.y,w:q.width,h:q.height,disabled:b.disabled}})()`));
await clickSel('button[aria-label="Add keyframe at playhead"]'); await sleep(800);
console.log('TITLE AFTER ADD',await js(`document.querySelector('button[data-kf-row="opacity"]')?.title`));
console.log('DIAMONDS',await js(`document.querySelectorAll('[data-kf-diamond]').length`));

console.log('--- POLYGON DIAG ---');
await clickText('Effect Controls'); await sleep(700);
console.log('PEN BUTTON',JSON.stringify(await js(`(()=>{const b=document.querySelector('button[title="Draw a custom Bézier curve mask with Pen tool"]');if(!b)return null;const q=b.getBoundingClientRect();return{x:q.x+q.width/2,y:q.y+q.height/2}})()`)));
await clickSel('button[title="Draw a custom Bézier curve mask with Pen tool"]'); await sleep(700);
console.log('ACTIVE TOOL',await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return p.ui&&p.ui.activeTool})()`));
console.log('DRAW SVG',JSON.stringify(await rect('svg[data-preview-drawing="true"]')));
console.log('POINTER HANDLERS?',await js(`(()=>{const s=document.querySelector('svg[data-preview-drawing="true"]');return s?{pe:getComputedStyle(s).pointerEvents,z:getComputedStyle(s).zIndex}:null})()`));
const r=await rect('svg[data-preview-drawing="true"]');
if(r){for(const [fx,fy] of [[0.3,0.3],[0.55,0.7],[0.75,0.35]]){await clickAt(r.x+r.w*fx,r.y+r.h*fy);await sleep(400)}; await sleep(600)}
console.log('MASKS AFTER DRAW',JSON.stringify(await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return Object.values(p.clips||{}).map(c=>(c.details&&c.details.masks&&c.details.masks.masks||[]).map(m=>m.name+':'+m.type+':'+m.shape))})()`)));

console.log('--- CURVE OPTIONS DIAG ---');
await clickText('Curve'); await sleep(800);
console.log('COMBO',JSON.stringify(await js(`(()=>{const b=document.querySelector('[role="combobox"]');if(!b)return null;const q=b.getBoundingClientRect();return{x:q.x+q.width/2,y:q.y+q.height/2,txt:b.textContent.trim()}})()`)));
await clickSel('[role="combobox"]'); await sleep(600);
console.log('OPTIONS',JSON.stringify(await js(`[...document.querySelectorAll('[role="option"],[role="listbox"] *')].map(o=>({role:o.getAttribute('role'),txt:(o.textContent||'').trim().slice(0,60)})).slice(0,30)`)));
ws.close();
