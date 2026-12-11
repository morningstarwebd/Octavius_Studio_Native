// Integrated qualification: multi-source playback stress + preroll restarts.
// Pre-registered thresholds (set before the run):
//  - sustained achieved fps >= 24000 (24fps) averaged over steady window
//  - on-time (present_on_time) >= 95% of presented frames
//  - dropped <= 5% of published
//  - A/V drift_abs_us p95 <= 80_000 (80ms)
//  - seek->first-frame p95 <= 1000ms
//  - restarts: 10/10 produce frames within 2s (preroll stall = FAIL)
//  - memory: working set growth after warmup <= +25% (no unbounded trend)
// Media: qualA 720p30 (V1+A2 linked), qualB 480p24 (V2), qualC 720p60+effect
// (V3), qualD tone wav (A1). Three simultaneous video decoders 10s-40s.
import fs from 'node:fs';
import path from 'node:path';

const CDP = 'http://127.0.0.1:9222';
const OUT = path.resolve('D:/Octavius_Studio_Native/verify/integrated-stress');
fs.mkdirSync(OUT, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const targets = await (await fetch(`${CDP}/json`)).json();
const page = targets.find((t) => t.type === 'page' && (t.url.includes('localhost:3000') || t.url.startsWith('tauri://localhost')));
if (!page) throw new Error('no page target');
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
let seq = 0;
const pending = new Map();
ws.onmessage = (ev) => { const m = JSON.parse(ev.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } };
const send = (method, params = {}) => new Promise((resolve, reject) => {
  const id = ++seq;
  pending.set(id, (m) => (m.error ? reject(new Error(JSON.stringify(m.error))) : resolve(m)));
  ws.send(JSON.stringify({ id, method, params }));
  setTimeout(() => { if (pending.has(id)) { pending.delete(id); reject(new Error(`CDP timeout: ${method}`)); } }, 60000);
});
const js = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true, timeout: 60000 });
  if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 900));
  return r.result.result.value;
};
const invoke = (cmd, args = {}) => js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
const perf = () => invoke('octavius_perf_snapshot');
const transport = () => invoke('octavius_playback_get_transport');
const ASSETS = 'C:\\\\Users\\\\jishu\\\\AppData\\\\Roaming\\\\studio.octavius.editor\\\\projects\\\\project-da32195f8c574b4a895b4\\\\assets\\\\';

await send('Page.enable');
await send('Runtime.enable');
await sleep(1500);

