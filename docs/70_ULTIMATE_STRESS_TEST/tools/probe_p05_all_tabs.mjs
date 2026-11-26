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

  const results = {};

  // 1. Transitions tab
  await evaluate(`(() => {
    const b = Array.from(document.querySelectorAll('button')).find(el => (el.textContent || '').trim() === 'Transitions');
    if (b) b.click();
  })()`);
  await new Promise(r => setTimeout(r, 600));
  results.transitions = await evaluate(`(() => {
    const items = Array.from(document.querySelectorAll('button, [role="button"]')).filter(b => (b.innerText || '').includes('Apply') || (b.className || '').includes('transition'));
    const cards = Array.from(document.querySelectorAll('.cursor-pointer, [data-transition-id]')).map(el => el.innerText.split('\\n')[0]);
    return { count: cards.length, sample: cards.slice(0, 10) };
  })()`);

  // 2. Keyframes tab
  await evaluate(`(() => {
    const b = Array.from(document.querySelectorAll('button')).find(el => (el.textContent || '').trim() === 'Keyframes');
    if (b) b.click();
  })()`);
  await new Promise(r => setTimeout(r, 600));
  results.keyframes = await evaluate(`(() => {
    const rows = Array.from(document.querySelectorAll('[data-kf-row], .keyframe-row, [data-property]')).map(el => el.getAttribute('data-kf-row') || el.innerText.split('\\n')[0]);
    return { rowsCount: rows.length, rows: rows.slice(0, 10) };
  })()`);

  // 3. Curve tab
  await evaluate(`(() => {
    const b = Array.from(document.querySelectorAll('button')).find(el => (el.textContent || '').trim() === 'Curve');
    if (b) b.click();
  })()`);
  await new Promise(r => setTimeout(r, 600));
  results.curve = await evaluate(`(() => {
    const selects = Array.from(document.querySelectorAll('select, [role="combobox"]')).map(s => s.innerText || s.value);
    const btns = Array.from(document.querySelectorAll('button')).map(b => b.innerText || b.getAttribute('title')).filter(Boolean);
    return { selects, btns: btns.slice(0, 15) };
  })()`);

  // 4. Text tab
  await evaluate(`(() => {
    const b = Array.from(document.querySelectorAll('button')).find(el => (el.textContent || '').trim() === 'Text');
    if (b) b.click();
  })()`);
  await new Promise(r => setTimeout(r, 600));
  results.text = await evaluate(`(() => {
    const items = Array.from(document.querySelectorAll('button, [role="listitem"]')).map(el => el.innerText || el.getAttribute('title')).filter(Boolean);
    return { count: items.length, sample: items.slice(0, 15) };
  })()`);

  // 5. Subtitle tab
  await evaluate(`(() => {
    const b = Array.from(document.querySelectorAll('button')).find(el => (el.textContent || '').trim() === 'Subtitle');
    if (b) b.click();
  })()`);
  await new Promise(r => setTimeout(r, 600));
  results.subtitle = await evaluate(`(() => {
    const btns = Array.from(document.querySelectorAll('button')).map(b => b.innerText || b.getAttribute('title')).filter(Boolean);
    return { btnsCount: btns.length, sample: btns.slice(0, 15) };
  })()`);

  console.log('All Tabs Probe:', JSON.stringify(results, null, 2));
  ws.close();
}

main().catch(console.error);
