// Embedded UI verification: tauri:// URL, full UI, playback, /api probe.
const CDP = 'http://127.0.0.1:9222';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const targets0 = await (await fetch(`${CDP}/json`)).json();
console.log('TARGETS', JSON.stringify(targets0.map((t) => ({ type: t.type, url: t.url, title: t.title }))));
const page = targets0.find((t) => t.type === 'page' && t.url !== 'about:blank') || targets0.find((t) => t.type === 'page');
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
const num = (s, k) => (typeof s?.[k] === 'number' ? s[k] : 0);
await send('Runtime.enable');
// Poll settle: full UI when bodyLen > 1000 (max ~50s).
let ui = null;
for (let i = 0; i < 25; i++) {
  ui = await js(`(() => ({
    title: document.title, url: location.href,
    bodyLen: document.body ? document.body.innerText.length : 0,
    head: document.body ? document.body.innerText.slice(0, 160).replace(/\\n/g, ' | ') : '',
  }))()`).catch(() => null);
  if (ui && ui.bodyLen > 1000) break;
  await sleep(2000);
}
console.log('UI', JSON.stringify(ui));
const api = await js(`(async () => {
  try {
    const r = await fetch('/api/health');
    return { status: r.status, ok: r.ok };
  } catch (e) { return { error: String(e).slice(0, 120) }; }
})()`).catch((e) => ({ evalError: String(e).slice(0, 160) }));
console.log('API_PROBE', JSON.stringify(api));
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await invoke('octavius_playback_seek', { timeMs: 20000, origin: 'embedded-verify' });
await sleep(600);
const pm = await js(`(() => {
  const labels = [...document.querySelectorAll('div, span')].find(e => (e.innerText||'').trim() === 'Program Monitor');
  let el = labels;
  for (let i = 0; i < 4 && el?.parentElement; i++) el = el.parentElement;
  if (!el) return null;
  const b = el.getBoundingClientRect();
  return { x: b.x + b.width/2, y: b.y + b.height/2 };
})()`);
console.log('PM', JSON.stringify(pm));
if (pm) {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: pm.x, y: pm.y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: pm.x, y: pm.y, button: 'left', clickCount: 1 });
  await sleep(450);
}
const a = await perf();
const t0 = Date.now();
await send('Input.dispatchKeyEvent', { type: 'keyDown', key: ' ', code: 'Space', windowsVirtualKeyCode: 32 });
await send('Input.dispatchKeyEvent', { type: 'keyUp', key: ' ', code: 'Space', windowsVirtualKeyCode: 32 });
await sleep(10000);
const b = await perf();
const dur = (Date.now() - t0) / 1000;
const dPub = num(b, 'ring.published') - num(a, 'ring.published');
console.log('EMBEDDED_B', JSON.stringify({
  measuredFps10s: Math.round((dPub / dur) * 10) / 10, framesPublished: dPub,
  providers: b?.['decode.stream.providers'], durationMs: b?.['content.duration_ms'],
  raster: `${b?.['render.raster.width.p50']}x${b?.['render.raster.height.p50']}`,
  audioPlaying: b?.['audio.playing'], prepReady: b?.['audio.prep_ready'],
}));
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
ws.close();
console.log('EMBEDDED_VERIFY_DONE');
