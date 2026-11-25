// Drives a simulated real 30-minute editing session against the deployed React
// build through raw CDP. Usage: node run-session.mjs [run-id]
// Outputs: runs/<run-id>/{SESSION.log,summary.json,events.ndjson,console.ndjson,
//   steps/*.json,shots/*.png}
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { openPage, sleep, writeJson, appendLog, waitForSelector, SITE } from './cdp-client.mjs';
import { INJECT_30M } from './fixture-30min.mjs';
import { INJECT_30M_REAL } from './fixture-30min-real.mjs';
import { HELPERS, ACTIONS } from './actions.mjs';

const FIXTURE_KIND = process.env.BEHAVIORAL_FIXTURE === 'synthetic' ? 'synthetic' : 'real';
const INJECT = FIXTURE_KIND === 'real' ? INJECT_30M_REAL : INJECT_30M;

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const BEHAVIORAL = path.resolve(__dirname, '..');
const RUN = process.argv[2] || 'R30M-' + new Date().toISOString().replace(/[:.]/g, '-');
const RUN_DIR = path.join(BEHAVIORAL, 'runs', RUN);
const SHOTS = path.join(RUN_DIR, 'shots');
const STEPS = path.join(RUN_DIR, 'steps');
fs.mkdirSync(SHOTS, { recursive: true });
fs.mkdirSync(STEPS, { recursive: true });
const LOG = path.join(RUN_DIR, 'SESSION.log');
const t0 = Date.now();
const stamp = () => new Date().toISOString();
const log = (line) => { console.log(line); appendLog(LOG, stamp() + ' | ' + line); };

const page = await openPage({ width: 1600, height: 900 });
const { send, evaluate, screenshot, events, close } = page;
const stepIndex = [];
let stepNo = 0;

async function snap() {
  try { return await evaluate('window.__SNAP()'); }
  catch (e) { return { error: String(e).slice(0, 500) }; }
}

async function shot(name) {
  const file = await screenshot(SHOTS, name);
  log(`SHOT ${name} -> ${path.relative(BEHAVIORAL, file)}`);
}

async function record(id, result, extra = {}) {
  const no = String(++stepNo).padStart(2, '0');
  const entry = { no, id, at: stamp(), durationMs: Date.now() - (extra.started || t0),
    result, snapshot: await snap(), ...extra };
  delete entry.started;
  writeJson(path.join(STEPS, `${no}_${id}.json`), entry);
  stepIndex.push({ no, id, file: `steps/${no}_${id}.json`, durationMs: entry.durationMs });
  log(`STEP ${no} ${id} ok=${result?.ok !== false} keys=${Object.keys(result || {}).slice(0, 12).join(',')}`);
  return entry;
}

async function evalStep(id, action, { shotName } = {}) {
  const started = Date.now();
  const expression = typeof action === 'string' && action.startsWith('async')
    ? `(${action})()` : action;
  const result = await evaluate(expression);
  if (shotName) await shot(shotName);
  await record(id, result, { started });
}

async function mouseStep(id, { selector = '[data-panel-id="timeline"]', xFrac = 0.75, yFrac = 0.03 } = {}) {
  const started = Date.now();
  const r = await evaluate(`window.__R(document.querySelector(${JSON.stringify(selector)}))`, false);
  if (!r) throw new Error(`mouseStep target missing: ${selector}`);
  const x = r.x + r.w * xFrac, y = r.y + Math.max(6, r.h * yFrac);
  for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
    await send('Input.dispatchMouseEvent', { type, x, y, button: 'left',
      buttons: type === 'mousePressed' ? 1 : 0, clickCount: 1 });
  }
  await sleep(250);
  await record(id, { dispatched: ['mouseMoved', 'mousePressed', 'mouseReleased'], x, y, target: selector });
}

async function keyStep(id, { key, code, vk }) {
  const started = Date.now();
  const base = { key, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk };
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...base });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...base });
  await sleep(300);
  await record(id, { dispatched: ['keyDown', 'keyUp'], key, code });
}

async function fileStep(id, file, shotName, selector = 'input[type="file"]') {
  const started = Date.now();
  const doc = await send('DOM.getDocument');
  const target = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector });
  if (!target.result?.nodeId) {
    await record(id, { ok: false, reason: `no ${selector} found` }, { started });
    return;
  }
  await send('DOM.setFileInputFiles', { files: [file], nodeId: target.result.nodeId });
  await sleep(1800);
  await record(id, { ok: true, selector, file, nodeId: target.result.nodeId });
  if (shotName) await shot(shotName);
}

async function expansionStep() {
  const started = Date.now();
  const samples = [];
  const probe = `(() => { const p = document.querySelector('[data-panel-id="timeline"]'); return {
    rect: window.__R(p), flight: p && p.getAttribute('data-expand-flight'),
    cls: p ? String(p.className || '').slice(0, 180) : null,
    scrim: window.__R(document.querySelector('[data-expand-flight],[data-scrim],.panel-scrim')),
    anims: window.__ANIM() }; })()`;
  await evaluate(`window.__DBL(document.querySelector('[data-panel-id="timeline"]'))`, false);
  samples.push({ label: 'dispatch', t: Date.now() - started, ...(await evaluate(probe, false)) });
  let waited = 0;
  for (const [label, ms, shotName] of [
    ['120ms', 120, '07_expand_120ms'], ['260ms', 140, '08_expand_260ms'],
    ['420ms', 160, '09_expand_420ms'], ['650ms', 230, '10_expand_650ms'],
  ]) {
    await sleep(ms); waited += ms;
    samples.push({ label, t: Date.now() - started, ...(await evaluate(probe, false)) });
    if (shotName) await shot(shotName);
  }
  await record('expand_timeline', { ok: true, samples, waitedMs: waited }, { started });
}

