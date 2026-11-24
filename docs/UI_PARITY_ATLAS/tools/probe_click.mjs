const CDP='http://127.0.0.1:9222'; const sleep=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
  const targets=await(await fetch(`${CDP}/json/list`)).json(); const page=targets.find(t=>t.type==='page');
  const ws=new WebSocket(page.webSocketDebuggerUrl); await new Promise(r=>ws.onopen=r);
  let id=0;const p=new Map();ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.id&&p.has(m.id)){p.get(m.id)(m);p.delete(m.id);}};
  const send=(m,params={})=>new Promise(r=>{const n=++id;p.set(n,r);ws.send(JSON.stringify({id:n,method:m,params}));});
  const ev=async e=>(await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true,timeout:30000})).result?.result?.value;
  await send('Page.enable');await send('Runtime.enable');
  await send('Emulation.setDeviceMetricsOverride',{width:1600,height:900,deviceScaleFactor:1,mobile:false});
  await send('Page.navigate',{url:'http://127.0.0.1:3000/'});await sleep(2200);
  const out=await ev(`(async()=>{
    const s=ms=>new Promise(r=>setTimeout(r,ms));
    const sel=()=>[...document.querySelectorAll('[role="tab"]')].map(e=>({t:(e.textContent||'').trim(),a:e.getAttribute('aria-selected')}));
    const before=sel();
    const tab=[...document.querySelectorAll('[role="tab"]')].find(e=>(e.textContent||'').trim()==='Text');
    tab.click(); await s(600); const afterClick=sel();
    const r=tab.getBoundingClientRect();
    tab.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true,clientX:r.x+5,clientY:r.y+5,pointerId:1,isPrimary:true}));
    tab.dispatchEvent(new MouseEvent('mousedown',{bubbles:true,clientX:r.x+5,clientY:r.y+5}));
    tab.dispatchEvent(new MouseEvent('mouseup',{bubbles:true,clientX:r.x+5,clientY:r.y+5}));
    tab.dispatchEvent(new PointerEvent('pointerup',{bubbles:true,clientX:r.x+5,clientY:r.y+5,pointerId:1,isPrimary:true}));
    await s(600); const afterPointer=sel();
    return {before,afterClick,afterPointer, bodyHasTextTab:(document.body.innerText||'').includes('14 characters')};
  })()`);
  console.log(JSON.stringify(out,null,2)); ws.close();
})().catch(e=>{console.error(e);process.exit(1);});
