// Authoritative full-session driver: real CDP mouse/keyboard/file interactions
// against a 30-minute real-media React project. Usage: node run-session-full.mjs [run-id]
// All artifacts are written to runs/<run-id>/. No Playwright; raw CDP only.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { openPage, sleep, writeJson, appendLog, waitForSelector, SITE } from './cdp-client.mjs';
import { INJECT_30M_REAL } from './fixture-30min-real.mjs';
import { HELPERS } from './actions.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const BEHAVIORAL = path.resolve(__dirname, '..');
const RUN = process.argv[2] || 'FULL-' + new Date().toISOString().replace(/[:.]/g, '-');
const DIR = path.join(BEHAVIORAL, 'runs', RUN);
const SHOTS = path.join(DIR, 'shots'), STEPS = path.join(DIR, 'steps');
fs.mkdirSync(SHOTS, { recursive: true }); fs.mkdirSync(STEPS, { recursive: true });
const LOG = path.join(DIR, 'SESSION.log');
const startedAt = Date.now();
const log = (s) => { console.log(s); appendLog(LOG, new Date().toISOString() + ' | ' + s); };
const page = await openPage({ width: 1600, height: 900 });
const { send, evaluate, screenshot, events, close } = page;
const index = []; let n = 0;
const ev = async (expr, awaitPromise = true) => evaluate(expr, awaitPromise);
const snap = async () => { try { return await ev('window.__SNAP()'); } catch (e) { return { error: String(e).slice(0, 400) }; } };
const shot = async (name) => { const f = await screenshot(SHOTS, name); log(`SHOT ${name}`); return f; };
async function record(id, result, started = startedAt, extra = {}) {
  const no = String(++n).padStart(2, '0');
  const entry = { no, id, at: new Date().toISOString(), durationMs: Date.now() - started,
    result, snapshot: await snap(), ...extra };
  writeJson(path.join(STEPS, `${no}_${id}.json`), entry);
  index.push({ no, id, file: `steps/${no}_${id}.json` });
  log(`STEP ${no} ${id} ${JSON.stringify(result).slice(0, 180)}`);
}
const rectOf = async (selector) => ev(`window.__R(document.querySelector(${JSON.stringify(selector)}))`, false);
async function mouse(type, x, y, button = 'left') {
  await send('Input.dispatchMouseEvent', { type, x, y, button,
    buttons: type === 'mousePressed' ? (button === 'right' ? 2 : 1) : 0, clickCount: 1 });
}
async function clickAt(x, y, button = 'left') {
  await mouse('mouseMoved', x, y, button); await mouse('mousePressed', x, y, button); await mouse('mouseReleased', x, y, button);
}
async function click(selector) {
  const r = await rectOf(selector);
  if (!r) return false;
  await clickAt(r.x + Math.min(12, r.w / 2), r.y + Math.min(12, r.h / 2));
  return true;
}
async function key(k, code, vk) {
  const b = { key: k, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk };
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...b });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...b });
}
async function file(selector, abs) {
  const doc = await send('DOM.getDocument');
  const q = await send('DOM.querySelector', { nodeId: doc.result.root.nodeId, selector });
  if (!q.result?.nodeId) return false;
  await send('DOM.setFileInputFiles', { files: [abs], nodeId: q.result.nodeId });
  return true;
}
const timecodes = () => ev(`[...document.querySelectorAll('*')].filter(e=>e.children.length===0 && /^\\d\\d:\\d\\d:\\d\\d:\\d\\d$/.test((e.textContent||'').trim())).map(e=>({text:e.textContent.trim(), cls:String(e.className||'').slice(0,80)}))`, false);
const visibleClip = () => ev(`(() => { const cs=[...document.querySelectorAll('[data-panel-id="timeline"] .clip')];
  const c=cs.find(e=>{const r=e.getBoundingClientRect();return r.width>4 && r.y>60 && r.y<860;}) || cs[0];
  return c ? { r:window.__R(c), idx:cs.indexOf(c), count:cs.length, style:c.getAttribute('style') } : null; })()`, false);

