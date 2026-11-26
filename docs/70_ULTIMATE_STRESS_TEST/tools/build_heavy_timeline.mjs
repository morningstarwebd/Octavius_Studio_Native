// Build a 4-hour heavy timeline on the REAL imported assets via native IPC,
// then verify the native store accepted it. No fake media, no localStorage quota.
import fs from 'node:fs'; import path from 'node:path';
const ROOT='D:\\Octavius_Studio_Native', RUN='ULT-20261126-UI-INTEGRATED';
const DOCS=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST'),RAW=path.join(DOCS,'07_RAW',RUN);
const STEPS=path.join(RAW,'steps'),CAPS=path.join(RAW,'captures'),LOGS=path.join(RAW,'logs');
for(const d of [STEPS,CAPS,LOGS]) fs.mkdirSync(d,{recursive:true});
const cs=fs.createWriteStream(path.join(LOGS,'heavy.console.log'),{flags:'a'});let errors=[];
const t=await(await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000/.test(x.url));const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const pend=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&pend.has(x.id)){pend.get(x.id)(x);pend.delete(x.id);return}if(x.method==='Runtime.consoleAPICalled'&&x.params.type==='error'){const l=x.params.args.map(a=>a.value??a.description??'').join(' ');errors.push(l);cs.write(new Date().toISOString()+' '+l+'\n')}};
const send=(method,params={})=>new Promise(r=>{const n=++i;pend.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});
const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});if(r.result?.exceptionDetails)throw new Error(JSON.stringify(r.result.exceptionDetails));return r.result?.result?.value};
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const shot=async(n)=>{const r=await send('Page.captureScreenshot',{format:'png'});fs.writeFileSync(path.join(CAPS,n+'.png'),Buffer.from(r.result.data,'base64'));return `07_RAW/${RUN}/captures/${n}.png`};
const step=async(id,action,observed,errStart,extra={})=>{const ne=errors.slice(errStart);const result=(observed===true&&ne.length===0)?'Pass':'Fail';fs.writeFileSync(path.join(STEPS,id+'.json'),JSON.stringify({step_id:id,utc:new Date().toISOString(),lane:'tauri-desktop-integrated',action,result,observed,console_errors:ne,...extra},null,2));console.log(`STEP ${id}: ${result} observed=${JSON.stringify(observed)} errors=${ne.length}`)};

