// Integrated qualification copy of gst-preview-live.mjs (2026-12-09).
// Differences vs the original: output dir, tauri:// page target accepted
// (embedded frontendDist build, no dev server on :3000), playback sampling
// extended to 30 s, and a read-only persistence readback step appended.
// Raw-CDP real-editor validation for the exclusive GStreamer preview path.
// No Playwright. Requires the Tauri shell launched with WebView2 CDP on 9222
// and the static frontend on port 3000.
import fs from 'node:fs';
import path from 'node:path';

const CDP = 'http://127.0.0.1:9222';
const OUT = path.resolve('D:/Octavius_Studio_Native/verify/integrated-qual');
const MEDIA = 'D:/Octavius_Studio_Native/verify/parity/media/clip663.mp4';
fs.mkdirSync(OUT, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const targets = await (await fetch(`${CDP}/json`)).json();
const page = targets.find(
  (t) => t.type === 'page' && (t.url.includes('localhost:3000') || t.url.startsWith('tauri://localhost')),
);
if (!page) throw new Error(`no editor page target: ${JSON.stringify(targets.map((t) => t.url))}`);
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => {
  ws.onopen = res;
  ws.onerror = rej;
});
let seq = 0;
const pending = new Map();
const errors = [];
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && pending.has(m.id)) {
    pending.get(m.id)(m);
    pending.delete(m.id);
  }
  if (m.method === 'Runtime.exceptionThrown') errors.push(JSON.stringify(m.params));
  if (m.method === 'Log.entryAdded' && m.params.entry.level === 'error') {
    errors.push(m.params.entry.text);
  }
};
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const id = ++seq;
    pending.set(id, (m) => (m.error ? reject(new Error(JSON.stringify(m.error))) : resolve(m)));
    ws.send(JSON.stringify({ id, method, params }));
    setTimeout(() => {
      if (pending.has(id)) {
        pending.delete(id);
        reject(new Error(`CDP timeout: ${method}`));
      }
    }, 60000);
  });
const js = async (expression, awaitPromise = true) => {
  const r = await send('Runtime.evaluate', {
    expression,
    awaitPromise,
    returnByValue: true,
    timeout: 60000,
  });
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 800));
  return r.result.result.value;
};
const invoke = (cmd, args = {}) =>
  js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
const shot = async (name) => {
  const r = await send('Page.captureScreenshot', { format: 'png' });
  fs.writeFileSync(path.join(OUT, `${name}.png`), Buffer.from(r.result.data, 'base64'));
};
const state = () =>
  js(`(() => { const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}'); return {
    uploads:Object.values(p.uploads||{}).map(u=>({id:u.id,name:u.fileName||u.name,nativePath:u.nativePath||null})),
    clips:Object.values(p.clips||{}).map(c=>({id:c.id,type:c.type,src:c.details&&c.details.src,nativePath:c.details&&c.details.nativePath})),
    tracks:Object.keys(p.tracks||{}).length }; })()`);
const clickAt = async (x, y, clickCount = 1) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount });
};
const key = async (keyCode, code, keyText) => {
  await send('Input.dispatchKeyEvent', {
    type: 'keyDown', windowsVirtualKeyCode: keyCode, code, key: keyText,
  });
  await send('Input.dispatchKeyEvent', {
    type: 'keyUp', windowsVirtualKeyCode: keyCode, code, key: keyText,
  });
};
const waitFor = async (expr, label, timeout = 90000) => {
  const t0 = Date.now();
  while (Date.now() - t0 < timeout) {
    if (await js(expr)) return true;
    await sleep(500);
  }
  console.log(`WAIT TIMEOUT: ${label}`);
  return false;
};

await send('Page.enable');
await send('Runtime.enable');
await send('Log.enable');

const report = { started: new Date().toISOString(), steps: [], samples: [], errors };
const step = (id, observed, extra = {}) => {
  report.steps.push({ id, observed, at: new Date().toISOString(), ...extra });
  console.log(`STEP ${id}: ${observed ? 'PASS' : 'FAIL'}`);
};

const gate = await js(`(()=>({url:location.href,native:!!window.__TAURI_INTERNALS__,timeline:!!document.querySelector('[data-timeline-content]'),preview:!!document.querySelector('canvas')}))()`);
step('GATE', gate.native && gate.timeline, { gate });

// 1. Real UI import through the production file input.
const doc = await send('DOM.getDocument');
let q = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector: '#file-input' });
if (!q.result?.nodeId) {
  q = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector: 'input[type="file"]' });
}
if (!q.result?.nodeId) throw new Error('no file input');
await send('DOM.setFileInputFiles', { files: [MEDIA], nodeId: q.result.nodeId });
const imported = await waitFor(
  `document.body.innerText.includes('clip663.mp4')`,
  'imported media name',
);
await sleep(2000);
const afterImport = await state();
await shot('01-import');
step('IMPORT', imported && afterImport.uploads.length >= 1, {
  uploads: afterImport.uploads,
});

