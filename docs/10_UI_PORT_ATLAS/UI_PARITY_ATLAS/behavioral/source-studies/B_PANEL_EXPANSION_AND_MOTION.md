# B — Panel Expansion & Chrome Motion (React ↔ GPUI source study)

Read-only study. Source files are authoritative; the two atlas volumes cited below are
corroboration only. Citations are `path:line` relative to repo root. No files other than
this one were touched; no scripts run; nothing committed.

## 0. Evidence base

React: `apps/editor-ui/src/features/editor/layout/resizable-panel-wrapper.tsx`,
`layout/use-panel-fullscreen-animation.ts`, `layout/genie-panel.tsx`,
`layout/editor-context.tsx`, `panels/panel-expand-animation.ts`,
`panels/panel-animation-layer.tsx`, `panels/genie-animation.ts`,
`app/globals.css`, `docs/20_SUBSYSTEM_SPECS/frontend/INTERACTION.md`, `panel-visibility-context.tsx`,
`lib/animation/{catalog.ts,drivers/waapi.ts}`.
Docs: `docs/10_UI_PORT_ATLAS/UI_PARITY_ATLAS/05_ANIMATION_AND_MOTION_ATLAS.md` (§1.3, §2.2),
`docs/10_UI_PORT_ATLAS/all-about-front-end/UX_AND_INTERACTIONS.md` (§1).
GPUI: `apps/native-gpui/src/shell.rs`, `geometry.rs`, `ui/expansion_model.rs`,
`design_tokens.rs`.

## 1. Exact double-click event chain (expand)

1. **Event.** Native `dblclick` on the wrapper element → React synthetic `onDoubleClick={toggle}`
   (`resizable-panel-wrapper.tsx:103`). A preceding `click` also fires `handleClick`, which
   `stopPropagation()`s and sets `selectedPanel` (`use-panel-fullscreen-animation.ts:69-75`);
   the selection ring is a separate state from `fullscreenPanel`.
2. **Guards, in order** (`use-panel-fullscreen-animation.ts:96-108`): `isTogglingRef` reentrancy
   → `target.closest("[data-no-panel-toggle]")` opt-out → 400 ms `COLLAPSE_GRACE_MS` since last
   collapse (`:17`, `:102`) → non-floating or monitor ids take a direct
   `setFullscreenPanel(isFullscreen ? null : id)` with **no flight** (`:103-106`) →
   `phase === "expanding" | "collapsing"` ignored (`:108`).
3. **Reduced-motion fast path** (`:112`): `prefersReducedMotionExpand()` → `setFullscreenPanel(id)`
   + `setPhaseSync("expanded")`; no measurement, no WAAPI, no scrim timer. Companion effect
   `:149-155` forces `contentHidden=false`, `scrimVisible=true` when reduced motion and
   `isFullscreen && phase==="idle"`. `prefersReducedMotion()` is
   `matchMedia("(prefers-reduced-motion: reduce)").matches`, SSR-guarded to `false`
   (`genie-animation.ts:307-309`). CSS also disables `.panel-expand-group` transitions
   (`genie-panel.tsx:45-48`).
4. **Geometry lock** (`:113-117`): `phaseRef="expanding"`, `isTogglingRef=true`, then
   `await waitForGeometryStable(el)` — 1 px epsilon / 2 consecutive stable frames / 900 ms
   timeout (`panel-animation-layer.tsx:305-307,333-367`); each frame calls `settleLayoutNow()`
   to force-finish FLIPs holding `fill:forwards` transforms (`:265-283`). This exists because
   an ancestor transform would turn `position:fixed` into a containing-block-relative box.
5. **Containing-block sweep** (`:119-123`): `sweepGenieTransientStyles(el)` clears inline
   `transform`/`willChange`/`transformOrigin` only on `[data-genie-panel]` ancestors, returning a
   restore closure (`panel-animation-layer.tsx:411-467`); non-Genie traps are logged, never
   cleared (`:389-401,437-450`). Force reflow `void el.offsetWidth`, measure `getBoundingClientRect()`;
   reject `< 8×8` (instant expand instead) (`:124-133`). Store `compactRectRef` and
   `flightOriginRef = new DOMRect(r.x, r.y, r.width, r.height)` (`:133-134`).
