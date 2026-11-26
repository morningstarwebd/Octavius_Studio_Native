const t=await(await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000/.test(x.url));const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const m=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&m.has(x.id)){m.get(x.id)(x);m.delete(x.id)}};const send=(method,params={})=>new Promise(r=>{const n=++i;m.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});const js=async(e)=>(await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true})).result?.result?.value;const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const rect=async(s)=>js(`(()=>{const e=document.querySelector(${JSON.stringify(s)});if(!e)return null;const b=e.getBoundingClientRect();return{x:b.x,y:b.y,w:b.width,h:b.height,cx:b.x+b.width/2,cy:b.y+b.height/2}})()`);
const clickAt=async(x,y)=>{await send('Input.dispatchMouseEvent',{type:'mousePressed',x,y,button:'left',clickCount:1});await send('Input.dispatchMouseEvent',{type:'mouseReleased',x,y,button:'left',clickCount:1})};
const tab=async(txt)=>{const r=await js(`(()=>{const b=[...document.querySelectorAll('[role="tab"]')].find(x=>x.textContent.trim()===${JSON.stringify(txt)});if(!b)return null;const q=b.getBoundingClientRect();return{x:q.x+q.width/2,y:q.y+q.height/2}})()`);if(!r)return false;await clickAt(r.x,r.y);return true};
console.log('--- KF ---');
await tab('Keyframes');await sleep(1000);
const row=await rect('button[data-kf-row="opacity"]');console.log('row rect',JSON.stringify(row));
await clickAt(row.cx,row.cy);await sleep(500);
console.log('pressed',await js(`document.querySelector('button[data-kf-row="opacity"]')?.getAttribute('aria-pressed')`));
console.log('titles before',await js(`[...document.querySelectorAll('[data-kf-row]')].map(b=>b.title)`));
const add=await rect('button[aria-label="Add keyframe at playhead"]');console.log('add rect',JSON.stringify(add));
await clickAt(add.cx,add.cy);await sleep(900);
console.log('titles after',await js(`[...document.querySelectorAll('[data-kf-row]')].map(b=>b.title)`));
console.log('diamonds',await js(`document.querySelectorAll('[data-kf-diamond]').length`));
// try stopwatch title button in effect controls
console.log('--- stopwatch ---');
await tab('Effect Controls');await sleep(700);
console.log('stopwatch buttons',await js(`[...document.querySelectorAll('button[title*="keyframing"]')].slice(0,4).map(b=>b.title)`));
const sw=await rect('button[title="Enable keyframing — click to add first keyframe"]');console.log('sw rect',JSON.stringify(sw));
if(sw){await clickAt(sw.cx,sw.cy);await sleep(900)}
console.log('titles after sw',await js(`[...document.querySelectorAll('[data-kf-row]')].map(b=>b.title)`));

console.log('--- POLYGON single gesture ---');
await tab('Effect Controls');await sleep(600);
await js(`(()=>{const b=document.querySelector('button[title="Draw a custom Bézier curve mask with Pen tool"]');if(b)b.click();return true})()`);await sleep(500);
const btn=await rect('button[title="Pen Tool (P)"]');if(btn){await clickAt(btn.cx,btn.cy);await sleep(600)}
const svg=await rect('svg[data-preview-drawing="true"]');console.log('svg',JSON.stringify(svg),'pe',await js(`(()=>{const s=document.querySelector('svg[data-preview-drawing="true"]');return s?getComputedStyle(s).pointerEvents:null})()`));
if(svg){const x1=svg.x+svg.w*0.25,y1=svg.y+svg.h*0.3;
 await send('Input.dispatchMouseEvent',{type:'mousePressed',x:x1,y:y1,button:'left',clickCount:1});
 for(const [fx,fy] of [[0.5,0.7],[0.75,0.3],[0.45,0.2]]){await send('Input.dispatchMouseEvent',{type:'mouseMoved',x:svg.x+svg.w*fx,y:svg.y+svg.h*fy,button:'left'});await sleep(200)}
 await send('Input.dispatchMouseEvent',{type:'mouseReleased',x:svg.x+svg.w*0.45,y:svg.y+svg.h*0.2,button:'left',clickCount:1});await sleep(900)}
console.log('masks',JSON.stringify(await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return Object.values(p.clips||{}).map(c=>(c.details&&c.details.masks&&c.details.masks.masks||[]).map(m=>m.name+':'+m.type+':'+m.shape+':'+((m.points||[]).length)))})()`)));
ws.close();
