import fs from 'node:fs';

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

  const domInfo = await evaluate(`(() => {
    const res = {};
    res.timelineContent = !!document.querySelector('[data-timeline-content]');
    res.timelineSelector = document.querySelector('[data-timeline-content]') ? '[data-timeline-content]' : (document.querySelector('[data-panel-id="timeline"]') ? '[data-panel-id="timeline"]' : null);
    res.tracks = Array.from(document.querySelectorAll('[data-track-id]')).map(el => el.getAttribute('data-track-id'));
    res.trackElementsCount = document.querySelectorAll('[data-track-id]').length;
    res.buttons = Array.from(document.querySelectorAll('button')).map(b => ({
      title: b.getAttribute('title') || b.getAttribute('aria-label') || b.innerText.trim(),
      dataTestId: b.getAttribute('data-testid')
    })).filter(b => b.title);
    res.tools = Array.from(document.querySelectorAll('[data-tool], [data-testid*="tool"]')).map(el => el.getAttribute('data-tool') || el.getAttribute('data-testid'));
    res.panels = Array.from(document.querySelectorAll('[data-panel-id]')).map(el => el.getAttribute('data-panel-id'));
    res.hasAddTrack = !!document.querySelector('button[title*="Add Track"], button[aria-label*="Add Track"], [data-testid*="add-track"]');
    res.currentProjectKeys = Object.keys(JSON.parse(localStorage.getItem('acs_project_v1') || '{}'));
    return res;
  })()`);

  console.log('DOM Probe Result:', JSON.stringify(domInfo, null, 2));
  ws.close();
}

main().catch(err => {
  console.error('Probe error:', err);
  process.exit(1);
});
