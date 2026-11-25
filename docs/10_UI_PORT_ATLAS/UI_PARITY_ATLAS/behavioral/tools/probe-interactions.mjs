// Diagnostic: find the real controls for play, effect toggles, text fields,
// context menu and source video in the loaded React editor.
import { openPage, sleep, SITE } from './cdp-client.mjs';
import { INJECT_30M_REAL } from './fixture-30min-real.mjs';
import { HELPERS } from './actions.mjs';

const tabs = await (await fetch('http://127.0.0.1:9222/json/list')).json();
for (const t of tabs.filter((x) => x.url && x.url.startsWith(SITE))) {
  await fetch(`http://127.0.0.1:9222/json/close/${t.id}`);
}
await sleep(500);
const p = await openPage({ width: 1600, height: 900 });
const { send, evaluate, close } = p;
await send('Page.navigate', { url: SITE });
await sleep(1200);
await evaluate(INJECT_30M_REAL);
await send('Page.reload', { ignoreCache: true });
await sleep(2800);
await evaluate(HELPERS, false);
const snap = (expr) => evaluate(expr, false);
console.log('CLIP', await snap(`(() => { const c=document.querySelector('[data-panel-id="timeline"] .clip');
  return {rect:window.__R(c), title:c&&c.title, attrs:c&&[...c.attributes].map(a=>a.name+'='+a.value.slice(0,50))}; })()`));
await snap(`window.__CLK(document.querySelector('[data-panel-id="timeline"] .clip'))`);
await sleep(400);
console.log('AFTER_SELECT', await snap(`({videos:[...document.querySelectorAll('video')].map(v=>({src:(v.src||'').slice(0,80),paused:v.paused})),
  tabs:[...document.querySelectorAll('[role="tab"]')].map(e=>e.textContent.trim()).slice(0,30),
  selection:(JSON.parse(localStorage.getItem('acs_project_v1')||'{}').ui||{}).selection})`));
for (const label of ['Effects', 'Text', 'Subtitle']) {
  await snap(`window.__CLK(window.__T(${JSON.stringify(label)}))`);
  await sleep(450);
  console.log(label, await snap(`(() => { const inputs=[...document.querySelectorAll('input,textarea,[contenteditable="true"]')].filter(e=>e.getBoundingClientRect().width>0);
    return {inputs:inputs.slice(0,10).map(e=>({tag:e.tagName,type:e.type,ph:e.getAttribute('placeholder'),val:(e.value||'').slice(0,30)})),
      boxes:document.querySelectorAll('input[type="checkbox"]').length,
      toggles:[...document.querySelectorAll('button,[role="switch"]')].filter(e=>/effect|on|off|enable/i.test((e.getAttribute('aria-label')||'')+(e.textContent||''))).slice(0,8).map(e=>({t:e.textContent.trim().slice(0,30),aria:e.getAttribute('aria-label')}))}; })()`));
}
const r = await snap(`window.__R(document.querySelector('[data-panel-id="timeline"] .clip'))`);
for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
  await send('Input.dispatchMouseEvent', { type, x: r.x + 20, y: r.y + 12, button: 'right',
    buttons: type === 'mousePressed' ? 2 : 0, clickCount: 1 });
}
await sleep(400);
console.log('CONTEXT', await snap(`({items:[...document.querySelectorAll('[role="menuitem"]')].map(e=>e.textContent.trim().slice(0,50)).slice(0,30),
  menus:document.querySelectorAll('[role="menu"]').length})`));
console.log('PLAYBUTTONS', await snap(`[...document.querySelectorAll('button[title]')].filter(e=>/play|pause/i.test(e.title)).map(e=>({title:e.title,html:e.outerHTML.slice(0,200)}))`));
await close();
