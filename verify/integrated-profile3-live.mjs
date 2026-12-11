// Clean-session B profile (3 decoders + effect, t=20000, 20s) with deltas.
import fs from 'node:fs';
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
const perf = () => invoke('octavius_perf_snapshot');
const click = async (x, y) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
};
const key = async (keyText, code, vk) => {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: keyText, code, windowsVirtualKeyCode: vk });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: keyText, code, windowsVirtualKeyCode: vk });
};
const num = (s, k) => (typeof s?.[k] === 'number' ? s[k] : 0);
await send('Runtime.enable');
await sleep(6000); // boot settle + workload hydrate
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await invoke('octavius_playback_seek', { timeMs: 20000, origin: 'cleanB' });
await sleep(600);
const pm = await js(`(() => {
  const labels = [...document.querySelectorAll('div, span')].find(e => (e.innerText||'').trim() === 'Program Monitor');
  let el = labels;
  for (let i = 0; i < 4 && el?.parentElement; i++) el = el.parentElement;
  if (!el) return null;
  const b = el.getBoundingClientRect();
  return { x: b.x + b.width/2, y: b.y + b.height/2 };
})()`);
if (pm) { await click(pm.x, pm.y); await sleep(450); }
const a = await perf();
const t0 = Date.now();
await key(' ', 'Space', 32);
await sleep(3000);
const mid = await perf();
console.log('MID3s pubDelta=', num(mid, 'ring.published') - num(a, 'ring.published'), 'renderTotalUsDelta=', num(mid, 'diag.render_total_us') - num(a, 'diag.render_total_us'));
await sleep(17000);
const b = await perf();
const dur = (Date.now() - t0) / 1000;
const dPub = num(b, 'ring.published') - num(a, 'ring.published');
const dRenderUs = num(b, 'diag.render_total_us') - num(a, 'diag.render_total_us');
const dDone = num(b, 'diag.render_completed') - num(a, 'diag.render_completed');
console.log('CLEAN_B', JSON.stringify({
  measuredFps: Math.round((dPub / dur) * 10) / 10,
  framesPublished: dPub, renderCompleted: dDone,
  renderAvgUsPerFrame: dDone > 0 ? Math.round(dRenderUs / dDone) : null,
  decodeP50: b?.['render.scene.decode.p50'], effectsP50: b?.['render.scene.effects.p50'],
  compositeP50: b?.['render.scene.composite.p50'], readbackP50: b?.['render.scene.readback.p50'],
  frameTotalP50: b?.['render.frame.total.p50'], queueP50: b?.['render.frame.queue.p50'],
  raster: `${b?.['render.raster.width.p50']}x${b?.['render.raster.height.p50']}`,
  gstPushed: num(b, 'diag.gst.frames_pushed') - num(a, 'diag.gst.frames_pushed'),
  gstConsumed: num(b, 'diag.gst.frames_consumed') - num(a, 'diag.gst.frames_consumed'),
  respawns: b?.['decode.stream.respawns'],
}));
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
ws.close();
