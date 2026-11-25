// React static-export capture harness (CDP).
// Usage:
//   node docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/tools/react_capture.mjs <scenarioId> <outName> [width] [height]
// Requires the static server on http://127.0.0.1:3000 and Chromium CDP on 127.0.0.1:9222.
// The deployed build in apps/editor-ui/out is the visual source of truth.

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ATLAS = path.resolve(__dirname, '..');
const CAPTURES = path.join(ATLAS, 'captures', 'react');
const MEASURE = path.join(ATLAS, 'measurements');
const CDP = 'http://127.0.0.1:9222';
const SITE = 'http://127.0.0.1:3000/';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function cdp() {
  // A fresh tab is mandatory: a previously navigated tab can carry a poisoned
  // HTTP cache (ERR_CACHE_READ_FAILURE) that renders Chromium's error page
  // while the static server is healthy. Cross-verified 2026-11-24.
  const page = await (await fetch(`${CDP}/json/new?about:blank`, { method: 'PUT' })).json();
  if (!page || !page.webSocketDebuggerUrl) throw new Error('Could not open a fresh CDP page target');
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  let id = 0;
  const pending = new Map();
  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
  };
  const send = (method, params = {}) => new Promise((res) => {
    const n = ++id; pending.set(n, res); ws.send(JSON.stringify({ id: n, method, params }));
  });
  return { ws, send, targetId: page.id };
}

