// Diagnostic: find the actual double-click target for panel expansion and
// capture the WAAPI flight with real CDP clickCount:2 mouse events.
import { openPage, sleep, SITE } from './cdp-client.mjs';
import { INJECT_30M_REAL } from './fixture-30min-real.mjs';
import { HELPERS } from './actions.mjs';

const tabs = await (await fetch('http://127.0.0.1:9222/json/list')).json();
for (const t of tabs.filter((x) => x.url && x.url.startsWith(SITE))) await fetch(`http://127.0.0.1:9222/json/close/${t.id}`);
await sleep(500);
const p = await openPage({ width: 1600, height: 900 });
const { send, evaluate, close, screenshot } = p;
await send('Page.navigate', { url: SITE }); await sleep(1200);
await evaluate(INJECT_30M_REAL); await send('Page.reload', { ignoreCache: true }); await sleep(2600);
await evaluate(HELPERS, false);
const candidates = await evaluate(`[...document.querySelectorAll('[data-panel-id="timeline"] .studio-panel, [data-panel-id="timeline"] [data-expand-flight], [data-panel-id="timeline"] div')]
  .filter(e=>{const r=e.getBoundingClientRect();return r.width>300&&r.height>100;})
  .slice(0,12).map(e=>({tag:e.tagName,cls:String(e.className||'').slice(0,100),flight:e.getAttribute('data-expand-flight'),r:window.__R(e),toggle:!!e.ondoubleclick}))`, false);
console.log('CANDIDATES', JSON.stringify(candidates, null, 2));
const target = await evaluate(`(() => { const p=document.querySelector('[data-panel-id="timeline"] .studio-panel');
  return p ? {r:window.__R(p), cls:String(p.className||'').slice(0,120)} : null; })()`, false);
console.log('TARGET', target);
if (target) {
  const x = target.r.x + 40, y = target.r.y + 12;
  for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
    await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', buttons: type === 'mousePressed' ? 1 : 0, clickCount: 2 });
  }
  for (const ms of [0, 120, 140, 160, 230]) {
    await sleep(ms);
    const s = await evaluate(`(() => { const p=document.querySelector('[data-panel-id="timeline"] .studio-panel');
      return {r:window.__R(p), flight:p&&p.getAttribute('data-expand-flight'), cls:p?String(p.className||'').slice(0,160):null,
        scrims:[...document.querySelectorAll('.fixed.inset-0')].map(e=>({cls:String(e.className||'').slice(0,90),op:getComputedStyle(e).opacity})),
        anims:window.__ANIM()}; })()`, false);
    console.log('SAMPLE +' + ms, JSON.stringify(s).slice(0, 2500));
    if (ms === 160) await screenshot('C:/Users/jishu/AppData/Local/Temp/opencode/expand-probe.png');
  }
}
await close();
