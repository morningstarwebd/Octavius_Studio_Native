// Real-UI verification of the INTEGRATED native (Tauri IPC) path.
// No data injection. No hardcoded results. Every step fails on any console error.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

const ROOT = 'D:\\Octavius_Studio_Native';
const RUN = 'ULT-20261126-UI-INTEGRATED';
const DOCS = path.join(ROOT, 'docs', '70_ULTIMATE_STRESS_TEST');
const RAW = path.join(DOCS, '07_RAW', RUN);
const MEDIA = path.join(RAW, 'media');
const STEPS = path.join(RAW, 'steps');
const CAPS = path.join(RAW, 'captures');
const LOGS = path.join(RAW, 'logs');
const EXPORTS = path.join(RAW, 'exports');
for (const d of [STEPS, CAPS, LOGS, EXPORTS]) fs.mkdirSync(d, { recursive: true });

const consoleStream = fs.createWriteStream(path.join(LOGS, 'integrated_ui.console.log'), { flags: 'a' });
const shellLog = path.join(LOGS, 'tauri_shell_fresh.log');
let errors = [];
let seq = 0;
const pending = new Map();
let ws;

async function connect() {
  const targets = await (await fetch('http://127.0.0.1:9222/json')).json();
  const page = targets.find(t => t.type === 'page' && /3000|octavius/.test(t.url)) || targets.find(t => t.type === 'page');
  if (!page) throw new Error('no CDP page target');
  ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((ok, bad) => { ws.onopen = ok; ws.onerror = bad; });
  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); return; }
    if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') {
      const line = m.params.args.map(a => a.value ?? a.description ?? '').join(' ');
      errors.push(line);
      consoleStream.write(`${new Date().toISOString()} [error] ${line}\n`);
    }
    if (m.method === 'Runtime.exceptionThrown') {
      const line = '[EXCEPTION] ' + (m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text);
      errors.push(line);
      consoleStream.write(`${new Date().toISOString()} ${line}\n`);
    }
  };
  await send('Runtime.enable');
  await send('Page.enable');
  await send('DOM.enable');
}
function send(method, params = {}) {
  return new Promise((resolve) => {
    const id = ++seq;
    pending.set(id, resolve);
    ws.send(JSON.stringify({ id, method, params }));
  });
}
async function js(expr) {
  const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
  if (r.result?.exceptionDetails) throw new Error('JS eval failed: ' + JSON.stringify(r.result.exceptionDetails));
  return r.result?.result?.value;
}
const sleep = (ms) => new Promise(r => setTimeout(r, ms));
async function waitFor(expr, timeoutMs = 60000, label = expr) {
  const t0 = Date.now();
  while (Date.now() - t0 < timeoutMs) {
    if (await js(expr)) return true;
    await sleep(750);
  }
  console.log('WAIT TIMEOUT: ' + label);
  return false;
}
async function rectOf(sel) {
  return js(`(() => { const e=document.querySelector(${JSON.stringify(sel)}); if(!e) return null; const b=e.getBoundingClientRect(); if(!b.width&&!b.height) return null; return {x:b.x,y:b.y,w:b.width,h:b.height,cx:b.x+b.width/2,cy:b.y+b.height/2,txt:(e.innerText||'').slice(0,50)}; })()`);
}
async function clickAt(x, y, n = 1) {
  if (n === 2) {
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 2 });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 2 });
  } else {
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
  }
}
async function clickTextReal(txt) {
  const r = await js(`(()=>{const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()===${JSON.stringify(txt)});if(!b)return null;const q=b.getBoundingClientRect();return {x:q.x+q.width/2,y:q.y+q.height/2};})()`);
  if (!r) return false;
  await clickAt(r.x, r.y);
  return true;
}
async function clickTitleReal(title) {
  const r = await rectOf(`button[title=${JSON.stringify(title)}]`);
  if (!r) return false;
  await clickAt(r.cx, r.cy);
  return true;
}
async function drag(x1, y1, x2, y2) {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: x1, y: y1, button: 'left', clickCount: 1 });
  for (let i = 1; i <= 8; i++) {
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: x1 + (x2 - x1) * i / 8, y: y1 + (y2 - y1) * i / 8, button: 'left' });
    await sleep(30);
  }
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: x2, y: y2, button: 'left', clickCount: 1 });
}
async function shot(name) {
  const r = await send('Page.captureScreenshot', { format: 'png' });
  const buf = Buffer.from(r.result.data, 'base64');
  fs.writeFileSync(path.join(CAPS, name + '.png'), buf);
  return `07_RAW/${RUN}/captures/${name}.png`;
}
function classify(errs) {
  return {
    decode: errs.filter(e => /DecodeError/i.test(e)).length,
    effectDecline: errs.filter(e => /native declined/i.test(e)).length,
    audioExtract: errs.filter(e => /extractAudio|Unable to decode audio/i.test(e)).length,
    unclassified: errs.filter(e => !/DecodeError/i.test(e) && !/native declined/i.test(e) && !/extractAudio|Unable to decode audio/i.test(e)).length,
  };
}
async function step(id, action, observed, errStart, extra = {}) {
  const newErrors = errors.slice(errStart);
  const result = (observed === true && newErrors.length === 0) ? 'Pass' : 'Fail';
  const rec = { step_id: id, utc: new Date().toISOString(), lane: 'tauri-desktop-integrated', action, result, observed,
    error_classification: classify(newErrors), console_errors: newErrors, ...extra };
  fs.writeFileSync(path.join(STEPS, id + '.json'), JSON.stringify(rec, null, 2));
  console.log(`STEP ${id}: ${result} observed=${JSON.stringify(observed)} errors=${newErrors.length}`);
  return result;
}
async function state() {
  return js(`(() => { const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}'); const ups=Object.values(p.uploads||{}); return {
    tracks:Object.keys(p.tracks||{}).length, clips:Object.keys(p.clips||{}).length, uploads:ups.length,
    uploadNames:ups.map(u=>u.fileName||u.name||'').slice(0,10),
    clipSample:Object.values(p.clips||{}).slice(0,2).map(c=>({id:c.id,type:c.type,src:c.details&&c.details.src,nativePath:c.details&&c.details.nativePath,masks:(c.details&&c.details.masks&&c.details.masks.masks||[]).map(m=>({name:m.name,type:m.type,shape:m.shape}))})) }; })()`);
}

