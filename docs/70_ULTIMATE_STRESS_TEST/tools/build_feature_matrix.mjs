// Feature-matrix timeline: one feature per clip/layer at a known time slot,
// so exported frames can be checked feature-by-feature.
// Uses only real imported native assets.
import fs from 'node:fs'; import path from 'node:path';
const ROOT='D:\\Octavius_Studio_Native',RUN='ULT-20261126-UI-INTEGRATED';
const RAW=path.join(ROOT,'docs','70_ULTIMATE_STRESS_TEST','07_RAW',RUN);
const t=await(await fetch('http://127.0.0.1:9222/json')).json();const p=t.find(x=>x.type==='page'&&/3000/.test(x.url));const ws=new WebSocket(p.webSocketDebuggerUrl);await new Promise(o=>ws.onopen=o);let i=0;const m=new Map();ws.onmessage=e=>{const x=JSON.parse(e.data);if(x.id&&m.has(x.id)){m.get(x.id)(x);m.delete(x.id)}};const send=(method,params={})=>new Promise(r=>{const n=++i;m.set(n,r);ws.send(JSON.stringify({id:n,method,params}))});const js=async(e)=>{const r=await send('Runtime.evaluate',{expression:e,awaitPromise:true,returnByValue:true});return r.result?.result?.value};

