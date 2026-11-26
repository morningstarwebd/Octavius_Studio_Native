// Focused real-UI interaction probe: keyframes tab, polygon mask, curve handles.
const t=await (await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000|octavius/.test(x.url))||t.find(x=>x.type==='page');const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const pend=new Map();const errs=[];ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&pend.has(x.id)){pend.get(x.id)(x);pend.delete(x.id);return}if(x.method==='Runtime.consoleAPICalled'&&x.params.type==='error')errs.push(x.params.args.map(a=>a.value??a.description??'').join(' '))};
const send=(method,params={})=>new Promise(r=>{const n=++i;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});if(r.result?.exceptionDetails)throw new Error(JSON.stringify(r.result.exceptionDetails));return r.result?.result?.value};
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
async function rectOf(sel){return js(`(()=>{const e=document.querySelector(${JSON.stringify(sel)});if(!e)return null;const b=e.getBoundingClientRect();return {x:b.x,y:b.y,w:b.width,h:b.height,cx:b.x+b.width/2,cy:b.y+b.height/2};})()`)}
async function clickAt(x,y,n=1){if(n===2){await send('Input.dispatchMouseEvent',{type:'mousePressed',x,y,button:'left',clickCount:1});await send('Input.dispatchMouseEvent',{type:'mouseReleased',x,y,button:'left',clickCount:1});await send('Input.dispatchMouseEvent',{type:'mousePressed',x,y,button:'left',clickCount:2});await send('Input.dispatchMouseEvent',{type:'mouseReleased',x,y,button:'left',clickCount:2})}else{await send('Input.dispatchMouseEvent',{type:'mousePressed',x,y,button:'left',clickCount:1});await send('Input.dispatchMouseEvent',{type:'mouseReleased',x,y,button:'left',clickCount:1})}}
async function drag(x1,y1,x2,y2){await send('Input.dispatchMouseEvent',{type:'mousePressed',x:x1,y:y1,button:'left',clickCount:1});for(let k=1;k<=10;k++){await send('Input.dispatchMouseEvent',{type:'mouseMoved',x:x1+(x2-x1)*k/10,y:y1+(y2-y1)*k/10,button:'left'});await sleep(25)}await send('Input.dispatchMouseEvent',{type:'mouseReleased',x:x2,y:y2,button:'left',clickCount:1})}
async function clickText(txt){const r=await js(`(()=>{const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()===${JSON.stringify(txt)});if(!b)return null;const q=b.getBoundingClientRect();return {x:q.x+q.width/2,y:q.y+q.height/2};})()`);if(!r){console.log('NO BUTTON TEXT',txt);return false}await clickAt(r.x,r.y);return true}

console.log('--- select clip via timeline click ---');
const track=await rectOf('[data-track-id]');
console.log('track rect',JSON.stringify(track));
if(track){ await clickAt(track.x+160, track.y+30); await sleep(600) }

console.log('--- KEYFRAMES tab real click ---');
console.log('clicked',await clickText('Keyframes'));await sleep(1000);
console.log('TABS',JSON.stringify(await js(`[...document.querySelectorAll('[role="tab"]')].map(b=>b.textContent.trim()+':'+b.getAttribute('data-state'))`)));
console.log('KF ROWS',JSON.stringify(await js(`[...document.querySelectorAll('[data-kf-row]')].map(b=>b.getAttribute('data-kf-row'))`)));

if(await js(`!!document.querySelector('button[data-kf-row="opacity"]')`)){
  const r=await rectOf('button[data-kf-row="opacity"]'); await clickAt(r.cx,r.cy); await sleep(500);
  const ruler=await rectOf('[data-kf-ruler]'); console.log('ruler',JSON.stringify(ruler));
  for(const f of [0.25,0.55,0.85]){
    if(ruler) await clickAt(ruler.x+ruler.w*f, ruler.y+ruler.h/2);
    await sleep(400);
    await js(`(()=>{const b=document.querySelector('button[aria-label="Add keyframe at playhead"]')||document.querySelector('button[aria-label="Add keyframe"]');if(b){b.click();return true}return false})()`);
    await sleep(400);
  }
  console.log('KF TITLE',JSON.stringify(await js(`document.querySelector('button[data-kf-row="opacity"]')?.title`)));
}

console.log('--- POLYGON mask real draw ---');
await clickText('Effect Controls'); await sleep(800);
await js(`(()=>{const b=document.querySelector('button[title="Draw a custom Bézier curve mask with Pen tool"]');if(b)b.click();return !!b})()`); await sleep(700);
const svg=await rectOf('svg[data-preview-drawing="true"]'); console.log('svg rect',JSON.stringify(svg));
if(svg){
  for(const [fx,fy] of [[0.30,0.30],[0.55,0.70],[0.75,0.32],[0.45,0.20]]){ await clickAt(svg.x+svg.w*fx,svg.y+svg.h*fy); await sleep(350) }
  await sleep(600);
}
console.log('MASKS',JSON.stringify(await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return Object.values(p.clips||{}).map(c=>((c.details&&c.details.masks&&c.details.masks.masks)||[]).map(m=>m.name+':'+m.type))})()`)));
console.log('OVERLAY',JSON.stringify(await js(`!!document.querySelector('svg[data-mask-overlay="true"]')`)));

console.log('--- CURVE ---');
console.log('curve tab clicked',await clickText('Curve')); await sleep(800);
const cb=await rectOf('[role="combobox"]'); console.log('combobox',JSON.stringify(cb));
if(cb){ await clickAt(cb.cx,cb.cy); await sleep(500); console.log('OPTIONS',JSON.stringify(await js(`[...document.querySelectorAll('[role="option"]')].map(o=>o.textContent.trim())`))); await js(`(()=>{const o=[...document.querySelectorAll('[role="option"]')].find(x=>/opacity/i.test(x.textContent||''));if(o){o.click();return true}return false})()`); await sleep(700) }
const h=await js(`(()=>{const h=document.querySelector('g[data-handle][role="slider"]');if(!h)return null;const c=h.querySelector('circle');const b=c.getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2,label:h.getAttribute('aria-label')}})()`);
console.log('HANDLE',JSON.stringify(h));
if(h){ await drag(h.x,h.y,h.x+24,h.y-18); await sleep(500); console.log('APPLY ENABLED',JSON.stringify(await js(`(()=>{const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='Apply');return b?!b.disabled:null})()`))) }
console.log('ERRORS',JSON.stringify(errs.slice(-8)));
ws.close();
