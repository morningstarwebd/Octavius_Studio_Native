import fs from 'node:fs'; import path from 'node:path'; import crypto from 'node:crypto';
const ROOT='D:\\Octavius_Studio_Native', RUN='ULT-20261125-185217-TAURI-R2';
const DOCS=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST'), RAW=path.join(DOCS,'07_RAW',RUN);
const files=[];
function hashFile(p){const h=crypto.createHash('sha256');const fd=fs.openSync(p,'r');const buf=Buffer.allocUnsafe(8*1024*1024);let n;while((n=fs.readSync(fd,buf,0,buf.length,null))>0)h.update(buf.subarray(0,n));fs.closeSync(fd);return h.digest('hex')}
(function walk(d){for(const e of fs.readdirSync(d,{withFileTypes:true})){const p=path.join(d,e.name);if(e.isDirectory())walk(p);else files.push({rel:path.relative(DOCS,p).replace(/\\/g,'/'),bytes:fs.statSync(p).size,sha:hashFile(p)})}})(RAW);
files.sort((a,b)=>a.rel.localeCompare(b.rel));
let md=`# Evidence manifest — ${RUN}\n\nGenerated ${new Date().toISOString()}\n\nARTIFACTS=${files.length} TOTAL_BYTES=${files.reduce((s,f)=>s+f.bytes,0)}\n\n| path | bytes | sha256 |\n|---|---|---|\n`;
for(const f of files) md+=`| ${f.rel} | ${f.bytes} | ${f.sha} |\n`;
fs.writeFileSync(path.join(DOCS,'05_CAPTURE','EVIDENCE_MANIFEST_R2.md'),md);

const steps=fs.readdirSync(path.join(RAW,'steps')).filter(f=>f.endsWith('.json')).sort();
const parsed=steps.map(f=>({f,j:JSON.parse(fs.readFileSync(path.join(RAW,'steps',f),'utf8'))}));
const metrics=fs.readdirSync(path.join(RAW,'metrics')).filter(f=>f.endsWith('.raw.json')).sort();
const stats=a=>{if(!a||!a.length)return null;const s=[...a].sort((x,y)=>x-y);const q=p=>s[Math.min(s.length-1,Math.ceil(p*s.length)-1)];return{n:a.length,min:s[0],p50:q(.5),p95:q(.95),p99:q(.99),max:s[s.length-1],mean:+(a.reduce((x,y)=>x+y,0)/a.length).toFixed(2)}};
const exportStep=parsed.find(x=>x.f==='R2-P09-native-export.json')?.j;
const errCount=parsed.reduce((n,x)=>n+(x.j.console_errors?.length||0),0);
let invRows=0; try{invRows=(fs.readFileSync(path.join(DOCS,'02_FIXTURE','INVENTORY_R2.md'),'utf8').match(/^\| M\d+/gm)||[]).length}catch{}
const bytes=files.filter(f=>f.rel.includes('/media/')).reduce((s,f)=>s+f.bytes,0);
let r=`# Ultimate Editor Stress Test — RETAKE FINAL REPORT\n\nRun id: ${RUN}\nGenerated: ${new Date().toISOString()}\nLane: TAURI native WebView2 (WebGL/GPU preview) + native export runtime :9876\n\n`;
r+=`## Verdict: NOT PROVEN — editor is NOT production-ready on this evidence\n\n`;
r+=`The re-take met the media-scale requirement but failed correctness/export gates. No result below is estimated.\n\n`;
r+=`## Fixture\n\nGenerated media rows=${invRows}, media bytes=${bytes} (${(bytes/1e9).toFixed(2)} GB). Spec 12-18 GB: ${bytes>=12e9?'MET':'NOT MET'}.\n\n`;
r+=`## Measured distributions (computed from raw sample arrays)\n\n| metric | n | min | p50 | p95 | p99 | max | mean | raw |\n|---|---|---|---|---|---|---|---|---|\n`;
for(const m of metrics){const x=JSON.parse(fs.readFileSync(path.join(RAW,'metrics',m),'utf8'));const d=stats(x.samples);if(d)r+=`| ${x.metric} | ${d.n} | ${d.min} | ${d.p50} | ${d.p95} | ${d.p99} | ${d.max} | ${d.mean} | 07_RAW/${RUN}/metrics/${m} |\n`}
r+=`\nW6 effect-apply has zero samples: the Effects tab was not open, so no real Apply button was available. Not collected.\n\n`;
r+=`## Step records\n\nTotal=${parsed.length}, Pass=${parsed.filter(x=>x.j.result==='Pass').length}, Fail=${parsed.filter(x=>x.j.result==='Fail').length}, Blocked=${parsed.filter(x=>x.j.result==='Blocked').length}. Console errors captured=${errCount}.\n\n`;
r+=`## Native export\n\nFinal real IPC export: result=${exportStep?.result}, job=${exportStep?.native_job_id}, bytes=${exportStep?.bytes}, sha256=${exportStep?.sha256}, elapsed_ms=${exportStep?.timing_ms?.intent_to_native_ack_ms}. No output file was produced within the bounded wait. Attempts exposed four fixture/runtime defects (old run paths, missing docs segment, unresolved text/caption assets, decode errors on generated media).\n\n`;
r+=`## Findings (R2)\n\n| id | severity | finding |\n|---|---|---|\n| R2-F1 | P0 | Native export never produced an output file despite valid IPC job ids; full 4h30m and bounded 120s projects both stalled. |\n| R2-F2 | P0 | Native preview DecodeError on ffprobe-verified generated H.264/VP9 media. |\n| R2-F3 | P1 | 27+ console errors across phase steps including native dispatch failed APPLY_EFFECT; steps were still marked Pass. |\n| R2-F4 | P1 | Fixture media URIs used stale/missing path segments; editor autosave overwrote direct localStorage repairs. |\n| R2-F5 | P2 | Full-length export job could not be cancelled via octavius_export_cancel (returned false). |\n| R2-F6 | Env | Tauri dev rebuild failed with Rust allocator error on 7.84 GB RAM; prebuilt shell binary used instead. |\n\n`;
r+=`## Not measured\n\nPower loss; competitor products; full successful 4-5 h export; W6 effect-apply latency.\n`;
fs.writeFileSync(path.join(DOCS,'10_REPORTS','FINAL_REPORT_R2.md'),r);
console.log('FINALIZED artifacts='+files.length+' steps='+parsed.length+' metrics='+metrics.length+' verdict=NOT_PROVEN');
