const t=await(await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000/.test(x.url));const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const m=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&m.has(x.id)){m.get(x.id)(x);m.delete(x.id)}};const send=(method,params={})=>new Promise(r=>{const n=++i;m.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});const js=async(e)=>(await send('Runtime.evaluate',{expression:e,returnByValue:true})).result?.result?.value;const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const state=()=>js(`[...document.querySelectorAll('[role="tab"]')].map(b=>b.textContent.trim()+':'+b.getAttribute('data-state')).join(', ')`);
console.log('BEFORE',await state());
for(let k=0;k<3;k++){
  const r=await js(`(()=>{const b=[...document.querySelectorAll('[role="tab"]')].find(x=>x.textContent.trim()==='Keyframes');const q=b.getBoundingClientRect();return{x:q.x+q.width/2,y:q.y+q.height/2}})()`);
  await send('Input.dispatchMouseEvent',{type:'mousePressed',x:r.x,y:r.y,button:'left',clickCount:1});
  await send('Input.dispatchMouseEvent',{type:'mouseReleased',x:r.x,y:r.y,button:'left',clickCount:1});
  await sleep(900);
  console.log('AFTER CLICK '+(k+1),await state());
}
console.log('KF ROWS',await js(`document.querySelectorAll('[data-kf-row]').length`));
ws.close();