// JS executed inside the page to inject a realistic project (clips, effects, tracks,
// markers). Matches the storage quirks discovered earlier: non-blob: details.src,
// mediaAssets as an ARRAY, text:// token on text clips.
const INJECT = String.raw`(async () => {
  const sleep = ms => new Promise(r=>setTimeout(r,ms));
  const uid = p => p+'_'+Math.random().toString(36).slice(2,10);
  let j = {};
  try { j = JSON.parse(localStorage.getItem('acs_project_v1')||'{}'); } catch(e) { j={}; }
  j.tracks = j.tracks || {}; j.clips = j.clips || {}; j.sequences = j.sequences || {}; j.ui = j.ui || {};
  let vt = Object.values(j.tracks).find(t=>t.type==='video');
  let at = Object.values(j.tracks).find(t=>t.type==='audio');
  let tt = Object.values(j.tracks).find(t=>t.type==='text');
  if(!vt){vt={id:uid('track'),type:'video',name:'V1',clipIds:[]};j.tracks[vt.id]=vt;}
  if(!at){at={id:uid('track'),type:'audio',name:'A1',clipIds:[]};j.tracks[at.id]=at;}
  if(!tt){tt={id:uid('track'),type:'text',name:'T1',clipIds:[]};j.tracks[tt.id]=tt;}
  const seq = Object.values(j.sequences)[0];
  if(seq){ seq.trackIds = seq.trackIds || []; if(!seq.trackIds.includes(tt.id)) seq.trackIds.push(tt.id); }
  const clip = o => Object.assign({display:{from:0,to:5000},trim:{from:0,to:5000},
    transform:{x:0,y:0,scaleX:0.85,scaleY:0.85,rotate:0,opacity:1,flipX:false,flipY:false,anchorX:0.5,anchorY:0.5},
    appliedEffects:[],effectIds:[],keyframeIds:[],details:{}},o);
  const v1=uid('clip'),v2=uid('clip'),a1=uid('clip'),t1=uid('clip'),c1=uid('cap');
  const SRC='http://127.0.0.1:3000/__audit/test-video.mp4';
  j.clips={};
  j.clips[v1]=clip({id:v1,trackId:vt.id,type:'video',name:'test-video.mp4',display:{from:0,to:6000},trim:{from:0,to:6000},
    details:{src:SRC,previewUrl:SRC},
    appliedEffects:[
      {id:uid('fx'),kind:'lumetri-color',enabled:true,params:{'basicCorrection.enabled':true,'basicCorrection.light.exposure':0.4,'basicCorrection.light.contrast':8,'creative.intensity':100,'vignette.amount':-8}},
      {id:uid('fx'),kind:'gaussian-blur',enabled:true,params:{'blurriness':4,'blurDimensions':'Horizontal and Vertical','repeatEdgePixels':false}},
      {id:uid('fx'),kind:'crop',enabled:true,params:{left:0,top:0,right:0,bottom:0}}
    ]});
  j.clips[v2]=clip({id:v2,trackId:vt.id,type:'video',name:'test-video-2.mp4',display:{from:6000,to:11000},trim:{from:0,to:5000},details:{src:SRC,previewUrl:SRC}});
  j.clips[a1]=clip({id:a1,trackId:at.id,type:'audio',name:'test-audio.wav',display:{from:0,to:8000},trim:{from:0,to:8000},details:{src:SRC,previewUrl:SRC}});
  j.clips[t1]=clip({id:t1,trackId:tt.id,type:'text',name:'Title Text',display:{from:1000,to:6000},trim:{from:0,to:5000},details:{src:'text://Hello Octavius',text:'Hello Octavius',fontSize:80,color:'#ffffff',fontFamily:'Inter',textAlign:'center'}});
  const words=[{text:'Welcome',start:0,end:420},{text:'to',start:440,end:620},{text:'Octavius',start:640,end:1180},{text:'Studio',start:1200,end:1680},{text:'the',start:1800,end:1980},{text:'video',start:2000,end:2480},{text:'editor',start:2500,end:3050}];
  j.clips[c1]=clip({id:c1,trackId:tt.id,type:'caption',name:'Caption 1',display:{from:0,to:4200},trim:{from:0,to:4200},details:{src:'caption://demo',text:'Welcome to Octavius Studio the video editor',words,fontSize:48,color:'#ffffff',fontFamily:'Inter',textAlign:'center'}});
  Object.values(j.tracks).forEach(t=>t.clipIds=[]);
  vt.clipIds=[v1,v2]; at.clipIds=[a1]; tt.clipIds=[t1,c1];
  j.mediaAssets=[
    {id:v1,name:'test-video.mp4',type:'video',sourceUrl:SRC,nativePath:'D:/media/test-video.mp4',duration:6,width:1280,height:720},
    {id:v2,name:'test-video-2.mp4',type:'video',sourceUrl:SRC,nativePath:'D:/media/test-video-2.mp4',duration:5,width:1280,height:720},
    {id:a1,name:'test-audio.wav',type:'audio',sourceUrl:SRC,nativePath:'D:/media/test-audio.wav',duration:8}
  ];
  j.uploads=j.mediaAssets.map(m=>({id:m.id,fileName:m.name,filePath:m.sourceUrl,fileSize:1024000,contentType:m.type==='audio'?'audio/wav':'video/mp4',type:m.type,objectUrl:m.sourceUrl,nativePath:m.nativePath,status:'completed',progress:100,createdAt:Date.now(),duration:m.duration,width:m.width,height:m.height}));
  j.timelineMarkers=[{id:uid('m'),time:2000,color:'#EF4444',name:'Intro'},{id:uid('m'),time:5500,color:'#A78BFA',name:'Transition'},{id:uid('m'),time:8000,color:'#22C55E',name:'Outro'}];
  j.markers=j.timelineMarkers;
  j.ui.selection=[SELECT_TOKEN]; j.ui.playheadTime=2500;
  localStorage.setItem('acs_project_v1',JSON.stringify(j));
  return {clips:Object.values(j.clips).length, ids:{v1,v2,a1,t1,c1}};
})()`;

// Radix/shadcn tabs respond to a real pointer sequence, not a bare .click().
// Installed into page scope once after reload; all actions use window.__CLK.
const HELPER = `window.__CLK = (el) => {
  if (!el) return false;
  const r = el.getBoundingClientRect();
  const x = r.x + Math.min(8, r.width / 2), y = r.y + Math.min(8, r.height / 2);
  const opts = { bubbles: true, cancelable: true, clientX: x, clientY: y };
  el.dispatchEvent(new PointerEvent('pointerdown', { ...opts, pointerId: 1, isPrimary: true, button: 0 }));
  el.dispatchEvent(new MouseEvent('mousedown', { ...opts, button: 0 }));
  el.dispatchEvent(new MouseEvent('mouseup', { ...opts, button: 0 }));
  el.dispatchEvent(new PointerEvent('pointerup', { ...opts, pointerId: 1, isPrimary: true, button: 0 }));
  el.dispatchEvent(new MouseEvent('click', { ...opts, button: 0 }));
  return true;
};`;

