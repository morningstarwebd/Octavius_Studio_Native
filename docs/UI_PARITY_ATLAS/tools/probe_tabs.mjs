// One-off DOM probe: dump all role=tab elements and tab-like nodes with exact rects.
const CDP='http://127.0.0.1:9222';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
  const targets=await(await fetch(`${CDP}/json/list`)).json();
  const page=targets.find(t=>t.type==='page');
  const ws=new WebSocket(page.webSocketDebuggerUrl); await new Promise(r=>ws.onopen=r);
  let id=0; const p=new Map(); ws.onmessage=e=>{const m=JSON.parse(e.data); if(m.id&&p.has(m.id)){p.get(m.id)(m);p.delete(m.id);}};
  const send=(method,params={})=>new Promise(r=>{const n=++id;p.set(n,r);ws.send(JSON.stringify({id:n,method,params}));});
  const ev=async expression=>(await send('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true,timeout:30000})).result?.result?.value;
  await send('Page.enable'); await send('Runtime.enable');
  await send('Emulation.setDeviceMetricsOverride',{width:1600,height:900,deviceScaleFactor:1,mobile:false});
  await send('Page.navigate',{url:'http://127.0.0.1:3000/'}); await sleep(2000);
  const out=await ev(`(() => {
    const R=e=>{const b=e.getBoundingClientRect();return [Math.round(b.x),Math.round(b.y),Math.round(b.width),Math.round(b.height)];};
    const roles=[...document.querySelectorAll('[role="tab"]')].map(e=>({tag:e.tagName,txt:(e.textContent||'').trim().slice(0,30),r:R(e),aria:e.getAttribute('aria-selected')}));
    const words=['Text','Subtitle','Recording','Animations','Presets','Edit','Keyframes','Curve','Transitions'];
    const byWord={};
    for(const w of words){ byWord[w]=[...document.querySelectorAll('button,[role="tab"],div,span')].filter(e=>e.children.length===0&&(e.textContent||'').trim()===w).map(e=>({tag:e.tagName,role:e.getAttribute('role'),r:R(e),vis:!!(e.offsetWidth||e.offsetHeight)})).slice(0,8); }
    return {roles,byWord};
  })()`);
  console.log(JSON.stringify(out,null,2));
  ws.close();
})().catch(e=>{console.error(e);process.exit(1);});
