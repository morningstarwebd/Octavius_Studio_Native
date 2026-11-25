# 06 — ANIMATIONS (exhaustive source-of-truth research)

Base: `D:\Octavius_Studio_Native\apps\editor-ui\src\`
Files read in full (14):

| # | File | Domain |
|---|------|--------|
| 1 | `features/editor/panels/genie-animation.ts` | UI chrome — genie math/config |
| 2 | `features/editor/panels/panel-animation-layer.tsx` | UI chrome — genie overlay + FLIP + geometry gate |
| 3 | `features/editor/panels/panel-expand-animation.ts` | UI chrome — panel expand/collapse flight |
| 4 | `features/editor/layout/use-panel-fullscreen-animation.ts` | UI chrome — fullscreen phase state machine |
| 5 | `features/editor/layout/resizable-panel-wrapper.tsx` | UI chrome — shell/scrim/chrome rendering |
| 6 | `features/editor/layout/editor-context.tsx` | UI chrome — fullscreen context, floating IDs, phase type |
| 7 | `features/editor/player/animated/presets.ts` | VIDEO CONTENT — legacy Remotion preset catalog |
| 8 | `features/editor/player/animated/types.ts` | VIDEO CONTENT — data model |
| 9 | `features/editor/player/animated/css-keyframes/frame-based-style.ts` | VIDEO CONTENT — scrub-compatible style math |
| 10 | `features/editor/player/animated/css-keyframes/gallery-keyframes.ts` | VIDEO CONTENT — keyframe CSS + easing functions |
| 11 | `features/editor/panels/animation-gallery-panel/part_01.tsx` | VIDEO CONTENT — gallery catalog, slider, word selector, card |
| 12 | `features/editor/panels/animation-gallery-panel/part_02.tsx` | VIDEO CONTENT — gallery panel container + dispatch |
| 13 | `features/editor/panels/components/animations-section/part_01.tsx` | VIDEO CONTENT — inspector Animation section + card + slider |
| 14 | `features/editor/panels/components/animations-section/part_02.tsx` | VIDEO CONTENT — inspector word selector |

Supporting files read for authoritative spec values (not part of the 14, referenced by them):
`lib/animation/catalog.ts` (panel/clip specs), `lib/animation/drivers/waapi.ts` (WAAPI driver), `docs/10_UI_PORT_ATLAS/gpuui_conversion/research/00_INDEX.md` (research rules).

---

## 0. THE TWO WORLDS — classification up front

**A. UI CHROME MOTION (recreate natively in GPUI)** — files 1–6. This is editor window/panel choreography:
- Genie hide/show of panels into the macOS-style "Window" dock (WAAPI keyframes, quadratic-bezier path, perspective/skew/scale warp, snapshot overlay).
- FLIP reorganization of neighboring panels after a layout collapse.
- Floating-panel expand/collapse rect flight (animating `left/top/width/height`).
- Scrim fade + backdrop blur, selection-ring fade, dock pulse, close-chrome hover colors.
- Geometry-stability gates and containing-block sweeps that exist only to make DOM fixed positioning reliable. **These are DOM-specific workarounds; GPUI does not need them, but it does need the same *visual* timing.**

**B. VIDEO-CONTENT KEYFRAME ANIMATION (data model, NOT GPUI chrome)** — files 7–14. These presets animate captions/text inside the exported video, are stored in clip `details`, are evaluated against the playhead (scrub-compatible), and are rendered by CSS inline styles / Remotion in the player. In GPUI these remain **serialized data + a frame evaluator**, not editor UI motion. The gallery panel chrome (cards, sliders, word selector) is UI to recreate; the presets and easing functions are the data model to port verbatim.

A one-line test: if the animation's duration is in **milliseconds and the target is a panel/DOM element** → GPUI chrome motion. If its duration is in **frames (`durationInFrames`) or derived from `clipDurationMs`/playhead** → video-content data model.

---

# PART A — UI CHROME MOTION

## A1. `genie-animation.ts` — dock target, snapshot, and genie keyframe math

### A1.1 Dock resolution (`getDockRect`, lines 17–24)
- Selector: `document.querySelector<HTMLElement>('[data-genie-dock="window"]')`.
- Returns `el.getBoundingClientRect()` unless `r.width < 1 || r.height < 1` (degenerate → `null`).
- Fallback in caller (`panel-animation-layer.tsx` 112–115): `new DOMRect(window.innerWidth / 2 - 6, 8, 12, 12)` — a 12×12 rect, 8px from top, horizontally centered (offset −6).

### A1.2 Snapshot abstraction (`createPanelSnapshot`, lines 60–142)
Invariant stated in code: *exactly one representation visible at any frame*; overlay host is transparent (`pointer-events:none; background:transparent`).

Container (`container` div):
- `width = rect.width px`, `height = rect.height px`
- `overflow = "visible"`, `position = "relative"`, `background = "transparent"`, `pointerEvents = "none"`
- `borderRadius` captured from source computed style, fallback `"8px"`
- `boxShadow` captured from source computed style, fallback `"0 8px 32px rgba(0,0,0,0.45)"`
- Radius/shadow applied to the **clone** (not the container) to avoid black-box artifact under perspective/skew.

DOM-only path (`hasCanvas === false`): `source.cloneNode(true)`, remove `id`, `width/height = 100%`, `pointerEvents = none`, `margin = 0`, radius/shadow only if unset/none, `overflow = hidden`, strip all `data-genie-panel` attributes from descendants; result `kind: "dom-clone", hasLiveContent: false`.

Live-content path (`querySelector("canvas, video") !== null`): same clone setup, then:
- For each `<canvas>`: set `dst.width = src.width`, `dst.height = src.height`, `dst.getContext("2d")?.drawImage(src, 0, 0)`; failures swallowed (WebGL readback can be tainted).
- For each `<video>`: create a `<canvas>` sized `videoWidth || clientWidth || 320` × `videoHeight || clientHeight || 180`, `drawImage(src, 0, 0, c.width, c.height)`, then `dst.replaceWith(c)`.
- Result `kind: "canvas-captured", hasLiveContent: true`.
- Snapshot kinds: `"dom-clone" | "canvas-captured"`.

### A1.3 Durations and easings — exact constants (lines 148–158)
```
GENIE_DURATIONS = { hide: 420, show: 380 }          // retuned from 620/560; budget 300–450 ms
GENIE_EASINGS   = {
  hide:   "cubic-bezier(0.32, 0.72, 0, 1)",
  show:   "cubic-bezier(0.16, 1, 0.3, 1)",
  layout: "cubic-bezier(0.32, 0.72, 0, 1)",
}
```
Catalog mirror (`lib/animation/catalog.ts` 81–97):
- `genie.hide`: `durationMs: 420`, `easing: { kind: "bezier", points: [0.32, 0.72, 0, 1] }`, `features: ["transform","opacity","filter"]`
- `genie.show`: `durationMs: 380`, `easing: { kind: "bezier", points: [0.16, 1, 0.3, 1] }`, `features: ["transform","opacity","filter"]`
- `waapiDriver.run` executes `target.animate(keyframes, { duration: spec.durationMs, easing, fill: "forwards" })` and **throws/returns capability failure** for unexpressible specs (capabilities: opacity, transform, filter, color, path, fill). `panel-animation-layer` throws `Unknown genie panel animation: <dir>` for missing spec and `Genie animation unsupported: <reason>` for capability failure — never silently approximates.

### A1.4 Curve math (`bezierPoint`, `computeBow`, lines 165–197)
```
bezierPoint(from, to, control, t):
  u = 1 - t
  x = u*u*from.x + 2*u*t*control.x + t*t*to.x
  y = u*u*from.y + 2*u*t*control.y + t*t*to.y
computeBow(len) = clamp(len * 0.08, 30, 100)   // was len*0.18 (~180px max)
```

### A1.5 `buildGenieKeyframes(from, dock, direction)` — exact sequence (lines 199–305)
1. `fromCx = from.left + from.width/2`, `fromCy = from.top + from.height/2`.
2. Dock **visual anchor** (text midpoint bias): `dockVisualCx = dock.left + dock.width * 0.48`, `dockVisualCy = dock.top + dock.height * 0.52`.
3. `dx = dockCx - fromCx`, `dy = dockCy - fromCy`, `len = hypot(dx,dy) || 1`, unit normal `nx = -dy/len`, `ny = dx/len`.
4. `centreInfluence = 0.05`, `bow = computeBow(len)`.
5. `towardsCentreX = innerWidth/2 - (fromCx+dockCx)/2`; `towardsCentreY = 40 - (fromCy+dockCy)/2`.
6. `sign = (nx*towardsCentreX + ny*towardsCentreY >= 0) ? 1 : -1`.
7. `bowForDir = hide ? bow : bow * 0.75` (restore uses tighter arc, not a perfect mirror).
8. `control.x = (fromCx+dockCx)/2 + sign*nx*bowForDir + 0.05*towardsCentreX`; `control.y` analogous with `ny`, `towardsCentreY`.
9. `steps = 14` → **15 keyframes** (i = 0…14). Comment: 5 samples was too coarse (tangent kinks).
10. `dockScale = min(0.18, min(dock.width/max(from.width,1), dock.height/max(from.height,1)) * 0.9)`; `clampedDockScale = max(0.08, min(dockScale, 0.22))`.
11. Per-sample `tRaw = i/14`; spatial `t = hide ? tRaw : 1 - tRaw` (timing offsets always use `tRaw`). `p = bezierPoint(fromOrigin, dockOrigin, control, t)`; `tx = p.x - fromCx`, `ty = p.y - fromCy`.

Non-uniform scale:
```
hide:
  scaleX = 1 - (1 - clampedDockScale) * (0.55*t + 0.45*t^1.6)
  scaleY = 1 - (1 - clampedDockScale*0.55) * (0.35*t + 0.65*t^1.25)
