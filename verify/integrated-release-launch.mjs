// Release launch probe: UI load + representative playback workload (clean B, 20s).
const CDP = 'http://127.0.0.1:9222';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const targets = await (await fetch(`${CDP}/json`)).json();
console.log('TARGETS', JSON.stringify(targets.map((t) => ({ type: t.type, url: t.url }))));
const page = targets.find((t) => t.type === 'page');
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
await sleep(6000);
const ui = await js(`(() => ({
  title: document.title,
  url: location.href,
  bodyLen: document.body ? document.body.innerText.length : 0,
  bodyHead: document.body ? document.body.innerText.slice(0, 300).replace(/\\n/g, ' | ') : '',
  hasTauri: typeof window.__TAURI_INTERNALS__ === 'object' && window.__TAURI_INTERNALS__ !== null,
  panels: ['Project Media','Source Monitor','Timeline','Program Monitor'].map(n => document.body && document.body.innerText.includes(n)),
}))()`);
console.log('UI', JSON.stringify(ui));
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await invoke('octavius_playback_seek', { timeMs: 20000, origin: 'release-launch' });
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
await sleep(20000);
const b = await perf();
const dur = (Date.now() - t0) / 1000;
const dPub = num(b, 'ring.published') - num(a, 'ring.published');
const dDone = num(b, 'diag.render_completed') - num(a, 'diag.render_completed');
console.log('RELEASE_B', JSON.stringify({
  measuredFps: Math.round((dPub / dur) * 10) / 10,
  framesPublished: dPub, renderCompleted: dDone,
  renderAvgUs: dDone > 0 ? Math.round((num(b, 'diag.render_total_us') - num(a, 'diag.render_total_us')) / dDone) : null,
  fetchP50: b?.['render.scene.fetch.p50'], allocP50: b?.['render.scene.alloc.p50'], uploadP50: b?.['render.scene.upload.p50'],
  decodeP50: b?.['render.scene.decode.p50'], effectsP50: b?.['render.scene.effects.p50'],
  compositeP50: b?.['render.scene.composite.p50'], readbackP50: b?.['render.scene.readback.p50'],
  frameTotalP50: b?.['render.frame.total.p50'], queueP50: b?.['render.frame.queue.p50'],
  raster: `${b?.['render.raster.width.p50']}x${b?.['render.raster.height.p50']}`,
  backend: b?.['render.frames.gpu'], audioPlaying: b?.['audio.playing'], driftUs: b?.['av.drift_abs_us'],
  prepReady: b?.['audio.prep_ready'],
}));
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
ws.close();
console.log('RELEASE_PROBE_DONE');