try {
  const tabs = await (await fetch('http://127.0.0.1:9222/json/list')).json();
  for (const t of tabs.filter((x) => x.url && x.url.startsWith(SITE))) await fetch(`http://127.0.0.1:9222/json/close/${t.id}`);
  await sleep(500);
  await send('Performance.enable');
  const perf0 = (await send('Performance.getMetrics')).result.metrics;
  await send('Page.navigate', { url: SITE }); await sleep(1200);
  const fixture = await ev(INJECT_30M_REAL);
  writeJson(path.join(DIR, 'fixture.json'), fixture);
  log(`FIXTURE ${JSON.stringify(fixture)}`);
  await send('Page.reload', { ignoreCache: true });
  const readyMs = await waitForSelector(page, '[data-panel-id="timeline"]', 45000);
  await sleep(2600);
  await ev(HELPERS, false);
  log(`READY ${readyMs}ms`);

  let t = Date.now(); await shot('01_baseline'); await record('baseline', { readyMs, fixture }, t);
  t = Date.now();
  const dataset = await ev(`(() => { const p=document.querySelector('[data-panel-id="timeline"]');
    return {panel:window.__R(p), clips:document.querySelectorAll('[data-panel-id="timeline"] .clip').length,
      lanes:document.querySelectorAll('[data-track-id]').length, buttons:p.querySelectorAll('button').length,
      first:[...p.querySelectorAll('.clip')].slice(0,5).map(e=>({r:window.__R(e),style:e.getAttribute('style')}))}; })()`, false);
  await shot('02_timeline'); await record('timeline_dataset', dataset, t);

  t = Date.now();
  const vc = await visibleClip();
  if (vc) await clickAt(vc.r.x + 12, vc.r.y + vc.r.h / 2);
  await sleep(350);
  await record('select_clip', { clip: vc, state: (await snap()).state }, t);

  t = Date.now();
  if (vc) { await clickAt(vc.r.x + 12, vc.r.y + vc.r.h / 2, 'left'); await sleep(50); await clickAt(vc.r.x + 12, vc.r.y + vc.r.h / 2, 'left'); }
  await sleep(900);
  const source = await ev(`({videos:[...document.querySelectorAll('video')].map(v=>({src:(v.currentSrc||v.src||'').slice(0,120),paused:v.paused,currentTime:v.currentTime,readyState:v.readyState})),
    sourceText:(document.querySelector('[data-panel-id="sourcePanel"]')||document.body).innerText.slice(0,300),
    timecodes:[...document.querySelectorAll('*')].filter(e=>e.children.length===0&&/^\\d\\d:\\d\\d:\\d\\d:\\d\\d$/.test((e.textContent||'').trim())).map(e=>e.textContent.trim())})`, false);
  await shot('03_source_double_click'); await record('source_double_click', { vc, ...source }, t);

  t = Date.now();
  const playSel = 'button[title="Play/Pause (Space)"]';
  const playBefore = await timecodes();
  const clickedPlay = await click(playSel);
  await sleep(500); const playMid = await timecodes();
  await sleep(700); const playLate = await timecodes();
  await click(playSel); await sleep(300); const playAfter = await timecodes();
  const vids = await ev(`[...document.querySelectorAll('video')].map(v=>({paused:v.paused,currentTime:v.currentTime,src:(v.currentSrc||v.src||'').slice(0,100)}))`, false);
  await shot('04_play_pause'); await record('play_pause', { selector: playSel, clickedPlay, playBefore, playMid, playLate, playAfter, videos: vids }, t);

  t = Date.now();
  for (let i = 0; i < 10; i++) await key('ArrowRight', 'ArrowRight', 39);
  await sleep(250);
  await record('seek_keyboard_10f', { timecodes: await timecodes() }, t);

  t = Date.now();
  const mediaDir = path.resolve(__dirname, '../../../../apps/editor-ui/out/__behavioral/media');
  const adds = {};
  adds.video = await file('input[type="file"]', path.resolve(mediaDir, 'loop_a_60s.mp4')); await sleep(1500);
  adds.audio = await file('input[type="file"]', path.resolve(mediaDir, 'tone_60s.wav')); await sleep(1500);
  adds.still = await file('input[type="file"]', path.resolve(mediaDir, 'still_banner.png')); await sleep(1500);
  await shot('05_real_file_import'); await record('real_file_import', { adds }, t);

  t = Date.now();
  // Real CDP clickCount:2 on the inner .studio-panel wrapper; synthetic
  // dblclick on the outer resizable shell does not trigger the handler.
  const flight = `(() => {
    const p = document.querySelector('[data-panel-id="timeline"] .studio-panel');
    const f = [...document.querySelectorAll('div')].find(e => {
      const c = getComputedStyle(e); return c.position === 'fixed' && c.zIndex === '9999'; });
    const scrim = [...document.querySelectorAll('div')].find(e => {
      const c = getComputedStyle(e); return c.position === 'fixed' && c.zIndex === '9998'; });
    const close = document.querySelector('[aria-label="Close expanded panel"]');
    return { wrapper: window.__R(p), wrapperCls: p ? String(p.className || '').slice(0, 180) : null,
      floating: window.__R(f), floatingCls: f ? String(f.className || '').slice(0, 200) : null,
      scrim: window.__R(scrim), scrimOpacity: scrim ? getComputedStyle(scrim).opacity : null,
      scrimBlur: scrim ? getComputedStyle(scrim).backdropFilter : null,
      close: window.__R(close), anims: window.__ANIM() }; })()`;
  const samples = [];
  const wrap = await rectOf('[data-panel-id="timeline"] .studio-panel');
  for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
    await send('Input.dispatchMouseEvent', { type, x: wrap.x + 40, y: wrap.y + 12,
      button: 'left', buttons: type === 'mousePressed' ? 1 : 0, clickCount: 2 });
  }
  samples.push({ label: 'dispatch', t: Date.now() - t, ...(await ev(flight, false)) });
  let w = 0;
  for (const [label, ms, name] of [['60ms', 60, '06_expand_60ms'], ['120ms', 60, '07_expand_120ms'],
    ['260ms', 140, '08_expand_260ms'], ['420ms', 160, '09_expand_420ms'], ['650ms', 230, '10_expand_650ms']]) {
    await sleep(ms); w += ms; samples.push({ label, t: Date.now() - t, ...(await ev(flight, false)) }); await shot(name);
  }
  await record('expand_timeline', { ok: true, target: '.studio-panel', clickCount: 2, samples, waitedMs: w }, t);
  t = Date.now(); await key('Escape', 'Escape', 27); await sleep(350);
  await shot('10_collapse'); await record('collapse_escape', { key: 'Escape' }, t);

  const tbtns = ['Effect Controls', 'Text', 'Subtitle', 'Keyframes', 'Curve', 'Transitions'];
  for (const label of tbtns) {
    t = Date.now();
    const found = await ev(`!!window.__T(${JSON.stringify(label)})`, false);
    await ev(`window.__CLK(window.__T(${JSON.stringify(label)}))`, false);
    await sleep(400);
    const s = await snap();
    await record('tab_' + label.toLowerCase().replace(/\s/g, '_'), { found,
      selectedTabs: s.tabs.filter(x => x.sel === 'true').map(x => x.t),
      anims: s.animations.length, dom: s.domNodes }, t);
  }
  await shot('11_tabs');

  t = Date.now();
  await ev(`window.__CLK(window.__T('Effect Controls'))`, false); await sleep(400);
  let boxes = await ev(`[...document.querySelectorAll('input[type="checkbox"]')].filter(e=>{const r=e.getBoundingClientRect();return r.width>0&&r.y<900;}).map(e=>{const r=e.getBoundingClientRect();return {x:r.x,y:r.y,w:r.width,h:r.height,checked:e.checked};})`, false);
  if (!boxes.length) {
    await ev(`window.__CLK(window.__T('Effects'))`, false); await sleep(450);
    boxes = await ev(`[...document.querySelectorAll('input[type="checkbox"]')].filter(e=>{const r=e.getBoundingClientRect();return r.width>0&&r.y<900;}).map(e=>{const r=e.getBoundingClientRect();return {x:r.x,y:r.y,w:r.width,h:r.height,checked:e.checked};})`, false);
  }
  if (boxes[0]) await clickAt(boxes[0].x + boxes[0].w / 2, boxes[0].y + boxes[0].h / 2);
  await sleep(350);
  await record('effect_toggle', { boxes: boxes.length, target: boxes[0] || null,
    after: await ev(`[...document.querySelectorAll('input[type="checkbox"]')].map(e=>e.checked)`, false) }, t);

  t = Date.now();
  await ev(`window.__CLK(window.__T('Subtitle'))`, false); await sleep(400);
  const ta = await ev(`(() => { const e=[...document.querySelectorAll('textarea')].find(x=>x.getAttribute('placeholder')==='Enter text');
    return e ? {r:window.__R(e), value:e.value} : null; })()`, false);
  if (ta) { await clickAt(ta.r.x + 30, ta.r.y + 10); await send('Input.insertText', { text: ' Behavioral probe subtitle' }); }
  await sleep(350);
  await record('subtitle_edit', { textarea: ta,
    after: await ev(`(() => { const e=[...document.querySelectorAll('textarea')].find(x=>x.getAttribute('placeholder')==='Enter text'); return e&&e.value; })()`, false) }, t);

  t = Date.now();
  await ev(`window.__CLK(window.__T('Transitions'))`, false); await sleep(400);
  const trans = await ev(`(() => { const e=[...document.querySelectorAll('button,[role="button"],div')]
    .filter(x=>/cross dissolve/i.test((x.textContent||'')) && x.getBoundingClientRect().width>20)
    .sort((a,b)=>a.querySelectorAll('*').length-b.querySelectorAll('*').length)[0];
    return e ? {r:window.__R(e),text:(e.textContent||'').trim().slice(0,60)} : null; })()`, false);
  if (trans) await clickAt(trans.r.x + 10, trans.r.y + 10);
  await sleep(400);
  await shot('12_transition'); await record('transition_apply', { target: trans, anims: (await snap()).animations.length }, t);

  t = Date.now();
  const cv2 = await visibleClip();
  if (cv2) await clickAt(cv2.r.x + 20, cv2.r.y + cv2.r.h / 2, 'right');
  await sleep(450);
  const menu = await ev(`({items:[...document.querySelectorAll('[role="menuitem"]')].map(e=>({text:(e.textContent||'').trim().slice(0,60),r:window.__R(e)})),
    leafItems:[...document.querySelectorAll('div,button,span')].filter(e=>e.children.length===0 &&
      /^(Cut|Copy|Paste|Delete|Duplicate|Ripple Delete|Ungroup|Select Track Clips|Add Track\\.\\.\\.|Synchronize|Merge Clips\\.\\.\\.|Unmerge|Nest\\.\\.\\.|Make Subsequence|Label|Speed\\/Duration\\.\\.\\.|Scale to Frame Size|Fit to Frame|Fill Frame|Adjustment Layer|Rename)$/.test((e.textContent||'').trim()))
      .map(e=>({text:e.textContent.trim(),r:window.__R(e)})),
    menus:document.querySelectorAll('[role="menu"]').length, text:(document.body.innerText||'').slice(-500)})`, false);
  await shot('13_context_menu'); await record('context_menu', { clip: cv2, ...menu }, t);
  await key('Escape', 'Escape', 27); await sleep(250);

  t = Date.now();
  const split = await click('button[title="Split at Playhead (S)"]'); await sleep(400);
  await record('split_at_playhead', { clicked: split, state: (await snap()).state }, t);

  t = Date.now();
  const stressT0 = Date.now();
  for (let i = 0; i < 40; i++) await key('ArrowRight', 'ArrowRight', 39);
  const seekMs = Date.now() - stressT0;
  for (let i = 0; i < 10; i++) { await click(playSel); }
  const s = await snap();
  await shot('14_final');
  await record('stress', { seeks: 40, seekMs, perSeekMs: +(seekMs / 40).toFixed(2),
    longTasks: s.longTasks, longTaskTail: s.longTaskTail, dom: s.domNodes, mem: s.memoryMB,
    playhead: s.state.playheadTime }, t);

  const perf1 = (await send('Performance.getMetrics')).result.metrics;
  const perf = {}; for (const m of perf1) { const a = perf0.find(x => x.name === m.name); if (a) perf[m.name] = +(m.value - a.value).toFixed(3); }
  const consoleEvents = events.filter(e => ['Runtime.consoleAPICalled', 'Runtime.exceptionThrown', 'Log.entryAdded'].includes(e.method));
  fs.writeFileSync(path.join(DIR, 'events.ndjson'), events.map(e => JSON.stringify(e)).join('\n') + '\n');
  fs.writeFileSync(path.join(DIR, 'console.ndjson'), consoleEvents.map(e => JSON.stringify(e)).join('\n') + '\n');
  writeJson(path.join(DIR, 'summary.json'), { run: RUN, startedAt: new Date(startedAt).toISOString(),
    finishedAt: new Date().toISOString(), elapsedMs: Date.now() - startedAt, readyMs, fixture,
    stepIndex: index, perf, cdpEvents: events.length, consoleEvents: consoleEvents.length,
    exceptions: consoleEvents.filter(e => e.method === 'Runtime.exceptionThrown').length });
  log(`DONE ${RUN} steps=${n} elapsedMs=${Date.now() - startedAt}`);
} catch (e) {
  log(`ERROR ${String(e).slice(0, 1200)}`);
  writeJson(path.join(DIR, 'error.json'), { error: String(e), stepIndex: index });
  process.exitCode = 1;
} finally { await close(); }
