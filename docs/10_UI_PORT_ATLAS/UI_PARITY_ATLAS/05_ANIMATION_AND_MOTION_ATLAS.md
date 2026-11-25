# 05 — ANIMATION AND MOTION ATLAS (React → GPUI parity)

Documentation only. No source files were modified. Every claim below carries a
`file:line` citation. Source beats research doc on conflict (none found in this volume).

## 0. Sources and classification

| Source | Role |
|---|---|
| `apps/editor-ui/src/app/globals.css` | Motion tokens, CSS transitions, `border-beam` keyframe, scrollbar/cursor rules |
| `apps/editor-ui/src/components/color-picker/colorpicker.css` | 0.3 s colour-picker transitions |
| `apps/editor-ui/src/features/editor/layout/genie-panel.tsx` | Injected `GENIE_STYLE`: layout transitions, dock pulse keyframes, content-hide transitions |
| `apps/editor-ui/src/features/editor/panels/genie-animation.ts`, `panel-animation-layer.tsx`, `panel-expand-animation.ts` | WAAPI hide/show, FLIP, rect flight, exact numbers |
| `apps/editor-ui/src/features/editor/layout/use-panel-fullscreen-animation.ts`, `resizable-panel-wrapper.tsx` | Phase state machine, scrim, selection ring, close chrome |
| `apps/editor-ui/src/features/editor/player/animated/css-keyframes/gallery-keyframes.ts` | Injected `@keyframes` CSS for video-content previews |
| TSX files named in tables below | Inline Tailwind `transition-*`/`animate-*` classes and `style={{ transition: … }}` |
| `docs/10_UI_PORT_ATLAS/gpuui_conversion/research/06_ANIMATIONS.md` (711 lines), `05_SCOPES.md`, `07_CONTROLS.md`, `08_MENUS_TOOLBARS.md` | Exhaustive source-derived timing/easing research |
| `docs/10_UI_PORT_ATLAS/all-about-front-end/ALL_ABOUT_FRONTEND.md` | Scroll sync, z-index, expansion formula |
| `apps/native-gpui/src/geometry.rs`, `design_tokens.rs` | GPUI mirror constants |
| `docs/10_UI_PORT_ATLAS/gpuui_conversion/19_FRONTEND_MIND_MAP.md`, `14_VISUAL_PARITY_PROGRESS.md`, `PROGRESS_LOG.md` | GPUI 0.2.2 feasibility limits |

**Two worlds** (`06_ANIMATIONS.md:28-39`): **A — UI chrome motion** (milliseconds, target is a
panel/DOM element) must be recreated natively in GPUI; **B — video-content keyframe
animation** (frames / `clipDurationMs` / playhead) stays serialized data plus a frame
evaluator. That split governs the feasibility column below.

**Global motion vocabulary** (`globals.css:99-115`): `--dur-1: 100ms`, `--dur-2: 180ms`,
`--dur-3: 280ms`, `--dur-4: 420ms`; `--ease-standard: cubic-bezier(0.2, 0.8, 0.2, 1)`,
`--ease-emphasized: cubic-bezier(0.16, 1, 0.3, 1)`,
`--ease-exit: cubic-bezier(0.7, 0, 0.84, 0)`. Components are required to use these rather
than invent per-site timings (`globals.css:99-108`).

---

## 1. Master index — every transition, animation and keyframe

### 1.1 CSS-file transitions (`globals.css` and `colorpicker.css`)

| Name / selector | Duration | Easing | Trigger | Properties animated | Source | GPUI 0.2.2 feasibility (closest result) |
|---|---:|---|---|---|---|---|
| `[data-slot="button"]` | 150 ms | `ease` | any state change | `color`, `background-color`, `border-color`, `opacity` | `globals.css:313-318` | **Approximation** — static hover colors are implementable; timed interpolation needs a manual ticker/`cx.notify()`; no CSS `transition` property. |
| button primary hover | 150 ms (inherits) | `ease` | hover | `background` `#A78BFA → #B4A0FB` + box-shadow | `globals.css:319-328` | **Approximation** — swap solid colour via `hover()`; no interpolated fade. |
| `[data-slot="input"]`, `input`, `select` | 150 ms | `ease` | hover/focus | `border-color`, `box-shadow` | `globals.css:362-372` | **Approximation** — focus ring colour swap; no CSS shadow animation. |
| `[data-slot="tabs-trigger"]` | 150 ms | `ease` | hover/state | `color`, `background` | `globals.css:403-412` | **Approximation** — static active/hover colours. |
| `[data-slot="slider-thumb"]` | 150 ms | `ease` | hover | `background` (`#A78BFA → #B4A0FB`) | `globals.css:430-441` | **Approximation** — colour swap. |
| scrollbar thumb | 150 ms | `ease` | hover | `background` (`#34343E → #414150`) | `globals.css:507-517` | **Impossible-no-equivalent** — native OS scrollbars have no GPUI equivalent; custom GPUI scrollbar can use static hover colours. |
| `.pc-download` | 150 ms | `ease` | hover | `background`, `border-color` | `globals.css:574-585` | **Approximation** — colour swap. |
| `.ScrollAreaScrollbar` | 160 ms | `ease-out` | hover | `background` | `globals.css:741-754` | **Approximation** — Radix scrollbar replaced by static GPUI overlay. |
| `.gradient-mode`, `::before`, `.gradient-angle`, `.gradient-pos`, `.gradient-pos > div`, `::before` | 300 ms (0.3 s) | default (`ease`) | hover / mode change | `background-color`, `border-color`, `box-shadow`, `opacity` | `colorpicker.css:24,35,71,102,113,131` | **Approximation** — picker controls, static states; no interpolation. |

### 1.2 Injected style-tag animations (`genie-panel.tsx`)

