# React / Next.js frontend — "how the web editor actually works"

Grounded in exhaustive source reads (per-file logs in `../01_READ_LOGS/reader_react_*.jsonl`) and the
built-export measurements. Machine maps: `component-registry.json` (pending final reader merge),
`element-geometry.json`, `interaction-map.json`, `animation-map.json`, `state-ownership.json`,
`backend-bridge-map.json`.

## 1. Authority and boot

The deployed export `apps/editor-ui/out` is appearance truth; `apps/editor-ui/src/**` is behaviour
truth; green engine tests are correctness truth. Boot: `editor.tsx` wraps `EngineProvider →
PanelVisibilityProvider → MaskDrawingProvider → HSLEyedropperProvider → AudioGraphMount →
EditorShell`, loads `acs_project_v1` from localStorage, validates Lumetri, then in the native shell
runs an ordered hydrate: `reportBootReady()` → AI restore → `hydrateFromNativeProject` →
`assetsInit()` → `migrateLegacyMediaToNativeStorage()` → `reconcileProjectMedia()`. Autosave is
debounced 800ms (max 5s), skips `SET_PLAYHEAD`, flushes on visibilitychange/pagehide.

## 2. State ownership (never more than one writer)

`engineStore` holds the local Project + history mirror (MAX_HISTORY=10). In the native shell it is a
non-undoable optimistic preview; the Rust `Store` is the sole writer of record (history depth 120).
Local UI state (search strings, drawer flags, selected ids, dialog form data) lives in components.
Several module singletons own cross-cutting live state: `livePlayheadRef`, `native-seek-session`,
`timelineScrollSync`, `trackPreviewManager`, `clip-clipboard`, `preview-mode`, `preview-quality`,
`native-preview` (single frame writer with gate initially closed).

## 3. The dispatch path (the critical chain)

Every meaningful edit: `useEngineDispatch` → `createEditorDispatcher` → preview guard → **local
dispatch first** (with `skipHistory=true` under native authority) → `nativeContentRouter.dispatch`
→ `invokeNative("octavius_dispatch", {command})` → Tauri `octavius_dispatch` → `store.dispatch(EditorCommand)`
→ reducer → `octavius://project-changed {revision,changed}` → `native-revision-mirror` → re-render.
A native `false` for a render-affecting command triggers `reconcileNativeDecline` = fresh
`octavius_get_project()` + hydrate. `LOAD_PROJECT` is never mirrored (Rust declines it). All command
strings are literals inside `invoke()` calls so the bridge-wiring gate can scan them.

## 4. The editor surface (see element-geometry.json for exact rects)

Navbar 48px (z-200) with File/Edit/Clip/Sequence/Markers/Graphics & Titles/View/Window/Help menus
(~50 disabled stubs), workspace pills, VCS badge, Agent X, Export popover (z-250). Left sidebar
(0,56,396×844) = source monitor (486.16h) + media bin (337.84h, 16px seam). Center (404,56,871.2×844)
= preview (604.23w, z-100 native-surface hole) + keyframe/curve panel (258.97w) + timeline
(568.8y, 331.2h). Right inspector (1283.2,56,316.8×844) = Effect Controls / Text / Subtitle /
Recording tabs. Horizontal seam 8px; vertical seam 16px (both quirks to preserve).

## 5. Timeline behaviour (most intricate subsystem)

Explicit seek contract: only `[data-timeline-seek-surface]` starts a seek; `SEEK_EXCLUSION` blocks
buttons/clips/chrome; ruler, lane and playhead all compute time as `pxToMs(clientX - rect.left +
scrollLeft)` clamped to `max(naturalEnd, duration)`. Native clock is the authority; seeks open a
session that suppresses stale ticks, and release resumes playback on both transport and audio.
Clip drag: 3px deadzone, local-only writes during the gesture with `magneticSnap(allowOverlap:false)`,
one native batch on release, Escape cancels the batch, edge scroll 40px zone / 18px step. Trim is
frame-quantized (`delta/frameMs` rounded); Shift extends hard bounds; ripple when the active tool is
rippleEdit. Split guards strict interior cuts. Delete expands link groups and cascades
keyframes/transitions. Ripple delete uses `planRippleDelete` with `preserveLinkedSync:true`.

## 6. Panels that mutate properties

Effect Controls: sliders RAF-coalesced (`EffectParamCoalescer`) with begin/tick/end effect-drag
gestures, stopwatch adds keyframes at the playhead, volume RAF-throttled with native audio sync.
Text: per-clip atomic `UPDATE_CLIP` details patches with number sanitisation and effect merging.
Subtitle: per-word keys batched into one atomic dispatch; animation gallery dispatches anim id +
duration + stagger. Transitions: caller-owned id, `waitForStoredTransition` 1500ms, explicit toasts
for no target / duplicate / overlap / decline. All of these have GPUI stubs today (display-only DTOs).

## 7. Animations (see animation-map.json)

Global tokens 100/180/280/420ms with three cubic-beziers. Genie layout 620ms; panel rect flight
420ms with content reveal +260ms and fold 140ms; timeline 3-stage collapse 135+245+135; scrim
480ms starting +20ms; context menus/dropdowns 100ms fade; toolbar 150–200ms; meters 50–75ms;
scopes ~15fps. FLIP, `backdrop-blur(6px)` and `clip-path: inset()` have no GPUI 0.2.2 equivalent and
are recorded as documented approximations — not claimed as parity.

## 8. Quirks that must survive the port

16px vertical / 8px horizontal seams; off-viewport Rotoscope (396,924,1180×820); ~50 stubbed menu
items with "Currently not available"; `details.src` never a `blob:` URL in the native path;
`mediaAssets` is an array; text clips use `text://`, captions `caption://`; factory canvas default
1080×1920 vs selector fallback 1920×1080; two duplicate TS `EditorCommand` declarations resolved by
the barrel; `VCS_ENABLED=false`; Stale `verify/n1-react-golden.png` and Slint-era N0–N5 docs are not
authority.

## 9. Native-only boundaries (Deferred, not defects)

Real preview frames and audio, waveforms/silence analysis, screen capture, export runner, VCS,
browser agent, AI gateway, connectors, power-word detection. Their React presence is mapped; their
GPUI absence is recorded as deferred with citations.