6. **State commit** (`:135-138`): `setContentHidden(true)`, `setFullscreenPanel(id)`,
   `setPhase("expanding")`, microtask clears the reentrancy guard.
7. **Render phase** (`resizable-panel-wrapper.tsx`): wrapper gets `data-expand-flight="active"`
   (`:93`), floating-active class string `fixed z-[9999] bg-[#18181D] border border-white/10
   shadow-[...] overflow-hidden` (`:68-69`), `panel-content-hidden` (`:100`), portal into
   lazily-created `#panel-expansion-layer` (`editor-context.tsx:55-63`;
   `resizable-panel-wrapper.tsx:167`), and a same-size placeholder in the original slot (`:164-166`).
   Scrim mounts at `z-[9998]` with inline `opacity:0` (`:80-89`).
8. **Flight layout effect** (`use-panel-fullscreen-animation.ts:157-226`): re-waits geometry on
   placeholder if present, re-derives `fromRect` (`:164-185`), rejects `<8×8` (`:186`); schedules
   scrim reveal at **20 ms** (`:187`); `toRect = computeExpandedRect(id)` (`:189`);
   `settleLayoutNow()` (`:190`); pins inline `left/top/width/height` to `fromRect`, forces reflow,
   sets `willChange="left, top, width, height"` (`:191-196`); calls `runShellExpand` (`:197`).
9. **Finish** (`:200-217`): on `anim.finished` clear `willChange`, write final `toRect` inline,
   `anim.cancel()`, `setPhaseSync("expanded")`; content is unhidden by a separate **260 ms**
   timer `queueTimeout(() => setContentHidden(false), PANEL_CONTENT_REVEAL_AT_MS)` (`:218`;
   constant `panel-expand-animation.ts:33`). Cleanup cancels the animation and scrim timer (`:220-225`).

## 2. Opt-outs, reduced motion, special ids

- `data-no-panel-toggle` markup opt-outs: curve graph (`curves/graph/curve-graph.tsx:357`),
  effects tab (`panels/effects-tab/part_01.tsx:44`, `part_02.tsx:266`), project panel
  (`:425,519`), keyframe lane (`panels/components/keyframe-timeline-lane.tsx:143`); timeline clip
  interactions additionally guard it (`timeline/timeline-clip-interactions.ts:162`). Keyframe
  stopwatches/diamonds use `stopPropagation` (`UX_AND_INTERACTIONS.md:85`).
- Scrim `onDoubleClick` and close button `onDoubleClick` both `stopPropagation()`
  (`resizable-panel-wrapper.tsx:88,129`) so a second dblclick cannot bubble into `toggle`.
- Monitor ids `scene`/`source`: no flight; `useLayoutEffect` calls `showPopover()` on the manual
  popover and hides it on cleanup (`resizable-panel-wrapper.tsx:41-48`); the layer is
  `fixed inset-0 z-[9998] … px-7 pb-12 pt-[60px]` with a plain `bg-black/40` scrim (`:143-159`).
- Non-floating ids (e.g. `effectControls`) get `fixed inset-0 z-[9999] bg-card` (`:72-74`).
- Reduced motion is checked in four independent places: toggle (`:112`), phase effect
  (`:151-155`), `createPanelFlight` (`panel-expand-animation.ts:65`), `runTimelineThreePhaseCollapse`
  (`:105`), `runGenie` (`panel-animation-layer.tsx:104-107`) and the CSS media query
  (`genie-panel.tsx:45-48`).

## 3. Expanded rect formula and all constants

`computeExpandedRect` (`panel-expand-animation.ts:43-56`); constants `:16-23`:

| Constant | Value | Source |
|---|---|---|
| `EXPAND_MAX_W` | 800 px | `:16` |
| `EXPAND_SIDE_MARGIN` | 56 px | `:17` |
| `EXPAND_MAX_W_TIMELINE` | 1440 px | `:18` |
| `EXPAND_SIDE_MARGIN_TIMELINE` | 32 px | `:19` |
| `EXPAND_MAX_H` | 700 px | `:20` |
| `EXPAND_V_MARGIN` | 120 px | `:21` |
| `NAVBAR_H` / `NAVBAR_GAP` | 48 / 12 px → top floor 60 | `:22-23,54` |