| Name / selector | Duration | Easing | Trigger | Properties animated | Source | GPUI 0.2.2 feasibility (closest result) |
|---|---:|---|---|---|---|---|
| `.genie-layout-animating [data-panel]` / `[data-slot="resizable-panel"]` | `var(--genie-layout-duration, 620ms)` | `cubic-bezier(0.32,0.72,0,1)` | `.genie-layout-animating` class (legacy fallback, `06_ANIMATIONS.md:214-215`) | `flex-basis`, `flex-grow`, `flex`, `width`, `height` (`!important`) | `genie-panel.tsx:7-14` | **Approximation** — GPUI layout uses explicit px (`geometry.rs:59-62` splits); animate via ticker or snap. |
| `.genie-layout-animating .genie-panel-shell` | 620 ms default | `cubic-bezier(0.32,0.72,0,1)` | same | `flex-basis` | `genie-panel.tsx:15-17` | **Approximation** — as above. |
| `.genie-dock-pulse` | **140 ms** | `cubic-bezier(0.16,1,0.3,1)` | class added by `pulseDock` | `transform: scale(var(--genie-pulse-scale,1.02))`, `filter: brightness(1.12)` | `genie-panel.tsx:18-26`; `panel-animation-layer.tsx:59-70` | **Partial** — scale ticker implementable; `filter: brightness()` has no GPUI equivalent (approximate with a lighter solid). |
| `@keyframes genie-dock-pulse` | 140 ms; 0%→40%→100% | same | triggered by class | `0% scale(1) brightness(1)`; `40% scale(var) brightness(1.12)`; `100% scale(1) brightness(1)` | `genie-panel.tsx:22-26` | **Partial** — 3-step manual scale; brightness omitted. |
| `.panel-expand-group` opacity | **180 ms** (`--dur-2`) | `cubic-bezier(0.16,1,0.3,1)` with `var(--peg-delay)` | `.panel-content-hidden` toggled on expand start | `opacity 1 → 0` | `genie-panel.tsx:27-38`; `06_ANIMATIONS.md:297,349-352` | **Approximation** — manual opacity ticker; `opacity()` is implementable in GPUI styling. |
| `.panel-expand-group` transform | **180 ms** | same | as above | `transform: translateY(0 → -8px)` | `genie-panel.tsx:30-31,35-38` | **Approximation** — manual y-offset ticker. |
| `.panel-expand-group.panel-expand-list` clip-path | **200 ms** | same | as above | `clip-path: inset(0 0 0 0) → inset(0 0 65% 0)` | `genie-panel.tsx:32,39-44` | **Impossible-no-equivalent** — no `clip-path` in GPUI 0.2.2; approximate with an opaque overlay covering the bottom 65%. |
| reduced-motion branch | n/a (`transition: none !important`) | n/a | `@media (prefers-reduced-motion: reduce)` | disables all three above; forces `opacity:1; transform:none; clip-path:none` | `genie-panel.tsx:45-48` | **Implementable** — read platform reduced-motion setting and skip animation (`06_ANIMATIONS.md:803`). |
| `GeniePanel` reveal | **140 ms** | `ease-out` | `useIsRevealing(panel)` | inline `opacity 0→1` (+ `pointerEvents:none` while revealing) | `genie-panel.tsx:82-86` | **Approximation** — manual opacity fade. |

### 1.3 WAAPI / imperative animations (the authoritative chrome motion)

| Name | Duration | Easing | Trigger | Properties animated | Source | GPUI 0.2.2 feasibility (closest result) |
|---|---:|---|---|---|---|---|
| `genie.hide` | **420 ms** | `cubic-bezier(0.32,0.72,0,1)` | panel hidden to Window dock | 15 keyframes: `transform` (`translate`, `perspective(1600px)`, `rotateX`, `skewY`, non-uniform `scale`), `opacity`, `filter: blur` | `genie-animation.ts:148-158,199-305`; `06_ANIMATIONS.md:70-138` | **Impossible as WAAPI**; **approximation** overall — manual 15-step keyframe interpolation with transform/opacity; perspective/skew/blur have no `Div` equivalent, so approximate with scale+translate+opacity only. |
| `genie.show` | **380 ms** | `cubic-bezier(0.16,1,0.3,1)` | panel restored from dock | same keyframes, tighter bow (`bow × 0.75`), 1.5% overshoot, no blur | `genie-animation.ts:148-158`; `06_ANIMATIONS.md:100-131` | **Approximation** — manual keyframes; overshoot via easing curve, omit 3D warp. |
| genie show cross-fade | **140 ms** | `ease-out` | after `onArrive()` | `opacity 1 → 0` on snapshot host | `panel-animation-layer.tsx` via `06_ANIMATIONS.md:171` | **Approximation** — manual opacity fade. |
| FLIP neighbour motion | `duration` argument (genie-timed; cleanup `duration + 80`) | layout easing (`cubic-bezier(0.32,0.72,0,1)`) | after hide commits layout | `transform: translate(dx,dy) scale(sx,sy) → none` | `06_ANIMATIONS.md:203-212` (source `panel-animation-layer.tsx:535-597`) | **Approximation** — recompute GPUI layout and animate offsets with a ticker; DOM-specific host `overflow:visible` dance is dropped (`06_ANIMATIONS.md:807`). |
| Panel rect flight expand | **420 ms** | `cubic-bezier(0.16,1,0.3,1)` (`GENIE_EASINGS.show`) | double-click fullscreen | `left`, `top`, `width`, `height` | `panel-expand-animation.ts:30-32,58-89`; `resizable-panel-wrapper.tsx:53-65` | **Implementable** — GPUI can drive absolute px geometry per frame; mirror constants in `geometry.rs:33-39`. |
| Panel rect flight collapse | **420 ms** | `cubic-bezier(0.7,0,0.84,0)` (exact time reverse) | collapse / Escape | `left`, `top`, `width`, `height` | `panel-expand-animation.ts:32,36`; note hook itself returns to idle without running it (`06_ANIMATIONS.md:308-312`) | **Implementable** — reverse the same px animation. |
| Timeline 3-stage collapse | **135 + 245 + 135 = 515 ms** | `cubic-bezier(0.7,0,0.84,0)` | timeline fullscreen collapse | 4 keyframes of `left/top/width/height`: squeeze to `max(80, h×0.52)` → travel to dock → dock rect; offsets `135/515 ≈ 0.26214`, `380/515 ≈ 0.73786` | `panel-expand-animation.ts:39-41`; `06_ANIMATIONS.md:270-277` | **Implementable** — 4-keyframe px interpolation; manual. |
| Scrim fade | **480 ms** | `cubic-bezier(0.16,1,0.3,1)` | 20 ms after expand start (`setScrimVisible`) | `background-color`, `backdrop-filter` (CSS class) + inline `opacity 0↔1` | `resizable-panel-wrapper.tsx:80-89`; `06_ANIMATIONS.md:302-344` | **Partial** — alpha overlay animatable; `backdrop-filter: blur(6px)` has no equivalent → use pre-blurred/static translucent overlay (`0x00000066`). |
| Selection ring fade | **300 ms** | `cubic-bezier(0.16,1,0.3,1)` | floating expand/collapse | `opacity` (ring `rgba(167,139,250,0.4)`, z-50) | `resizable-panel-wrapper.tsx:113-120`; `06_ANIMATIONS.md:354-360` | **Implementable** — opacity + solid ring colour literal `0xA78BFA66`. |
| Content reveal delay | **260 ms** after flight start | n/a (timer) | expand effect | sets `contentHidden = false` (unhides `.panel-expand-group`) | `panel-expand-animation.ts:33`; `06_ANIMATIONS.md:305` | **Implementable** — timeout. |
| Dock pulse class lifespan | 140 ms hide / 120 ms show | `scale 1.02 / 1.015` | `pulseDock(direction)` | CSS class + `--genie-pulse-scale` | `panel-animation-layer.tsx:59-70`; `06_ANIMATIONS.md:155-158` | **Partial** — scale only. |
| Collapse re-toggle guard | **400 ms** (`COLLAPSE_GRACE_MS`) | n/a | after collapse | blocks re-toggle | `06_ANIMATIONS.md:284-290` | **Implementable** — timestamp guard. |
| Geometry stability gate | 2 frames / 1 px / **900 ms** timeout | n/a | before every flight | measures rects via rAF | `06_ANIMATIONS.md:179-195` | **Drop** — DOM-only workaround; GPUI layout is deterministic (`06_ANIMATIONS.md:807`). |