show:  easedT = 1 - t   // 0 at dock, 1 at panel
  scaleX = clampedDockScale + (1 - clampedDockScale) * (0.62*easedT + 0.38*easedT^1.35)
  scaleY = clampedDockScale*0.55 + (1 - clampedDockScale*0.55) * (0.48*easedT + 0.52*easedT^1.45)
```
Hide: X leads, Y lags ("squash into dock"). Show: X expands faster early ("released", not reverse-played).

Warp (reduced from ±6° skew / 8° rotate):
```
skewY   = (hide ? -1 : 1) * 2.5 * sin(π*t) * (dx > 0 ? 1 : -1)
rotateX = 3 * sin(π*t)
perspective(1600px)
```
Show overshoot (1.5%, was 3%): if `show && tRaw > 0.88`: `o = (tRaw-0.88)/0.12`, `overshootScale = 1 + 0.015*sin(o*π)`.

Opacity:
```
hide: t < 0.65 → 1 - 0.08*(t/0.65)
      else     → 1 - 0.08 - 0.92*((t-0.65)/0.35)^1.15
show: easedT = 1-t; opacity = 0.92 + 0.08*min(1, easedT/0.15)
```
Blur: default `"blur(0px)"`; hide only, `t > 0.9` → `blur(${0.75*((t-0.9)/0.1)}px)` (0→0.75px in final 10%; was 0→2px over 30%).

Final keyframe object:
```
{ offset: tRaw,
  transform: `translate(${tx}px, ${ty}px) perspective(1600px) rotateX(${rotateX}deg) skewY(${skewY}deg) scale(${scaleX*overshootScale}, ${scaleY*overshootScale})`,
  opacity: clamp(opacity, 0, 1),
  filter }
```

### A1.6 Reduced motion (line 307–310)
`prefersReducedMotion()` = `window.matchMedia("(prefers-reduced-motion: reduce)").matches`, with SSR guard (`typeof window === "undefined" || typeof window.matchMedia !== "function"` → false).

---

## A2. `panel-animation-layer.tsx` — overlay orchestration, FLIP, geometry gate

### A2.1 Animated panels & ref registry (16–53)
`AnimatedPanel = Exclude<keyof PanelVisibility, "aiChat">`.
`ANIMATED_PANELS` (ordered): `"sourceMonitor"`, `"projectPanel"`, `"preview"`, `"effectControls"`, `"keyframePanel"`, `"timeline"`, `"videoScopes"`.
- `registerPanelRef(panel, el)` writes/deletes `panelRefs: Map<AnimatedPanel, HTMLElement>`.
- `resolveSourceRect`: use own `getBoundingClientRect()` if `width>4 && height>4`; else walk parent chain taking first rect with `width>8 && height>8`; else return own rect.
- `captureLayoutRects()` (523–533): for each animated panel still in document, if `width>=8 && height>=8`, store `new DOMRect(r.x, r.y, r.width, r.height)`.

### A2.2 Dock pulse (`pulseDock`, lines 59–70)
- Selector `[data-genie-dock="window"]`; adds class `genie-dock-pulse`.
- CSS var `--genie-pulse-scale`: hide `"1.02"`, show `"1.015"` (comment spec: hide 1→1.02→1, ~120ms).
- Removal timeout: **140 ms hide / 120 ms show**. Called **before** genie for show (emit) and in `finally` for hide (receive).

### A2.3 `runGenie(panel, direction, opts)` contract (94–231)
Documented contract:
- Hide: capture → create snapshot overlay → START genie → immediately commit hidden state (layout collapses) → animate neighbors → genie reaches dock → cleanup.
- Show: commit visible → mount real panel invisibly → measure destination → genie from dock → fly to destination → reveal real panel → cleanup.

Steps:
1. `prefersReducedMotion()` → return immediately (caller does cheap fade).
2. Resolve `fromRect` (hide via `resolveSourceRect`; show requires `opts.toRect` else return).
3. Snapshot source: hide → real panel; show → destination panel already mounted invisibly; force snapshot opacity `"1"` and first child opacity `"1"`. Fallback (no ref): transparent div with width/height = rect, `borderRadius: "8px"`.
4. Host div `data-genie-host=<panel>`: `position: fixed`, `left/top/width/height` from rect, `pointerEvents: none`, `background: transparent`, `overflow: visible`, `zIndex: "5"` (inside navbar `z-[200]`, below dropdown `z-[10000]`), `transformOrigin: "center center"` (both directions), `willChange: "transform, opacity, filter"`. Appended to closest `.studio-panel` of the dock element (or `document.body`) to sit in navbar stacking context.
5. `buildGenieKeyframes(rect, dock, direction)` + `getPanelAnimation("genie.hide"|"genie.show")` → `waapiDriver.run`. Await `finished`.
6. Show only: `onArrive()` after main animation finishes; then cross-fade host `[{opacity:1},{opacity:0}]` over **140 ms**, easing `"ease-out"`, `fill:"forwards"`.
7. `finally`: `host.remove()`; hide → `pulseDock("hide")`. Catch also calls `onArrive` for show so reveal never gets lost.

### A2.4 FLIP registry & settle (238–287)
`FlipEntry = { el, anim: Animation, cleanup: () => void, timer: number }`; `activeFlipEntries: FlipEntry[]`.
`settleLayoutNow()`: copies and clears registry; each entry → `clearTimeout(timer)`, `anim.finish()` (fallback `cancel()`), `cleanup()`, `anim.cancel()`. Purpose: finish WAAPI FLIPs (with `fill:forwards`) to restore committed layout **before** measuring geometry for expansion; otherwise a transformed ancestor becomes the containing block for `position:fixed`.
`isLayoutAnimating()` = `activeFlipEntries.length > 0`.

### A2.5 Geometry-stability gate (289–367)
```
GEOMETRY_EPSILON_PX    = 1
GEOMETRY_STABLE_FRAMES = 2
GEOMETRY_TIMEOUT_MS    = 900
rectsNear(a,b,eps): |Δleft| ≤ eps && |Δtop| ≤ eps && |Δwidth| ≤ eps && |Δheight| ≤ eps
waitForGeometryStable(target, opts):
  settleLayoutNow(); void document.documentElement.offsetHeight
  loop while performance.now()-start < 900:
    await requestAnimationFrame
    settleLayoutNow(); void target.offsetWidth
    cur = target.getBoundingClientRect()
    if rectsNear(prev,cur): stableCount++; if ≥2 return cur
    else stableCount=0; prev=cur
  return prev   // caller must validate ≥8px before trusting