```
maxW = isTimeline ? 1440 : 800 ; sideMargin = isTimeline ? 32 : 56
w = min(maxW, max(360, vw - sideMargin))
h = min(700, max(320, vh - 120))
left = (vw - w) / 2 ; top = max(60, (vh - h) / 2)
```

At 1600×900: normal panels `(400,100,800×700)`; timeline `(80,100,1440×700)` — matches the
live capture in `UX_AND_INTERACTIONS.md:35-37`. GPUI mirrors every constant in
`geometry.rs:33-39` and reproduces the formula in `shell.rs:252-263`.

## 4. WAAPI objects (exact)

| Object | Keyframes / properties | Timing object | Source |
|---|---|---|---|
| Panel flight | 2 frames `{left,top,width,height}` from→to; **no delay** | `{duration:420, easing:"cubic-bezier(0.16,1,0.3,1)", fill:"forwards"}`; `composite` omitted → default `replace` | `panel-expand-animation.ts:72-78`, `genie-animation.ts:156` |
| Panel collapse (exported, **dead code**) | same 2 frames reverse, easing `"cubic-bezier(0.7,0,0.84,0)"` | same `{duration:420, fill:"forwards"}` | `:32,35-36,92-98` |
| Timeline 3-stage collapse (exported, **dead code**) | 4 frames offsets `0`, `135/515≈0.26214`, `380/515≈0.73786`, `1`; squeeze to `max(80,h×0.52)`, travel to dock centre, dock rect | `{duration:515, easing:"cubic-bezier(0.7,0,0.84,0)", fill:"forwards"}`, then `anim.cancel()` | `:39-41,100-142` |
| Genie hide/show | 15 keyframes of `transform`/`opacity`/`filter` (bow + non-uniform scale + skew/rotate + blur on hide); run via `waapiDriver.run` | `{duration:420 hide / 380 show, easing from catalog, fill:"forwards"}`, no delay/composite | `genie-animation.ts:148-158`, `catalog.ts:82-97`, `drivers/waapi.ts:44-48`, `panel-animation-layer.tsx:191-212` |
| Genie show cross-fade | `[{opacity:1},{opacity:0}]` on snapshot host | `{duration:140, easing:"ease-out", fill:"forwards"}` | `panel-animation-layer.tsx:217-222` |
| FLIP neighbours | `[{transform:translate(dx,dy) scale(sx,sy)},{transform:"none"}]`; skips a panel containing `[data-expand-flight="active"]` | `{duration,easing,fill:"forwards"}`; cleanup at `duration+80 ms` | `panel-animation-layer.tsx:535-597` |

The flight deliberately animates layout rects (not `transform`) so children reflow at natural
scale — documented exception to `docs/20_SUBSYSTEM_SPECS/frontend/INTERACTION.md:20-24`. Scrim, ring and content hide are **CSS transitions**, not WAAPI: scrim 480 ms / emphasized easing on `background-color,backdrop-filter`
plus inline `opacity`; ring 300 ms opacity; `.panel-expand-group` 180 ms opacity + 180 ms
`translateY(-8px)` + 200 ms `clip-path`, all `cubic-bezier(0.16,1,0.3,1)` with `--peg-delay`
(`resizable-panel-wrapper.tsx:83,113-120`; `genie-panel.tsx:27-44`).

## 5. DOM/CSS phase matrix

| Phase | Wrapper classes / attrs | Scrim | Ring | Close | Content |
|---|---|---|---|---|---|
| idle | `relative group h-full min-h-0 overflow-hidden studio-panel [rounded-lg]`; `data-expand-flight` absent | none | opacity 100 when selected | none | visible |
| expanding | `fixed z-[9999] bg-[#18181D] … overflow-hidden studio-panel rounded-lg panel-content-hidden`, `data-expand-flight="active"`, inline from-rect; portalled; placeholder mounted | mounted, opacity 0→1 after 20 ms, `z-[9998]`, `bg-black/40 backdrop-blur-[6px]` | opacity 0 | none (only for `phase==="expanded"`, `:75`) | `.panel-expand-group` opacity 0 / `translateY(-8px)` |
| expanded | final inline rect, same flight classes | opacity 1 | opacity 0 | `absolute top-2 right-2 z-[10000]`, `bg rgba(0,0,0,0.5)`, hover `rgba(167,139,250,0.4)`, 14 px X, `aria-label="Close expanded panel"` | unhidden at 260 ms |
| collapsing / collapse | **no CSS/WAAPI phase** — effect clears inline styles, `lastCollapseAtRef=Date.now()`, sets idle instantly (`:228-255`) | unmounted | restored | removed | restored |