### 1.4 Injected keyframe CSS — video-content preview (`gallery-keyframes.ts`)

`KEYFRAMES_CSS` is injected once into `<head>` with id `"video-editor-anim-keyframes"`
(`06_ANIMATIONS.md:570`; source `gallery-keyframes.ts:100-204`). These are Part-B data-model
previews, **not** GPUI chrome.

| Keyframe name | Duration (from `computeAnimationStyle`) | Easing | Trigger | Properties animated | Source | GPUI feasibility |
|---|---:|---|---|---|---|---|
| `anim-fade` | loop 1200 ms; in/out `max(200, animDurationMs ?? min(clipDurationMs×0.5,1500))` | loop `ease-in-out`; in `ease-out`; out `ease-in` | caption clip playhead window | `opacity 0→1` | `gallery-keyframes.ts:100-102`; `06_ANIMATIONS.md:574,601-608` | Data model — port as frame evaluator, not GPUI chrome. |
| `anim-pop` | same | same | same | `opacity`, `transform: scale(0→1)` | `gallery-keyframes.ts:104-106`; `06_ANIMATIONS.md:575` | Data model. |
| `anim-pop-bounce` | same | same | same | `opacity`, scale `0.3 → 1.1 (60%) → 0.95 (80%) → 1` | `gallery-keyframes.ts:108-112`; `06_ANIMATIONS.md:576-581` | Data model. |
| `anim-slide-right` / `-left` / `-top` / `-bottom` | same | same | same | `opacity`, `translateX(∓900px)` / `translateY(±900px) → 0` | `gallery-keyframes.ts:114-129`; `06_ANIMATIONS.md:582-585` | Data model. |
| `anim-typewriter` | same (default 400 ms in gallery) | same | same | `clip-path: inset(0 100% 0 0) → inset(0 0 0 0)` | `gallery-keyframes.ts:130-137`; `06_ANIMATIONS.md:586,676` | **Impossible-no-equivalent** as GPUI chrome; data evaluator can emit revealed character count. |
| `anim-handwriting` | same | same | same | `opacity`, `translateY(8px) rotate(-4deg) → 0` | `gallery-keyframes.ts:142-150`; `06_ANIMATIONS.md:587` | Data model. |
| `anim-pulse-loop` | 1200 ms | `ease-in-out`, infinite | loop preset | `scale(1→1.08→1)` | `gallery-keyframes.ts:152-155`; `06_ANIMATIONS.md:588` | Data model. |
| `anim-wave-loop` | 1200 ms | `ease-in-out`, infinite | loop preset | `translateY(0 → -6 → +6 → 0)` | `gallery-keyframes.ts:157-161`; `06_ANIMATIONS.md:589` | Data model. |
| `anim-heartbeat-loop` | 1200 ms | `ease-in-out`, infinite | loop preset | `scale(1 → 1.12 → 1 → 1.08 → 1)` | `gallery-keyframes.ts:162-167`; `06_ANIMATIONS.md:590` | Data model. |
| `anim-spin-loop` | 1200 ms | `ease-in-out`, infinite | loop preset | `rotate(0 → 360deg)` | `gallery-keyframes.ts:169-171`; `06_ANIMATIONS.md:591` | Data model. |
| `anim-shake-loop` | 1200 ms | `ease-in-out`, infinite | loop preset | `translateX(0 → -2 → 2 → -1.5 → 1.5 → 0)` | `gallery-keyframes.ts:173-178`; `06_ANIMATIONS.md:592` | Data model. |
| `anim-rotate` | same | same | in/out | `opacity`, `rotate(-180deg) scale(0.6) → 0/1` | `gallery-keyframes.ts:180-182`; `06_ANIMATIONS.md:593` | Data model. |
| `anim-flip` | same | same | in/out | `opacity`, `rotateY(-90deg → 0)` | `gallery-keyframes.ts:184-186`; `06_ANIMATIONS.md:594` | Data model. |
| `anim-shake-x` / `anim-shake-y` | same | same | in/out | `translateX/Y(0 → ∓6 → ±6 → ∓4 → ±4 → 0)` | `gallery-keyframes.ts:188-202`; `06_ANIMATIONS.md:595-596` | Data model. |
| `anim-flip-loop` | 1200 ms | `ease-in-out`, infinite | loop preset | `rotateY(0 → 180 → 360deg)` | `gallery-keyframes.ts:204-207`; `06_ANIMATIONS.md:597` | Data model. |
| `border-beam` (`--animate-border-beam`) | `calc(var(--duration) * 1s)` (site-set) | `linear`, infinite | continuous | `offset-distance: 0 → 100%` along a rect path | `globals.css:86-90`; `border-beam.tsx:41,44` | **Impossible-no-equivalent** — `offset-path`/CSS mask; approximate with a static violet 1px edge. |
| `animate-accordion-down` / `animate-accordion-up` | tw-animate default (no explicit duration in file) | library default | Radix accordion state | height | `components/ui/accordion.tsx:58`; import `globals.css:2` | **Approximation** — show/hide without height interpolation. |

