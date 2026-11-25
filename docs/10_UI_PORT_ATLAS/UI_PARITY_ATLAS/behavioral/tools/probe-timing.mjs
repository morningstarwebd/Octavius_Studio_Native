// Diagnostic: when does the injected project get overwritten?
import { openPage, sleep, SITE } from './cdp-client.mjs';
import { INJECT_30M_REAL } from './fixture-30min-real.mjs';

const tabs = await (await fetch('http://127.0.0.1:9222/json/list')).json();
for (const t of tabs.filter((x) => x.url && x.url.startsWith(SITE))) {
  await fetch(`http://127.0.0.1:9222/json/close/${t.id}`);
}
const p = await openPage({ width: 1600, height: 900 });
const { send, evaluate, close, events } = p;
const read = () => evaluate(`(() => { const j=JSON.parse(localStorage.getItem('acs_project_v1')||'{}');
  return {clips:Object.keys(j.clips||{}).length, playhead:j.ui&&j.ui.playheadTime,
    root:j.rootSequenceId, seqs:Object.keys(j.sequences||{}).slice(0,3)}; })()`, false);
await send('Page.navigate', { url: SITE });
await sleep(1200);
console.log('start', await read());
console.log('inject', (await evaluate(INJECT_30M_REAL)).clips, await read());
await send('Page.reload', { ignoreCache: true });
for (const ms of [80, 200, 400, 800, 1600, 3000]) {
  await sleep(ms === 80 ? 80 : ms - (ms === 200 ? 80 : ms === 400 ? 200 : ms === 800 ? 400 : ms === 1600 ? 800 : 1600));
  console.log('after reload +' + ms + 'ms', await read());
}
const logs = events.filter(e => e.method === 'Runtime.consoleAPICalled')
  .map(e => (e.params.args || []).map(a => a.value || a.description || '').join(' '))
  .filter(s => /save|load|project|storage/i.test(s));
console.log('LOGS', logs.slice(-25));
await close();