Stagger: `--peg-delay` is **0 ms** on the wrapper's `.panel-expand-group`
(`resizable-panel-wrapper.tsx:107`); inside the keyframe panel children are 0 / 32 / 62 ms
(`keyframe-panel.tsx:356,417,460`), selected-keyframe detail 48 ms
(`selected-keyframe-detail.tsx:181`), transition tab strip 0 ms (`transition-panel.tsx:665`).
Because the delays are CSS `transition-delay`, they apply to both hide and reveal.
`panel-expand-list` additionally clips to `inset(0 0 65% 0)` (`genie-panel.tsx:39-44`).

## 6. Collapse / Escape / scrim paths — and the dead reverse

- All four exit paths converge on `setFullscreenPanel(null)`: wrapper double-click when
  `phase==="expanded"` (`use-panel-fullscreen-animation.ts:139-141`); scrim `onClick`
  (`resizable-panel-wrapper.tsx:85-87`); close button `onClick` (`:125-128`); global
  `useShortcut("Escape", …)` in `FullscreenProvider` (`editor-context.tsx:32-34`, listener
  capture-phase and active for bare keys outside text fields — `hooks/use-shortcuts.ts:166-184,219-225`).
- Monitor scrim is a separate plain `div` with the same onClick (`resizable-panel-wrapper.tsx:155`).
- The collapse effect (`:228-255`) cancels WAAPI/timeouts, clears inline rects and `willChange`,
  restores the sweep closure, sets scrim/content flags false, stamps the 400 ms guard, clears
  cached rects and sets phase `idle`. **It never calls `runShellCollapse` or
  `runTimelineThreePhaseCollapse`** — a repo-wide grep finds both only at their definitions
  (`panel-expand-animation.ts:92,100`). The documented "exact mathematical reverse"
  (`panel-expand-animation.ts:5-9`; atlas §2.2) is currently unreachable. There is also no
  `phase === "collapsing"` assignment anywhere; the `SidePanelPhase` member
  (`editor-context.tsx:65`) is unused. No FLIP is run for expansion collapse.

## 7. Live CDP observation checklist

Attach to the Tauri/Chromium page, then for each step run the snippets in the console.

1. **Preflight:** `!!document.getElementById("panel-expansion-layer")` (created lazily);
   `getComputedStyle(document.documentElement).getPropertyValue("--dur-4")` → `420ms`;
   `--ease-emphasized` → `cubic-bezier(0.16, 1, 0.3, 1)` (`globals.css:109-115`).
2. **Trigger:** `document.querySelector('.studio-panel').dispatchEvent(new MouseEvent('dblclick',{bubbles:true}))`
   — or real double-click. Confirm opt-out with a target inside `[data-no-panel-toggle]`:
   no animation objects should appear.
3. **Animation inventory (sample at t≈0/100/260/430 ms):**
   `document.getAnimations().map(a => ({state:a.playState, t:a.currentTime,
   dur:a.effect.getTiming().duration, easing:a.effect.getTiming().easing,
   fill:a.effect.getTiming().fill, target:a.effect.target?.getAttribute('data-expand-flight')}))`.
   Expect exactly one WAAPI flight (`420`, emphasized easing, `forwards`) on the wrapper, plus
   CSSTransition objects for scrim/ring/content; **none** on collapse.
4. **Geometry sampler (rAF):** log
   `document.querySelector('[data-expand-flight="active"]').getBoundingClientRect()` and
   `#panel-expansion-layer > div[aria-hidden]` scrim rect/opacity. Start must equal the docked
   rect (≥8×8), end must equal §3 formula; with reduced motion emulated via CDP
   `Emulation.setEmulatedMedia` (`features:[{name:'prefers-reduced-motion',value:'reduce'}]`)
   the rect should jump in one frame.
5. **Computed style:** `getComputedStyle(el).position` → `fixed`; `zIndex` → `9999`;
   `backgroundColor` → `rgb(24, 24, 29)`; `willChange` → `left, top, width, height` mid-flight
   and empty after finish; `getComputedStyle(scrim).zIndex` → `9998`, `backdropFilter` → `blur(6px)`.