### 1.5 Tailwind `animate-*`/`transition-*` utilities observed in components

| Class / name | Duration | Easing | Trigger | Properties | Source | GPUI feasibility |
|---|---:|---|---|---|---|---|
| `animate-in fade-in duration-100` (menu dropdowns + submenus) | 100 ms | tw-animate default | menu open | opacity | `menu-bar.tsx:123,199`; `08_MENUS_TOOLBARS.md:228-230,250-253` | **Approximation** — opacity ticker. |
| `animate-in fade-in slide-in-from-top-1 duration-100` (context menus) | 100 ms | default | right-click | opacity + Y translate | `portal-overlay.tsx:115`; `timeline/context-menu.tsx:79`; `panels/project-panel.tsx:135`; `06_ANIMATIONS.md:895` (research/10) | **Approximation** — opacity + offset ticker. |
| `animate-out fade-out-0 zoom-out-95` / `animate-in zoom-in-95` (shadcn popover/dropdown/tooltip/dialog) | library default (dialog content adds `duration-200`) | default | Radix state | opacity + scale 0.95↔1 | `popover.tsx:33`; `dropdown-menu.tsx:45,233`; `tooltip.tsx:54`; `dialog.tsx:63`; `color-picker/popover.tsx:20` | **Approximation** — static state; scale ticker optional. |
| `animate-spin` (loaders) | library default (no duration declared in repo sources) | library default | loading state | `rotate 360°` infinite | `loading-screen.tsx:13`; `MediaSearchPanel.tsx:75`; `MediaResultCard.tsx:208`; `images.tsx:144`; `captions.tsx:248` | **Approximation** — manual rotation ticker (implementable with a timer). |
| `animate-pulse` (skeletons/status dots) | library default (no duration declared in repo sources) | library default | loading / dirty state | opacity pulse | `MediaSearchPanel.tsx:27,34`; `images.tsx:101`; `menu-item/videos.tsx:105`; `navbar.tsx:495`; `08_MENUS_TOOLBARS.md:126,758` | **Approximation** — manual opacity ticker; no shimmer keyframe exists in source (grep `shimmer` returns no matches; skeletons are `animate-pulse`). |
| `transition-[color,background-color,border-color] duration-200` (media tool buttons) | 200 ms | default ease | hover/active | colours | `media-toolbar.tsx:230`; `menu-list.tsx:94` | **Approximation** — colour swap. |
| `transition-[color,background-color,border-color] duration-150` (editing/timeline rails) | 150 ms | default | hover/active | colours | `editing-toolbar.tsx:222`; `timeline-toolbar.tsx:206,223`; `timeline-markers.tsx:358` | **Approximation** — colour swap. |
| `transition-[background-color] duration-150` (Export button) | 150 ms | default | hover | background | `navbar.tsx:608` | **Approximation** — colour swap. |
| `transition-opacity duration-150` (volume bubble) | 150 ms | default | drag/mixed | opacity | `media-toolbar.tsx:165` | **Approximation** — opacity ticker. |
| inline `bottom 120ms ease-out, box-shadow 150ms ease` (volume thumb idle) | 120 / 150 ms | `ease-out`, `ease` | end of drag | `bottom`, `box-shadow` | `media-toolbar.tsx:208`; `08_MENUS_TOOLBARS.md:743-744` | **Approximation** — position ticker; shadow swap. |
| `transition-[width] duration-300` (progress bars) | 300 ms | default | progress change | width | `progress-bar.tsx:9`; `timeline/header.tsx:851`; `auto-cut-silence-panel.tsx:354` | **Implementable** — animate width px. |
| `transition-[height] duration-[50ms] ease-linear` (waveform meter) | 50 ms | `linear` | meter level | height | `sidebar-panels.tsx:243` | **Implementable** — animate height px. |
| `transition-[height]/[left]/[width] duration-75` (audio meters) | 75 ms | default | meter level | height/left/width | `analysis-dock.tsx:169,186,202`; `mixer-strips.tsx:79`; `console-limiter.tsx:91`; `console-dynamics.tsx:298` | **Implementable** — animate px values. |
| `transition-transform duration-200` (accordion chevron / copy icons) | 200 ms | default | state | rotate/transform | `accordion.tsx:44`; `copy-button.tsx:31,38` | **Approximation** — manual rotation. |
| `transition-transform group-hover:scale-110` (slider thumbs, gallery cards) | tw default | default | hover | `scale(1.1)` | `06_ANIMATIONS.md:422,708-709,787` | **Approximation** — manual scale ticker. |
| `transition: border-color .1s ease, box-shadow .1s ease, background-color .1s ease` (word selector) | 100 ms | `ease` | hover/select | border, shadow, background | `06_ANIMATIONS.md:720,423` | **Approximation** — colour swap. |
| word card `transition-[border-color,background-color,box-shadow]` / chevron `transition-transform rotate-180` | no explicit duration | default | active/expanded | colours, rotate | `06_ANIMATIONS.md:421,739-740` | **Approximation** — static states. |
| VCS workspace pill `transition-colors` | no explicit duration | default | workspace change | colours | `navbar.tsx` per `08_MENUS_TOOLBARS.md:96-98`; inline `.agentx-btn` style `background-color 150ms ease, color 150ms ease` at `08_MENUS_TOOLBARS.md:112` | **Approximation** — static active state; Agent X button can use a 150 ms ticker. |
| VCS dirty-dot pulse / waveform meter dot | `animate-pulse` | default | dirty / meter-visible | opacity | `08_MENUS_TOOLBARS.md:126,758`; `timeline-overlays-layer.tsx:156` | **Approximation** — opacity ticker. |

