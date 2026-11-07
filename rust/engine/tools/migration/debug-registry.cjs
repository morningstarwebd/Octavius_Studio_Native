const fs=require('fs');
const path=require('path');
const ROOT=path.resolve(__dirname,'..','..','..','..');
const regSrc=fs.readFileSync(path.join(ROOT,'apps/editor-ui/src/features/editor/data/audio-effects/registry.ts'),'utf8');
const baseM=regSrc.match(/const AUDIO_EFFECTS_BASE:\s*AudioEffectDef\[\]\s*=\s*\[/);
console.log('baseM?', !!baseM, baseM && baseM.index);
console.log('slice', JSON.stringify(regSrc.slice(baseM.index, baseM.index+200)));
function balanced(s,i,open,close){let depth=0,start=-1,instr=null;for(let j=i;j<s.length;j++){const ch=s[j];if(instr){if(ch==='\\'){j++;continue;} if(instr==='`'&&ch==='$'&&s[j+1]==='{'){j=balanced(s,j+1,'{','}').end;continue;} if(ch===instr)instr=null; continue;} if(ch==='"'||ch==="'"||ch==='`'){instr=ch;continue;} if(ch===open){if(depth===0)start=j;depth++;} else if(ch===close){depth--; if(depth===0)return{start,end:j,text:s.slice(start+1,j)};}} throw new Error('unbalanced '+open+close+' at '+i);}
const idx=regSrc.indexOf('[', baseM.index);
console.log('idx',idx, JSON.stringify(regSrc.slice(idx,idx+200)));
const t=balanced(regSrc, idx, '[', ']').text;
console.log('text len', t.length, JSON.stringify(t.slice(0,400)));
console.log('order', t.split(',').map(s=>s.trim()).filter(Boolean));