6. **Phase markers:** count `#panel-expansion-layer .studio-panel` (1 when active), placeholder
   `.studio-panel[aria-hidden="true"]` in original slot (1), close button
   `button[aria-label="Close expanded panel"]` (only `expanded`). Content reveal: sample
   `getComputedStyle(document.querySelector('.panel-expand-group')).opacity` — 0 before 260 ms,
   1 after; `transitionDelay` should show stagger (0/32/48/62 ms).
7. **Exit paths:** press `Escape`, click scrim, click close, double-click wrapper. For each,
   verify `document.getAnimations()` has **no** reverse flight, `data-expand-flight` disappears,
   inline `left/top/width/height` are empty, scrub `lastCollapseAtRef` behaviour by a second
   dblclick within 400 ms (ignored), then after 400 ms (accepted).
8. **Perf:** `new PerformanceObserver(l => console.log(l.getEntries()))` with
   `observe({type:'longtask',buffered:true})` and, where supported,
   `{type:'long-animation-frame',buffered:true}`; confirm no >50 ms task during the 420 ms
   flight despite per-frame layout (deliberate rect animation).

**Cross-check against the existing 30-minute capture** (`behavioral/runs/R30M-20261125-01`):
step `07_expand_timeline.json:8-79` records five samples after `__DBL` with unchanged rect
`(404,568.8,871.2×331.2)`, `flight:null`, `scrim:null`, `anims:[]`. The harness
(`behavioral/tools/actions.mjs:108-123`) samples `[data-panel-id="timeline"]`, i.e. the **inner**
panel node, not the portalled `ResizablePanelWrapper` that carries `data-expand-flight`, so this
is a sampling false negative (or a pre-hydration dispatch), **not** proof the flight is absent.
Step `08_collapse_escape.json:165` likewise reports `animations:[]`, which is consistent with the
dead collapse-reverse code in §6 but is not a positive test of it. Treat the source analysis above
as authoritative; fix the harness selector to `#panel-expansion-layer [data-expand-flight="active"]`
before drawing runtime conclusions.

## 8. React → GPUI gap table

Legend: **C** correct · **A** approximation · **M** missing (runtime behaviour absent).