```
Rationale in code: animation absence ≠ settled layout (ResizeObserver batching, React commit order, nested flex recalc).

### A2.6 Containing-block sweeps (369–521)
- `isComputedFixedContainingBlock(el)`: true if computed `transform !== "none"`, `perspective !== "none"`, `filter !== "none"`, `backdropFilter/webkitBackdropFilter !== "none"`, `willChange` matches `/\b(transform|perspective|filter)\b/`, `contain` matches `/(paint|layout|strict|content)/`, or `containerType` set and ≠ `"normal"`.
- `sweepGenieTransientStyles(target)`: walks `parentElement` chain; only `[data-genie-panel]` ancestors with inline `transform`/`willChange`/`transformOrigin` are neutralized (set to `""`); records stored in `activeSweeps: Map<HTMLElement, SweepRecord[]>`; returns idempotent restore closure; dev-only logs `[genie-sweep] neutralized` and `[genie-sweep] computed containing-block ancestor (not cleared)` (never clears non-Genie styles).
- `restoreGenieTransientStyles(target)`: lookup-by-target restore.
- `sweepAllGenieTransientStyles()`: sweeps every `[data-genie-panel]` element with lingering inline FLIP state; returns restore closure.

### A2.7 `animateFLIP(oldRects, newRects, duration, easing)` (535–597)
For each key present in both maps (disappearing panels are genie-owned):
- Skip the panel if `el.querySelector('[data-expand-flight="active"]')` exists (would become containing block for fixed flight shell).
- `dx = old.left - new.left`, `dy = old.top - new.top`, `sx = old.width / new.width`, `sy = old.height / new.height`.
- Skip if `|dx|<1 && |dy|<1 && |sx-1|<0.01 && |sy-1|<0.01`.
- Host = `el.closest('[data-panel], [data-slot="resizable-panel"]')`; save inline `overflow` + priority; force `overflow: visible !important` (otherwise inverted larger rect clips).
- Set `transformOrigin: "top left"`, `willChange: "transform"`, `transform: translate(dx px, dy px) scale(sx, sy)`; force reflow.
- `el.animate([{transform: inverted}, {transform:"none"}], { duration, easing, fill: "forwards" })`.
- cleanup (once): restore transform/willChange/transformOrigin and host overflow, remove entry from registry; triggered by `finish`, `cancel`, or `setTimeout(cleanup, duration + 80)`.
- Registered in `activeFlipEntries` so `settleLayoutNow()` can fast-forward.

### A2.8 Legacy/misc (599–631)
- `setLayoutAnimating(active, durationMs = 620)` (legacy fallback, no longer main path): on `[data-genie-layout-root]` sets `--genie-layout-duration: <ms>ms` and class `genie-layout-animating`; removes both when inactive.
- `PanelAnimationLayer()` renders `null` (imperative layer).
- `PanelAnimationPortal` creates `<div data-genie-portal="true">` in body, portals children; unused by current fixed-host path.

---

## A3. `panel-expand-animation.ts` — compact ↔ expanded rect flight

### A3.1 Exact geometry constants (lines 13–23)
```
EXPAND_MAX_W                = 800
EXPAND_SIDE_MARGIN          = 56
EXPAND_MAX_W_TIMELINE       = 1440
EXPAND_SIDE_MARGIN_TIMELINE = 32
EXPAND_MAX_H                = 700
EXPAND_V_MARGIN             = 120   // comment: ~12px breathable gap below 48px navbar
NAVBAR_H                    = 48
NAVBAR_GAP                  = 12
```

### A3.2 Timings (25–41)
```
PANEL_FLIGHT_MS                 = 420     // was 620/560/760; budget 300–450ms
PANEL_SHELL_EXPAND_EASING       = "cubic-bezier(0.16, 1, 0.3, 1)"   // = GENIE_EASINGS.show
PANEL_SHELL_COLLAPSE_EASING     = "cubic-bezier(0.7, 0, 0.84, 0)"   // exact time-reverse of expand
PANEL_CONTENT_REVEAL_AT_MS      = 260
PANEL_SHELL_EXPAND_MS           = PANEL_FLIGHT_MS  (back-compat)
PANEL_SHELL_COLLAPSE_MS         = PANEL_FLIGHT_MS  (back-compat)
PANEL_CONTENT_FOLD_MS           = 140  (back-compat)
TIMELINE_COLLAPSE_STAGE1_MS     = 135
TIMELINE_COLLAPSE_STAGE2_MS     = 245
TIMELINE_COLLAPSE_STAGE3_MS     = 135
```
Note: flight deliberately animates `left/top/width/height` (children reflow at natural scale, not bitmap-scaled); only the clock was retuned.

### A3.3 `computeExpandedRect(panelId?)` (43–56)
```
isTimeline = panelId === "timeline"
maxW       = isTimeline ? 1440 : 800
sideMargin = isTimeline ? 32   : 56
w          = min(maxW, max(360, vw - sideMargin))
h          = min(700,  max(320, vh - 120))
left       = (vw - w) / 2
centeredTop= (vh - h) / 2
top        = max(48 + 12 = 60, centeredTop)
return new DOMRect(left, top, w, h)
```

### A3.4 `createPanelFlight` (58–82)
- Returns `null` immediately if `prefersReducedMotion()`.
- Writes inline `left/top/width/height` from `fromRect`, forces reflow, then:
  `el.animate([{left,top,width,height from}, {left,top,width,height to}], { duration, easing, fill: "forwards" })`; exceptions → `null`.
- `runShellExpand` = createPanelFlight with 420 ms + expand easing.
- `runShellCollapse` = createPanelFlight with 420 ms + collapse easing.

### A3.5 `runTimelineThreePhaseCollapse(el, fromRect, dockRect)` (100–142)
- Reduced motion → return.
- `compressedHeight = max(80, fromRect.height * 0.52)`.
- Stage 1 rect: `(from.left, from.top + (from.height - compressedHeight)/2, from.width, compressedHeight)` — vertical squeeze in place.
- `dockCx = dock.left + dock.width/2`, `dockCy = dock.top + dock.height/2`.
- Stage 2 rect: `(dockCx - stage1.width/2, dockCy - stage1.height/2, stage1.width, stage1.height)` — travel to dock centered.
- Total = 135+245+135 = **515 ms**; offsets `o1 = 135/515 ≈ 0.26214`, `o2 = 380/515 ≈ 0.73786`.
- Single animation with 4 keyframes (offset 0 → o1 → o2 → 1, final = raw `dockRect`), `{duration: 515, easing: PANEL_SHELL_COLLAPSE_EASING, fill: "forwards"}`; awaits `finished`, then cancels.

---

## A4. `use-panel-fullscreen-animation.ts` — phase state machine

### A4.1 State & helpers (17–67)
- `COLLAPSE_GRACE_MS = 400` (blocks re-toggle within 400 ms of a collapse).
- Refs: `wrapperRef`, `placeholderRef`, `animRef`, `compactRectRef`, `flightOriginRef`, `timeoutsRef`, `lastCollapseAtRef`, `sweepRestoreRef`; `phase: SidePanelPhase` + `phaseRef` (sync mirror); `isTogglingRef`; `contentHidden`, `scrimVisible` booleans.
- `setPhaseSync` updates ref + state; `queueTimeout(fn, ms)` tracks timers; unmount cleanup clears timers, cancels animation, restores sweeps, clears refs.
- `compactRectRef` reset on `[data-genie-layout-root]` visibility change and on `editor-panel-layout`/`window.resize` events **only when phase is idle** (78–94).

### A4.2 `toggle(e)` (96–142)
- `e.stopPropagation()`; ignore if target closest `[data-no-panel-toggle]`; ignore while `isTogglingRef` or within 400 ms grace (`Date.now() - lastCollapseAtRef.current < 400`).
- If `!isFloating || isMonitor` → plain `setFullscreenPanel(isFullscreen ? null : id)` (no custom animation).
- `phase === "expanding" || "collapsing"` → return.
- `idle`:
  - reduced motion → `setFullscreenPanel(id)`, `setPhaseSync("expanded")`, return.
  - else `await waitForGeometryStable(el)`; re-check phase; `sweepGenieTransientStyles(el)`; measure `r = el.getBoundingClientRect()`.
  - if `r.width < 8 || r.height < 8` → instant: `setFullscreenPanel(id)`, `setPhase("expanded")`.
  - else `compactRectRef = r`, `flightOriginRef = new DOMRect(r.x, r.y, r.width, r.height)`, `setContentHidden(true)`, `setFullscreenPanel(id)`, `setPhase("expanding")`, unlock `isTogglingRef` in `queueMicrotask`.
- `expanded` → `setFullscreenPanel(null)` (collapse).

### A4.3 Expand layout effect (157–226)
- Wait for geometry stability on `placeholderRef` (fallback `wrapperRef`); use stable placeholder rect if `>=8×8` → overwrite `compactRectRef`/`flightOriginRef`; else fall back to flightOrigin/compact/wrapper rect; if still `<8` → instant expanded.
- **Scrim**: `scrimTimer = setTimeout(() => setScrimVisible(true), 20)` — **20 ms** delay after flight start.
- `toRect = computeExpandedRect(id)`; `settleLayoutNow()`; write inline from-rect, force reflow, `willChange = "left, top, width, height"`.
- `runShellExpand` → on `finished`: clear willChange, commit to-rect inline values, `anim.cancel()`, `setPhaseSync("expanded")`.
- `queueTimeout(() => setContentHidden(false), PANEL_CONTENT_REVEAL_AT_MS)` → **260 ms**.
- Cleanup: `cancelled = true`, clear scrimTimer, cancel animation.

### A4.4 Collapse / reset effect (228–255)
When `!isFullscreen && (phase === "expanded" || "expanding")`:
- clear all timeouts, cancel animation; clear inline `willChange/left/top/width/height`; restore sweep; `setScrimVisible(false)`, `setContentHidden(false)`.
- `lastCollapseAtRef = Date.now()` (starts 400 ms grace), `flightOriginRef = null`, `compactRectRef = null`, `setPhaseSync("idle")`.
- No explicit collapse flight is run here — collapse is handled by the rect transition of the shell back to its grid slot (the hook returns to idle; `runShellCollapse` is available to callers). Comment in `panel-expand-animation.ts` calls collapse the exact mathematical reverse of expansion.

### A4.5 Reduced-motion branches (149–155, 257–263)
- If reduced motion: fullscreen+idle → phase `"expanded"`, `contentHidden=false`, `scrimVisible=true`; not fullscreen+expanded → phase `"idle"`, `contentHidden=false`, `scrimVisible=false`. Also forces scrim visibility by phase when no expansion/collapse in flight.

Returned API: `isFullscreen, isAnyFullscreen, isSelected, isFloating, isMonitor, phase, contentHidden, scrimVisible, wrapperRef, placeholderRef, flightOriginRef, compactRectRef, handleClick, toggle, setFullscreenPanel`.

---

## A5. `resizable-panel-wrapper.tsx` — rendered chrome, exact strings & Tailwind→px

### A5.1 Visibility / inline geometry (50–65)
- `if (isAnyFullscreen && !isFullscreen && !FLOATING_PANEL_IDS.has(fullscreenPanel!)) return null`.
- `isFloatingActive = isFloating && phase !== "idle"`.
- `floatingInline`:
  - `phase === "expanding"` → `{left, top, width, height}` from `flightOriginRef ?? compactRectRef`.
  - `phase === "expanded" || "collapsing"` → `{left, top, width, height}` from `computeExpandedRect(id)`.
  - otherwise `undefined`.
- `radiusCls`: `rounded && phase === "idle" && !isFullscreen` → `"rounded-lg"`; `isFloatingActive` → `"rounded-lg"`; else `""`.
- `fullscreenCls` (exact strings):
  - floating active: `"fixed z-[9999] bg-[#18181D] border border-white/10 shadow-[0_0_0_1px_rgba(255,255,255,0.03),0_24px_64px_rgba(0,0,0,0.55),0_12px_28px_rgba(0,0,0,0.35),inset_0_1px_0_rgba(255,255,255,0.04)] overflow-hidden"`
  - monitor expanded: `"z-[9999] w-full max-w-[800px] max-h-[700px] rounded-lg border border-white/10 shadow-2xl"`
  - fullscreen (non-floating): `"fixed inset-0 z-[9999] bg-card"`
  - else `""`.
- `showChrome = isFloating && !isMonitor ? (phase === "expanded" || "expanding") : isFullscreen`; `scrimMounted = isFloatingActive`.

### A5.2 Scrim (80–90) — exact class and behavior
```
className="fixed inset-0 z-[9998] bg-black/40 backdrop-blur-[6px] transition-[background-color,backdrop-filter] duration-[480ms] ease-[cubic-bezier(0.16,1,0.3,1)]"
style={{ opacity: scrimVisible ? 1 : 0 }}
aria-hidden="true"
```
- Expanded: `inset:0` (0px all), `z-index: 9998`, background `rgba(0,0,0,0.4)`, backdrop blur **6px**, transitioned properties `background-color, backdrop-filter`, duration **480 ms**, easing `cubic-bezier(0.16, 1, 0.3, 1)`; opacity toggled 0↔1 (opacity itself has no explicit transition duration on this element).
- Click closes only when `phase === "expanded"`; double-click stops propagation.

### A5.3 Wrapper & inner group (91–112)
- `data-expand-flight={isFloatingActive ? "active" : undefined}`.
- Classes: `"relative group h-full min-h-0 overflow-hidden"` + fullscreenCls + `"studio-panel"` + radiusCls + className + (`contentHidden && isFloatingActive && "panel-content-hidden"`).
- `style`: `floatingInline` when phase expanding/expanded.
- `onDoubleClick={toggle}`, `onClick={handleClick}`.
- Inner for floating non-monitor non-`sidepanel`: `className="panel-expand-group h-full w-full min-h-0 flex flex-col"` with inline `["--peg-delay"]: "0ms"`.

### A5.4 Selection ring (113–121)
```
absolute inset-0 pointer-events-none ring-1 ring-[rgba(167,139,250,0.4)] ring-inset z-50
transition-opacity duration-300 ease-[cubic-bezier(0.16,1,0.3,1)]
```
- 1px inset ring, color `rgba(167,139,250,0.4)`, z-index 50, opacity **300 ms** transition with `cubic-bezier(0.16, 1, 0.3, 1)`.
- Opacity `0` while floating and phase expanding/expanded, else `100`.

### A5.5 Close chrome (122–138)
- Container `absolute top-2 right-2 z-[10000]` → 8px top/right, z-index 10000.
- Button `aria-label="Close expanded panel"`; classes `bg-[rgba(0,0,0,0.5)] hover:bg-[rgba(167,139,250,0.4)] text-white p-1 rounded-md border border-[rgba(255,255,255,0.1)] transition-colors`; padding 4px, radius 6px, 1px border rgba(255,255,255,0.1); stops click/dblclick propagation; calls `setFullscreenPanel(null)`.
- SVG: `width=14 height=14 viewBox="0 0 24 24" fill=none stroke=currentColor strokeWidth=2`, path `M18 6L6 18M6 6l12 12`.

### A5.6 Monitor branch & portal (143–169)
- Monitor layer ref; `useLayoutEffect` calls `layer.showPopover()` when `isMonitor && isFullscreen` and `popover="manual"`; cleanup calls `hidePopover()` if `:popover-open`.
- Expanded monitor classes: `"fixed inset-0 z-[9998] m-0 grid h-full max-h-none w-full max-w-none place-items-center overflow-hidden border-0 bg-transparent px-7 pb-12 pt-[60px]"` → horizontal padding 28px, bottom 48px, top 60px; non-expanded: `"h-full min-h-0"`.
- Monitor scrim: `absolute inset-0 bg-black/40` (no blur), click closes.
- Non-monitor: floating-active placeholder `<div ref={placeholderRef} aria-hidden className="h-full min-h-0 w-full min-w-0 studio-panel" (rounded-lg if rounded) />`; shell rendered into `getPanelExpansionLayer()` portal when available.

---

## A6. `editor-context.tsx` — context/data needed for chrome
- `FullscreenContext`: `{ fullscreenPanel: string|null, setFullscreenPanel }`; `PanelSelectionContext`: `{ selectedPanel, setSelectedPanel }`; both default to `null`/no-op.
- `FullscreenProvider` registers shortcut `"Escape"` → `setFullscreenPanel(null)`, `{ description: "Exit fullscreen panel" }`.
- `FLOATING_PANEL_IDS = new Set(["sidepanel","timeline","scene","source","project"])`.
- `getPanelExpansionLayer()` lazily creates `<div id="panel-expansion-layer">` appended to `document.body`.
- `SidePanelPhase = "idle" | "expanding" | "expanded" | "collapsing"` (note: `"collapsing"` is only a possible value; the float hook never sets it — collapse goes straight to idle).

---

## A7. COMPLETE UI-CHROME TIMING / EASING / TRANSITION INDEX

### Durations (ms)
| Value | Where |
|---|---|
| 420 | genie hide; panel flight expand/collapse; legacy `setLayoutAnimating` default 620 (separate) |
| 380 | genie show |
| 140 | genie show cross-fade (`ease-out`); dock pulse hide removal; `PANEL_CONTENT_FOLD_MS` |
| 120 | dock pulse show removal (spec text says ~120 ms hide pulse 1→1.02→1) |
| 260 | `PANEL_CONTENT_REVEAL_AT_MS` — content unhidden after expand start |
| 480 | scrim `transition-[background-color,backdrop-filter] duration-[480ms]` |
| 300 | selection ring `transition-opacity duration-300` |
| 400 | `COLLAPSE_GRACE_MS` (re-toggle guard) |
| 20 | scrim `setScrimVisible(true)` timer after expand |
| 515 | timeline three-phase collapse total = 135 + 245 + 135 |
| 900 | `GEOMETRY_TIMEOUT_MS` geometry-stability timeout |
| duration + 80 | FLIP cleanup safety timer |
| 620 | legacy `setLayoutAnimating(active, 620)` default (not main path) |
| 2 frames / 1px | geometry stable frames / epsilon |

### Easing strings / specs
| String | Use |
|---|---|
| `cubic-bezier(0.32, 0.72, 0, 1)` | genie hide; `GENIE_EASINGS.layout`; catalog `genie.hide`; FLIP layout default |
| `cubic-bezier(0.16, 1, 0.3, 1)` | genie show; `GENIE_EASINGS.show`; catalog `genie.show`; shell expand; scrim; selection ring |
| `cubic-bezier(0.7, 0, 0.84, 0)` | shell collapse / timeline collapse (exact time-reverse of expand) |
| `ease-out` | genie show 140 ms cross-fade; caption `in` animations |
| `ease-in` | caption `out` animations |
| `ease-in-out` | caption loops (1.2 s) |
| `ease` | word-selector button transitions (0.1 s) |
| `Easing.linear / Easing.ease / Easing.elastic(1)` | Remotion video presets (data model, §B) |

### Transition properties (verbatim)
- Scrim: `transition-[background-color,backdrop-filter]`, 480 ms, `cubic-bezier(0.16,1,0.3,1)`.
- Selection ring: `transition-opacity`, 300 ms, `cubic-bezier(0.16,1,0.3,1)`.
- Close button: `transition-colors` (no explicit duration).
- Chevron: `transition-transform` with `rotate-180` (no explicit duration).
- Cards (both gallery and inspector): `transition-[border-color,background-color,box-shadow]` (no explicit duration).
- Slider thumbs: `transition-transform group-hover:scale-110` (scale 1.1 on hover).
- Word buttons: `transition: "border-color 0.1s ease, box-shadow 0.1s ease, background-color 0.1s ease"`.
- WAAPI: animated properties are `left, top, width, height` (flight), `transform` (FLIP/genie), `opacity` (cross-fade), `filter` (genie blur); all with `fill: "forwards"`.

---

# PART B — VIDEO-CONTENT KEYFRAME ANIMATION (DATA MODEL)

## B1. `types.ts` — data model (verbatim shapes)
```
Animation {
  property: string
  from: number
  to: number
  durationInFrames: number
  ease: (t: number) => number
  delay?: number
  previewUrl?: string
  name?: string
  details?: { fonts?: { fontFamily: string; url: string }[] }
}
StaggerConfig { amount: number; overlap?: number }   // 0-1, 1 = full overlap
AnimationConfig { in?: Animation|Animation[]; out?: Animation|Animation[]; stagger?: StaggerConfig }
AnimatedElementProps { animationIn?, animationOut?, durationInFrames, children, className? }
AnimatedTextProps { children: string; durationInFrames, wordAnimation?, letterAnimation?, className? }
CombineAnimations = (...animations) => Animation[]
CreateStaggeredAnimations = (animations, count, stagger, durationInFrames, isOut) => Animation[]
```
Clip `details` keys used by the gallery/inspector: `animations: { in?:{name?,direction?}, out?:{name?}, loop?:{name?} }`, `animDurationMs`, `perWordStaggerMs`, `impactIntensity`, `motionVariability`, `animatedWordIndices: number[]`, `text: string`.

## B2. `presets.ts` — full legacy preset catalog (68 names, 2 commented out)

All entries carry `from`, `to`, `durationInFrames`, `ease`, `previewUrl`, `name`. Default preview for most text loops is `"https://cdn.designcombo.dev/animations/scaleAndRotate.webp"`.

### B2.1 Simple geometric presets (the ones with real property math)
| Name (key) | property | from → to | frames | ease | previewUrl | display `name` |
|---|---|---|---|---|---|---|
| `fadeIn` | `opacity` | 0 → 1 | 15 | `Easing.linear` | FadeIn.webp | "Fade" |
| `fadeOut` | `opacity` | 1 → 0 | 15 | `Easing.linear` | FadeOut.webp | "Fade" |
| `scaleIn` | `scale` | 0 → 1 | 15 | `Easing.ease` | ScaleIn.webp | "Scale" |
| `scaleOut` | `scale` | 1 → 0 | 15 | `Easing.ease` | ScaleOut.webp | "Scale" |
| `slideInRight` | `translateX` | −900 → 0 | 15 | `Easing.ease`, `delay:0` | SlideInRight.webp | "Slide Right" |
| `slideInLeft` | `translateX` | 900 → 0 | 15 | `Easing.ease`, `delay:0` | SlideInLeft.webp | "Slide Left" |
| `slideInTop` | `translateY` | 900 → 0 | 15 | `Easing.ease`, `delay:0` | SlideInTop.webp | "Slide Top" |
| `slideInBottom` | `translateY` | −900 → 0 | 15 | `Easing.ease`, `delay:0` | SlideInBottom.webp | "Slide Bottom" |
| `slideOutRight` | `translateX` | 0 → −50 | 15 | `Easing.ease`, `delay:0` | SlideOutRight.webp | "Slide Right" |
| `slideOutLeft` | `translateX` | 0 → 50 | 15 | `Easing.ease`, `delay:0` | SlideOutLeft.webp | "Slide Left" |
| `slideOutTop` | `translateY` | 0 → 50 | 15 | `Easing.ease`, `delay:0` | SlideOutUp.webp | "Slide Top" |
| `slideOutBottom` | `translateY` | 0 → −50 | 15 | `Easing.ease`, `delay:0` | slideOutDown.webp | "Slide Bottom" |
| `rotateIn` | `rotate` | 0 → 360 | 30 | `Easing.linear` | scaleAndRotate.webp | "Rotate" |
| `rotateOut` | `rotateOut` | 0 → 1 | 30 | `Easing.ease` | `""` | "Rotate Out" |
| `flipIn` | `rotateY` | −90 → 0 | 30 | `Easing.linear` | flipIn.webp | "Flip" |
| `flipOut` | `flipOut` | 0 → 1 | 30 | `Easing.ease` | `""` | "Flip Out" |
| `popIn` | `popIn` | 0 → 1 | 30 | `Easing.ease` | `""` | "Pop In" |
| `popOut` | `popOut` | 0 → 1 | 30 | `Easing.ease` | `""` | "Pop Out" |
| `handwritingIn` | `handwritingIn` | 0 → 1 | **60** | `Easing.ease` | `""` | "Handwriting In" |
| `handwritingOut` | `handwritingOut` | 0 → 1 | **60** | `Easing.ease` | `""` | "Handwriting Out" |
| `shakeHorizontalIn` | same | 0 → **−0** | 30 | `Easing.elastic(1)` | ShakeHorizontalIn.webp | "Shake Horizontal" |
| `shakeHorizontalOut` | same | 0 → **−0** | 30 | `Easing.elastic(1)` | ShakeHorizontalOut.webp | "Shake Horizontal" |
| `shakeVerticalIn` | same | 0 → **−0** | 30 | `Easing.elastic(1)` | ShakeVerticalIn.webp | "Shake Vertical" |
| `shakeVerticalOut` | same | 0 → **−0** | 30 | `Easing.elastic(1)` | ShakeVerticalOut.webp | "Shake Vertical" |

Note the literal `-0` for all four shake presets (JS negative zero), and that `flipIn`/`rotateIn` carry the actual numeric rotation while `flipOut`/`rotateOut` use named properties with 0→1.

### B2.2 Named text presets (all 30 frames, `Easing.linear`; URLs verbatim incl. typos)
| Key | property | previewUrl | display name |
|---|---|---|---|
| `animatedTextIn` | `animatedTextIn` | animated-text-in.webp | "Animated Text" |
| `animatedTextOut` | `animatedTextOut` | animated-text-out.webp | "Animated Text" |
| `sunnyMorningsAnimationIn` | `sunnyMorningsTextAnimationIn` | sunny-mornings-in.webp | "Sunny Mornings" |
| `sunnyMorningsAnimationOut` | `sunnyMorningsTextAnimationOut` | sunny-mornings-out.webp | "Sunny Mornings" |
| `dominoDreamsIn` | `dominoDreamsTextAnimationIn` | domino-dreams-in.webp | "Domino Dreams" |
| `dominoDreamsAnimationOut` | `dominoDreamsTextAnimationOut` | domino-dreams-out.webp | "Domino Dreams" |
| `greatThinkersAnimationIn` | `greatThinkersTextAnimationIn` | great-thinker-in.webp | "Great Thinkers" |
| `greatThinkersAnimationOut` | `greatThinkersTextAnimationOut` | great-thinker-out.webp | "Great Thinkers" |
| `beautifulQuestionsAnimationIn` | `beautifulQuestionsTextAnimationIn` | beautiful-questions-in.webp | **"Beatiful Questions"** (typo in source) |
| `beautifulQuestionsAnimationOut` | `beautifulQuestionsTextAnimationOut` | beatiful-question-out.webp (typo in URL) | "Beautiful Questions" |
| `madeWithLoveAnimationIn` | `madeWithLoveTextAnimationIn` | made-with-love-in.webp | "Made With Love" |
| `madeWithLoveAnimationOut` | `madeWithLoveTextAnimationOut` | made-with-love-out.webp | "Made With Love" |
| `realityIsBrokenAnimationIn` | `realityIsBrokenTextAnimationIn` | reality-is-broken-in.webp | "Reality is Broken" |
| `realityIsBrokenAnimationOut` | `realityIsBrokenTextAnimationOut` | realisty-is-broken-out.webp (typo in URL) | "Reality is Broken" |
| `typeWriterIn` | `typeWriterTextAnimationIn` | scaleAndRotate.webp | "Type Writer" |
| `typeWriterOut` | `typeWriterTextAnimationOut` | scaleAndRotate.webp | "Type Writer" |

All above: `from:0 → to:1`, 30 frames, `Easing.linear`; full URL prefix `https://cdn.designcombo.dev/animations/`.

