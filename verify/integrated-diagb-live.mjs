// B profile with streaming diagnosis armed: decode.stream.* stall split.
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
const num = (s, k) => (typeof s?.[k] === 'number' ? s[k] : 0);
await send('Runtime.enable');
await sleep(1500);
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await invoke('octavius_preview_decode_diagnosis', { enabled: true });
await invoke('octavius_playback_seek', { timeMs: 20000, origin: 'diagB' });
await sleep(500);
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
await send('Input.dispatchKeyEvent', { type: 'keyDown', key: ' ', code: 'Space', windowsVirtualKeyCode: 32 });
await send('Input.dispatchKeyEvent', { type: 'keyUp', key: ' ', code: 'Space', windowsVirtualKeyCode: 32 });
await sleep(20000);
const b = await perf();
const dur = (Date.now() - t0) / 1000;
const d = (k) => num(b, k) - num(a, k);
console.log('DIAG_B', JSON.stringify({
  measuredFps: Math.round(((num(b, 'ring.published') - num(a, 'ring.published')) / dur) * 10) / 10,
  streamCalls: d('decode.stream.calls'),
  cacheHits: d('decode.stream.cache_hits'),
  covered: d('decode.stream.covered'),
  respawns: d('decode.stream.respawns'),
  timeouts: d('decode.stream.timeouts'),
  fallbacks: d('decode.stream.fallbacks'),
  waitUs: d('decode.stream.wait_us'),
  spawnUs: d('decode.stream.spawn_us'),
  killUs: d('decode.stream.kill_us'),
  maxTotalUs: b?.['decode.stream.max_total_us'],
  renderAvgUs: (() => { const dc = num(b, 'diag.render_completed') - num(a, 'diag.render_completed'); return dc > 0 ? Math.round((num(b, 'diag.render_total_us') - num(a, 'diag.render_total_us')) / dc) : null; })(),
  decodeP50: b?.['render.scene.decode.p50'],
  effectsP50: b?.['render.scene.effects.p50'],
  compositeP50: b?.['render.scene.composite.p50'],
}));
try { await js(`window.__TAURI_INTERNALS__.invoke('octavius_playback_pause')`); } catch {}
await invoke('octavius_preview_decode_diagnosis', { enabled: false }).catch(() => {});
ws.close();