async function main() {
  await connect();
  console.log('=== 0. GATE ===');
  let s0 = errors.length;
  const gate = await js(`(()=>({url:location.href,native:!!window.__TAURI_INTERNALS__,backend:localStorage.getItem('octavius.exportBackend'),timeline:!!document.querySelector('[data-timeline-content]')}))()`);
  console.log('GATE', JSON.stringify(gate));
  if (gate.backend === 'legacy-ws') { await js(`localStorage.setItem('octavius.exportBackend','tauri-ipc'); true`); console.log('OVERRODE legacy-ws -> tauri-ipc'); }
  await step('INT-00-GATE', 'Verify real Tauri shell + integrated transport', gate.native === true && gate.timeline === true, s0, { gate });

  console.log('=== 1. IMPORT via real UI file input ===');
  s0 = errors.length;
  const doc = await send('DOM.getDocument');
  let q = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector: '#file-input' });
  if (!q.result?.nodeId) q = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector: 'input[type="file"]' });
  const nodeId = q.result?.nodeId;
  if (!nodeId) throw new Error('no file input');
  const files = ['V1.mp4', 'V2.mp4', 'V3.mp4'].map(f => path.join(MEDIA, f));
  await send('DOM.setFileInputFiles', { files, nodeId });
  const imported = await waitFor(`document.body.innerText.includes('V1.mp4') && document.body.innerText.includes('V2.mp4') && document.body.innerText.includes('V3.mp4')`, 90000, '3 asset names');
  await sleep(3000);
  const st1 = await state();
  const shot1 = await shot('INT-01-import');
  await step('INT-01-IMPORT', 'Import 3 real 10s H.264 videos with audio via real UI', imported && st1.uploads >= 3, s0, { state: st1, screenshots: [shot1], files });

  console.log('=== 2. TIMELINE via real UI double-click ===');
  s0 = errors.length;
  const before2 = await state();
  const rowCenter = await js(`(()=>{const d=[...document.querySelectorAll('div[data-no-panel-toggle]')].find(e=>(e.innerText||'').includes('V1.mp4'));if(!d)return null;const b=d.getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2};})()`);
  let added = false;
  if (rowCenter) { await clickAt(rowCenter.x, rowCenter.y, 2); added = await waitFor(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return Object.keys(p.clips||{}).length > ${before2.clips};})()`, 30000, 'clip count'); }
  const st2 = await state();
  const shot2 = await shot('INT-02-timeline');
  await step('INT-02-TIMELINE', 'Place imported V1.mp4 on timeline via real UI double-click', added && st2.clips > before2.clips, s0, { before: before2, after: st2, screenshots: [shot2] });

  // Select the clip with a real mouse click so Keyframes/Mask panels have a target.
  console.log('=== select clip ===');
  const clipRect = await rectOf('div.clip');
  if (clipRect) { await clickAt(clipRect.cx, clipRect.cy); await sleep(600); }
  console.log('clip rect', JSON.stringify(clipRect));

  console.log('=== 3. KEYFRAMES via real UI ===');
  s0 = errors.length;
  await clickTextReal('Keyframes'); await sleep(900);
  const activeTab = await js(`(()=>{const b=[...document.querySelectorAll('[role="tab"]')].find(x=>x.textContent.trim()==='Keyframes');return b&&b.getAttribute('data-state')})()`);
  const kfRowFound = await waitFor(`!!document.querySelector('button[data-kf-row="opacity"]')`, 15000, 'opacity row');
  let kfAdded = 0;
  if (kfRowFound) {
    const r = await rectOf('button[data-kf-row="opacity"]'); await clickAt(r.cx, r.cy); await sleep(500);
    const ruler = await rectOf('[data-kf-ruler]');
    for (const f of [0.2, 0.5, 0.8]) {
      if (ruler) await clickAt(ruler.x + ruler.w * f, ruler.y + ruler.h / 2);
      await sleep(350);
      await js(`(()=>{const b=document.querySelector('button[aria-label="Add keyframe at playhead"]')||document.querySelector('button[aria-label="Add keyframe"]');if(b){b.click();return true}return false})()`);
      await sleep(350);
      kfAdded++;
    }
  }
  const kfTitle = await js(`(()=>{const b=document.querySelector('button[data-kf-row="opacity"]');return b?b.title:null;})()`);
  const kfOk = activeTab === 'active' && kfRowFound && kfAdded === 3 && /3 keyframes/.test(kfTitle || '');
  const shot3 = await shot('INT-03-keyframes');
  await step('INT-03-KEYFRAMES', 'Add 3 opacity keyframes via real UI clicks', kfOk, s0, { activeTab, kfAdded, kfTitle, screenshots: [shot3] });

  console.log('=== 4. MASKS Oval/Rectangle/Polygon via real UI (no AI) ===');
  s0 = errors.length;
  await clickTextReal('Effect Controls'); await sleep(800);
  const ovalBtn = await clickTitleReal('Add oval mask'); await sleep(500);
  const rectBtn = await clickTitleReal('Add rectangle mask'); await sleep(500);
  // Polygon = custom Pen mask (NOT the AI Object Selection button).
  const penMaskBtn = await clickTitleReal('Draw a custom Bézier curve mask with Pen tool'); await sleep(700);
  const svg = await rectOf('svg[data-preview-drawing="true"]');
  if (svg) {
    for (const [fx, fy] of [[0.30, 0.30], [0.55, 0.70], [0.75, 0.32], [0.45, 0.20]]) {
      await clickAt(svg.x + svg.w * fx, svg.y + svg.h * fy); await sleep(300);
    }
    await sleep(800);
  }
  const st4 = await state();
  const masks = (st4.clipSample && st4.clipSample[0] && st4.clipSample[0].masks) || [];
  const shapes = masks.map(m => m.type + ':' + m.shape);
  const maskOk = ovalBtn && rectBtn && penMaskBtn && shapes.includes('oval:ellipse') && shapes.includes('rectangle:rect') && shapes.some(s => s.startsWith('custom:')) && !shapes.some(s => /object/i.test(s));
  const shot4 = await shot('INT-04-masks');
  await step('INT-04-MASKS', 'Create Oval, Rectangle, Polygon masks via real UI; AI mask excluded', maskOk, s0, { ovalBtn, rectBtn, penMaskBtn, shapes, svg: !!svg, screenshots: [shot4] });

  console.log('=== 5. CURVE panel via real UI ===');
  s0 = errors.length;
  await clickTextReal('Curve'); await sleep(900);
  const cb = await rectOf('[role="combobox"]');
  let optionPicked = false;
  if (cb) { await clickAt(cb.cx, cb.cy); await sleep(500); optionPicked = await js(`(()=>{const o=[...document.querySelectorAll('[role="option"]')].find(x=>/opacity/i.test(x.textContent||''));if(o){o.click();return true}return false})()`); await sleep(700); }
  const handle = await js(`(()=>{const h=document.querySelector('g[data-handle][role="slider"]');if(!h)return null;const c=h.querySelector('circle');const b=c.getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2,label:h.getAttribute('aria-label')}})()`);
  let applyEnabled = false;
  if (handle) { await drag(handle.x, handle.y, handle.x + 26, handle.y - 22); await sleep(500); applyEnabled = await js(`(()=>{const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='Apply');return b?!b.disabled:false})()`); await js(`(()=>{const b=[...document.querySelectorAll('button')].find(x=>x.textContent.trim()==='Apply');if(b&&!b.disabled)b.click();return true})()`); await sleep(600); }
  const curveOk = !!cb && optionPicked && !!handle && applyEnabled;
  const shot5 = await shot('INT-05-curve');
  await step('INT-05-CURVE', 'Select Opacity and drag a bezier handle in Curve panel via real UI', curveOk, s0, { cb: !!cb, optionPicked, handle, applyEnabled, screenshots: [shot5] });

  console.log('=== 6. EXPORT via integrated Tauri IPC ===');
  s0 = errors.length;
  const outPath = path.join(EXPORTS, 'integrated_export.mp4').replace(/\\/g, '/');
  const jobId = await js(`(async()=>{const inv=window.__TAURI_INTERNALS__.invoke;return await inv('octavius_export_start',{outputPath:${JSON.stringify(outPath)},assetDir:'',fps:30,width:1280,height:720,container:'',codec:'',audioCodec:'',quality:'',rangeInMs:0,rangeOutMs:10000,config:null});})()`);
  console.log('EXPORT JOB', jobId);
  const outFile = path.join(EXPORTS, 'integrated_export.mp4');
  let stable = null, lastSize = -1, stableTicks = 0;
  const t0 = Date.now();
  while (Date.now() - t0 < 240000) {
    await sleep(2000);
    const sz = fs.existsSync(outFile) ? fs.statSync(outFile).size : 0;
    if (sz > 0 && sz === lastSize) { stableTicks++; if (stableTicks >= 3) { stable = sz; break; } } else { stableTicks = 0; lastSize = sz; }
  }
  const shellTail = fs.existsSync(shellLog) ? fs.readFileSync(shellLog, 'utf8').replace(/\0/g,'').split('\n').slice(-80).join('\n') : '';
  let sha = null, ffprobeObj = null;
  if (stable) {
    sha = crypto.createHash('sha256').update(fs.readFileSync(outFile)).digest('hex').toUpperCase();
    try {
      const { execFileSync } = await import('node:child_process');
      const txt = execFileSync('C:\\ffmpeg\\ffmpeg-8.1.2-essentials_build\\bin\\ffprobe.exe', ['-v','error','-show_entries','format=duration,size:stream=codec_name,width,height,nb_frames','-of','json', outFile], { encoding:'utf8', timeout:30000 });
      try { ffprobeObj = JSON.parse(txt); } catch { ffprobeObj = txt; }
    } catch (e) { ffprobeObj = 'FFPROBE_ERROR: ' + e.message; }
  }
  const exportOk = !!jobId && stable !== null && stable > 0;
  const shot6 = await shot('INT-06-export');
  await step('INT-06-EXPORT', 'Export 10s work area through integrated octavius_export_start (Tauri IPC)', exportOk, s0, { jobId, output: outPath.replace(/\//g,'\\'), bytes: stable, sha256: sha, ffprobe: ffprobeObj, shellLogTail: shellTail.slice(-4000), screenshots: [shot6] });

  console.log('=== SUMMARY ===');
  for (const f of fs.readdirSync(STEPS).filter(f => f.startsWith('INT-')).sort()) {
    const s = JSON.parse(fs.readFileSync(path.join(STEPS, f), 'utf8'));
    console.log(`${s.step_id} ${s.result} errors=${s.console_errors.length}`);
  }
  ws.close();
}
main().catch(e => { console.error('DRIVER FAILED:', e); if (ws) ws.close(); process.exit(1); });