---

## 2. Required specific coverage

### 2.1 Genie hide/show — exact numbers

- Durations: `GENIE_DURATIONS = { hide: 420, show: 380 }`, retuned from 620/560 into a
  300–450 ms budget (`genie-animation.ts:148-152`).
- Easings: hide/layout `cubic-bezier(0.32,0.72,0,1)`; show `cubic-bezier(0.16,1,0.3,1)`
  (`genie-animation.ts:154-158`). Catalog mirror: `lib/animation/catalog.ts:81-97` with
  `features: ["transform","opacity","filter"]` (`06_ANIMATIONS.md:79-81`).
- Path: quadratic Bézier from panel centre to dock visual anchor
  (`dockCx = dock.left + dock.width×0.48`, `dockCy = dock.top + dock.height×0.52`);
  `bow = clamp(len×0.08, 30, 100)`; 14 samples → **15 keyframes**; show uses `bow×0.75`
  (`06_ANIMATIONS.md:93-104`).
- Scale: hide X leads, Y lags; show X expands faster; `clampedDockScale ∈ [0.08,0.22]`
  (`06_ANIMATIONS.md:103-115`). Warp: `skewY = ±2.5°·sin(πt)`, `rotateX = 3°·sin(πt)`,
  `perspective(1600px)`; show overshoot 1.5% at `tRaw > 0.88`; end blur 0→0.75 px in the
  final 10% of hide only (`06_ANIMATIONS.md:117-131`).
- Dock fallback rect when `[data-genie-dock="window"]` is degenerate:
  `DOMRect(innerWidth/2 - 6, 8, 12, 12)` (`06_ANIMATIONS.md:47-50`).
- Host overlay: `position:fixed`, `pointerEvents:none`, `zIndex:5` (inside navbar z-200,
  below menus z-10000), `transformOrigin:center center`, `willChange:"transform, opacity, filter"`
  (`06_ANIMATIONS.md:169`).
- Reduced motion: `matchMedia("(prefers-reduced-motion: reduce)")`, SSR-guarded
  (`06_ANIMATIONS.md:141-142`); caller does a cheap fade instead.

**GPUI:** exact WAAPI is impossible (no WAAPI/`filter`/`perspective` on `Div`). Closest:
manual 15-step transform+opacity interpolation with `cx.notify()` ticks; omit blur and 3D
warp, keep the bow path and asymmetric X/Y scale. All DOM-only scaffolding (snapshot
cloning, canvas copy, fixed-host stacking hacks, `settleLayoutNow`,
`waitForGeometryStable`, containing-block sweeps, portal, WAAPI capability rejection)
should be dropped, keeping only the visual timing (`06_ANIMATIONS.md:795-809`).

### 2.2 Expansion flight, formula and scrim

**Exact expanded-rect formula** (source, not paraphrase):

```
maxW       = isTimeline ? 1440 : 800
sideMargin = isTimeline ? 32   : 56
w          = min(maxW, max(360, vw - sideMargin))
h          = min(700, max(320, vh - 120))
left       = (vw - w) / 2
centeredTop= (vh - h) / 2
top        = max(48 + 12 = 60, centeredTop)
```

Citation: `apps/editor-ui/src/features/editor/panels/panel-expand-animation.ts:16-23`
(constants), `:43-56` (formula). GPUI mirror constants:
`apps/native-gpui/src/geometry.rs:33-39` (`EXPAND_MAX_W=800`, `EXPAND_MAX_W_TIMELINE=1440`,
`EXPAND_SIDE_MARGIN=56`, `EXPAND_SIDE_MARGIN_TIMELINE=32`, `EXPAND_MAX_H=700`,
`EXPAND_V_MARGIN=120`, `EXPAND_NAVBAR_GAP=12`). DOM measurement confirms timeline expanded
at (80,100) 1440×700 on a 1600×900 viewport (`ALL_ABOUT_FRONTEND.md:471-481`).

- Flight: `PANEL_FLIGHT_MS = 420`; expand easing `cubic-bezier(0.16,1,0.3,1)`;
  collapse `cubic-bezier(0.7,0,0.84,0)` (`panel-expand-animation.ts:25-36`). The flight
  deliberately animates `left/top/width/height` so children reflow at natural scale
  (`:27-29,72-78`).
- Content reveal at **260 ms** (`:33`; `06_ANIMATIONS.md:305`); legacy fold 140 ms (`:37`).
- Scrim: `fixed inset-0 z-[9998] bg-black/40 backdrop-blur-[6px]
  transition-[background-color,backdrop-filter] duration-[480ms]
  ease-[cubic-bezier(0.16,1,0.3,1)]`, `opacity` toggled 0↔1, visible after **20 ms**
  (`resizable-panel-wrapper.tsx:80-89`; `06_ANIMATIONS.md:302,340-345`).
- Content hide: `.panel-expand-group` opacity **180 ms**, transform **180 ms**
  (`translateY(-8px)`), clip-path **200 ms** (`inset(0 0 65% 0)` for `.panel-expand-list`),
  all `cubic-bezier(0.16,1,0.3,1)` with `--peg-delay`
  (`genie-panel.tsx:27-44`; `06_ANIMATIONS.md:349-352`).
