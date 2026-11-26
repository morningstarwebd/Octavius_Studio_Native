const t=await (await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000|octavius/.test(x.url))||t.find(x=>x.type==='page');const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const pend=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&pend.has(x.id)){pend.get(x.id)(x);pend.delete(x.id)}};const send=(method,params={})=>new Promise(r=>{const n=++i;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});if(r.result?.exceptionDetails)throw new Error(JSON.stringify(r.result.exceptionDetails));return r.result?.result?.value};const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const rect=async(sel)=>js(`(()=>{const e=document.querySelector(${JSON.stringify(sel)});if(!e)return null;const b=e.getBoundingClientRect();return {x:b.x,y:b.y,w:b.width,h:b.height,cx:b.x+b.width/2,cy:b.y+b.height/2}})()`);
const clickAt=async(x,y)=>{await send('Input.dispatchMouseEvent',{type:'mousePressed',x,y,button:'left',clickCount:1});await send('Input.dispatchMouseEvent',{type:'mouseReleased',x,y,button:'left',clickCount:1})};
const clickSel=async(sel)=>{const r=await rect(sel);if(!r){console.log('NOT FOUND',sel);return false}await clickAt(r.cx,r.cy);return true};
const tab=async(txt)=>{const r=await js(`(()=>{const b=[...document.querySelectorAll('[role="tab"]')].find(x=>x.textContent.trim()===${JSON.stringify(txt)});if(!b)return null;const q=b.getBoundingClientRect();return{x:q.x+q.width/2,y:q.y+q.height/2}})()`);if(!r)return false;await clickAt(r.x,r.y);return true};

console.log('TAB click Keyframes',await tab('Keyframes')); await sleep(1000);
console.log('TABS',await js(`[...document.querySelectorAll('[role="tab"]')].map(b=>b.textContent.trim()+':'+b.getAttribute('data-state'))`));
console.log('ROWS',JSON.stringify(await js(`[...document.querySelectorAll('[data-kf-row]')].map(b=>({p:b.getAttribute('data-kf-row'),title:b.title,pressed:b.getAttribute('aria-pressed')}))`)));
console.log('RULER',JSON.stringify(await rect('[data-kf-ruler]')));
console.log('ADD BUTTONS',JSON.stringify(await js(`[...document.querySelectorAll('button')].filter(b=>/keyframe/i.test(b.title||b.getAttribute('aria-label')||'')).map(b=>({title:b.title,aria:b.getAttribute('aria-label'),dis:b.disabled})).slice(0,12)`)));

await clickSel('button[data-kf-row="opacity"]'); await sleep(500);
console.log('ROW PRESSED',await js(`document.querySelector('button[data-kf-row="opacity"]')?.getAttribute('aria-pressed')`));
const ruler=await rect('[data-kf-ruler]');
if(ruler){ await clickAt(ruler.x+ruler.w*0.35, ruler.y+ruler.h/2); await sleep(500) }
console.log('PLAYHEAD AFTER RULER CLICK',JSON.stringify(await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return {ph:p.ui&&p.ui.playhead,sel:p.ui&&p.ui.selection}})()`)));
const addSel='button[aria-label="Add keyframe at playhead"]';
console.log('HEADER ADD EXISTS',await js(`!!document.querySelector(${JSON.stringify(addSel)})`));
console.log('HEADER ADD CLICK',await clickSel(addSel)); await sleep(900);
console.log('TITLE AFTER ADD',await js(`document.querySelector('button[data-kf-row="opacity"]')?.title`));
console.log('DIAMONDS',await js(`document.querySelectorAll('[data-kf-diamond]').length`));
console.log('KF STATE',JSON.stringify(await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return {keyframes:Object.keys(p.keyframes||{}).length,byClip:Object.keys(p.keyframesByClip||{}).length}})()`)));
ws.close();
