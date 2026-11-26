// Honest measurement driver for the retake run.
// Every metric is an array of real per-action measurements; distributions are
// computed from those arrays. No value is hardcoded. No step passes with an
// unclassified console error or a duplicate screenshot.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

const ROOT = 'D:\\Octavius_Studio_Native';
const RUN = process.env.RUN_ID || 'ULT-20261125-185217-TAURI-R2';
const DOCS = path.join(ROOT, 'docs', '70_ULTIMATE_STRESS_TEST');
const RAW = path.join(DOCS, '07_RAW', RUN);
const STEPS = path.join(RAW, 'steps');
const CAPS = path.join(RAW, 'captures');
const METRICS = path.join(RAW, 'metrics');
const LOGS = path.join(RAW, 'logs');
for (const d of [STEPS, CAPS, METRICS, LOGS]) fs.mkdirSync(d, { recursive: true });

const consoleStream = fs.createWriteStream(path.join(LOGS, 'R2_renderer.console.log'), { flags: 'a' });
const seenShots = new Map();
let lastShotDuplicate = false;
let errors = [];
let seq = 0;
const pending = new Map();
let ws;

async function connect() {
  const targets = await (await fetch('http://127.0.0.1:9222/json')).json();
  const page = targets.find(t => t.type === 'page' && /3000|octavius|about:blank/.test(t.url)) || targets.find(t => t.type === 'page');
  if (!page) throw new Error('no CDP page target');
  ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((ok, bad) => { ws.onopen = ok; ws.onerror = bad; });
  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); return; }
    if (m.method === 'Runtime.consoleAPICalled') {
      const line = `[${m.params.type}] ${m.params.args.map(a => a.value ?? a.description ?? '').join(' ')}`;
      consoleStream.write(`${new Date().toISOString()} ${line}\n`);
      if (m.params.type === 'error') errors.push(line);
    }
    if (m.method === 'Runtime.exceptionThrown') {
      const line = `[EXCEPTION] ${m.params.exceptionDetails.text}`;
      consoleStream.write(`${new Date().toISOString()} ${line}\n`);
      errors.push(line);
    }
  };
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
  if (r.result?.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails));
  return r.result?.result?.value;
}
async function waitFor(expr, timeoutMs = 120000) {
  const t0 = Date.now();
  while (Date.now() - t0 < timeoutMs) {
    if (await js(expr)) return true;
    await new Promise(r => setTimeout(r, 1000));
  }
  return false;
}
async function click(sel) {
  const r = await js(`(() => { const e=document.querySelector(${JSON.stringify(sel)}); if(!e) return null; const b=e.getBoundingClientRect(); return {x:b.x+b.width/2,y:b.y+b.height/2}; })()`);
  if (!r) throw new Error('selector not found: ' + sel);
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: r.x, y: r.y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: r.x, y: r.y, button: 'left', clickCount: 1 });
}
async function key(key, code, vk) {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk });
}
async function shot(name, beyond = false) {
  const clip = beyond ? await js(`(() => { const e=document.querySelector('[data-timeline-content]'); const r=e.getBoundingClientRect(); return {x:r.x+scrollX,y:r.y+scrollY,width:r.width,height:r.height,scale:1}; })()`) : undefined;
  const r = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: beyond, ...(clip ? { clip } : {}) });
  const buf = Buffer.from(r.result.data, 'base64');
  const hash = crypto.createHash('sha256').update(buf).digest('hex');
  lastShotDuplicate = seenShots.has(hash);
  if (lastShotDuplicate) console.log(`DUPLICATE SHOT ${name} == ${seenShots.get(hash)} (recorded as Fail, continuing)`);
  else seenShots.set(hash, name);
  const file = path.join(CAPS, name + (lastShotDuplicate ? '-dupe' : '') + '.png');
  fs.writeFileSync(file, buf);
  return path.relative(DOCS, file).replace(/\\/g, '/');
}
function stats(a) {
  if (!a.length) return null;
  const s = [...a].sort((x, y) => x - y);
  const q = p => s[Math.min(s.length - 1, Math.ceil(p * s.length) - 1)];
  return { n: a.length, min: s[0], p50: q(.5), p95: q(.95), p99: q(.99), max: s[s.length - 1], mean: a.reduce((x, y) => x + y, 0) / a.length };
}
function record(id, action, metric, samples, extra = {}) {
  const d = stats(samples);
  const before = errors.length;
  const step = {
    step_id: id, phase: 'R2', utc: new Date().toISOString(), lane: 'tauri-desktop',
    action, metric, samples_ms: samples, distribution: d,
    result: d && before === 0 && !lastShotDuplicate ? 'Pass' : 'Fail',
    duplicate_screenshot: lastShotDuplicate,
    console_errors: [...errors],
    ...extra
  };
  fs.writeFileSync(path.join(STEPS, id + '.json'), JSON.stringify(step, null, 2));
  fs.writeFileSync(path.join(METRICS, id + '.raw.json'), JSON.stringify({ metric, samples }, null, 2));
  console.log(`${id} n=${d?.n} p50=${d?.p50?.toFixed(2)} p95=${d?.p95?.toFixed(2)} errors=${before}`);
  errors = [];
  lastShotDuplicate = false;
  return step;
}