- Selection ring: 1px inset `rgba(167,139,250,0.4)`, z-50, opacity **300 ms**
  (`resizable-panel-wrapper.tsx:113-120`).
- Close chrome: 8px from top/right, z-10000, `bg rgba(0,0,0,0.5)`, hover
  `rgba(167,139,250,0.4)`, `transition-colors` (`resizable-panel-wrapper.tsx:122-136`).
- FullscreenCls strings: floating active `fixed z-[9999] bg-[#18181D] border
  border-white/10 shadow-[0_0_0_1px_rgba(255,255,255,0.03),0_24px_64px_rgba(0,0,0,0.55),
  0_12px_28px_rgba(0,0,0,0.35),inset_0_1px_0_rgba(255,255,255,0.04)] overflow-hidden`;
  monitor `z-[9999] w-full max-w-[800px] max-h-[700px] …`; non-floating
  `fixed inset-0 z-[9999] bg-card` (`resizable-panel-wrapper.tsx:68-74`).
- Timeline 3-stage collapse: 135/245/135 = 515 ms, compressed height
  `max(80, from.height×0.52)` (`06_ANIMATIONS.md:270-277`).

**GPUI:** rect flight, ring opacity, 20/260 ms timers and content opacity/translate are
**implementable** with GPUI px layout + ticker. Scrim is **partial** (no blur), content
clip-path is **impossible-no-equivalent** (use an opaque bottom-65% overlay), and the
navbar/dropdown z-ladder must be recreated by child order
(`PROGRESS_LOG.md:189-201`).

### 2.3 Hover, dock/pill and tab-underline highlights

- Global button/tab/input hover transitions: `globals.css:313-359,362-379,403-419`;
  media/editing/timeline tool buttons 200/150 ms (`media-toolbar.tsx:230`,
  `editing-toolbar.tsx:222`, `timeline-toolbar.tsx:206,223`).
- Workspace pills: active `bg-primary/15 text-primary`, inactive
  `text-muted-foreground hover:text-foreground`, `transition-colors`
  (`08_MENUS_TOOLBARS.md:93-98`); Agent X button inline 150 ms colour transition
  (`08_MENUS_TOOLBARS.md:112`).
- Dock pulse: `.genie-dock-pulse` 140 ms, scale 1→1.02→1 hide, 1→1.015→1 show, brightness
  1→1.12→1 (`genie-panel.tsx:18-26`; `panel-animation-layer.tsx:63-69`).
- Tab underline highlights: `[data-slot="tabs-trigger"][data-state="active"]` uses
  `box-shadow: inset 0 -2px 0 #A78BFA` (`globals.css:393-399`); Project panel Media/Effects
  tabs use `border-b-2 transition-colors` with active `border-primary`
  (`project-panel.tsx:960-981`, measured 35.5 px tab bar at `ALL_ABOUT_FRONTEND.md:260-262`);
  tab strip uses `transition-colors` with focus ring `#A78BFA/60`
  (`components/ui/tab-strip.tsx:61`). All are static-state swappable in GPUI.

### 2.4 Loading shimmer / spinners (actual source state)

- No `shimmer` keyframes exist in source (grep over `apps/editor-ui/src` returns no
  `@keyframes shimmer` / `shimmer` UI usage); skeletons use `animate-pulse`:
  `MediaSearchPanel.tsx:27,34,118`; `images.tsx:101`; `menu-item/videos.tsx:105`.
- Spinners are `Loader2 … animate-spin` or a CSS border spinner:
  `loading-screen.tsx:13` (`border-2 border-t-transparent animate-spin`),
  `MediaSearchPanel.tsx:75`, `MediaResultCard.tsx:208`, `timeline/header.tsx:834`,
  `source-control-panel.tsx:887`, `native-export-setup-modal.tsx:122`.
- Preview timers that drive animation (data-model chrome): initial 100 ms start, replay
  every 800 ms when stopped, 50 ms restart on parameter change, `totalMs + 300` stop
  (`06_ANIMATIONS.md:685-696`).
- Other motion-driving timers: VCS poll 5000 ms (`08_MENUS_TOOLBARS.md:50-51`); scope
  render throttle ~15 fps (`setTimeout(66) → rAF`) while playing
  (`05_SCOPES.md:284-285`, `:682`); false-colour scope 400 ms timer ≈2.5 fps
  (`05_SCOPES.md:593-596`); rotary wheel 150 ms gesture-settle debounce
  (`07_CONTROLS.md:639-646`); keyframe stopwatch 220 ms click/double-click debounce
  (`07_CONTROLS.md:350-358`).

**GPUI:** spinners/pulses are **approximation** (manual rotation/opacity ticker; no CSS
animation engine in 0.2.2), timers are **implementable**.

---

## 3. GPUI 0.2.2 feasibility summary

| Class | Animations | Closest achievable result |
|---|---|---|
| **Implementable** (explicit px/opacity/timer) | rect flight expand/collapse, timeline 3-stage collapse, ring opacity, content opacity + translateY, progress/meter width/height, all timers/debounces, reduced-motion fallback | Deterministic GPUI layout (`geometry.rs` mirrors) + `cx.notify()`/refresh ticker (`docs/10_UI_PORT_ATLAS/gpuui_conversion/06_PERFORMANCE_AND_RENDERING_STRATEGY.md:22` verifies `Context::notify()` requests a re-render); exact px endpoints and durations preserved. |
| **Approximation** (manual ticker needed; no CSS transition) | all hover/state colour transitions, tab underline state, pill/dock scale, spinner rotation, pulse opacity, menu fade/zoom, genie path (transform+opacity only) | Static `hover()` colours plus a small number of interpolated frames; keep timing/easing numbers verbatim; drop `filter`, `perspective`, `skew`, `box-shadow` interpolation. |
| **Impossible-no-equivalent** | `clip-path: inset(...)`, `backdrop-filter: blur(6px)`, CSS `filter: blur`, `offset-path`/`offset-distance` border-beam, WebKit scrollbar styling, CSS `@keyframes` as a mechanism | Opaque overlay for clip; pre-blurred or static translucent scrim (`0x00000066`); static violet edge for beam; custom GPUI scrollbar with static hover colours. |

