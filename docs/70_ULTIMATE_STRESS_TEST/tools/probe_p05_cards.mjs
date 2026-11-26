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

  const info = await evaluate(`(() => {
    const buttons = Array.from(document.querySelectorAll('button')).filter(b => (b.textContent || '').includes('Apply')).map(b => {
      const parentCard = b.closest('div');
      return {
        cardText: parentCard ? parentCard.innerText.replace(/\\n/g, ' | ') : '',
        btnText: b.innerText
      };
    });
    return buttons;
  })()`);

  console.log('Apply buttons in Effects panel:', JSON.stringify(info, null, 2));
  ws.close();
}

main().catch(console.error);
