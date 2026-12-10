// XP-2 runtime helper: wait for CDP, optionally ask the browser to close
// (clean shutdown path -> Tauri RunEvent::Exit).
const PORT = 9223;
const mode = process.argv[2] ?? 'wait';
async function list() {
  const r = await fetch(`http://127.0.0.1:${PORT}/json/list`);
  return r.json();
}
if (mode === 'wait') {
  for (let i = 0; i < 90; i++) {
    try { const t = await list(); if (t.length) { console.log('READY targets=' + t.length); process.exit(0); } } catch {}
    await new Promise((r) => setTimeout(r, 1000));
  }
  console.log('NOT_READY'); process.exit(1);
} else if (mode === 'winclose') {
  const targets = await list();
  const page = targets.find((t) => t.type === 'page');
  if (!page) { console.log('NO_PAGE'); process.exit(1); }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  let seq = 0; const pending = new Map();
  ws.onmessage = (ev) => { const m = JSON.parse(ev.data); if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); } };
  const send = (method, params = {}) => new Promise((resolve) => { const id = ++seq; pending.set(id, resolve); ws.send(JSON.stringify({ id, method, params })); });
  await send('Runtime.enable');
  const expr = `window.__TAURI_INTERNALS__.invoke('plugin:window|close', { label: 'main' }).then(()=>'closed', (e)=>'err:'+e)`;
  const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
  console.log('WINCLOSE_RESULT=' + JSON.stringify(r.result?.result?.value ?? r.result?.exceptionDetails ?? r));
  ws.close();
} else if (mode === 'close') {
  const targets = await list();
  const page = targets.find((t) => t.type === 'page');
  if (!page) { console.log('NO_PAGE'); process.exit(1); }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  ws.send(JSON.stringify({ id: 1, method: 'Browser.close', params: {} }));
  await new Promise((r) => setTimeout(r, 800));
  console.log('CLOSE_SENT');
  ws.close();
}