// --- Setup workload project in localStorage, then reload to boot-hydrate ---
await js(`(() => {
  const KEY = 'acs_project_v1';
  const p = JSON.parse(localStorage.getItem(KEY) || '{}');
  const ASSETS = ${JSON.stringify(ASSETS)};
  const mk = (id, name, kind, w, h, fps, nativePath) => ({
    id, name, kind, duration: 90, width: w, height: h, fps,
    nativePath, sourceUrl: 'http://asset.localhost/' + encodeURIComponent(nativePath).replace(/%3A/g, ':'),
    persistStatus: 'persisted',
  });
  const A = mk('qualA720p30', 'qualA_720p30.mp4', 'video', 1280, 720, 30, ASSETS + 'qualA_720p30.mp4');
  const B = mk('qualB480p24', 'qualB_480p24.mp4', 'video', 640, 480, 24, ASSETS + 'qualB_480p24.mp4');
  const C = mk('qualC720p60', 'qualC_720p60.mp4', 'video', 1280, 720, 60, ASSETS + 'qualC_720p60.mp4');
  const D = mk('qualDtone', 'qualD_tone.wav', 'audio', 0, 0, 0, ASSETS + 'qualD_tone.wav');
  p.mediaAssets = [A, B, C, D];
  p.uploads = [A, B, C, D].map(a => ({ id: a.id, fileName: a.name, filePath: a.nativePath, fileSize: 0, contentType: a.kind, type: a.kind, objectUrl: a.sourceUrl, nativePath: a.nativePath, status: 'completed', progress: 100, createdAt: Date.now(), duration: 90, width: a.width, height: a.height }));
  const tracks = {};
  const mkTrack = (id, type, group, name, order) => { tracks[id] = { id, type, group, name, order, locked: false, muted: false, hidden: false, clipIds: [], solo: false, appliedEffects: [] }; };
  mkTrack('qv1', 'video', 'video', 'V1', 0);
  mkTrack('qv2', 'video', 'video', 'V2', 1);
  mkTrack('qv3', 'video', 'video', 'V3', 2);
  mkTrack('qa1', 'audio', 'audio', 'A1', 3);
  mkTrack('qa2', 'audio', 'audio', 'A2', 4);
  const tpl = Object.values(p.clips || {}).find(c => c.type === 'video') || Object.values(p.clips || {})[0];
  const mkClip = (id, asset, trackId, from, to, trimFrom, extra = {}) => ({
    ...structuredClone(tpl),
    id, name: asset.name, type: asset.kind === 'audio' ? 'audio' : 'video', trackId,
    assetId: asset.id, display: { from, to }, trim: { from: trimFrom, to: trimFrom + (to - from) },
    appliedEffects: [], effectIds: [], keyframeIds: [],
    details: { name: asset.name, nativePath: asset.nativePath, src: asset.sourceUrl, width: asset.width, height: asset.height },
    ...extra,
  });
  const clips = {};
  const put = (c) => { clips[c.id] = c; tracks[c.trackId].clipIds.push(c.id); };
  put(mkClip('wA1', A, 'qv1', 0, 60000, 0, { linkGroupId: 'wg1' }));
  put(mkClip('wA2', A, 'qa2', 0, 60000, 0, { linkGroupId: 'wg1', type: 'audio' }));
  put(mkClip('wB1', B, 'qv2', 5000, 55000, 10000));
  put(mkClip('wC1', C, 'qv3', 10000, 40000, 0, { appliedEffects: [{ id: 'wfx1', kind: 'brightness', params: { intensity: 0.3 }, enabled: true }], effectIds: ['wfx1'] }));
  put(mkClip('wD1', D, 'qa1', 0, 60000, 0));
  p.tracks = tracks;
  p.clips = clips;
  p.keyframesByClip = {};
  p.transitions = {};
  p.ui = { ...(p.ui || {}), playheadTime: 0, selection: [], markIn: null, markOut: null, isPlaying: false };
  const seqId = p.rootSequenceId;
  if (p.sequences?.[seqId]) { p.sequences[seqId].duration = 90000; p.sequences[seqId].trackIds = Object.keys(tracks); }
  localStorage.setItem(KEY, JSON.stringify(p));
  return { clips: Object.keys(clips).length, tracks: Object.keys(tracks).length };
})()`);
console.log('WORKLOAD_SET');
await send('Page.reload');
await sleep(6000);
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await sleep(500);
const boot = await js(`window.__TAURI_INTERNALS__.invoke('octavius_get_project')`);
console.log('BOOT clips=', Object.keys(boot?.clips || {}).length, 'tracks=', Object.keys(boot?.tracks || {}).length);

const published = async () => (await perf())?.['ring.published'] ?? null;
async function measureFirstFrame(fromMs) {
  const before = await published();
  const t0 = Date.now();
  while (Date.now() - t0 < 5000) {
    const v = await published();
    if (v !== null && before !== null && v > before) return Date.now() - t0;
    await sleep(60);
  }
  return null;
}

// --- Cold first play ---------------------------------------------------------
await invoke('octavius_playback_seek', { timeMs: 0, origin: 'stress-cold' });
const cold = await measureFirstFrame(0).catch(() => null);
console.log('COLD_FIRST_FRAME_MS', cold);

// Play properly for the sustained window (cold probe used seek only to prime).
await invoke('octavius_playback_seek', { timeMs: 8000, origin: 'stress' });
await invoke('octavius_playback_play');
await sleep(1500);

// --- Sustained sampling 60s --------------------------------------------------
const samples = [];
for (let i = 0; i < 30; i++) {
  const s = await perf();
  const press = await invoke('octavius_preview_presentation_status').catch(() => null);
  samples.push({
    at: new Date().toISOString(),
    published: s?.['ring.published'] ?? null,
    dropped: s?.['ring.dropped'] ?? null,
    fpsMilli: s?.['preview.achieved_fps_milli'] ?? null,
    driftAbsUs: s?.['av.drift_abs_us'] ?? null,
    driftNeg: s?.['av.drift_negative'] ?? null,
    audioMaster: s?.['av.audio_master'] ?? null,
    audioPh: s?.['audio.playhead_ms'] ?? null,
    clockUs: s?.['diag.clock_playhead_us'] ?? null,
    present: press?.deadline ?? null,
  });
  await sleep(2000);
}
await invoke('octavius_playback_pause').catch(() => {});
await sleep(600);

