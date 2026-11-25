// Diagnostic: why does the injected fixture not survive reload?
import { openPage, sleep, SITE } from './cdp-client.mjs';
import { INJECT_30M_REAL } from './fixture-30min-real.mjs';

const tabs = await (await fetch('http://127.0.0.1:9222/json/list')).json();
console.log('TABS', tabs.map(t => ({ id: t.id, url: t.url, title: t.title })));
const p = await openPage({ width: 1600, height: 900 });
const { send, evaluate, close } = p;
await send('Page.navigate', { url: SITE });
await sleep(1500);
console.log('BEFORE', await evaluate(`(() => { const j=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  return {clips:Object.keys(j.clips||{}).length, playhead:j.ui&&j.ui.playheadTime,
    keys:Object.keys(j), src:(Object.values(j.clips||{})[0]||{}).details?.src}; })()`, false));
console.log('INJECT', await evaluate(INJECT_30M_REAL));
console.log('AFTER_INJECT', await evaluate(`(() => { const j=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  return {clips:Object.keys(j.clips||{}).length, playhead:j.ui&&j.ui.playheadTime,
    src:(Object.values(j.clips||{})[0]||{}).details?.src}; })()`, false));
await send('Page.reload', { ignoreCache: true });
await sleep(2500);
console.log('AFTER_RELOAD', await evaluate(`(() => { const j=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  return {clips:Object.keys(j.clips||{}).length, playhead:j.ui&&j.ui.playheadTime,
    src:(Object.values(j.clips||{})[0]||{}).details?.src,
    keys:Object.keys(localStorage)}; })()`, false));
await close();
