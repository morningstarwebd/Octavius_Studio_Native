import fs from 'node:fs'; import path from 'node:path';
const RUN='ULT-20261125-185217-TAURI-R2';
const RAW=path.join('D:\\Octavius_Studio_Native','docs','70_ULTIMATE_STRESS_TEST','07_RAW',RUN);
const t=await (await fetch('http://127.0.0.1:9222/json')).json();
const p=t.find(x=>x.type==='page'&&x.url.includes('3000'));
if(!p) throw new Error('no editor page');
const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise((o,b)=>{ws.onopen=o;ws.onerror=b});
let i=0;const pend=new Map();const errors=[];
ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.id&&pend.has(m.id)){pend.get(m.id)(m);pend.delete(m.id);return}
 if(m.method==='Runtime.consoleAPICalled'&&m.params.type==='error')errors.push(m.params.args.map(a=>a.value??a.description??'').join(' '));
 if(m.method==='Runtime.exceptionThrown')errors.push(m.params.exceptionDetails.text);
};
const send=(method,params={})=>new Promise(r=>{const n=++i;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
await send('Runtime.enable');
for(let k=0;k<40;k++){
 await send('Input.dispatchKeyEvent',{type:'keyDown',key:'ArrowRight',code:'ArrowRight',windowsVirtualKeyCode:39,nativeVirtualKeyCode:39});
 await send('Input.dispatchKeyEvent',{type:'keyUp',key:'ArrowRight',code:'ArrowRight',windowsVirtualKeyCode:39,nativeVirtualKeyCode:39});
 await new Promise(r=>setTimeout(r,60));
}
await new Promise(r=>setTimeout(r,10000));
const decode=errors.filter(e=>e.includes('DecodeError'));
const step={step_id:'R2-VERIFY-DECODE',utc:new Date().toISOString(),lane:'tauri-desktop',action:'40 frame steps after corrected fixture; verify no native preview DecodeError',result:decode.length===0?'Pass':'Fail',console_errors:errors,decode_errors:decode,samples:40};
fs.writeFileSync(path.join(RAW,'steps','R2-VERIFY-DECODE.json'),JSON.stringify(step,null,2));
console.log(JSON.stringify({errors:errors.length,decode:decode.length,result:step.result}));
ws.close();