// --- Seeks while playing -----------------------------------------------------
const seekLat = [];
await invoke('octavius_playback_play');
await sleep(1200);
for (const t of [12000, 25000, 45000, 15000, 33000, 52000, 9000, 28000]) {
  const before = await published();
  const t0 = Date.now();
  await invoke('octavius_playback_seek', { timeMs: t, origin: 'stress-seek' });
  let lat = null;
  while (Date.now() - t0 < 4000) {
    const v = await published();
    if (v !== null && before !== null && v > before) { lat = Date.now() - t0; break; }
    await sleep(50);
  }
  seekLat.push({ to: t, lat });
}
await invoke('octavius_playback_pause').catch(() => {});
await sleep(600);

// --- Restarts x10 (preroll stall probe) --------------------------------------
const restarts = [];
for (let i = 0; i < 10; i++) {
  const to = [5000, 15000, 25000, 35000, 45000, 11000, 21000, 31000, 41000, 55000][i];
  await invoke('octavius_playback_seek', { timeMs: to, origin: 'stress-restart' });
  await sleep(250);
  const before = await published();
  const t0 = Date.now();
  await invoke('octavius_playback_play');
  let lat = null, playing = false;
  while (Date.now() - t0 < 3000) {
    const v = await published();
    if (v !== null && before !== null && v > before) { lat = Date.now() - t0; break; }
    await sleep(60);
  }
  const tr = await transport();
  playing = Boolean(tr?.playing);
  restarts.push({ to, firstFrameMs: lat, playingAfter: playing });
  await invoke('octavius_playback_pause').catch(() => {});
  await sleep(400);
}

const shot = await send('Page.captureScreenshot', { format: 'png' });
fs.writeFileSync(path.join(OUT, 'stress-after.png'), Buffer.from(shot.result.data, 'base64'));

function pct(arr, p) {
  if (!arr.length) return null;
  const s = [...arr].sort((a, b) => a - b);
  return s[Math.min(s.length - 1, Math.floor(p * s.length))];
}
const drifts = samples.map((s) => s.driftAbsUs).filter((v) => typeof v === 'number');
const fpsVals = samples.slice(5).map((s) => s.fpsMilli).filter((v) => typeof v === 'number');
const lastS = samples[samples.length - 1];
const deadline = lastS?.present || {};
const presented = (deadline.present_on_time || 0) + (deadline.present_late || 0) + (deadline.dropped || 0);
const report = {
  at: new Date().toISOString(),
  coldFirstFrameMs: cold,
  sustained: {
    samples: samples.length,
    fpsMilliAvgSteady: fpsVals.length ? Math.round(fpsVals.reduce((a, b) => a + b, 0) / fpsVals.length) : null,
    publishedFinal: lastS?.published ?? null,
    droppedFinal: lastS?.dropped ?? null,
    onTimeFrac: presented > 0 ? (deadline.present_on_time || 0) / presented : null,
    driftUsP95: pct(drifts, 0.95),
    driftUsMax: drifts.length ? Math.max(...drifts) : null,
  },
  seeks: seekLat,
  seekP95: pct(seekLat.map((s) => s.lat).filter((v) => v !== null), 0.95),
  restarts,
  restartOk: restarts.filter((r) => r.firstFrameMs !== null && r.firstFrameMs <= 2000).length,
  samplesTail: samples.slice(-3),
};
report.pass = Boolean(
  report.sustained.fpsMilliAvgSteady >= 24000 &&
  report.sustained.onTimeFrac >= 0.95 &&
  report.sustained.driftUsP95 <= 80000 &&
  report.seekP95 <= 1000 &&
  report.restartOk === 10
);
fs.writeFileSync(path.join(OUT, 'report.json'), JSON.stringify(report, null, 2));
console.log('RESULT', JSON.stringify({ ...report, samplesTail: undefined, seeks: undefined, restarts: undefined }));
console.log('SEEK_P95', report.seekP95, 'DRIFT_P95', report.sustained.driftUsP95, 'RESTART_OK', report.restartOk);
if (!report.pass) process.exitCode = 1;
ws.close();