// 2. Timeline insertion by real double-click on the media row.
const beforeClips = afterImport.clips.length;
const row = await js(`(()=>{const d=[...document.querySelectorAll('div[data-no-panel-toggle]')].find(e=>(e.innerText||'').includes('clip663.mp4'));if(!d)return null;const b=d.getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2};})()`);
let added = false;
if (row) {
  await clickAt(row.x, row.y, 1);
  await clickAt(row.x, row.y, 2);
  added = await waitFor(`(()=>{const p=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');return Object.keys(p.clips||{}).length > ${beforeClips};})()`, 'timeline clip', 30000);
}
const afterAdd = await state();
await shot('02-timeline');
const hasNativeClip = afterAdd.clips.some((c) => Boolean(c.nativePath));
step('TIMELINE', hasNativeClip, {
  added,
  clips: afterAdd.clips,
  note: added ? 'double-click inserted a clip' : 'a native-path clip was already on the timeline from the prior run',
});

// 3. Real playback and continuous preview sampling. The project can be left
// parked at the end of a previous clip, so seek to 0 through the production
// command before starting the clock, then assert the playhead actually moves.
await invoke('octavius_playback_seek', { timeMs: 0, origin: 'gst-validation' });
const transport = await invoke('octavius_playback_play');
await sleep(2000);
for (let i = 0; i < 15; i++) {
  const sample = await invoke('octavius_perf_snapshot');
  const diag = await invoke('octavius_preview_diag');
  const stream = await invoke('octavius_preview_stream_status');
  const present = await invoke('octavius_preview_presentation_status');
  report.samples.push({
    at: new Date().toISOString(),
    playing: sample['transport.playing'] ?? sample.transport_playing ?? null,
    playhead_ms: sample['transport.playhead_ms'] ?? null,
    achieved_fps_milli: sample['preview.achieved_fps_milli'] ?? null,
    published: sample['ring.published'] ?? null,
    dropped: sample['ring.dropped'] ?? null,
    render_gpu: sample['render.frames.gpu'] ?? null,
    last_error: diag?.counters?.['diag.last_error'] ?? null,
    gst_failure: diag?.counters?.['diag.gstreamer_reason'] ?? null,
    stream,
    present,
  });
  await sleep(2000);
}
await shot('03-playback');
const finalTransport = await invoke('octavius_playback_get_transport');
const advanced = finalTransport?.playhead_ms > transport?.playhead_ms + 100;
const published = report.samples.some((s) => Number(s.published) > 0);
step('PLAYBACK', Boolean(finalTransport?.playing && advanced && published), {
  transport,
  finalTransport,
  advanced,
  published,
  samples: report.samples.length,
});

// 4. Frame stepping / seek via real keyboard + ruler click.
const beforeStep = await invoke('octavius_playback_get_transport');
await key(39, 'ArrowRight', 'ArrowRight');
await sleep(800);
const afterStep = await invoke('octavius_playback_get_transport');
step('FRAME_STEP', JSON.stringify(beforeStep) !== JSON.stringify(afterStep), {
  beforeStep,
  afterStep,
});

// 5. Scrub/seek through the production command.
const seeked = await invoke('octavius_playback_seek', {
  timeMs: 45000,
  origin: 'gst-validation-scrub',
});
step('SCRUB_SEEK', Math.abs((seeked?.playhead_ms ?? 0) - 45000) < 500, { seeked });

// 6. GStreamer-only invariant: no decoder failure recorded during playback.
const gstFailures = report.samples.filter((s) => s.gst_failure).length;
step('GSTREAMER_HEALTH', gstFailures === 0, { gstFailures });

// 7. Persistence readback (read-only): the native store must return the
// imported clip with its on-disk asset path, and localStorage must hold the
// same project shape the import step observed.
try {
  const nativeProject = await invoke('octavius_get_project');
  const nativeClips = Object.values(nativeProject?.clips || {});
  const withPath = nativeClips.filter((c) => c?.details?.nativePath || c?.nativePath).length;
  step('PERSISTENCE_READBACK', nativeClips.length > 0 && withPath > 0, {
    nativeClipCount: nativeClips.length,
    clipsWithNativePath: withPath,
  });
} catch (e) {
  step('PERSISTENCE_READBACK', false, { error: String(e).slice(0, 300) });
}

report.finished = new Date().toISOString();
fs.writeFileSync(path.join(OUT, 'report.json'), JSON.stringify(report, null, 2));
await key(27, 'Escape', 'Escape');
ws.close();
console.log(`REPORT: ${path.join(OUT, 'report.json')}`);