const readList=(f,limit)=>{const p=path.join(RAW,f);const all=fs.existsSync(p)?fs.readFileSync(p,'utf8').replace(/^\uFEFF/,'').split(',').map(s=>s.trim()).filter(Boolean):[];if(limit<0)return [];return limit>0?all.slice(0,limit):all};
const EFFECTS=readList('cpu_effect_kinds.txt',Number(process.env.EFFECT_LIMIT||0));
const ANIMS=readList('animation_presets.txt',Number(process.env.ANIM_LIMIT||0));
const SUBS=readList('subtitle_templates.txt',Number(process.env.SUB_LIMIT||0));
const TEXT_STYLES=Number(process.env.TEXT_LIMIT||17);
console.log('CATALOGS',{effects:EFFECTS.length,anims:ANIMS.length,subs:SUBS.length,texts:TEXT_STYLES});
const built=await js(`(async()=>{
  const inv=window.__TAURI_INTERNALS__.invoke;
  const native=await inv('octavius_get_project');
  const ups=Object.values(native.mediaAssets||{});
  const media=ups.filter(a=>a.nativePath&&a.kind==='video').map(a=>({id:a.id,name:a.name,nativePath:a.nativePath,src:'http://asset.localhost/'+encodeURIComponent(a.nativePath)}));
  if(!media.length) return {error:'no native video assets'};
  const effects=${JSON.stringify(EFFECTS)};
  const DUR=4*60*60*1000,slot=${Number(process.env.SLOT_MS||1000)};
  const TF=()=>({x:0,y:0,scaleX:1,scaleY:1,rotate:0,opacity:1,flipX:false,flipY:false,anchorX:0.5,anchorY:0.5});
  const tracks={},clips={},trackIds=[],manifest=[];let n=0,ord=0;
  const mkTrack=(name,type,group)=>{const id='mt_'+name;trackIds.push(id);tracks[id]={id,name,type,group,order:ord++,clipIds:[],muted:false,locked:false,hidden:false};return id};
  const vfx=mkTrack('FX','video','video'),vmask=mkTrack('MASK','video','video'),vtrans=mkTrack('TRANSFORM','video','video');
  const tText=mkTrack('TEXT','text','text'),tSub=mkTrack('SUB','caption','subtitle'),tAudio=mkTrack('AUDIO','audio','audio');
  const asset=media[0];
  const addClip=(tid,type,from,to,details,extra={})=>{n++;const id='mf_'+n;clips[id]={id,trackId:tid,type,name:extra.name||type,display:{from,to},trim:{from:0,to:to-from},transform:TF(),details,...extra.clip};tracks[tid].clipIds.push(id);return id};
  // One clip per effect, 2s each, at t=0,2,4,...
  effects.forEach((kind,k)=>{
    const from=k*slot,to=from+slot-50;
    // Strong, non-identity values for every browser param key the native
    // evaluator reads (from_browser.rs). Each effect consumes only its own.
    const fxParams={brightness:180,contrast:180,saturation:220,hueRotate:120,amount:100,grayscale:100,invertAmount:100,radius:12,bluriness:12,sharpenAmount:100,tintAmount:100,posterizeLevels:4,videoLimiterMaxLuma:70,procampBrightness:150,procampContrast:150,procampSaturation:150,procampHue:60,levelsInputBlack:30,levelsInputWhite:220,levelsGamma:1.6,extractBlack:40,extractWhite:200,extractSoftness:20,echoThreshold:30,echoCount:4,echoRadiusPx:6,echoSpread:2,echoIntensity:1.2,echoDecay:0.8};
    const fx={id:'mfx_'+k,kind,enabled:true,params:fxParams};
    const cid=addClip(vfx,'video',from,to,{src:asset.src,previewUrl:asset.src,nativePath:asset.nativePath,mediaId:asset.id,volume:100},{name:'FX_'+kind,clip:{appliedEffects:[fx],effectIds:[fx.id]}});
    manifest.push({t:(from+Math.floor(slot/2))/1000,feature:'effect:'+kind,clip:cid});
  });
  // Mask shapes, one per clip, after effects
  const masks=[
    {name:'Oval',type:'oval',shape:'ellipse',points:[],closed:false},
    {name:'Rectangle',type:'rectangle',shape:'rect',points:[],closed:true},
    {name:'Polygon',type:'custom',shape:'polygon',points:[{x:300,y:200},{x:900,y:200},{x:640,y:560}],closed:true}];
  masks.forEach((mk,k)=>{
    const from=(effects.length+k)*slot,to=from+slot-50;
    const mask={id:'mm_'+k,name:mk.name+' (01)',enabled:true,type:mk.type,shape:mk.shape,centerX:640,centerY:360,radiusX:300,radiusY:180,x:340,y:180,width:600,height:360,cornerRadius:0,points:mk.points,closed:mk.closed,feather:0,opacity:100,expansion:0,inverted:false};
    const cid=addClip(vmask,'video',from,to,{src:asset.src,previewUrl:asset.src,nativePath:asset.nativePath,mediaId:asset.id,masks:{masks:[mask],activeMaskId:mask.id}},{name:'MASK_'+mk.name});
    manifest.push({t:(from+Math.floor(slot/2))/1000,feature:'mask:'+mk.name,clip:cid});
  });
  // Animation presets / keyframe sets on transform clips
  const anim=${JSON.stringify(ANIMS)};
  anim.forEach((a,k)=>{
    const from=(effects.length+masks.length+k)*slot,to=from+slot-50;
    const kfs=[{id:'ak0_'+k,time:0,value:0,interpolation:'linear'},{id:'ak1_'+k,time:1000,value:1,interpolation:'bezier',handles:{in:[-500,0],out:[500,0]}}];
    const cid=addClip(vtrans,'video',from,to,{src:asset.src,previewUrl:asset.src,nativePath:asset.nativePath,mediaId:asset.id,opacity:1,animations:{in:{name:a},out:null,loop:null}},{name:'ANIM_'+a,clip:{keyframeIds:kfs.map(x=>x.id)}});
    manifest.push({t:(from+Math.floor(slot/2))/1000,feature:'animation:'+a,clip:cid});
  });
  // All text presets
  const TP=Array.from({length:${TEXT_STYLES}},(_,i)=>'Text Preset '+(i+1));
  const base=effects.length+masks.length+anim.length;
  TP.forEach((preset,k)=>{const from=(base+k)*slot,to=from+slot-50;const cid=addClip(tText,'text',from,to,{src:'text://'+preset,text:preset+' SAMPLE',fontSize:64,color:'#ffffff',fontFamily:'Inter',textAlign:'center',textPreset:preset,animations:{in:{name:anim[k%Math.max(1,anim.length)]},out:null,loop:null}},{name:'TEXT_'+preset});manifest.push({t:(from+Math.floor(slot/2))/1000,feature:'text:'+preset,clip:cid})});
  // All subtitle presets + decorations
  const SP=${JSON.stringify(SUBS)};
  const base2=base+TP.length;
  SP.forEach((preset,k)=>{const from=(base2+k)*slot,to=from+slot-50;const cid=addClip(tSub,'caption',from,to,{src:'caption://Sub '+preset,text:'SUBTITLE '+preset,fontSize:48,color:'#ffff00',fontFamily:'Inter',textAlign:'center',subtitlePreset:preset,animations:{in:{name:anim[k%Math.max(1,anim.length)]},out:null,loop:null},decoration:{background:'#000000aa',outline:2,shadow:true,bold:k%2===0}},{name:'SUB_'+preset});manifest.push({t:(from+Math.floor(slot/2))/1000,feature:'subtitle:'+preset,clip:cid})});
  // Audio variants (tone/silence/pan/volume changes via details)
  const base3=base2+SP.length;
  ['tone','silence','volume','pan'].forEach((a,k)=>{const from=(base3+k)*slot,to=from+slot-50;const cid=addClip(tAudio,'audio',from,to,{src:media[Math.min(k+1,media.length-1)].src,nativePath:media[Math.min(k+1,media.length-1)].nativePath,mediaId:media[Math.min(k+1,media.length-1)].id,volume:k===1?0:100,pan:k===3?-1:0},{name:'AUDIO_'+a});manifest.push({t:(from+Math.floor(slot/2))/1000,feature:'audio:'+a,clip:cid})});
  const seqId='seq_feature_matrix';
  const project={id:'proj_feature_matrix',name:'Feature Matrix 4h',version:1,rootSequenceId:seqId,sequences:{[seqId]:{id:seqId,name:'Feature Matrix',duration:DUR,fps:30,canvas:{width:1280,height:720},trackIds,background:{type:'color',value:'#000000'}}},tracks,clips,assets:{},effects:{},transitions:{},captions:{},keyframes:{},keyframesByClip:{},markers:{},timelineMarkers:[],uploads:native.uploads||[],mediaAssets:ups,folders:[],fonts:[],showUploadModal:false,ui:{},background:{type:'color',value:'#000000'},viewTimeline:false,globalGrading:{},masterVolume:100};
  // Persist to the UI mirror too: on every shell restart boot hydration pushes
  // localStorage into the native store, so a native-only hydrate is lost.
  localStorage.setItem('acs_project_v1',JSON.stringify(project));
  const res=await inv('octavius_project_hydrate',{project});
  return {hydrated:!!res,tracks:Object.keys(tracks).length,clips:Object.keys(clips).length,features:manifest.length,exportMs:(base3+4)*slot,manifest};
})()`);
console.log('BUILT',JSON.stringify({...built,manifest:built.manifest&&built.manifest.length}));
if(built.manifest)fs.writeFileSync(path.join(RAW,'steps','FEATURE_MATRIX.json'),JSON.stringify({effects:EFFECTS,features:built.manifest},null,2));
ws.close();