### B2.3 Loop & utility presets (all `from:0 → to:1`, 30 frames, `Easing.linear`, scaleAndRotate preview unless noted)
- `pulseAnimationLoop` → property `pulseTextAnimationLoop`, "Pulse Animation Loop"
- `glitchAnimationLoop` → `glitchTextAnimationLoop`, "Glitch Animation Loop"
- `countDownAnimationIn` → `countDownTextAnimationIn`, "Count Down Animation In"
- `soundWaveIn` → `soundWaveTextAnimationIn`, "Sound Wave Animation In"
- `backgroundAnimationIn` → `backgroundTextAnimationIn`, "Background Animation In"
- `backgroundAnimationOut` → `backgroundTextAnimationOut`, "Background Animation Out"
- `descompressAnimationIn` → `descompressTextAnimationIn`, "Descompress Animation In" (source spelling)
- `descompressAnimationOut` → `descompressTextAnimationOut`, "Descompress Animation Out"
- `dropAnimationIn` → `dropTextAnimationIn`, "Drop Animation In"
- `dropAnimationOut` → `dropTextAnimationOut`, "Drop Animation Out"
- `vogueAnimationLoop` → `vogueTextAnimationLoop`, "Vogue Animation Loop"
- `dragonFlyAnimationLoop` → `dragonFlyTextAnimationLoop`, "Dragon Fly Animation Loop"
- `billboardAnimationLoop` → `billboardTextAnimationLoop`, "Billboard Animation Loop"
- `heartbeatAnimationLoop` → `heartbeatTextAnimationLoop`, "Heartbeat Animation Loop"
- `spinAnimationLoop` → `spinTextAnimationLoop`, "Spin Animation Loop"
- `waveAnimationLoop` → `waveTextAnimationLoop`, "Wave Animation Loop"
- `rotate3dAnimationLoop` → `rotate3dTextAnimationLoop`, **from 0 → 360**, "Rotate 3D Animation Loop"
- `shakeTextAnimationLoop` → `shakeTextAnimationLoop`, "Shake Text Animation Loop"
- `shakyLettersTextAnimationLoop` → `shakyLettersTextAnimationLoop`, "Shaky Letters Animation Loop"
- `vintageAnimationLoop` → `vintageTextAnimationLoop`, "Vintage Animation Loop"
- `textFontChangeAnimationLoop` → `textFontChangeAnimationLoop`, "Font Change Animation Loop", **plus `details.fonts`** (5 entries, in order):
  1. `Bangers-Regular` — `https://fonts.gstatic.com/s/bangers/v13/FeVQS0BTqb0h60ACL5la2bxii28.ttf`
  2. `AnonymousPro-BoldItalic` — `https://fonts.gstatic.com/s/anonymouspro/v14/rP2ap2a15UIB7Un-bOeISG3pHl4OTCzc6IG30KqB9Q.ttf`
  3. `Frijole` — `https://fonts.gstatic.com/s/frijole/v9/uU9PCBUR8oakM2BQ7xPb3vyHmlI.ttf`
  4. `Bangers-Regular` (duplicate) — same Bangers URL
  5. `Allura-Regular` — `https://fonts.gstatic.com/s/allura/v15/9oRPNYsQpS4zjuAPjAIXPtrrGA.ttf`

