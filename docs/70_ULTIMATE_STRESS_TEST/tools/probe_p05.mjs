async function main() {
  const res = await fetch('http://127.0.0.1:9222/json');
  const targets = await res.json();
  const pageTarget = targets.find(t => t.type === 'page' && (t.url.includes('3000') || t.url.includes('about:blank'))) || targets[0];

  const ws = new WebSocket(pageTarget.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = reject;
  });

  let seq = 0;
  const pending = new Map();
  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) {
      pending.get(m.id).resolve(m);
      pending.delete(m.id);
    }
  };

  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++seq;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
  });

  const evaluate = async (expr) => {
    const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
    return r.result?.result?.value;
  };

  // Click "Effects" tab
  await evaluate(`(() => {
    const b = Array.from(document.querySelectorAll('button')).find(el => (el.textContent || '').trim() === 'Effects' || el.getAttribute('title') === 'Effects');
    if (b) b.click();
  })()`);
  await new Promise(r => setTimeout(r, 600));

  const effectsInfo = await evaluate(`(() => {
    const items = Array.from(document.querySelectorAll('[data-effect-id], [data-effect-kind], .effect-item, [data-panel-id="effects"] button, [data-panel-id="effects"] [role="listitem"]')).map(el => ({
      text: el.textContent?.trim(),
      id: el.getAttribute('data-effect-id') || el.getAttribute('data-effect-kind')
    }));
    const applyButtons = Array.from(document.querySelectorAll('button')).filter(b => (b.textContent || '').includes('Apply')).map(b => b.textContent?.trim());
    const tabs = Array.from(document.querySelectorAll('[role="tab"], button')).filter(b => ['Effects', 'Transitions', 'Keyframes', 'Curve', 'Text', 'Captions', 'Subtitle'].includes(b.textContent?.trim())).map(b => b.textContent?.trim());
    return {
      itemCount: items.length,
      sampleItems: items.slice(0, 10),
      applyButtonsCount: applyButtons.length,
      tabs
    };
  })()`);

  console.log('Effects Tab Probe:', JSON.stringify(effectsInfo, null, 2));
  ws.close();
}

main().catch(err => {
  console.error(err);
  process.exit(1);
});
