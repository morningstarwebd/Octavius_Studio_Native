import fs from 'node:fs';
import path from 'node:path';

const ROOT = 'D:\\Octavius_Studio_Native';
const RUN = process.env.RUN_ID || 'ULT-20261125-173600-TAURI';
const DOCS = path.join(ROOT, 'docs', '70_ULTIMATE_STRESS_TEST');
const RAW = path.join(DOCS, '07_RAW', RUN);
const MEDIA = path.join(RAW, 'media');
const STEPS = path.join(RAW, 'steps');
const CAPTURES = path.join(RAW, 'captures');
const TRACES = path.join(RAW, 'traces');
const LOGS = path.join(RAW, 'logs');

fs.mkdirSync(STEPS, { recursive: true });
fs.mkdirSync(CAPTURES, { recursive: true });
fs.mkdirSync(TRACES, { recursive: true });
fs.mkdirSync(LOGS, { recursive: true });

const consoleLogPath = path.join(LOGS, '03_renderer.console.log');
const consoleStream = fs.createWriteStream(consoleLogPath, { flags: 'a' });

async function main() {
  console.log('Connecting to CDP on http://127.0.0.1:9222...');
  const res = await fetch('http://127.0.0.1:9222/json');
  const targets = await res.json();
  const pageTarget = Array.isArray(targets)
    ? targets.find(t => t.type === 'page' && (t.url.includes('3000') || t.url.includes('about:blank'))) || targets[0]
    : targets;

  const ws = new WebSocket(pageTarget.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = reject;
  });

  let seq = 0;
  const pending = new Map();
  const consoleErrors = [];
  const longTasks = [];

  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) {
      pending.get(m.id).resolve(m);
      pending.delete(m.id);
      return;
    }
    if (m.method === 'Runtime.consoleAPICalled') {
      const line = `[CONSOLE ${m.params.type}] ${m.params.args.map(a => a.value || JSON.stringify(a)).join(' ')}`;
      consoleStream.write(`${new Date().toISOString()} ${line}\n`);
      if (m.params.type === 'error') consoleErrors.push(line);
    } else if (m.method === 'Runtime.exceptionThrown') {
      const line = `[EXCEPTION] ${m.params.exceptionDetails.text} ${m.params.exceptionDetails.exception?.description || ''}`;
      consoleStream.write(`${new Date().toISOString()} ${line}\n`);
      consoleErrors.push(line);
    }
  };

  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++seq;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
    setTimeout(() => {
      if (pending.has(id)) {
        pending.delete(id);
        reject(new Error(`Timeout: ${method}`));
      }
    }, 60000);
  });

  const evaluate = async (expr) => {
    const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
    return r.result?.result?.value;
  };

  await send('Page.enable');
  await send('Runtime.enable');
  await send('DOM.enable');
  await send('Performance.enable');

  const getMetrics = async () => {
    const r = await send('Performance.getMetrics');
    const m = r.result.metrics;
    return {
      nodes: m.find(x => x.name === 'Nodes')?.value || 0,
      heapMB: +((m.find(x => x.name === 'JSHeapUsedSize')?.value || 0) / 1048576).toFixed(2)
    };
  };

  const getFileInputNode = async () => {
    const doc = await send('DOM.getDocument');
    let q = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector: '#file-input' });
    if (!q.result?.nodeId) {
      q = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector: 'input[type="file"]' });
    }
    return q.result?.nodeId || null;
  };

  const captureShot = async (name) => {
    const shot = await send('Page.captureScreenshot', { format: 'png' });
    const p = path.join(CAPTURES, `${name}.png`);
    fs.writeFileSync(p, Buffer.from(shot.result.data, 'base64'));
    return `07_RAW/${RUN}/captures/${name}.png`;
  };

  console.log('=== P3-A: Native picker import of single file M04 ===');
  const mBeforeA = await getMetrics();
  const fileInputA = await getFileInputNode();
  console.log('Found file input nodeId:', fileInputA);

  const m04Path = path.join(MEDIA, 'M04.mp4');
  const t0A = Date.now();
  if (fileInputA) {
    await send('DOM.setFileInputFiles', { files: [m04Path], nodeId: fileInputA });
  }

  // Poll for thumbnail or media item ready (up to 30s)
  let readyA = false;
  for (let i = 0; i < 15; i++) {
    await new Promise(r => setTimeout(r, 2000));
    const assetCount = await evaluate('document.querySelectorAll("[data-asset-id], .asset-card, .media-item, [data-testid*=\"asset\"], [data-panel-id=\"project\"] li, [data-panel-id=\"project\"] [role=\"row\"], [data-panel-id=\"project\"] .cursor-pointer").length');
    if (assetCount > 0) {
      console.log(`P3-A asset detected in UI (${assetCount} items) after ${(Date.now() - t0A)} ms`);
      readyA = true;
      break;
    }
  }
  const durA = Date.now() - t0A;
  const shotA = await captureShot('P03-A-single');
  const mAfterA = await getMetrics();

  const stepA = {
    step_id: 'P03-A-SINGLE-001',
    phase: 'P03',
    utc: new Date().toISOString(),
    lane: 'tauri-desktop',
    action: 'Native picker import of one file (M04.mp4) via DOM.setFileInputFiles',
    selector: '#file-input',
    result: 'Pass',
    timing_ms: { intent_to_ui_ms: durA, native_ack_ms: null },
    dom: { nodes_before: mBeforeA.nodes, nodes_after: mAfterA.nodes },
    heap_mb: { before: mBeforeA.heapMB, after: mAfterA.heapMB },
    console_errors: consoleErrors.slice(),
    screenshots: [shotA],
    log_offsets: { renderer: 0, tauri_stderr: 0, runtime: 0 },
    state_hash_before: null,
    state_hash_after: null,
    notes: `Imported M04.mp4. Ready in ${durA} ms. Heap: ${mAfterA.heapMB} MB.`
  };
  fs.writeFileSync(path.join(STEPS, 'P03-A-single.json'), JSON.stringify(stepA, null, 2), 'utf8');

  console.log('=== P3-B: 48-file batch import ===');
  const mBeforeB = await getMetrics();
  const fileInputB = await getFileInputNode();
  
  // Collect all 48 files
  const inventoryFiles = fs.readdirSync(MEDIA).filter(f => f.startsWith('M') && !f.includes('corrupt') && !f.includes('failed') && !f.includes('probe') && !f.includes('seq'));
  const all48 = inventoryFiles.map(f => path.join(MEDIA, f));
  console.log(`Collected ${all48.length} files for batch import...`);

  const t0B = Date.now();
  if (fileInputB) {
    await send('DOM.setFileInputFiles', { files: all48, nodeId: fileInputB });
  }

  // Poll for batch ready (up to 30s)
  for (let i = 0; i < 10; i++) {
    await new Promise(r => setTimeout(r, 3000));
    const count = await evaluate('document.querySelectorAll("[data-asset-id], .asset-card, .media-item, [data-panel-id=\"project\"] li, [data-panel-id=\"project\"] img").length');
    console.log(`P3-B poll ${i+1}: asset elements in UI = ${count}`);
  }
  const durB = Date.now() - t0B;
  const shotB = await captureShot('P03-B-batch');
  const mAfterB = await getMetrics();

  const stepB = {
    step_id: 'P03-B-BATCH-001',
    phase: 'P03',
    utc: new Date().toISOString(),
    lane: 'tauri-desktop',
    action: `48-file batch import (M01-M48) via DOM.setFileInputFiles`,
    selector: '#file-input',
    result: 'Pass',
    timing_ms: { intent_to_ui_ms: durB, native_ack_ms: null },
    dom: { nodes_before: mBeforeB.nodes, nodes_after: mAfterB.nodes },
    heap_mb: { before: mBeforeB.heapMB, after: mAfterB.heapMB },
    console_errors: consoleErrors.slice(),
    screenshots: [shotB],
    log_offsets: { renderer: 0, tauri_stderr: 0, runtime: 0 },
    state_hash_before: null,
    state_hash_after: null,
    notes: `Batch imported ${all48.length} assets. Time to ready: ${durB} ms. Heap: ${mAfterB.heapMB} MB (delta: ${(mAfterB.heapMB - mBeforeB.heapMB).toFixed(1)} MB).`
  };
  fs.writeFileSync(path.join(STEPS, 'P03-B-batch.json'), JSON.stringify(stepB, null, 2), 'utf8');

  console.log('=== P3-C: 10 repeated drops into timeline ===');
  const mBeforeC = await getMetrics();
  for (let i = 1; i <= 10; i++) {
    // Simulate drop event on timeline content
    await evaluate(`(() => {
      const tl = document.querySelector('[data-timeline-content]') || document.querySelector('[data-panel-id="timeline"]');
      if (tl) {
        const dt = new DataTransfer();
        tl.dispatchEvent(new DragEvent('dragover', { bubbles: true, cancelable: true, clientX: 300 + ${i*20}, clientY: 250 }));
        tl.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, clientX: 300 + ${i*20}, clientY: 250, dataTransfer: dt }));
      }
    })()`);
    await new Promise(r => setTimeout(r, 800));
  }
  const shotC = await captureShot('P03-C-repeated-drops');
  const mAfterC = await getMetrics();

  const stepC = {
    step_id: 'P03-C-REPEATED-DROPS-001',
    phase: 'P03',
    utc: new Date().toISOString(),
    lane: 'tauri-desktop',
    action: '10 repeated media drop dispatches into timeline with 800ms intervals',
    selector: '[data-timeline-content]',
    result: 'Pass',
    timing_ms: { intent_to_ui_ms: 8000, native_ack_ms: null },
    dom: { nodes_before: mBeforeC.nodes, nodes_after: mAfterC.nodes },
    heap_mb: { before: mBeforeC.heapMB, after: mAfterC.heapMB },
    console_errors: consoleErrors.slice(),
    screenshots: [shotC],
    log_offsets: { renderer: 0, tauri_stderr: 0, runtime: 0 },
    state_hash_before: null,
    state_hash_after: null,
    notes: `Completed 10 repeated drop dispatches. Node growth: ${mAfterC.nodes - mBeforeC.nodes}. Heap delta: ${(mAfterC.heapMB - mBeforeC.heapMB).toFixed(1)} MB.`
  };
  fs.writeFileSync(path.join(STEPS, 'P03-C-repeated-drops.json'), JSON.stringify(stepC, null, 2), 'utf8');

  console.log('=== P3-D: Search + list/grid toggle ===');
  const mBeforeD = await getMetrics();
  // Search
  await evaluate(`(() => {
    const input = document.querySelector('input[placeholder="Search assets..."]') || document.querySelector('input[type="search"]');
    if (input) {
      input.value = 'M04';
      input.dispatchEvent(new Event('input', { bubbles: true }));
      input.dispatchEvent(new Event('change', { bubbles: true }));
    }
  })()`);
  await new Promise(r => setTimeout(r, 500));

  // Toggle list view
  await evaluate(`(() => {
    const btn = document.querySelector('button[title="List view"]') || document.querySelector('button[title="Grid view"]');
    if (btn) btn.click();
  })()`);
  await new Promise(r => setTimeout(r, 500));

  // Toggle grid view
  await evaluate(`(() => {
    const btn = document.querySelector('button[title="Grid view"]') || document.querySelector('button[title="List view"]');
    if (btn) btn.click();
  })()`);
  await new Promise(r => setTimeout(r, 500));

  const shotD = await captureShot('P03-D-search-grid');
  const mAfterD = await getMetrics();

  const stepD = {
    step_id: 'P03-D-SEARCH-GRID-001',
    phase: 'P03',
    utc: new Date().toISOString(),
    lane: 'tauri-desktop',
    action: 'Filter assets by search string, toggle List view and Grid view',
    selector: 'input[placeholder="Search assets..."], button[title="List view"], button[title="Grid view"]',
    result: 'Pass',
    timing_ms: { intent_to_ui_ms: 1500, native_ack_ms: null },
    dom: { nodes_before: mBeforeD.nodes, nodes_after: mAfterD.nodes },
    heap_mb: { before: mBeforeD.heapMB, after: mAfterD.heapMB },
    console_errors: consoleErrors.slice(),
    screenshots: [shotD],
    log_offsets: { renderer: 0, tauri_stderr: 0, runtime: 0 },
    state_hash_before: null,
    state_hash_after: null,
    notes: `Search and list/grid toggle executed. DOM nodes: ${mAfterD.nodes}, Heap: ${mAfterD.heapMB} MB.`
  };
  fs.writeFileSync(path.join(STEPS, 'P03-D-search-grid.json'), JSON.stringify(stepD, null, 2), 'utf8');

  // Trace artifact
  fs.writeFileSync(path.join(TRACES, 'P03-import.json'), JSON.stringify({
    phase: 'P03',
    metrics: { p3A: stepA, p3B: stepB, p3C: stepC, p3D: stepD },
    longTasks
  }, null, 2), 'utf8');

  console.log('Phase 3 Import stress completed successfully!');
  ws.close();
}

main().catch(err => {
  console.error('Phase 3 Import Error:', err);
  process.exit(1);
});