Commented-out (not in the union/object): `thursdayIn`, `risingStrongAnimationIn`.

## B3. `gallery-keyframes.ts` — keyframe registry & timing rules

### B3.1 Phase→keyframe maps (verbatim)
`AnimationPhase = "in" | "out" | "loop"`. `getKeyframeFor(phase, presetName)` → loop map or in/out map (in/out use the same keyframe; direction is applied by the overlay: `normal` for in, `reverse` for out).

`INOUT_PRESET_TO_KEYFRAME` (40 entries):
```
fadeIn→anim-fade, fadeOut→anim-fade,
scaleIn→anim-pop, scaleOut→anim-pop,
slideInRight→anim-slide-right, slideOutRight→anim-slide-right,
slideInLeft→anim-slide-left, slideOutLeft→anim-slide-left,
slideInTop→anim-slide-top, slideInBottom→anim-slide-bottom,
slideOutTop→anim-slide-top, slideOutBottom→anim-slide-bottom,
typeWriterIn→anim-typewriter, typeWriterOut→anim-typewriter,
popIn→anim-pop-bounce, popOut→anim-pop-bounce,
handwritingIn→anim-handwriting, handwritingOut→anim-handwriting,
rotateIn→anim-rotate, rotateOut→anim-rotate,
flipIn→anim-flip, flipOut→anim-flip,
shakeHorizontalIn→anim-shake-x, shakeHorizontalOut→anim-shake-x,
shakeVerticalIn→anim-shake-y, shakeVerticalOut→anim-shake-y,
slideUp→anim-slide-bottom, slideDown→anim-slide-top,
slideLeft→anim-slide-right, slideRight→anim-slide-left,
popUp→anim-pop-bounce, popDown→anim-pop-bounce,
zoomIn→anim-pop, zoomOut→anim-pop,
typewriter→anim-typewriter, rotation→anim-rotate, flipEntry→anim-flip
```
`LOOP_PRESET_TO_KEYFRAME`:
```
pulseAnimationLoop→anim-pulse-loop, waveAnimationLoop→anim-wave-loop,
heartbeatAnimationLoop→anim-heartbeat-loop, spinAnimationLoop→anim-spin-loop,
shakyLettersTextAnimationLoop→anim-shake-loop, spin→anim-spin-loop, flip→anim-flip-loop
```
Injection: `KEYFRAMES_CSS` is injected once into `<head>` via `ensureKeyframesInjected()` with id `"video-editor-anim-keyframes"`, `export let injected = false`, SSR-safe.

