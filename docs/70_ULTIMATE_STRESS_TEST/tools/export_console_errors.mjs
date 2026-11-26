import fs from 'node:fs'; import path from 'node:path';
const RUN='ULT-20261125-185217-TAURI-R2';
const RAW=path.join('D:\\Octavius_Studio_Native','docs','70_ULTIMATE_STRESS_TEST','07_RAW',RUN);
const uniq=new Map();
for(const f of fs.readdirSync(path.join(RAW,'steps')).filter(x=>x.endsWith('.json'))){
  const j=JSON.parse(fs.readFileSync(path.join(RAW,'steps',f),'utf8'));
  for(const e of (j.console_errors||[])){
    if(!uniq.has(e)) uniq.set(e,[]);
    uniq.get(e).push(f);
  }
}
let md=`# Exact console errors — ${RUN}\n\nGenerated ${new Date().toISOString()}\n\n`;
md+=`Total captured error entries = ${[...uniq.values()].reduce((n,a)=>n+a.length,0)}. Unique error strings = ${uniq.size}.\n\n`;
let i=0;
for(const [err,files] of uniq){
  i++;
  md+=`## Error ${i} — seen in ${files.length} step(s)\n\n`;
  md+=`Steps: ${files.join(', ')}\n\n`;
  md+=`\`\`\`text\n${err}\n\`\`\`\n\n`;
}
fs.writeFileSync(path.join('D:\\Octavius_Studio_Native','docs','70_ULTIMATE_STRESS_TEST','08_ANALYSIS','CONSOLE_ERRORS_EXACT.md'),md);
console.log(`WROTE ${uniq.size} unique errors / ${[...uniq.values()].reduce((n,a)=>n+a.length,0)} entries`);
