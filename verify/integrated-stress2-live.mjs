// Follow-up: audio path state, decode path, restart promotion, drift validity.
import fs from 'node:fs';
import path from 'node:path';
const CDP = 'http://127.0.0.1:9222';
const OUT = path.resolve('D:/Octavius_Studio_Native/verify/integrated-stress');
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
await send('Runtime.enable');
await sleep(1200);
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await sleep(400);

await invoke('octavius_playback_seek', { timeMs: 20000, origin: 'stress2' });
const p0 = await perf();
console.log('PRE_PLAY published=', p0?.['ring.published'], 'audio.playing=', p0?.['audio.playing'], 'prep_ready=', p0?.['audio.prep_ready'], 'prep_failed=', p0?.['audio.prep_failed'], 'prep_pending=', p0?.['audio.prep_pending']);
await invoke('octavius_playback_play');
for (let i = 0; i < 15; i++) {
  const s = await perf();
  const tr = await invoke('octavius_playback_get_transport').catch(() => null);
  console.log(`t+${i * 2}s pub=${s?.['ring.published']} fpsMilli=${s?.['preview.achieved_fps_milli']} playing=${tr?.playing} audioPlaying=${s?.['audio.playing']} audioPh=${s?.['audio.playhead_ms']} driftUs=${s?.['av.drift_abs_us']} master=${s?.['av.audio_master']} decodeHit=${s?.['diag.decode_hit']} streamFallbacks=${s?.['decode.stream.fallbacks']} prepReady=${s?.['audio.prep_ready']}/${s?.['audio.prep_total']} prepFailed=${s?.['audio.prep_failed']}`);
  await sleep(2000);
}
await invoke('octavius_playback_pause').catch(() => {});
await sleep(500);
const end = await perf();
console.log('END published=', end?.['ring.published'], 'clockUs=', end?.['diag.clock_playhead_us']);
ws.close();