### B3.2 KEYFRAMES_CSS — every keyframe verbatim
```
@keyframes anim-fade { from{opacity:0} to{opacity:1} }
@keyframes anim-pop { from{opacity:0;transform:scale(0)} to{opacity:1;transform:scale(1)} }
@keyframes anim-pop-bounce {
  0%{opacity:0;transform:scale(0.3)}
  60%{opacity:1;transform:scale(1.1)}
  80%{transform:scale(0.95)}
  100%{opacity:1;transform:scale(1)}
}
@keyframes anim-slide-right { from{opacity:0;transform:translateX(-900px)} to{opacity:1;transform:translateX(0)} }
@keyframes anim-slide-left  { from{opacity:0;transform:translateX(900px)}  to{opacity:1;transform:translateX(0)} }
@keyframes anim-slide-top   { from{opacity:0;transform:translateY(900px)}  to{opacity:1;transform:translateY(0)} }
@keyframes anim-slide-bottom{ from{opacity:0;transform:translateY(-900px)} to{opacity:1;transform:translateY(0)} }
@keyframes anim-typewriter { from{clip-path:inset(0 100% 0 0);opacity:1} to{clip-path:inset(0 0 0 0);opacity:1} }
@keyframes anim-handwriting { from{opacity:0;transform:translateY(8px) rotate(-4deg)} to{opacity:1;transform:translateY(0) rotate(0)} }
@keyframes anim-pulse-loop { 0%{transform:scale(1)} 50%{transform:scale(1.08)} 100%{transform:scale(1)} }
@keyframes anim-wave-loop { 0%,100%{transform:translateY(0)} 25%{transform:translateY(-6px)} 75%{transform:translateY(6px)} }
@keyframes anim-heartbeat-loop { 0%,100%{transform:scale(1)} 20%{transform:scale(1.12)} 40%{transform:scale(1)} 60%{transform:scale(1.08)} 80%{transform:scale(1)} }
@keyframes anim-spin-loop { from{transform:rotate(0deg)} to{transform:rotate(360deg)} }
@keyframes anim-shake-loop { 0%,100%{translateX(0)} 20%{-2px} 40%{2px} 60%{-1.5px} 80%{1.5px} }
@keyframes anim-rotate { from{opacity:0;transform:rotate(-180deg) scale(0.6)} to{opacity:1;transform:rotate(0deg) scale(1)} }
@keyframes anim-flip { from{opacity:0;transform:rotateY(-90deg)} to{opacity:1;transform:rotateY(0deg)} }
@keyframes anim-shake-x { 0%{0} 20%{-6px} 40%{6px} 60%{-4px} 80%{4px} 100%{0} }  // translateX
@keyframes anim-shake-y { 0%{0} 20%{-6px} 40%{6px} 60%{-4px} 80%{4px} 100%{0} }  // translateY
@keyframes anim-flip-loop { 0%{rotateY(0deg)} 50%{rotateY(180deg)} 100%{rotateY(360deg)} }
```
Handwriting comment: per-character staggering done in `HandwritingText` via `animationDelay`.

### B3.3 `computeAnimationStyle(params)` (240–312) — exact timing math
- Params: `phase, presetName, clipDurationMs, playheadMs, animDurationMs?, direction?` (default `"normal"`).
- Loop: `animationName: name`, `animationDuration: "1.2s"` (**1200 ms**), `animationTimingFunction: "ease-in-out"`, `animationIterationCount: "infinite"`, `willChange: "transform, opacity"`.
- In/out: `defaultMs = clipDurationMs * 0.3` (declared; comment says default 30% window). Actual duration:
  `dur = Math.max(200, animDurationMs ?? Math.min(clipDurationMs * 0.5, 1500))` — **200 ms floor**, upper cap 1500 ms (the old 600 ms cap removed because captions are 1–3 s).
- If `phase === "out" && clipDurationMs - playheadMs > dur` → `{}` (animation not yet in window).
- In: `animationDuration: "${dur}ms"`, `animationTimingFunction: "ease-out"`, `animationFillMode: "both"`, `animationDirection: direction`, `animationIterationCount: 1`, `willChange: "transform, opacity"`.
- Out: `remainingMs = Math.max(dur, clipDurationMs - playheadMs)`; `animationDuration: "${remainingMs}ms"`, `animationTimingFunction: "ease-in"`, `animationFillMode: "both"`, `animationDirection: "reverse"`, `animationIterationCount: 1`, `willChange: "transform, opacity"`.
- Uses only longhand `animation*` properties to avoid React "conflicting property" warning with the shorthand.

### B3.4 Easing functions (319–375) — exact formulas
```
easeOut(t)        = 1 - (1-t)^2                                  // snappy
spring(t)         = t===0?0 : t===1?1 : 2^(-10t)*sin((t*10-0.75)*(2π/3))+1   // overshoot past 1
impact(t, I=0.5)  = t<=0?0 : t>=1?1 : (1-(1-t)^3) + sin(t*2.5π)*(I^2*0.18)*(1-t)
                    // bounce amplitude: I=0→0, 0.5→0.045, 1→0.18 (comment says 0.5→0.08)
flow(t, I=0.5)    = t<=0?0 : t>=1?1 : min(1, 3u²t*0.1 + 3ut²*0.7 + t³ + (t>0.7? sin((t-0.7)π/0.3)*(I*0.08)*(1-t):0)), u=1-t
variableMotion(t, v=0.5): if 0/1 return; power = 1 - v*0.75 (1.0→0.25);
    s = t^power * (1-(1-t)^power); mid = 0.5^power * (1-0.5^power); return s/(mid*2)
easeInOut(t)      = t<0.5 ? 2t² : 1 - (-2t+2)²/2
lerp(a,b,t)       = a + (b-a)*t
```
`FrameBasedAnimationName` union (14): `fadeIn, slideUp, slideDown, slideLeft, slideRight, popUp, popDown, zoomIn, zoomOut, typewriter, rotation, flipEntry, spin, flip`.

## B4. `frame-based-style.ts` — `computeFrameBasedStyle` (scrub-compatible per-frame CSS)

