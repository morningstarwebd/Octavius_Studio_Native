import fs from 'node:fs'; import path from 'node:path';
const RAW='D:\\Octavius_Studio_Native\\docs\\70_ULTIMATE_STRESS_TEST\\07_RAW\\ULT-20261126-UI-INTEGRATED';
const t=await(await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000/.test(x.url));const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const m=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&m.has(x.id)){m.get(x.id)(x);m.delete(x.id)}};const send=(method,params={})=>new Promise(r=>{const n=++i;m.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});const js=async(e)=>(await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true})).result?.result?.value;
const doc=await send('DOM.getDocument');let q=await send('DOM.querySelector',{nodeId:doc.result.root.nodeId,selector:'#file-input'});if(!q.result?.nodeId)q=await send('DOM.querySelector',{nodeId:doc.result.root.nodeId,selector:'input[type="file"]'});
const files=['V1.mp4','V2.mp4','V3.mp4'].map(f=>path.join(RAW,'media',f));
await send('DOM.setFileInputFiles',{files,nodeId:q.result.nodeId});
let ok=false;for(let k=0;k<90;k++){await new Promise(r=>setTimeout(r,1000));const v=await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return Object.keys(p.uploads||{}).length})()`);if(v>=3){ok=true;break}}
console.log('IMPORTED',ok,JSON.stringify(await js(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return Object.values(p.uploads||{}).map(u=>({name:u.fileName,native:u.nativePath}))})()`)));
ws.close();