let s0=errors.length;
console.log('=== BUILD + HYDRATE HEAVY 4H PROJECT ===');
const built=await js(`(async()=>{
  const inv=window.__TAURI_INTERNALS__.invoke;
  const native=await inv('octavius_get_project');
  const ups=Object.values(native.mediaAssets||{}).length?Object.values(native.mediaAssets||{}):[];
  const media=ups.map(a=>({id:a.id,fileName:a.name||a.source_name||'asset',nativePath:a.native_path||a.nativePath||a.path,src:'http://asset.localhost/'+encodeURIComponent(a.native_path||a.nativePath||a.path),type:a.kind||'video'}));
  if(media.length<3) return {error:'need >=3 native assets',got:media.length};
  const DUR=4*60*60*1000,slot=10000;
  const TF=()=>({x:0,y:0,scaleX:1,scaleY:1,rotate:0,opacity:1,flipX:false,flipY:false,anchorX:0.5,anchorY:0.5});
  const tracks={},clips={},trackIds=[];let n=0;
  const groups=[['video',20],['audio',12],['text',8],['subtitle',6],['image',4]];
  let orderIdx=0;
  for(const [type,count] of groups) for(let g=0;g<count;g++){
    const tid='trk_'+type+'_'+g;trackIds.push(tid);
    const tt=type==='video'?'video':type==='audio'?'audio':type==='subtitle'?'caption':'text';
    const grp=type==='video'?'video':type==='audio'?'audio':type==='subtitle'?'subtitle':'text';
    tracks[tid]={id:tid,name:type.toUpperCase()+'_'+(g+1),type:tt,group:grp,order:orderIdx++,clipIds:[],muted:false,locked:false,hidden:false,height:type==='audio'?60:80};
  }
  const by=pre=>trackIds.filter(x=>x.startsWith('trk_'+pre+'_'));
  const vid=by('video'),aud=by('audio'),txt=by('text'),sub=by('subtitle'),img=by('image');
  const pick=(a,k)=>a[k%a.length];
  // 20 video clips per video track across 4h; first clip of each is inside 2 min.
  for(let k=0;k<vid.length;k++) for(let q=0;q<20;q++){
    const m=pick(media,q+k),from=q*480000,to=from+9950;n++;const cid='c_v_'+n;
    clips[cid]={id:cid,trackId:vid[k],type:'video',name:m.fileName,display:{from,to},trim:{from:0,to:9950},transform:TF(),details:{src:m.src,previewUrl:m.src,nativePath:m.nativePath,mediaId:m.id,volume:100},appliedEffects:[],effectIds:[],keyframeIds:[]};tracks[vid[k]].clipIds.push(cid);
  }
  for(let k=0;k<aud.length;k++) for(let q=0;q<20;q++){
    const m=pick(media,q+k+1),from=q*480000,to=from+9950;n++;const cid='c_a_'+n;
    clips[cid]={id:cid,trackId:aud[k],type:'audio',name:'Audio_'+(k+1),display:{from,to},trim:{from:0,to:9950},transform:TF(),details:{src:m.src,previewUrl:m.src,nativePath:m.nativePath,mediaId:m.id,volume:100},appliedEffects:[],effectIds:[],keyframeIds:[]};tracks[aud[k]].clipIds.push(cid);
  }
  for(let k=0;k<img.length;k++) for(let q=0;q<20;q++){
    const m=pick(media,q+k+2),from=q*480000,to=from+2000;n++;const cid='c_i_'+n;
    clips[cid]={id:cid,trackId:img[k],type:'image',name:'Image_'+(k+1),display:{from,to},trim:{from:0,to:2000},transform:TF(),details:{src:m.src,previewUrl:m.src,nativePath:m.nativePath,mediaId:m.id},appliedEffects:[],effectIds:[],keyframeIds:[]};tracks[img[k]].clipIds.push(cid);
  }
  // Dense zone: first clip of each video track (0-10s) carries every feature.
  const dense=vid.map(tid=>clips[tracks[tid].clipIds[0]]).filter(Boolean);
  const effects={};const FX=['gaussian-blur','unsharp-mask','color-correction','vignette','film-grain','sharpen'];let fx=0;
  for(let k=0;k<dense.length;k++){const fid='fx_'+k;fx++;effects[fid]={id:fid,kind:FX[k%6],enabled:true,params:{amount:20+k%30,radius:2,softness:0.3}};dense[k].appliedEffects.push(effects[fid]);dense[k].effectIds.push(fid)}
  const kfBy={};let kf=0;const PROPS=[['transform.opacity',1,[1,0.8,0.5,0.9,1]],['transform.scaleX',1,[1,1.1,1.25,1.05,1]],['transform.scaleY',1,[1,1.1,1.25,1.05,1]],['transform.x',0,[0,50,-50,25,0]],['transform.y',0,[0,-30,30,-15,0]],['transform.rotate',0,[0,5,-5,2,0]]];
  for(let c=0;c<dense.length;c++){const cid=dense[c].id;kfBy[cid]={};for(const [prop,def,vals] of PROPS){const kfs=[];for(let q=0;q<5;q++){const id='kf_'+cid+'_'+prop.replace(/\\W/g,'_')+'_'+q;kfs.push({id,time:q*2000,value:vals[q],interpolation:q%2?'linear':'bezier',handles:{in:[-500,0],out:[500,0]}});dense[c].keyframeIds.push(id);kf++}kfBy[cid][prop]={property:prop,defaultValue:def,valueTypeName:'number',keyframes:kfs}}}
  let masks=0;
  for(let c=0;c<dense.length;c++){
    const ms=[
      {id:'mo_'+c,name:'Oval (01)',enabled:true,type:'oval',shape:'ellipse',centerX:640,centerY:360,radiusX:300,radiusY:180,x:340,y:180,width:600,height:360,cornerRadius:0,points:[],closed:false,feather:10,opacity:100,expansion:0,inverted:false},
      {id:'mr_'+c,name:'Rectangle (02)',enabled:true,type:'rectangle',shape:'rect',centerX:640,centerY:360,radiusX:300,radiusY:180,x:340,y:180,width:600,height:360,cornerRadius:0,points:[],closed:true,feather:0,opacity:100,expansion:0,inverted:false},
      {id:'mp_'+c,name:'Pen (03)',enabled:true,type:'custom',shape:'polygon',centerX:640,centerY:360,radiusX:200,radiusY:120,x:440,y:240,width:400,height:240,cornerRadius:0,points:[{x:440,y:240},{x:840,y:240},{x:640,y:480}],closed:true,feather:0,opacity:100,expansion:0,inverted:false}];
    masks+=3;dense[c].details.masks={masks:ms,activeMaskId:'mp_'+c};
  }
  const TP=['Title Card','Kinetic Type','Lower Third','Credits Roll','Chapter Marker','Quote','Call To Action','Kinetic Words'];
  const AN=['fade-in','slide-up','zoom-in','blur-in','typewriter','bounce','wipe','pop'];
  for(let k=0;k<txt.length;k++)for(let q=0;q<20;q++){const from=q*60000,to=from+4000;n++;const cid='c_t_'+n;clips[cid]={id:cid,trackId:txt[k],type:'text',name:'Text_'+q,display:{from,to},trim:{from:0,to:4000},transform:TF(),details:{src:'text://'+TP[q%8],text:'Section '+(q+1)+' — '+TP[q%8],fontSize:64,color:'#ffffff',fontFamily:'Inter',textAlign:'center',textPreset:TP[q%8],animationPreset:AN[q%8],fontWeight:700,letterSpacing:2},appliedEffects:[],effectIds:[],keyframeIds:[]};tracks[txt[k]].clipIds.push(cid)}
  const SP=['Standard','Bold Caption','Karaoke','Boxed','Outline','Neon','Lower Third','Broadcast'];
  for(let k=0;k<sub.length;k++)for(let q=0;q<25;q++){const from=q*45000,to=from+3000;n++;const cid='c_s_'+n;clips[cid]={id:cid,trackId:sub[k],type:'caption',name:'Sub_'+q,display:{from,to},trim:{from:0,to:3000},transform:TF(),details:{src:'caption://Subtitle '+(q+1),text:'Subtitle line '+(q+1),fontSize:48,color:'#ffff00',fontFamily:'Inter',textAlign:'center',subtitlePreset:SP[q%8],decoration:{background:'#000000aa',outline:2,shadow:true,bold:q%2===0}},appliedEffects:[],effectIds:[],keyframeIds:[]};tracks[sub[k]].clipIds.push(cid)}
  const transitions={};for(let k=0;k<12;k++){const id='tr_'+k;transitions[id]={id,kind:k%2?'cross-dissolve':'wipe',outgoingClipId:dense[k].id,incomingClipId:dense[k+1]&&dense[k+1].id,placement:'BETWEEN',durationMs:500,alignment:'center',easing:'linear',params:{},reverse:false,handles:{leftAvailableMs:500,rightAvailableMs:500,warning:false}}}
  const seqId='seq_heavy_4h';
  const project={id:'proj_heavy_4h',name:'Heavy 4h Integrated Test',version:1,rootSequenceId:seqId,sequences:{[seqId]:{id:seqId,name:'Heavy 4h',duration:DUR,fps:30,canvas:{width:1280,height:720},trackIds,background:{type:'color',value:'#000000'}}},tracks,clips,assets:{},effects,transitions,captions:{},keyframes:kfBy,keyframesByClip:kfBy,markers:{},timelineMarkers:Array.from({length:36},(_,q)=>({id:'mk_'+(q+1),timeMs:Math.floor(DUR/37)*(q+1),label:'Checkpoint '+(q+1),color:'color'+(q%10+1),type:'sequence',notes:'Heavy test marker '+(q+1)})),uploads:(await inv('octavius_get_project')).uploads||[],mediaAssets:ups,folders:[],fonts:[],showUploadModal:false,ui:{},background:{type:'color',value:'#000000'},viewTimeline:false,globalGrading:{},masterVolume:100};
  const res=await inv('octavius_project_hydrate',{project});
  return {dur:DUR,tracks:Object.keys(tracks).length,clips:Object.keys(clips).length,effects:fx,keyframes:kf,masks,transitions:Object.keys(transitions).length,media:media.length,hydrated:!!res,projectName:res&&res.name};
})()`);
console.log('BUILT',JSON.stringify(built));
await step('HEAVY-01-BUILD','Hydrate 4h heavy timeline with real assets via native IPC',!built.error&&built.tracks>=50&&built.clips>=1000&&built.hydrated,s0,{built,screenshot:await shot('HEAVY-01-build')});
const native=await js(`(async()=>{const p=await window.__TAURI_INTERNALS__.invoke('octavius_get_project');return {tracks:Object.keys(p.tracks||{}).length,clips:Object.keys(p.clips||{}).length,mediaAssets:(p.mediaAssets||[]).length,dur:p.sequences&&Object.values(p.sequences)[0]&&Object.values(p.sequences)[0].duration}})()`);
console.log('NATIVE',JSON.stringify(native));
s0=errors.length;
await step('HEAVY-02-HYDRATE','Native store holds 4h heavy project',native.clips>=1000&&native.mediaAssets>=3,s0,{native,screenshot:await shot('HEAVY-02-hydrated')});
ws.close();