Inputs: `(animName, progress, isReverse=false, impactLevel=0.5, motionVariable=0.5)`.
`p = clamp(progress,0,1)`; `t = isReverse ? 1-p : p`; `vt = variableMotion(t, motionVariable)`. Returns inline CSS:
```
fadeIn / fadeOut        → { opacity: impact(vt, impactLevel) }
slideUp                 → opacity: flow(vt,I); transform: translateY(lerp(60,0,flow(vt,I)) px)
slideDown               → opacity: flow(vt,I); transform: translateY(lerp(-60,0,flow(vt,I)) px)
slideLeft               → opacity: flow(vt,I); transform: translateX(lerp(60,0,flow(vt,I)) px)
slideRight              → opacity: flow(vt,I); transform: translateX(lerp(-60,0,flow(vt,I)) px)
popUp / popDown         → opacity: min(1, vt*5); transform: scale(lerp(0.8,1,spring(vt)))
zoomIn / zoomOut        → opacity: impact(vt,I); transform: scale(lerp(0.85,1,spring(vt)))
typewriter              → opacity:1; clipPath: inset(0 lerp(100,0,impact(vt,I))% 0 0)
rotation                → opacity: impact(vt,I); transform: rotate(lerp(-12,0,spring(vt))deg) scale(lerp(0.95,1,spring(vt)))
flipEntry               → opacity: impact(vt,I); transform: perspective(600px) rotateY(lerp(-35,0,spring(vt))deg)
spin                    → transform: rotate(t*360 deg)
flip                    → transform: perspective(600px) rotateY(t*360 deg)
pulseAnimationLoop      → transform: scale(1 + 0.05*sin(t*2π))
waveAnimationLoop       → transform: translateY(3*sin(t*2π) px)
heartbeatAnimationLoop  → beat = t<0.3? sin(t/0.3*π) : t<0.5?0 : sin((t-0.5)/0.3*π)*0.6;
                          transform: scale(1 + beat*0.08)
shakeHorizontalIn/Out   → shakeX = sin(t*4π)*3*(1-t); transform: translateX(shakeX px)
shakeVerticalIn/Out     → shakeY = sin(t*4π)*3*(1-t); transform: translateY(shakeY px)
default                 → {}
```
`resolveGalleryAnimation(name)` maps legacy names to the 14 frame-based names:
```
fadeIn→fadeIn, slideUp→slideUp, slideDown→slideDown, slideLeft→slideLeft, slideRight→slideRight,
popUp→popUp, popDown→popDown, zoomIn→zoomIn, zoomOut→zoomOut, typewriter→typewriter,
rotation→rotation, flipEntry→flipEntry, spin→spin, flip→flip,
fadeOut→fadeIn, scaleIn→zoomIn, scaleOut→zoomOut,
slideInRight/slideOutRight→slideRight, slideInLeft/slideOutLeft→slideLeft,
slideInTop/slideOutTop→slideUp, slideInBottom/slideOutBottom→slideDown,
typeWriterIn/typeWriterOut→typewriter, popIn→popUp, popOut→popDown,
rotateIn/rotateOut→rotation, flipIn/flipOut→flipEntry
```
Unknown → `null` (callers fall back to `item.key`). Note: despite their names, `fadeOut`, `scaleOut`, `slideOut*`, etc. resolve to the same frame-based name as their "In" counterpart; the `isReverse` flag from `item.direction === "reverse"` is what reverses them in preview.

## B5. Gallery catalog (`animation-gallery-panel/part_01.tsx`) — 12 unified clip animations
`AnimKind = { key, label, category: "slide"|"pop"|"zoom"|"type"|"spin"|"flip"|"rotate", keyframe, direction?, loop?, defaultDurationMs, defaultStaggerMs }`.

| key | label | category | keyframe | direction | loop | defaultDurationMs | defaultStaggerMs |
|---|---|---|---|---|---|---|---|
| `slideUp` | "Slide Up" | slide | anim-slide-bottom | — | — | 250 | 40 |
| `slideDown` | "Slide Down" | slide | anim-slide-top | reverse | — | 250 | 40 |
| `slideLeft` | "Slide Left" | slide | anim-slide-right | — | — | 250 | 40 |
| `slideRight` | "Slide Right" | slide | anim-slide-left | — | — | 250 | 40 |
| `popUp` | "Pop Up" | pop | anim-pop-bounce | — | — | 250 | 35 |
| `popDown` | "Pop Down" | pop | anim-pop-bounce | reverse | — | 250 | 35 |
| `zoomIn` | "Zoom In" | zoom | anim-pop | — | — | 220 | 35 |
| `zoomOut` | "Zoom Out" | zoom | anim-pop | reverse | — | 220 | 35 |
| `typewriter` | "Typewriter" | type | anim-typewriter | — | — | 400 | 0 |
| `spin` | "Spin" | spin | anim-spin-loop | — | **true** | 1000 | 0 |
| `flip` | "Flip" | flip | anim-flip-loop | — | **true** | 1000 | 0 |
| `rotation` | "Rotation" | rotate | anim-rotate | — | — | 300 | 50 |

`WORDS = ["Your", "Text", "Here"]` (gallery card preview — capital T/H).
This exact table is mirrored in `lib/animation/catalog.ts` as `CLIP_ANIMATIONS` (`ClipSpec` with `durationMs`/`staggerMs`) — authoritative values identical.
`CAPTION_ENTRY_KEYS` in the same catalog (separate caption-entry list): `"none", "fadeIn", "slideUp", "scalePop", "bounce", "pulseGlow", "wordReveal", "karaoke", "typeIn", "slideUpImpact", "staggeredLineReveal"`.

### B5.1 Preview animation loop (`AnimCard`, lines 213–269) — stagger/delay math
```
elapsed = timestamp - startRef.current
wordDelay = i * stagger                       // per-word stagger delay
wordElapsed = max(0, elapsed - wordDelay)
loop item:     progress = (wordElapsed % dur) / dur; isReverse = false
non-loop item: progress = min(1, wordElapsed / dur); isReverse = item.direction === "reverse"
style_i = computeFrameBasedStyle(resolved ?? item.key, progress, isReverse, impact, variable)
totalMs = WORDS.length * stagger + dur         // 3 words
if (!loop && elapsed >= totalMs + 300) stop    // 300 ms hold after last word finishes
```
Timers: initial `setTimeout(() => setPlaying(true), 100)` (**100 ms** after mount); replay non-loop every `setTimeout(..., 800)` (**800 ms** idle) while stopped; on any of `dur/stagger/impact/variable` change → `setPlaying(false)` then `setTimeout(..., 50)` (**50 ms** restart).

### B5.2 Slider (`Slider`, part_01 lines 45–77) — exact strings/px
```
wrapper: "flex flex-col gap-1"                    // gap 4px
label:   "text-[9px] text-muted-foreground"       // 9px, muted
value:   "text-[9px] text-white/70 font-medium tabular-nums"  // 9px, rgba(255,255,255,0.7)
track row: "relative h-4 flex items-center group" // 16px
track:   "absolute h-[3px] w-full rounded-full bg-white/10"   // 3px, rgba(255,255,255,0.1)
fill:    "absolute h-[3px] rounded-full bg-[rgba(167,139,250,0.7)]", width = pct%
pct = (value-min)/(max-min)*100
input:   type=range, "absolute w-full h-4 opacity-0 cursor-pointer z-10"
thumb:   "absolute w-3 h-3 rounded-full bg-white shadow-md border border-white/20 pointer-events-none transition-transform group-hover:scale-110"
         left = calc(pct% - 6px)                  // 12px thumb → −6px offset; hover scale 1.1
```

### B5.3 WordSelectorPanel (gallery part_01, 86–176; inspector part_02, 6–96 — identical)
```
container: minHeight 64px, backgroundColor "#171a21", "relative w-full rounded overflow-hidden" (radius 4px)
inner: "absolute inset-0 flex items-center justify-center", padding 8px
word row: display flex; flexWrap wrap; gap 4px; justify/align center; width 100%
word button: display inline-block; padding 2px 4px; fontSize 12; fontWeight 600; color #ffffff;
  cursor pointer; border 1px solid #4ea1ff (selected) else 1px solid transparent;
  borderRadius 4px; background rgba(78,161,255,0.15) (selected) else transparent;
  transition "border-color 0.1s ease, box-shadow 0.1s ease, background-color 0.1s ease";
  userSelect none; lineHeight normal
empty: <p className="text-[9px] text-muted-foreground text-center">No text</p>
```
Selection logic (identical in both): `e.stopPropagation()`; Shift+click with `lastClickedIndex` → select inclusive range `min..max`, union with `new Set`; Ctrl/Cmd+click → toggle single; plain click → toggle single; updates `lastClickedIndex` every click.

### B5.4 AnimCard layout (gallery part_01, 278–400) — exact strings/px
```
card: "flex flex-col rounded-lg overflow-hidden border transition-[border-color,background-color,box-shadow]"
  active:   "border-[rgba(167,139,250,0.85)] ring-1 ring-[rgba(167,139,250,0.35)]"
  inactive: "border-[rgba(255,255,255,0.06)] hover:border-[rgba(255,255,255,0.12)]"
  background: #1D1D23; radius 8px; border 1px; ring 1px
preview: height 84px, background #0E0E12, flex center
word row inline: gap 6, fontSize 15, fontWeight 600, color white,
                 fontFamily "system-ui, -apple-system, sans-serif"
each word span: display inline-block; padding 2px 4px; willChange "transform, opacity"; ...wordStyles[i]
label row: "px-2 py-1.5 flex items-center justify-between", background #1D1D23  → 8px/6px
  label <p>: "text-[10px] font-medium truncate"  (10px)
  category <p>: "text-[8px] text-muted-foreground capitalize"  (8px)
  chevron svg: "w-3 h-3 text-muted-foreground transition-transform" + (expanded ? "rotate-180" : ""),
               12×12, path "M19 9l-7 7-7-7", strokeWidth 2
expanded controls (only when expanded && isActive):
  "px-3 py-2.5 flex flex-col gap-3 border-t border-white/5", background #16161B
  → 12px/10px padding, 12px gap, 1px top border rgba(255,255,255,0.05)
  Sliders: Duration value=dur min=80 max=1500 step=10 unit="";
           Word Delay (only !loop) value=stagger min=0 max=200 step=5 unit="";
           Impact value=round(impact*100) min=0 max=100 step=1 unit="%", onChange v/100;
           Motion value=round(variable*100) min=0 max=100 step=1 unit="%", onChange v/100;
           WordSelectorPanel when words.length>0
```
Card click: if not active → `onApply()` (applies preset), then toggles `expanded`.
Opacity `min(1, vt*5)` for pop means pop reaches full opacity at vt=0.2.