// Scenario actions. Each is a page-side async arrow body (string) run after injection.
const ACTIONS = {
  base: `async () => { return {state:'base'}; }`,
  file_menu: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('button')].find(x=>(x.innerText||'').trim()==='File'); if(b){window.__CLK(b);await s(350);} return {opened:!!b}; }`,
  edit_menu: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('button')].find(x=>(x.innerText||'').trim()==='Edit'); if(b){window.__CLK(b);await s(350);} return {opened:!!b}; }`,
  effects_tab: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('*')].find(x=>x.children.length===0 && (x.textContent||'').trim()==='Effects'); if(b){window.__CLK(b);await s(500);} return {clicked:!!b}; }`,
  text_tab: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('[role="tab"],button,div')].find(x=>x.children.length===0 && (x.textContent||'').trim()==='Text'); if(b){window.__CLK(b);await s(500);} return {clicked:!!b, text:(b&&b.textContent||'').trim()}; }`,
  subtitle_tab: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('[role="tab"],button,div')].find(x=>x.children.length===0 && (x.textContent||'').trim()==='Subtitle'); if(b){window.__CLK(b);await s(500);} return {clicked:!!b}; }`,
  subtitle_animations: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const t=[...document.querySelectorAll('[role="tab"],button,div')].find(x=>x.children.length===0 && (x.textContent||'').trim()==='Subtitle'); if(t){window.__CLK(t);await s(400);} const a=[...document.querySelectorAll('[role="tab"],button,div')].find(x=>x.children.length===0 && (x.textContent||'').trim()==='Animations'); if(a){window.__CLK(a);await s(500);} return {sub:!!t,anim:!!a}; }`,
  subtitle_presets: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const t=[...document.querySelectorAll('[role="tab"],button,div')].find(x=>x.children.length===0 && (x.textContent||'').trim()==='Subtitle'); if(t){window.__CLK(t);await s(400);} const a=[...document.querySelectorAll('[role="tab"],button,div')].find(x=>x.children.length===0 && (x.textContent||'').trim()==='Presets'); if(a){window.__CLK(a);await s(500);} return {sub:!!t,presets:!!a}; }`,
  recording_tab: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('[role="tab"],button,div')].find(x=>x.children.length===0 && (x.textContent||'').trim()==='Recording'); if(b){window.__CLK(b);await s(500);} return {clicked:!!b}; }`,
  keyframes_subtab: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('[role="tab"],button,div')].find(x=>x.children.length===0 && (x.textContent||'').trim()==='Keyframes'); if(b){window.__CLK(b);await s(500);} return {clicked:!!b}; }`,
  curve_subtab: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('[role="tab"],button,div')].find(x=>x.children.length===0 && (x.textContent||'').trim()==='Curve'); if(b){window.__CLK(b);await s(500);} return {clicked:!!b}; }`,
  transitions_tab: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('[role="tab"],button,div')].find(x=>x.children.length===0 && (x.textContent||'').trim()==='Transitions'); if(b){window.__CLK(b);await s(500);} return {clicked:!!b}; }`,
  clip_context: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const c=document.querySelector('[data-clip-id]')||[...document.querySelectorAll('div')].find(x=>(x.className||'').toString().includes('clip')); if(c){const r=c.getBoundingClientRect(); c.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,clientX:r.x+10,clientY:r.y+10})); await s(450);} return {clip:!!c}; }`,
  expand_timeline: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const p=document.querySelector('[data-panel-id="timeline"]'); if(p){p.dispatchEvent(new MouseEvent('dblclick',{bubbles:true})); await s(650);} return {panel:!!p}; }`,
  menu_rails: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('button')].find(x=>(x.getAttribute('aria-label')||'').toLowerCase().includes('menu')); if(b){window.__CLK(b);await s(400);} return {clicked:!!b}; }`,
  window_menu: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('button')].find(x=>(x.textContent||'').trim()==='Window'); if(b){window.__CLK(b);await s(400);} return {clicked:!!b}; }`,
  video_scopes: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const w=[...document.querySelectorAll('button')].find(x=>(x.textContent||'').trim()==='Window'); if(w){window.__CLK(w);await s(400);} const v=[...document.querySelectorAll('button,[role="menuitem"],div,span')].filter(x=>(x.textContent||'').trim()==='Video Scopes').sort((a,b)=>a.children.length-b.children.length)[0]; if(v){window.__CLK(v);await s(550);} return {window:!!w, scopes:!!v, kids:v&&v.children.length}; }`,
  track_context: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const h=[...document.querySelectorAll('div')].find(x=>x.children.length<=3 && (x.textContent||'').trim()==='V1'); if(h){const r=h.getBoundingClientRect();h.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,clientX:r.x+10,clientY:r.y+10}));await s(450);} return {header:!!h}; }`,
  applied_effect_panel: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const e=[...document.querySelectorAll('div,button,span')].find(x=>(x.textContent||'').trim()==='Lumetri Color'); if(e){window.__CLK(e);await s(600);} return {clicked:!!e}; }`,
  export_popover: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const b=[...document.querySelectorAll('button')].find(x=>(x.textContent||'').trim()==='Export'); if(b){window.__CLK(b);await s(500);} return {clicked:!!b}; }`,
  shortcuts_dialog: `async () => { const s=ms=>new Promise(r=>setTimeout(r,ms)); const h=[...document.querySelectorAll('button')].find(x=>(x.textContent||'').trim()==='Help'); if(h){window.__CLK(h);await s(400);} const k=[...document.querySelectorAll('button,[role="menuitem"],div,span')].filter(x=>(x.textContent||'').trim().startsWith('Keyboard Shortcuts')).sort((a,b)=>a.children.length-b.children.length)[0]; if(k){window.__CLK(k);await s(500);} return {help:!!h, shortcuts:!!k}; }`,
  // P01 media-bin dataset: dump every rendered row/header/control with exact
  // rects and computed colors. Visual truth for the GPUI port, no assumptions.
  timeline_core_dataset: `async () => {
    const R=e=>{if(!e)return null;const b=e.getBoundingClientRect();return{x:+b.x.toFixed(1),y:+b.y.toFixed(1),w:+b.width.toFixed(1),h:+b.height.toFixed(1),text:(e.innerText||'').trim().slice(0,80)};};
    const t=document.querySelector('[data-panel-id="timeline"]');
    if(!t) return {ok:false,reason:'timeline not found'};
    const buttons=[...t.querySelectorAll('button')].map(e=>({...R(e),title:e.getAttribute('title')||'',aria:e.getAttribute('aria-label')||''}));
    const clips=[...t.querySelectorAll('[data-clip-id]')].map(e=>({...R(e),id:e.getAttribute('data-clip-id')}));
    const lanes=[...t.querySelectorAll('[data-track-id]')].map(e=>({...R(e),id:e.getAttribute('data-track-id')}));
    return {ok:true,panel:R(t),buttons,clips,lanes,text:(t.innerText||'').trim().slice(0,400)};
  }`,
  media_bin_dataset: `async () => {
    const R=e=>{if(!e)return null;const b=e.getBoundingClientRect();const c=getComputedStyle(e);return{x:+b.x.toFixed(1),y:+b.y.toFixed(1),w:+b.width.toFixed(1),h:+b.height.toFixed(1),text:(e.innerText||'').trim().slice(0,120),color:c.color,bg:c.backgroundColor,border:c.borderBottomColor,cls:(e.className||'').toString().slice(0,140)};};
    const p=document.querySelector('[data-panel-id="projectPanel"]');
    if(!p) return {ok:false,reason:'projectPanel not found'};
    const buttons=[...p.querySelectorAll('button')].map(R);
    const inputs=[...p.querySelectorAll('input')].map(e=>({...R(e),placeholder:e.getAttribute('placeholder'),value:e.value}));
    const rows=[...p.querySelectorAll('[data-no-panel-toggle]')].map(R);
    const all=[...p.querySelectorAll('div')];
    const groups=all.filter(e=>/^(VIDEOS|IMAGES|AUDIO|ADJUSTMENT LAYERS|COLOR MATTES) \\(\\d+\\)$/.test((e.innerText||'').trim())&&e.children.length<=3).map(R);
    return {ok:true,panel:R(p),buttons,inputs,rows,groups,text:(p.innerText||'').trim()};
  }`,
};

async function evaluate(send, expression, awaitPromise = true) {
  const r = await send('Runtime.evaluate', { expression, awaitPromise, returnByValue: true, timeout: 30000 });
  if (r.result?.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails));
  return r.result?.result?.value;
}

async function main() {
  const [scenario, outName, wStr, hStr] = process.argv.slice(2);
  if (!scenario || !outName) { console.error('usage: react_capture.mjs <scenario> <outName> [w] [h]'); process.exit(1); }
  const W = Number(wStr || 1600), H = Number(hStr || 900);
  fs.mkdirSync(CAPTURES, { recursive: true }); fs.mkdirSync(MEASURE, { recursive: true });
  const { ws, send, targetId } = await cdp();
  await send('Page.enable'); await send('Runtime.enable');
  await send('Network.enable'); await send('Network.setCacheDisabled', { cacheDisabled: true });
  await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, screenWidth: W, screenHeight: H, deviceScaleFactor: 1, mobile: false });
  await send('Page.navigate', { url: SITE });
  await sleep(2200);
  const injectExpr = INJECT.replace('SELECT_TOKEN', scenario.startsWith('subtitle') ? 'c1' : 'v1');
  const inject = await evaluate(send, injectExpr);
  await send('Page.reload', { ignoreCache: true });
  await sleep(2600);
  await evaluate(send, HELPER, false);
  const action = ACTIONS[scenario];
  if (!action) throw new Error(`Unknown scenario ${scenario}. Known: ${Object.keys(ACTIONS).join(', ')}`);
  const actResult = await evaluate(send, `(${action})()`);
  await sleep(500);
  const shot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
  const out = path.join(CAPTURES, `${outName}.png`);
  fs.writeFileSync(out, Buffer.from(shot.result.data, 'base64'));
  const dom = await evaluate(send, `(() => {
    const R=e=>{if(!e)return null;const b=e.getBoundingClientRect();return{x:+b.x.toFixed(1),y:+b.y.toFixed(1),w:+b.width.toFixed(1),h:+b.height.toFixed(1)};};
    const panels={}; document.querySelectorAll('[data-panel-id]').forEach(e=>panels[e.getAttribute('data-panel-id')]=R(e));
    const tabs=[...document.querySelectorAll('[role="tab"]')].map(e=>({t:(e.textContent||'').trim().slice(0,40),r:R(e),sel:e.getAttribute('aria-selected')}));
    return {url:location.href, panels, tabs, buttons:document.querySelectorAll('button').length, inputs:document.querySelectorAll('input').length, scrollHeight:document.documentElement.scrollHeight};
  })()`, false);
  const meta = { scenario, outName, viewport: `${W}x${H}`, inject, actResult, dom, capturedAt: new Date().toISOString() };
  fs.writeFileSync(path.join(MEASURE, `${outName}.json`), JSON.stringify(meta, null, 2));
  console.log(`CAPTURED ${outName} (${W}x${H}) inject=${JSON.stringify(inject)} action=${JSON.stringify(actResult)}`);
  ws.close();
  try { await fetch(`${CDP}/json/close/${targetId}`); } catch { /* tab cleanup is best-effort */ }
}
main().catch((e) => { console.error('ERROR', e); process.exit(1); });