Additional 0.2.2 constraints: no CSS `z-index` (tree order instead,
`PROGRESS_LOG.md:189-201`); no `on_double_click` (`click_count == 2`,
`19_FRONTEND_MIND_MAP.md:157`); `Rgba` literals are `0xRRGGBBAA` (see
`04_COLOR_AND_GRADIENT_ATLAS.md §5`); gradients are approximated with solid tokens
(`14_VISUAL_PARITY_PROGRESS.md:101-104`). The shipped GPUI port already maps genie motion
to `shell::PanelMotion` with "hide 420/show 380ms, reduced-motion instant"
(`docs/10_UI_PORT_ATLAS/gpuui_conversion/02_COMPONENT_MIGRATION_INVENTORY.md:20`).

---

## 4. Scrolling & interconnection

### 4.1 Root scroller and scrollbar styling

- Document root is locked: `html, body { overflow:hidden; width:100%; max-width:100%;
  overscroll-behavior:none }` so native drag auto-scroll cannot shift the whole `<body>`
  (`globals.css:271-283`). There is exactly **one** outer scroller design: all scrolling
  happens inside nested panel containers.
- WebKit scrollbar: 10×10 px, transparent track, thumb `#34343E` with 2 px transparent
  border and `background-clip: content-box`, radius 999px, 150 ms background transition;
  hover `#414150`; corner transparent (`globals.css:499-520`). Firefox:
  `scrollbar-width: thin; scrollbar-color: #34343E transparent` (`globals.css:521-525`).
- Radix `ScrollArea` custom classes: `.ScrollAreaRootH` bottom/left absolute
  (`globals.css:716-723`); `.ScrollAreaRootV` top/right (`:725-732`);
  `.ScrollAreaViewport` 100%/opacity 0 (`:734-739`); `.ScrollAreaScrollbar`
  `touch-action:none`, padding 2px, 160 ms ease-out background hover (`:741-761`);
  `.ScrollAreaThumb` `var(--zinc-700)`, radius 10px, with a 44×44 px touch target
  (`:763-780`). `[data-slot="scroll-area-viewport"] > * { display:block !important }`
  (`:906-908`).
- Hidden scrollbar utilities: `.no-scrollbar` (`display:none`, width/height 0,
  `scrollbar-width:none`, `-ms-overflow-style:none`, `globals.css:910-919`) and Tailwind
  `scrollbar-hidden!` / `scrollbar-none` used by media toolbar, menu rail, audio workspace,
  keyframe strip (`media-toolbar.tsx:512`; `menu-list.tsx:184`;
  `keyframe-editor-strip.tsx:265`; `audio-editor-toolbar.tsx:181`; `audio-browser.tsx:303`).
- GPUI note: `.overflow_y_scroll()`/`.overflow_x_scroll()` require `.id(...)`
  (`19_FRONTEND_MIND_MAP.md:159`); native scrollbar styling has no equivalent.

### 4.2 Every scroll container (direction and role)

