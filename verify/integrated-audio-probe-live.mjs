// Probe: UI play path (click Program Monitor, Space) — does audio engage?
const CDP = 'http://127.0.0.1:9222';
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
const click = async (x, y) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
};
const key = async (keyText, code, vk) => {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: keyText, code, windowsVirtualKeyCode: vk });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: keyText, code, windowsVirtualKeyCode: vk });
};
await send('Runtime.enable');
await sleep(1000);
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await sleep(400);
await invoke('octavius_playback_seek', { timeMs: 15000, origin: 'audio-probe' });
await sleep(500);

// Click Program Monitor canvas center (surface ownership), then Space.
const pm = await js(`(() => {
  const labels = [...document.querySelectorAll('div, span')].find(e => (e.innerText||'').trim() === 'Program Monitor');
  let el = labels;
  for (let i = 0; i < 4 && el?.parentElement; i++) el = el.parentElement;
  if (!el) return null;
  const b = el.getBoundingClientRect();
  return { x: b.x + b.width/2, y: b.y + b.height/2 };
})()`);
console.log('PM', JSON.stringify(pm));
if (pm) { await click(pm.x, pm.y); await sleep(600); }
await key(' ', 'Space', 32);
for (let i = 0; i < 6; i++) {
  const s = await invoke('octavius_perf_snapshot');
  const tr = await invoke('octavius_playback_get_transport').catch(() => null);
  console.log(`t+${i * 2}s pub=${s?.['ring.published']} playing=${tr?.playing} audioPlaying=${s?.['audio.playing']} audioPh=${s?.['audio.playhead_ms']} driftUs=${s?.['av.drift_abs_us']} master=${s?.['av.audio_master']} prep=${s?.['audio.prep_ready']}/${s?.['audio.prep_total']} failed=${s?.['audio.prep_failed']}`);
  await sleep(2000);
}
await key(' ', 'Space', 32);
await sleep(500);
ws.close();