## B6. Gallery panel container (`part_02.tsx`) — layout & handlers
- Engine selectors: `selectActiveClip`, `selectSelection`, `(p) => p.clips || {}`.
- Caption clip ID resolution order: selected IDs with `type === "caption"` → else active clip if caption → else **all** caption clips.
- `activeKey = allClips[firstId]?.details?.animations?.in?.name ?? null`.
- Defaults when no values: `{ duration: 250, stagger: 40, impact: 0.5, variable: 0.5 }`; clip overrides: `details.animDurationMs`, `details.perWordStaggerMs`, `details.impactIntensity`, `details.motionVariability`.
- `clipWords = details.text.split(/\s+/).filter(Boolean)`; `animatedWordIndices = details.animatedWordIndices ?? []`.
- `handleApply(key)`: loop item → `animations = { in:null, out:null, loop:{name:key} }`; otherwise `{ in:{ name:key, direction: item.direction ?? "normal" }, out:null, loop:null }`; also writes `perWordStaggerMs: defaultStaggerMs ?? 40`, `animDurationMs: defaultDurationMs ?? 250`. Dispatches via `dispatchEditorCommands(... updateDetails(id, {...}))` to **all** caption clip IDs.
- `handleDurationChange/handleStaggerChange/handleImpactChange/handleVariableChange/handleWordSelectionChange` → `updateDetails` with `animDurationMs/perWordStaggerMs/impactIntensity/motionVariability/animatedWordIndices`.
- `handleClearAnimation` → `{ animations: { in:null, out:null, loop:null } }`.
- Empty state exact string: `"Select a caption clip to apply animations"` (10px muted, centered).
- Root: `"flex flex-col h-full min-h-0"` with `onKeyDown` swallowing `" "` / `"Spacebar"` (`preventDefault`).
- `ScrollArea className="h-full"`; inner `"p-2 flex flex-col gap-2"` → 8px padding, 8px gap.
- "None" card: same card classes; active when `activeKey === null` → purple border/ring; else `"border-dashed border-[rgba(255,255,255,0.12)] hover:border-[rgba(255,255,255,0.2)]"`; background #1D1D23; preview height 84px, background #0E0E12, text `"None"` at `text-[13px] text-muted-foreground/60 font-medium`; label rows exactly `"None"` (10px) / `"No animation"` (8px); click → clear animation.
- Cards receive per-item values: active item gets stored currentValues, inactive items get their defaults (impact/variable 0.5, animatedWordIndices []).

## B7. Inspector `animations-section` (part_01 / part_02) — differences from gallery
- `AnimationsSection({ clipId, clip })`: collapsible, `isOpen = useState(true)` (default **open**); renders `null` unless `clip.type === "text"` (gallery uses `type === "caption"`).
- Header button: `"flex items-center gap-1 w-full px-1.5 py-1 text-[10px] font-medium text-muted-foreground hover:text-white transition-colors cursor-pointer"` → gap 4px, padding 6px/4px, 10px text. Icons `ChevronDown`/`ChevronRight` from lucide-react at `w-2 h-2` (8×8); label `"Animation"`.
- Open content: `"p-1.5 flex flex-col gap-2"` → 6px padding, 8px gap.
- Wrapper: `"border-b border-border/30"`.
- `activeAnimName = details.animations?.in?.name`; None card active when `null` **or** `undefined`. None card is otherwise identical (84px preview, #0E0E12, "None"/"No animation").
- `PREVIEW_WORDS = ["Your", "text", "here"]` (lowercase t/h — differs from gallery's `WORDS = ["Your","Text","Here"]`).
- Dispatch path: `useEngineDispatch()` with `{ type: "UPDATE_CLIP", payload: { clipId, details: { [property]: safeValue } } }`; numeric values sanitized with `Number.isFinite(value) ? value : 0`.
- `handleApply(animKey)`: writes `animations = { in: { name: animKey } }` (no direction/out/loop), `animDurationMs = def?.defaultDurationMs ?? 250`, `perWordStaggerMs = def?.defaultStaggerMs ?? 40`.
- `handleClearAnimation`: `{ animations: { in:null, out:null, loop:null } }`.
- `TextAnimCard` preview/RAF logic identical to `AnimCard` (100 ms start, 800 ms replay, 50 ms param restart, `totalMs + 300` stop, `wordDelay = i*stagger`).
- `SliderRow` differs visually from gallery `Slider`:
```
wrapper: "flex flex-col gap-1" (4px)
label "text-[9px] text-white/50"; value "text-[9px] text-white/70 font-medium tabular-nums"
row: "relative h-5 flex items-center group"  (20px)
track: "absolute inset-x-0 h-1 rounded-full bg-white/10 overflow-hidden pointer-events-none" (4px)
fill: "h-full rounded-full", background "linear-gradient(90deg, rgba(167,139,250,0.45), rgba(167,139,250,0.9))", width pct%
input: "absolute inset-0 w-full h-full opacity-0 cursor-pointer z-10", type=range
thumb: "absolute h-3.5 w-3.5 rounded-full border-2 border-[rgba(167,139,250,1)] bg-[#1D1D23] shadow transition-transform group-hover:scale-110 pointer-events-none flex items-center justify-center"
       → 14×14, 2px border, left calc(pct% - 7px), inner dot "h-1.5 w-1.5 rounded-full bg-[rgba(167,139,250,1)]" (6×6)
```
Slider ranges identical: Duration 80–1500 step 10; Word Delay 0–200 step 5 (non-loop only); Impact 0–100 step 1 unit `%`; Motion 0–100 step 1 unit `%`.
- `WordSelectorPanel` in the inspector is byte-equivalent in behavior/strings to the gallery one (§B5.3).

---

## C. GPUI PORT CHECKLIST (what to recreate vs. port as data)

**Recreate as GPUI chrome motion (Part A):**
1. Genie hide 420 ms / show 380 ms with the exact 15-frame bezier keyframe math (§A1.5) — path bow, asymmetric X/Y squash, ±2.5° skew, 3° rotateX, perspective 1600px, 1.5% show overshoot, opacity gates, 0.75px end blur. Easings `cubic-bezier(0.32,0.72,0,1)` / `(0.16,1,0.3,1)`.
2. Cross-fade 140 ms `ease-out` on show; dock pulse 1→1.02→1 over 140 ms hide / 1.015 over 120 ms show.
3. FLIP neighbor motion with `dx/dy/sx/sy` math and skip thresholds (§A2.7), timed to genie.
4. Panel rect flight 420 ms animating left/top/width/height; expand easing `(0.16,1,0.3,1)`, collapse `(0.7,0,0.84,0)`; content reveal at 260 ms; scrim fade 480 ms `(0.16,1,0.3,1)` with 20 ms delay, `rgba(0,0,0,0.4)` + 6px blur; selection ring 300 ms.
5. Timeline 3-stage collapse 135/245/135 ms with the compressed-height (52%, min 80) and dock-centered stage math.
6. 400 ms collapse grace; reduced-motion instant fallback (all motion paths check `prefers-reduced-motion: reduce` — GPUI should read the platform setting).
7. Expanded rect constants: 800/56 (timeline 1440/32), height 700, v-margin 120, navbar 48+12.
8. Exact chrome strings/colors in §A5.

**Drop in GPUI (DOM-only, no visual counterpart):** snapshot cloning/canvas-copy, `getBoundingClientRect` resolution, `position:fixed` host stacking hacks, `settleLayoutNow`, `waitForGeometryStable`, `sweepGenieTransientStyles`, `activeFlipEntries` registry, `overflow:visible !important` dance, portal layer, WAAPI capability rejection. Keep the *intent* (measure-before-flight, no clipped scaling) but implement with GPUI layout primitives.

**Port as video-content data model (Part B):** `Animation`/`AnimationConfig`/`StaggerConfig` types; the 68-name preset catalog (property/from/to/frames/ease/previewUrl/name/fonts); the 12-item unified gallery catalog with 250/220/400/1000/300 ms durations and 40/35/0/50 ms staggers; keyframe CSS math (§B3.2); `computeAnimationStyle` 200 ms floor / 1500 ms cap / 1.2 s loops; the five easing functions; `computeFrameBasedStyle` + `resolveGalleryAnimation` maps; clip `details` field names. The gallery/inspector controls (sliders 80–1500/0–200/0–100, word selector selection semantics, 100/800/50/300 ms preview timers) are UI chrome around that data and should be recreated with the exact strings/px above.