| Behaviour | Class | React evidence | GPUI evidence | Data a native port must carry |
|---|---|---|---|---|
| Expanded rect per panel | **C** | `panel-expand-animation.ts:16-23,43-56` | `geometry.rs:33-39`, `shell.rs:248-263` identical formula | viewport w/h, panel id, timeline flag, 800/1440/56/32/700/120/48/12 constants |
| Floating vs non-floating fullscreen split | **A** | `editor-context.tsx:47-53`, `resizable-panel-wrapper.tsx:68-74` | `shell.rs:239-246,313` (EffectControls→viewport); id sets differ (6 vs 5 floating + many React-only ids) | explicit panel-id set + per-id mode enum |
| Double-click event & guards | **A** | `use-panel-fullscreen-animation.ts:96-108`; `resizable-panel-wrapper.tsx:88,103,129` | `shell.rs:208-215` — `on_mouse_down(left)` + `click_count==2`, no opt-out/grace/propagation guard | opt-out predicate, reentrancy flag, 400 ms timestamp, event-phase contract |
| Phase state machine | **M** | `SidePanelPhase` + `phase/phaseRef` (`:36-45`, `editor-context.tsx:65`) | only `expanded: Option<PanelId>` (`shell.rs:108-109,184`) | idle/expanding/expanded/collapsing, phaseRef mirror, origin/to rect refs |
| Expand WAAPI flight (420 ms) | **M** | `panel-expand-animation.ts:58-90`; hook `:191-210` | overlay is built fresh and static (`shell.rs:265-320`) | from/to rects, duration 420, easing bezier(.16,1,.3,1), fill-forwards, per-frame px layout |
| Collapse reverse / easing | **M (both)** | exported but unreachable (`:92-98`); no caller | no equivalent | reverse easing bezier(.7,0,.84,0), cancel-on-finish, final-rect write |
| Timeline 3-stage collapse | **M (both)** | dead code `:100-142` (135/245/135, dock offsets) | no equivalent | 4 keyframe offsets, `max(80,h×0.52)`, dock rect |
| Scrim | **A** | 480 ms fade, 20 ms delay, blur 6, z-9998 (`:80-89`; hook `:187`) | static `rgba(0x00000066)`, tree order (`shell.rs:318`) | alpha 0x00000066, fade 480 ms, delay 20 ms, blur flag, overlay order |
| Selection ring | **M** | 1 px `rgba(167,139,250,0.4)` inset, z-50, 300 ms (`resizable-panel-wrapper.tsx:113-120`) | `expandable` border only switches to `primary()` (`shell.rs:216-221`) | selectedPanel id, ring colour 0xA78BFA66, 300 ms opacity |
| Close chrome | **A** | 24×24 top-right 8 px, z-10000, 14 px X, hover violet (`:122-138`) | text `✕` in 30 px header bar, `id("expanded-close")` (`shell.rs:278-309`) | close handler, placement, size, hover state, z-order |
| Placeholder / portal | **M** | placeholder + `#panel-expansion-layer` (`:162-168`, `editor-context.tsx:55-63`) | same entity handle rendered twice, docked one remains (`shell.rs:231-238,265-320`) | one-mount ownership, placeholder slot rect, top-layer id |
| Content hide/reveal/stagger | **M** | `.panel-expand-group` 180/180/200 ms, `--peg-delay` 0/32/48/62, reveal at 260 ms (`genie-panel.tsx:27-48`; hook `:218`) | content entity rendered unchanged (`shell.rs:311`) | per-child delay map, hide/reveal timers, clip-path substitute (opaque bottom-65% overlay) |
| Monitor popover path | **M** | manual `popover` + `showPopover()` (`resizable-panel-wrapper.tsx:41-48,143-159`) | no popover API; same overlay for all ids | per-id top-layer mode |
| Escape / scrim / close collapse | **A/M** | all three → `setFullscreenPanel(null)` (`editor-context.tsx:32-34`; wrapper `:85-87,125-128`) | close click only (`shell.rs:305-308`); `dispatch_shortcut` has no Escape (`:2108-2152`) | keyboard action binding, scrim hit-test, close action |
| Geometry-stability gate + sweep | **M** (DOM-only) | 1 px/2 frames/900 ms, ancestor transform sweep (`panel-animation-layer.tsx:305-367,411-467`) | deterministic layout; no gate needed (`geometry.rs:66-80`) | trustworthy origin rect; drop DOM scaffolding |
| Genie hide/show + FLIP chrome motion | **M** | `runGenie` 420/380 ms, 15 keyframes, dock pulse, FLIP `duration+80` (`panel-animation-layer.tsx:59-70,94-231,535-597`; `panel-visibility-context.tsx:74-83,119-204`) | no equivalent (`shell.rs` only toggles overlay) | hide/show duration+easing, bow path, dock rect, neighbour old/new rects |
| Reduced motion | **M** | four checks + CSS media query (§2) | none | platform reduced-motion flag + instant-commit branch |
| Runtime expansion model | **M** | hook state + refs (`:28-40`) | `ui/expansion_model.rs:1-21` is tests only | typed `ExpansionState { phase, id, from, to, scrim, contentAt }` |

Corroboration: atlas `05_ANIMATION_AND_MOTION_ATLAS.md:167-217,261-275` classifies the rect
flight as implementable, scrim/clip as partial/impossible, and notes GPUI has no `z-index`, no
native double-click event and uses tree order for stacking — all confirmed in source above.

## 9. Summary

* React expansion is a 420 ms WAAPI rect flight with a 20 ms scrim, 260 ms content reveal and a
  phase state machine; its collapse reverse and timeline 3-stage collapse are exported dead code.
* GPUI reproduces the expanded-rect formula and static scrim alpha correctly but swaps the whole
  flight for an instant overlay rendered from the same entity handles at tree-order z-level.
* The largest parity risks are the missing phase model, opt-outs/grace/reduced-motion guards,
  placeholder ownership, selection ring, staggered content hide, and Escape/scrim collapse.
* `ui/expansion_model.rs` tests constants only; no runtime model exists to hang motion off.
* A faithful port needs typed phase/from-rect/to-rect state plus the full token set (420/480/300/
  180/200/260/20/400 ms; emphasized/exit beziers; 0xA78BFA66 ring; 0x00000066 scrim).
