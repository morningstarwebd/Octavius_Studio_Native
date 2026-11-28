// Verify EVERY feature slot in the exported full-catalog file: extract the
// real frame at each feature midpoint, hash it and measure luminance.
import fs from 'node:fs'; import path from 'node:path'; import crypto from 'node:crypto';
import { spawnSync } from 'node:child_process';
const ROOT='D:\\Octavius_Studio_Native',RUN='ULT-20261126-UI-INTEGRATED';
const RAW=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST','07_RAW',RUN);
const FF='C:\\ffmpeg\\ffmpeg-8.1.2-essentials_build\\bin\\ffmpeg.exe';
const file=path.join(RAW,'exports',process.env.VERIFY_FILE||'full_catalog_export.mp4');
const matrix=JSON.parse(fs.readFileSync(path.join(RAW,'steps','FEATURE_MATRIX.json'),'utf8'));
if(!fs.existsSync(file))throw new Error('missing export');
const run=(a)=>{const r=spawnSync(FF,a,{encoding:'utf8',timeout:60000,maxBuffer:8*1024*1024});return {s:(r.stderr||'')+(r.stdout||''),code:r.status}};
const rows=[];const t0=Date.now();
for(const f of matrix.features){
  const t=Number(f.t);
  const r=run(['-y','-v','error','-ss',t.toFixed(3),'-i',file,'-frames:v','1','-f','image2pipe','-vcodec','png','-']);
  let sha=null;if(r.code===0&&r.s)sha=crypto.createHash('sha256').update(r.s).digest('hex').toUpperCase();
  const p=run(['-hide_banner','-loglevel','info','-ss',t.toFixed(3),'-i',file,'-frames:v','1','-vf','signalstats,metadata=print:key=lavfi.signalstats.YAVG','-f','null','-']);
  const m=p.s.match(/lavfi\.signalstats\.YAVG=([0-9.]+)/);
  rows.push({t,feature:f.feature,clip:f.clip,sha256:sha,yavg:m?Number(m[1]):null});
}
const groups={};for(const r of rows){const fam=r.feature.split(':')[0];groups[fam]=groups[fam]||{n:0,distinct:new Set(),yavgs:[],black:0};const g=groups[fam];g.n++;if(r.sha256)g.distinct.add(r.sha256);if(r.yavg!==null){g.yavgs.push(r.yavg);if(r.yavg<1)g.black++}}
const summary=Object.fromEntries(Object.entries(groups).map(([k,v])=>[k,{count:v.n,distinctFrameHashes:v.distinct.size,minYavg:Math.min(...v.yavgs),maxYavg:Math.max(...v.yavgs),blackFrames:v.black}]));
const rec={step_id:'FULL-CATALOG-FRAME-VERIFY',utc:new Date().toISOString(),file:path.relative(RAW,file).replace(/\\/g,'/'),featureCount:rows.length,elapsedMs:Date.now()-t0,summary,rows};
fs.writeFileSync(path.join(RAW,'steps',rec.step_id+'.json'),JSON.stringify(rec,null,2));
console.log(JSON.stringify({featureCount:rows.length,elapsedMs:rec.elapsedMs,summary},null,2));
