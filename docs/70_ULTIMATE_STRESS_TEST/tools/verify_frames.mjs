// Frame-level verification: extract real frames from an exported MP4 and
// measure per-frame luminance in the whole frame and three regions using
// ffmpeg's own signalstats filter (no invented numbers).
import fs from 'node:fs'; import path from 'node:path'; import crypto from 'node:crypto';
import { spawnSync } from 'node:child_process';
const ROOT='D:\\Octavius_Studio_Native',RUN='ULT-20261126-UI-INTEGRATED';
const RAW=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST','07_RAW',RUN);
const FF='C:\\ffmpeg\\ffmpeg-8.1.2-essentials_build\\bin\\ffmpeg.exe';
const file=path.join(RAW,'exports',process.env.VERIFY_FILE||'event_export.mp4');
const times=(process.env.TIMES||'0.5,1.5,2.5').split(',').map(Number);
const outdir=path.join(RAW,'frames',path.basename(file,'.mp4'));fs.mkdirSync(outdir,{recursive:true});
if(!fs.existsSync(file))throw new Error('missing export '+file);
const run=(args,timeout=60000)=>{const r=spawnSync(FF,args,{encoding:'utf8',timeout,maxBuffer:8*1024*1024});return (r.stderr||'')+(r.stdout||'')};
const yavg=(s)=>{const a=s.match(/lavfi\.signalstats\.YAVG=([0-9.]+)/);return a?Number(a[1]):null};
const rows=[];
for(const sec of times){
  const png=path.join(outdir,`frame_${sec.toFixed(3)}.png`);
  run(['-y','-v','error','-ss',String(sec),'-i',file,'-frames:v','1',png]);
  const whole=yavg(run(['-hide_banner','-loglevel','info','-ss',String(sec),'-i',file,'-frames:v','1','-vf','signalstats,metadata=print:key=lavfi.signalstats.YAVG','-f','null','-']));
  const region=(vf)=>yavg(run(['-hide_banner','-loglevel','info','-ss',String(sec),'-i',file,'-frames:v','1','-vf',vf+',signalstats,metadata=print:key=lavfi.signalstats.YAVG','-f','null','-']));
  const row={t:sec,yavg:whole,top:region('crop=1280:160:0:0'),bottom:region('crop=1280:160:0:560'),center:region('crop=640:360:320:180'),png:path.relative(RAW,png).replace(/\\/g,'/'),sha256:fs.existsSync(png)?crypto.createHash('sha256').update(fs.readFileSync(png)).digest('hex').toUpperCase():null};
  rows.push(row);console.log(JSON.stringify(row));
}
const out=path.join(RAW,'steps','FRAME-VERIFY-'+path.basename(file,'.mp4')+'.json');
fs.writeFileSync(out,JSON.stringify({file:path.relative(RAW,file).replace(/\\/g,'/'),frames:rows},null,2));
console.log('WROTE',path.relative(RAW,out));
