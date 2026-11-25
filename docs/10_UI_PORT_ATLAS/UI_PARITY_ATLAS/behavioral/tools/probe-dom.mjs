// Diagnostic: locate real clip DOM after a clean fixture load.
import { openPage, sleep, SITE } from './cdp-client.mjs';
import { INJECT_30M_REAL } from './fixture-30min-real.mjs';

const tabs = await (await fetch('http://127.0.0.1:9222/json/list')).json();
for (const t of tabs.filter((x) => x.url && x.url.startsWith(SITE))) {
  await fetch(`http://127.0.0.1:9222/json/close/${t.id}`);
}
await sleep(500);
const p = await openPage({ width: 1600, height: 900 });
const { send, evaluate, close } = p;
await send('Page.navigate', { url: SITE });
await sleep(1500);
await evaluate(INJECT_30M_REAL);
await send('Page.reload', { ignoreCache: true });
await sleep(3000);
const out = await evaluate(`(() => {
  const all = [...document.querySelectorAll('*')];
  const clips = all.filter(e => e.children.length <= 2 && /loop_a_60s|loop_b_60s/.test(e.textContent||''));
  const attrs = e => [...e.attributes].map(a=>a.name+'='+a.value.slice(0,60)).join(' ');
  const t = document.querySelector('[data-panel-id="timeline"]');
  return { state: (() => { const j=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
      return {clips:Object.keys(j.clips||{}).length, playhead:j.ui&&j.ui.playheadTime,
        src:(Object.values(j.clips||{})[0]||{}).details?.src}; })(),
    clipCount: clips.length, sample: clips.slice(0,3).map(e=>({tag:e.tagName, attrs:attrs(e), text:e.textContent.slice(0,60), rect:(r=>({x:r.x,y:r.y,w:r.width,h:r.height}))(e.getBoundingClientRect())})),
    trackCount: document.querySelectorAll('[data-track-id]').length,
    anyDataClip: document.querySelectorAll('[data-clip-id]').length,
    timelineAttrs: t ? attrs(t) : null,
    buttons: [...(t?t.querySelectorAll('button'):[])].slice(0,25).map(e=>({text:(e.textContent||'').trim().slice(0,20),title:e.title,aria:e.getAttribute('aria-label')})) };
})()`, false);
console.log(JSON.stringify(out, null, 2));
await close();