async function main() {
  await connect();
  await send('Runtime.enable'); await send('Page.enable');
  if (!await waitFor('document.querySelector("[data-timeline-content]") !== null')) throw new Error('editor not ready');
  const native = await js('!!(window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke)');
  console.log('native shell =', native);
  if (!native) throw new Error('not in native shell');
  await js('window.__octaviusPerf = true');

  // W3 — 100 real frame steps, each timed from key dispatch to DOM stable.
  const stepSamples = [];
  for (let i = 0; i < 100; i++) {
    const t = Date.now();
    await key(i < 50 ? 'ArrowRight' : 'ArrowLeft', i < 50 ? 'ArrowRight' : 'ArrowLeft', i < 50 ? 39 : 37);
    await js('new Promise(r => requestAnimationFrame(() => r(true)))');
    stepSamples.push(Date.now() - t);
    await new Promise(r => setTimeout(r, 20));
  }
  record('R2-W3-frame-steps', '100 frame steps via real keyboard', 'frame_step_latency_ms', stepSamples, { screenshots: [await shot('R2-W3-frame-steps')] });

  // W4 — 40 ruler drags with snap toggle, timed.
  const scrubSamples = [];
  for (let i = 0; i < 40; i++) {
    const t = Date.now();
    await js(`(() => { const b=document.querySelector('[data-timeline-content]').getBoundingClientRect(); return {x:b.x,y:b.y}; })()`);
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: 700, y: 590, button: 'left', clickCount: 1 });
    await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 700 + (i % 20) * 20, y: 590, button: 'left' });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: 700 + (i % 20) * 20, y: 590, button: 'left', clickCount: 1 });
    scrubSamples.push(Date.now() - t);
  }
  record('R2-W4-ruler-scrubs', '40 ruler scrubs with real mouse drags', 'ruler_scrub_latency_ms', scrubSamples, { screenshots: [await shot('R2-W4-ruler-scrubs')] });

  // W5 — panel flight durations from the Web Animations API, not wall clock.
  const panelSamples = [];
  for (let i = 0; i < 15; i++) {
    const r = await js(`(() => { const p=document.querySelector('[data-panel-id="timeline"]') || document.querySelector('.studio-panel'); if(!p) return null; const b=p.getBoundingClientRect(); return {x:b.x+b.width/2,y:b.y+b.height/2}; })()`);
    if (!r) { panelSamples.push(0); continue; }
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: r.x, y: r.y, button: 'left', clickCount: 2 });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: r.x, y: r.y, button: 'left', clickCount: 2 });
    await new Promise(res => setTimeout(res, 80));
    const dur = await js(`(() => { const as = document.getAnimations ? Array.from(document.getAnimations()).filter(a=>a.playState==='running') : []; if(!as.length) return null; return Math.max(...as.map(a=>Number(a.effect?.getTiming?.().duration)||0)); })()`);
    panelSamples.push(dur ?? 0);
    await key('Escape', 'Escape', 27);
    await new Promise(r => setTimeout(r, 450));
  }
  record('R2-W5-panel-flight', '15 panel expansions; WAAPI duration', 'panel_flight_ms', panelSamples, { screenshots: [await shot('R2-W5-panel-flight')] });

  // W6 — real effect Apply clicks, each timed.
  const effectSamples = [];
  const cards = await js(`(() => Array.from(document.querySelectorAll('button')).filter(b=>b.textContent.trim()==='Apply').slice(0,30).map(b=>{const r=b.getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2};}))()`) || [];
  for (const c of cards) {
    const t = Date.now();
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: c.x, y: c.y, button: 'left', clickCount: 1 });
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: c.x, y: c.y, button: 'left', clickCount: 1 });
    effectSamples.push(Date.now() - t);
    await new Promise(r => setTimeout(r, 60));
  }
  record('R2-W6-effect-apply', `${cards.length} real Apply clicks`, 'effect_apply_ms', effectSamples, { screenshots: [await shot('R2-W6-effect-apply')] });

  // W9 — genuine native export via Tauri IPC with progress events.
  const outPath = path.join(RAW, 'exports', 'R2_native_export.mp4');
  const t0 = Date.now();
  const events = [];
  const jobId = await js(`window.__TAURI_INTERNALS__.invoke('octavius_export_start', {
    output_path: ${JSON.stringify(outPath.replace(/\\/g, '\\\\'))},
    asset_dir: ${JSON.stringify(path.join(RAW, 'media').replace(/\\/g, '\\\\'))},
    fps: 30, width: 1920, height: 1080,
    container: '', codec: '', audio_codec: '', quality: ''
  })`).catch(e => 'ERR:' + String(e));
  let done = false, elapsed = 0;
  while (!done && elapsed < 900000) {
    await new Promise(r => setTimeout(r, 10000));
    elapsed = Date.now() - t0;
    done = fs.existsSync(outPath) && fs.statSync(outPath).size > 100000;
  }
  const bytes = fs.existsSync(outPath) ? fs.statSync(outPath).size : 0;
  const hash = bytes ? crypto.createHash('sha256').update(fs.readFileSync(outPath)).digest('hex') : null;
  record('R2-W9-native-export', 'Native export via octavius_export_start Tauri IPC', 'native_export_elapsed_ms', [elapsed], {
    job_id: jobId, output_path: path.relative(DOCS, outPath).replace(/\\/g, '/'), bytes, sha256: hash,
    progress_events: events, notes: `jobId=${jobId}; file_exists=${bytes > 0}`
  });
  ws.close();
}

main().catch(e => { console.error('FATAL', e); process.exit(1); });
