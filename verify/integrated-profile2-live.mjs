// P0 delta profiles: per-window cumulative-counter deltas per condition.
// A t=2000 1dec | B t=20000 3dec+fx | C t=20000 fx OFF | D t=45000 2dec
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
const click = async (x, y) => {
  await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
  await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
};
const key = async (keyText, code, vk) => {
  await send('Input.dispatchKeyEvent', { type: 'keyDown', key: keyText, code, windowsVirtualKeyCode: vk });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', key: keyText, code, windowsVirtualKeyCode: vk });
};
async function uiPlay() {
  const pm = await js(`(() => {
    const labels = [...document.querySelectorAll('div, span')].find(e => (e.innerText||'').trim() === 'Program Monitor');
    let el = labels;
    for (let i = 0; i < 4 && el?.parentElement; i++) el = el.parentElement;
    if (!el) return null;
    const b = el.getBoundingClientRect();
    return { x: b.x + b.width/2, y: b.y + b.height/2 };
  })()`);
  if (pm) { await click(pm.x, pm.y); await sleep(450); }
  await key(' ', 'Space', 32);
}
const pause = async () => { try { await invoke('octavius_playback_pause'); } catch {} };
const toggleEffect = (enabled) => invoke('octavius_dispatch', {
  command: { type: 'TOGGLE_EFFECT', payload: { clipId: 'wC1', effectId: 'wfx1', enabled } },
}).catch((e) => `ERR ${String(e).slice(0, 120)}`);
const num = (s, k) => (typeof s?.[k] === 'number' ? s[k] : 0);

async function profile(name, seekMs, setup) {
  await pause();
  await sleep(400);
  await invoke('octavius_playback_seek', { timeMs: seekMs, origin: 'delta-' + name });
  if (setup) await setup();
  await sleep(400);
  const a = await perf();
  const t0 = Date.now();
  await uiPlay();
  await sleep(20000);
  const b = await perf();
  const dur = (Date.now() - t0) / 1000;
  await pause();
  await sleep(500);
  const dPub = num(b, 'ring.published') - num(a, 'ring.published');
  const dRenderUs = num(b, 'diag.render_total_us') - num(a, 'diag.render_total_us');
  const dConsumed = num(b, 'diag.render_completed') - num(a, 'diag.render_completed');
  const row = {
    condition: name, seekMs,
    measuredFps: Math.round((dPub / dur) * 10) / 10,
    framesPublished: dPub,
    renderCompleted: dConsumed,
    renderAvgUsPerFrame: dConsumed > 0 ? Math.round(dRenderUs / dConsumed) : null,
    decodeHitDelta: num(b, 'diag.decode_hit') - num(a, 'diag.decode_hit'),
    decodeMissDelta: num(b, 'diag.decode_miss') - num(a, 'diag.decode_miss'),
    gstPushedDelta: num(b, 'diag.gst.frames_pushed') - num(a, 'diag.gst.frames_pushed'),
    gstConsumedDelta: num(b, 'diag.gst.frames_consumed') - num(a, 'diag.gst.frames_consumed'),
    deliveryTakesDelta: num(b, 'diag.delivery_takes') - num(a, 'diag.delivery_takes'),
    snapshotBuildDeltaUs: num(b, 'render.snapshot.build') - num(a, 'render.snapshot.build'),
    sceneDecodeP50us: b?.['render.scene.decode.p50'] ?? null,
    sceneEffectsP50us: b?.['render.scene.effects.p50'] ?? null,
    sceneCompositeP50us: b?.['render.scene.composite.p50'] ?? null,
    sceneReadbackP50us: b?.['render.scene.readback.p50'] ?? null,
    frameTotalP50us: b?.['render.frame.total.p50'] ?? null,
    raster: `${b?.['render.raster.width.p50']}x${b?.['render.raster.height.p50']}`,
  };
  console.log('PROFILE', JSON.stringify(row));
  return row;
}

await send('Runtime.enable');
await sleep(3000);
try { await pause(); } catch {}
const results = [];
results.push(await profile('A_1dec', 2000));
results.push(await profile('B_3dec_fx', 20000));
results.push(await profile('C_3dec_nofx', 20000, async () => console.log('TOGGLE_OFF', await toggleEffect(false))));
results.push(await profile('D_2dec', 45000, async () => console.log('TOGGLE_ON', await toggleEffect(true))));
fs.writeFileSync(path.join(OUT, 'profiles-delta.json'), JSON.stringify(results, null, 2));
console.log('DELTA_PROFILES_DONE');
ws.close();