| Container | Direction | Sticky / fixed behaviour | Interconnection | Source |
|---|---|---|---|---|
| Timeline lane scroller `[data-timeline]` | both (`overflow-auto`) | fixed 140 px track-header column | `scrollLeft` feeds ruler, markers and playhead; zoom anchors viewport-centre time; wheel locks to dominant axis | `timeline/timeline.tsx:638`; `ALL_ABOUT_FRONTEND.md:363-371` |
| Timeline track-header column | vertical | its `scrollTop` is mirrored to the lane scroller | two-way vertical sync with lanes | `ALL_ABOUT_FRONTEND.md:365` |
| Timeline ruler | horizontal (follows `scrollLeft`) | canvas, ticks from ladder `[0.01…60]` | redraws on scroll | `ALL_ABOUT_FRONTEND.md:359-362` |
| Keyframe Editor strip body | both (`overflow-auto no-scrollbar`) | sticky 176 px property column (`sticky left-0 z-10`), sticky ruler (`sticky top-0 z-20`), 26 px lanes | playhead at `176 + playhead×pps/1000`; shares playhead store with timeline | `keyframe-editor-strip.tsx:264-265,308`; `keyframe-strip-ruler.tsx:36,47`; `ALL_ABOUT_FRONTEND.md:405-421` |
| Media toolbar strip | horizontal (`overflow-x-auto scrollbar-hidden!`) | — | volume slider anchor recalculated on resize/scroll(capture) | `media-toolbar.tsx:512`; `08_MENUS_TOOLBARS.md:727` |
| Menu rail | horizontal (`overflow-x-auto scrollbar-hidden!`) | fade overlays driven by `scrollLeft` vs `scrollWidth-clientWidth` + ResizeObserver | scroll state toggles 32 px edge fades | `menu-list.tsx:184`; `08_MENUS_TOOLBARS.md:488-493` |
| `menu-list-horizontal` inner / mobile drawer body | horizontal / vertical | — | same `handleMenuItemClick` logic | `menu-list-horizontal.tsx:109,134` |
| Project panel asset list | vertical (`no-scrollbar`) | — | shares `useUploadStore` with dropdowns and Source drop target | `panels/project-panel.tsx:1028`; `ALL_ABOUT_FRONTEND.md:620` |
| Effect Controls panel body | vertical (`overflow-y-auto overflow-x-hidden no-scrollbar`) | — | 36 px property rows, sliders write same project state | `effect-controls/effect-controls-inner.tsx:118`; `ALL_ABOUT_FRONTEND.md:381-399` |
| Keyframe panel rows / collapsible timeline | vertical | `.panel-expand-group` with `--peg-delay: 32ms` | shares `useKeyframeStore` with strip and Curve tab | `panels/keyframe-panel.tsx:417,484`; `ALL_ABOUT_FRONTEND.md:618` |
| Video Scopes render area | vertical (`overflow-y-auto overflow-x-hidden no-scrollbar`) | grid cards fixed by `getGridStyle` | one shared frame capture, sequence-gated ~15 fps | `video-scopes-panel/part_01.tsx:430`; `05_SCOPES.md:144-149,272-286` |
| Scopes 6-up / 4-up / color-workspace panels | vertical + tab strips horizontal | — | share `ScopeData` capture and tab state | `05_SCOPES.md:663-665,686-690,694-700` |
| Panel tab strips (`studio-tabbar`, transitions) | horizontal (`overflow-x-auto no-scrollbar`) | — | active tab drives underline colour | `layout/sidebar-panels.tsx:94`; `panels/transition-panel.tsx:665` |
| AI chat transcript | vertical | sticky header (`sticky top-0 z-10`) and sticky composer/footer (`sticky bottom-0`) | auto-scrolls to bottom on new message with `behavior:"smooth"` | `ai/ui/ai-input.tsx:514,617`; `ai/ui/ai-panel.tsx:551`; `panels/agenting-workspace.tsx:494` |
| AI model/slash menus | vertical (`max-h-64` / `max-h-[320px]`) | positioned `fixed z-[1000]` | keyboard selection uses `scrollIntoView({block:"nearest"})` | `ai/ui/ai-model-menu.tsx:157`; `ai/ui/ai-input.tsx:466,506,375,382` |
| AI settings dialog | vertical (`max-h-[90dvh]`) | — | `scrollIntoView({block:"nearest"})` on focus | `ai/ui/ai-settings-dialog.tsx:466,182,193` |
| Find dialog / keyframe panel focus | vertical | — | `scrollIntoView({block:"nearest"})` brings selected row into view | `08_MENUS_TOOLBARS.md:414-420`; `panels/keyframe-panel.tsx:171` |
| Curve tab / preset rail / gallery / effects lists | vertical + horizontal rails | `sticky top-0 z-10` header | share curve/keyframe state | `curves/graph/curve-tab.tsx:326,349`; `preset-rail.tsx:139,168`; `color-workspace/gallery/gallery-panel.tsx:33,54` |
| Audio workspace consoles/racks/meters | horizontal rack strips + vertical panes | — | meter bars animate width/left/height at 75 ms | `audio-workspace/core-console.tsx:176`; `effect-rack.tsx:285`; `mixer-strips.tsx:433`; `automation-dock.tsx:393`; `analysis-dock.tsx:135,169,186,202` |
| Radix `ScrollArea` wrappers (generic panels/dialogs) | vertical | thumb min 44×44 touch target | shared styling via globals.css classes | `components/ui/scroll-area.tsx` (per `globals.css:716-780`) |
| Modals / history dialogs | vertical sub-lists (`max-h-40`, `max-h-60`, `max-h-[60vh]`) | overlay `fixed inset-0` | open/close driven by modal state | `history/combine-dialog.tsx:149,220`; `history/history-workspace-modal.tsx:321,861`; `timeline/add-tracks-modal.tsx:93` |

### 4.3 Smooth scroll and scroll-into-view

- `bottomRef.current?.scrollIntoView({ behavior:"smooth", block:"end" })` — AI chat
  (`ai/ui/ai-panel.tsx:551`) and Agenting workspace
  (`panels/agenting-workspace.tsx:494`).
- `scrollIntoView({ block:"nearest" })` (no smooth behaviour) — AI settings
  (`ai/ui/ai-settings-dialog.tsx:182,193`), AI input (`ai/ui/ai-input.tsx:375,382`),
  keyframe panel (`panels/keyframe-panel.tsx:171`).
- No global `scroll-behavior: smooth` declaration exists in `globals.css` (grep confirms;
  only `overscroll-behavior:none` at `:282`). Smoothness is per-call.

### 4.4 How scroll ties panels together

1. **Timeline coupling** — a single external `scrollLeft` store feeds ruler, markers and
   playhead; zoom keeps viewport-centre time anchored; two-axis wheel input locks to the
   dominant axis; track headers mirror `scrollTop` (`ALL_ABOUT_FRONTEND.md:363-371`).
2. **Keyframe coupling** — strip, Keyframes tab and Curve tab share one keyframe store and
   playhead; the strip's sticky 176 px gutter and 26 px lanes scroll horizontally in sync
   with the playhead line (`ALL_ABOUT_FRONTEND.md:311-312,405-419`; `keyframe-editor-strip.tsx:265,308`).
3. **Shared project data** — Timeline ↔ Program Monitor ↔ Effect Controls ↔ Keyframe
   Panel ↔ Scopes read one engine store; Volume slider and Effect Controls Audio row edit
   the same `details.volume` 0–200 % field live (`ALL_ABOUT_FRONTEND.md:617-621`).
4. **Panel visibility / expansion** — Window menu, shell layout, floating wrappers and
   Agent X toggle share one visibility context; expansion adds scrim z-9998, panel z-9999,
   close z-10000 and a placeholder that keeps the original slot occupied
   (`ALL_ABOUT_FRONTEND.md:615,623`; `06_ANIMATIONS.md:321-345`).
5. **Dock anchoring** — the genie dock is the `Window` menu header
   (`08_MENUS_TOOLBARS.md:18-20`); the volume portal and media dropdowns re-anchor on
   scroll/resize capture (`08_MENUS_TOOLBARS.md:727`; `menu-list.tsx:491-493`).
6. **Scroll-linked fades** — horizontal menu rail fades appear/disappear from scroll
   position (`08_MENUS_TOOLBARS.md:491-493`).
7. **Not shared** — Source Monitor vs Program Monitor and Source In/Out vs timeline clip
   range are deliberately independent (`ALL_ABOUT_FRONTEND.md:624`).

**GPUI port rule:** reproduce each container as its own scrollable entity with an `.id()`
(`19_FRONTEND_MIND_MAP.md:159`), implement timeline scroll sync via shared float state
rather than DOM `scrollLeft`, and replace sticky/fixed behaviour with explicit child
ordering plus non-scrolling overlay entities (`PROGRESS_LOG.md:189-201`).