try {
  // Stale editor tabs from earlier atlas work autosave their in-memory project
  // every 800 ms and overwrite our injected fixture. Close them before running.
  const liveTabs = await (await fetch('http://127.0.0.1:9222/json/list')).json();
  for (const t of liveTabs.filter((x) => x.url && x.url.startsWith(SITE))) {
    await fetch(`http://127.0.0.1:9222/json/close/${t.id}`);
    log(`CLOSED stale tab ${t.id}`);
  }
  await sleep(500);
  log(`RUN ${RUN} started; viewport 1600x900`);
  await send('Performance.enable');
  const perfStart = (await send('Performance.getMetrics')).result.metrics;
  await send('Page.navigate', { url: SITE });
  await sleep(2200);
  const inject = await evaluate(INJECT);
  writeJson(path.join(RUN_DIR, 'fixture.json'), inject);
  log(`FIXTURE ${JSON.stringify(inject)}`);
  await send('Page.reload', { ignoreCache: true });
  const readyMs = await waitForSelector(page, '[data-panel-id="timeline"]', 45000);
  await sleep(1800);
  await evaluate(HELPERS, false);
  log(`READY timeline mounted in ${readyMs}ms; helpers installed`);

  await shot('01_baseline');
  await evalStep('baseline', ACTIONS.baseline);
  await evalStep('timeline_dataset', ACTIONS.timeline_dataset, { shotName: '02_timeline_dataset' });
  await evalStep('play_pause', ACTIONS.play_pause, { shotName: '03_play_pause' });
  await fileStep('add_media', path.resolve(__dirname, '../../../../verify/parity/media/clip.mp4'), '04_after_add_video');
  await fileStep('add_audio', path.resolve(__dirname, '../../../../apps/editor-ui/out/__behavioral/media/tone_60s.wav'), '04b_after_add_audio');
  await fileStep('add_still', path.resolve(__dirname, '../../../../apps/editor-ui/out/__behavioral/media/still_banner.png'), '04c_after_add_still');
  await mouseStep('seek_75pct', { xFrac: 0.75, yFrac: 0.02 });
  await shot('05_seek_75pct');
  await evalStep('select_clip', ACTIONS.select_clip);
  await expansionStep();
  await keyStep('collapse_escape', { key: 'Escape', code: 'Escape', vk: 27 });
  await shot('11_after_collapse');
  await evalStep('tab_tour', ACTIONS.tab_tour, { shotName: '12_tab_tour' });
  await evalStep('context_menu', ACTIONS.context_menu, { shotName: '13_context_menu' });
  await keyStep('dismiss_menu', { key: 'Escape', code: 'Escape', vk: 27 });
  await evalStep('effect_toggle', ACTIONS.effect_toggle);
  await evalStep('subtitle_edit', ACTIONS.subtitle_edit);
  await evalStep('transition_apply', ACTIONS.transition_apply);
  await keyStep('split_s', { key: 's', code: 'KeyS', vk: 83 });
  await evalStep('stress_40_seeks', ACTIONS.stress, { shotName: '14_after_stress' });
  await evalStep('final', ACTIONS.final, { shotName: '15_final' });

  const perfEnd = (await send('Performance.getMetrics')).result.metrics;
  const diff = {};
  for (const m of perfEnd) {
    const prev = perfStart.find((x) => x.name === m.name);
    if (prev) diff[m.name] = +(m.value - prev.value).toFixed(3);
  }
  const consoleEvents = events.filter((e) => ['Runtime.consoleAPICalled', 'Runtime.exceptionThrown', 'Log.entryAdded'].includes(e.method));
  fs.writeFileSync(path.join(RUN_DIR, 'events.ndjson'), events.map((e) => JSON.stringify(e)).join('\n') + '\n');
  fs.writeFileSync(path.join(RUN_DIR, 'console.ndjson'), consoleEvents.map((e) => JSON.stringify(e)).join('\n') + '\n');
  writeJson(path.join(RUN_DIR, 'summary.json'), {
    run: RUN, startedAt: new Date(t0).toISOString(), finishedAt: stamp(),
    elapsedMs: Date.now() - t0, fixtureKind: FIXTURE_KIND, fixture: inject, stepIndex,
    readyMs, perfDelta: diff, cdpEvents: events.length, consoleEvents: consoleEvents.length,
    exceptions: consoleEvents.filter((e) => e.method === 'Runtime.exceptionThrown').length,
  });
  log(`DONE ${RUN} elapsedMs=${Date.now() - t0} steps=${stepNo} consoleEvents=${consoleEvents.length}`);
} catch (e) {
  log(`ERROR ${String(e).slice(0, 1500)}`);
  writeJson(path.join(RUN_DIR, 'error.json'), { error: String(e), at: stamp(), stepIndex });
  process.exitCode = 1;
} finally {
  await close();
}
