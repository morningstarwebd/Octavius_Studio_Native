# Octavius Studio Native — End-to-End Low-Level Direct-Conversion Plan (Lifetime: agent.md)

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical conversion plan. Its audio directives are stale as written:
> - "Audio: existing `ner-audio` rack; replace `schedule-webaudio.ts`, `preview-mixer.ts` WebAudio scheduling with native sink (`octavius-playback::audio_sink`)" — the Web Audio scheduling path was removed from the live spine; the audible preview is the native `AudioSession` (`audio_session.rs`), not `audio_sink.rs`. `preview-mixer.ts` is dev/test-only.
> - "WebAudio" listed under REMOVE from shipped runtime — done in the P5 cleanup; the TS audio stack is a parity mirror only.
> - The Slint/wgpu target itself is obsolete (the shipped architecture is Tauri + React). Nothing in this plan should be used as implementation guidance for audio.
> - All performance figures in this document are pre-implementation speculation or single-capture logs with hardware unrecorded.

> Lifetime rule: **Take the existing React+TypeScript video editor and convert it into Rust+Slint/wgpu,
> preserving the existing product exactly. Do not redesign. Do not recreate. Do not build another editor.**
> Target is **native desktop software, NOT a web app.**
>
> Correction adopted from user: **REMOVE the "native contract" / extra mapping layer idea.**
> Conversion is direct:
>
> ```text
> EXISTING REACT/TS EDITOR --DIRECT CONVERSION--> RUST + SLINT + WGPU
>   --> EXISTING RUST ENGINE (reuse, no second engine) --> OCTAVIUS STUDIO .EXE
> ```
>
> Parity docs = audit/checklist evidence only, never ship. Dependency graph = agent work graph only,
> never ships. New technology is introduced **only where strictly necessary** (listed in §2).

## 1. High-level plan (the whole job in one page)

1. Freeze `video-editor/` as the specification. Every behavior ships from there.
2. Reuse the working Rust execution engine as-is (`rust/engine/crates/*` + `rust/export/crates/*`).
3. Convert subsystem-by-subsystem **from the source outward**, following actual imports:
   main editor component → child components → panels → layout/Tailwind → state → hooks →
   handlers → stores → commands → registries → conditionals. Translate that implementation.
4. Never patch the current approximate Slint UI as the spec. The React/TS source is the spec.
5. Stop a subsystem only when **all** its files + state + hooks + commands + icons + conditionals +
   tests are converted and parity-checked. Visible shell alone is never "done".
6. End state: same product, same UI, same state, same features, same editing, same registries,
   same interactions, same project model. Only runtime/language/platform changes.

## 2. Locked technology (native only; nothing new unless necessary)

* UI: **Slint 1.10 `backend-winit`** (already in `apps/desktop/Cargo.toml`). Styling/layout in `.slint`,
  converted from Tailwind/CSS per component. No browser CSS runtime.
* Preview/render: **wgpu via existing `ner-gpu` / `ner-renderer`**; port GLSL (`transition-shaders.ts`,
  `gpu-pipeline/shaders.ts`, grading `shader-snippets.ts`) to WGSL inside those crates only.
* Decode/media: existing `ner-decoder` (ffmpeg-next) + `octavius-media` (probe/registry/thumbnail).
  Replace browser-only `media/capabilities/browser-decoding.ts`, `decode/decode-session.ts`,
  `probe/browser-probe.ts`, `media-info-probe.ts`, `opfs-media-store.ts` with native probe/store.
* Audio: existing `ner-audio` rack; replace `schedule-webaudio.ts`, `preview-mixer.ts` WebAudio
  scheduling with native sink (`octavius-playback::audio_sink`). Keep DSP math/measure/loudness logic.
* Dialogs/files: `rfd 0.14` (already a dependency) for import/save/export dialogs. Replace
  `<input type=file>`, browser file picker, `download.ts`, object URLs.
* Persistence/cache: native FS + sqlite/redb-style store via `octavius-project` (`octproj.rs`,
  `app_data.rs`); replace `localStorage`, `idb-keyval`, OPFS (`preview-cache/idb.ts`, `opfs-storage.ts`).
* Fonts/text: system font stack + `ab_glyph` (already in workspace) driven by transcribed
  `fonts.ts` / `font-definitions.ts` registries. No `@fontsource` web loading.
* Introduced **only if necessary** during a node: single image crate (`image`, already present),
  `dirs` (present), `parking_lot` (present). Anything else needs a written justification in the node PR.

REMOVE from shipped runtime: React, Next.js, DOM, CSS runtime, WebCodecs, WebGL, WebAudio, OPFS,
localStorage, browser portals (`portal-overlay.tsx` behavior re-implemented as Slint layers/popups).

## 3. Source inventory — the actual folders being converted (enumerated 2026-09-15)

Root shell (`src/features/editor/*.tsx/.ts`):
`editor.tsx`, `navbar.tsx`, `menu-bar.tsx`, `menu-list.tsx`, `menu-list-horizontal.tsx`,
`media-toolbar.tsx`, `editing-toolbar.tsx`, `timeline-toolbar.tsx`, `control-list.tsx`,
`control-item-horizontal.tsx`, `drag-overlay.tsx`, `editor-notice.tsx`, `shortcuts-modal.tsx`,
`auto-caption-modal.tsx`, `connector-export-modal.tsx`, `download-progress-modal.tsx`,
`native-export-setup-modal.tsx`, `panel-visibility-context.tsx`, `mock.ts`, `index.ts`.

`components/`: root `back-nav, editor-loader, loading-screen, query-provider, store-initializer,
theme-provider`; `color-picker/` (button, color-control, index, input, popover, tabs +
`color-panel/{alpha,board,index,ribbon}`, `gradient/`, `gradient-panel/`, `solid/`, `utils/*`
checkFormat/color/getGradient/getHexAlpha/hexToRgba/parseGradient/rgbaToArray/rgbaToHex/
isValidHex/isValidRgba/useDebounce/validGradient); `shared/` (`drag-data.ts`, `draggable.tsx`,
`icons.tsx`, `logos.tsx`, `octavius-icons.tsx`, `portal-overlay.tsx`); `ui/` (37:
accordion, autosize-input, avatar, badge, border-beam, button, card, chat-message, checkbox,
copy-button, dialog, drawer, dropdown-menu, droppable, file-preview, horizontal-scroll,
image-loading, input, interrupt-prompt, kbd, label, markdown-renderer, mode-toggle, popover,
resizable, scroll-area, select, separator, slider, sonner, switch, tabs, textarea, toggle-group,
toggle, tooltip, visually-hidden); `uploads/uploads.tsx`.

`engine/`: `engine-core.ts`, `commands.ts`, `selectors.ts`, `keyframe-engine.ts`,
`property-registry.ts`, `snap-engine.ts`, `trim-logic.ts`, `transition-context.ts`,
`transition-instance.ts`, `transition-overlap.ts`, `time-scale.ts`, `track-select.ts`,
`clip-time.ts`, `render-graph-ir.ts`, `adjustment-effects.ts`, `lumetri-types.ts`, `mappers.ts`,
`presentation-clip.ts`, `preview-cache-middleware.ts`, `texture-state-machine.ts`,
`audio-preview.ts`, `silence-detection/apply/rethreshold/types.ts`, `ripple-delete/` (7 files),
`subsystems/drag-engine,snap-engine.ts`, `engine-hooks.ts`, `engine-provider.tsx`,
`legacy-state-adapter.ts`, `migration-adapter.ts`, `shallow-equal.ts`, `index.ts`, `tests/`.

`timeline/`: `timeline.tsx`, `header.tsx`, `track-headers.tsx`, `ruler.tsx`, `playhead.tsx`,
`selection-manager.ts`, `scroll-sync.ts`, `clip-clipboard.ts`, `clip-context-menu.tsx`,
`context-menu.tsx`, `add-tracks-modal.tsx`, `delete-track-modal.tsx`, `auto-cut-silence-panel.tsx`,
`auto-caption-modal.tsx`, `preview-cache-bar.tsx`, `track-preview-lane.tsx`,
`track-preview-manager.ts`, `decibel-meter.tsx`, `fade-curve.tsx`, `interactive-waveform.tsx`,
`new-track-drop-resolver.ts`, `types.ts`, `index.ts`, `controls/{controls,draw,index}.ts`,
`items/{audio,audio-waveform,caption,clip-item,helper,hill-audio-bars,image,index,lineal-audio-bars,
preview-drag-item,radial-audio-bars,text,timeline,timeline-clip,track,video,wave-audio-bars}.ts(x)`.

`scene/`: `scene.tsx`, `board.tsx`, `interactions.tsx`, `droppable.tsx`, `empty.tsx`,
`monitor-grid.tsx`, `preview-transport.tsx`, `scale-control.tsx`, `scene.types.ts`, `index.ts`,
`guides/{guide-constants,guide-geometry,GuideLayer,GuidesPopover,types}.ts(x)`.

`player/`: `player.tsx`, `composition.tsx`, `sequence-item.tsx`, `base-sequence.tsx`,
`motion-text.tsx`, `mask-overlay.tsx`, `media-background.tsx`, `preview-drawing-overlay.tsx`,
`playhead-context.tsx`, `transform-override-context.tsx`, `effect-param-override-context.tsx`,
`adjustment-layer-context.tsx`, `webgl-transition-compositor.tsx`, `handoff-telemetry*.ts(x)`,
`clip-transition-visibility.ts`, `filter-active-clips.ts`, `get-clip-source.ts`,
`incoming-preload.ts`, `live-playhead.ts`, `media-playhead.ts`, `merge-boundaries.ts`,
`renderer-selector.ts`, `sample-clip-values.ts`, `playback-resource-counters.ts`,
`use-media-pacing.ts`, `styles.ts`, `index.ts`, `items/` (adjustment, audio, caption,
caption-word, caption-word-renderer, caption-animations, color-matte, hill/lineal/radial/wave-audio-bars,
illustration, image, motion-graphic, progress-bar/frame, roto-subject, shape, text, video),
`items/audio-bars/` (7 files), `animated/` (AnimationOverlay, HandwritingText, css-keyframes,
presets, types), `transitions/` (context, transition-series, use-transition-progress, timings
linear/spring, presentations circle/rectangle/slide/sliding-doors/star + transition-map, types,
validate, flatten-children), `components/hsl-eyedropper-overlay.tsx`, `lib/audio-data.ts`,
`lib/use-audio-meter-feed.ts`.

`panels/` + `control-item/` + `menu-item/` + `curves/` + `crop-modal/`:
panels list = `animation-gallery-panel`, `audio-graph-mount/panel`, `audio-monitor/scope`,
`caption-preview/review-panel`, `color-workspace.tsx` + `color-workspace/` (asc-cdl,
basic-correction, blend-modes, color-wheels, creative, curves, embedded-scopes, grading-bridge,
hsl-secondary, inspector, layer-grade-stack, limiter, lut-tool, mini-timeline, node-graph,
preview-surface, qualifier, scopes-grid, tool-rail, transport, viewer-bar, vignette),
`components/` (~35: analysis-drawer, animations/appearance/background/colors/format/layout/
spacing/text/effects/presets sections, asccdl, audio-effect-graph, audio-health-banner,
camera-blur, caption-colors/settings, collapsible-section, color-balance/controls,
directional-blur, effect-context-menu, effect-keyframe-control, effect-mask-editor,
effect-reorder-list, extract-panel, gaussian-blur, keyframe-timeline-lane, lumetri-color-panel,
panel-switch, preset-dropdown, reduce-flicker, save-preset-modal, slider-input-row, tint,
transform-section, unsharp-mask, audio-fx/{AudioFxCard,primitives,tokens}),
`effect-controls-panel.tsx`, `effects-tab.tsx`, `transition-panel.tsx`, `keyframe-panel.tsx`,
`preset-gallery-panel.tsx`, `project-panel.tsx`, `render-queue-panel.tsx`,
`ripple-delete-preview-panel.tsx`, `source-control-panel.tsx`, `subtitle-panel.tsx`,
`subtitle-edit-panel.tsx`, `text-properties-panel.tsx`, `timeline-markers.tsx`,
`video-scopes-panel.tsx` + `video-scopes/{compute-scopes,render-scopes}.ts`,
`hsl-eyedropper-context.tsx`, `mask-drawing-context.tsx`, `panel-animation-layer.tsx`,
`panel-expand-animation.ts`, `genie-animation.ts`, `audio-analysis-engine.ts`,
`rotoscope/{rotoscope-mount,panel,trigger}`, `utils/{caption-text,per-word-effects}.ts`.
control-item = `control-item.tsx/index/smart/presets/clip-compat` + basics
(basic-audio/caption/image/text/video, animations) + `common/` (~30: aliases, animation-caption/
duration/animations, aspect-ratio, blur, brightness, caption-colors/words, flip, mask-editor,
opacity, outline, playback-rate, preset-caption/picker/text, radius, shadow, speed/speed-control,
subtitle-animation/background-box/colors/edit/glow/text-effects/transform/typography, text,
transform, volume) + `floating-controls/` (6) + `keyframes/keyframe-row.tsx`.
menu-item = `menu-item.tsx/index/ai-voice/audio-item/audios/captions/elements/images/sfx/texts/
transitions/videos/voice-over` (left asset browsers). curves = evaluator/math/easing-catalog/
graph (curve-graph/shape-controls/tab/toolbar/param-strip/preset-rail/track-view)/presets-store/
use-curve-staging. crop-modal = `crop-modal.tsx`, `element-crop.tsx`.

`data/`: `video-effects.ts` (52 kinds on disk), `video-transitions.ts` (39) + `transitions.ts`,
`audio.ts`, `audio-effects.ts`, `audio-presets.ts`, `fonts.ts`, `font-definitions.ts`,
`font-imports.ts`, `caption-templates.ts`, `caption-template-apply/types.ts`, `language.ts`,
`uploads.ts`, `motion-graphic-presets/{presets,registry}.ts`.

`audio/`: `audio-engine.ts`, `preview-mixer.ts`, `diagnostics.ts`, `automation/`
(resolve-automation, schedule-webaudio, types), `dsp/{math,processors}.ts`, `graph/`
(clip-effects, graph-compiler, graph-validator, node-factory, types), `loudness/normalize.ts`,
`measure/{analyze,source-measure,fixtures*}`, `time-stretch/{apply,wsola}.ts`,
`test-harness/{audio-test-api,mount}.ts`.

`media/`: `capabilities/` (browser-decoding, capability-registry, format-profiles, strategy),
`decode/decode-session.ts`, `detect/{extension,magic-bytes}.ts`, `probe/` (browser-probe,
media-info-mapper/probe, native-probe, probe-manager/provider), `pipeline/{import-pipeline,
normalize}.ts`, `storage/` (asset-ref/resolver, background-jobs, hashing, opfs-media-store),
`kinds.ts`, `types.ts`, `events.ts`, `telemetry.ts`, `diagnostics.ts`, `mediainfo-runtime.ts`.

`render/`: `render-graph.ts`, `render-orchestrator.ts`, `effect-executor.ts`,
`transition-engine/executor/debug.ts`, `transition-shaders.ts`, `color-grading-engine/pipeline.ts`,
`grading/{asc-cdl,color-utils,extract,hsl-secondary,index,migrations,opponent-wheel,
shader-snippets,tint,tonal-masks,vignette}.ts`, `gpu-pipeline/{index,pipeline,shaders}.ts`,
`backends/webgl.ts`, `gpu-renderer.tsx`, `gpu-video-wrapper.tsx`, `frame-cache.ts`,
`render-types.ts`, `render-queue.ts`, `queue-monitor.ts`, `export/` (9 files),
`export-v2/` (10 files), `preview-cache/` (17 files), `shared/` (~45: canonical, compile-*,
scene-*, frame-evaluator, compositor(s), feature-registry + features/*, renderers/*,
parity/validation/dashboard, protocol, renderer-contract/interface/backend, etc.),
plus `adaptive-resolution`, `background-scheduler`, `local-render`, `mask-geometry`,
`media-monitor/source`, `native-export-adapter`, `phase-timer`, `preview-bake-scheduler`,
`proxy-generator`, `raf-monitor`, `render.worker`, diagnostics/validators/trackers.

`hooks/` (editor, 21): `use-timeline-events`, `use-player-engine-sync`,
`use-player-events`, `player-bus`, `use-current-frame`, `use-cached-playhead-advance`,
`use-pointer-drag`, `use-tool-behavior`, `use-shortcuts`, `use-zoom`, `useRippleDelete`,
`use-keyframe-playback`, `use-effect-clipboard`, `use-auto-caption`, `use-native-runtime`,
`use-proxy-generator`, `use-timeline-offset`, `use-update-ansestors`, `use-raf-throttle`,
`useClickOutside`, `is-dragging-over-timeline`.
`store/` (editor, 10): `use-store`, `use-data-state`, `use-layout-store`, `use-keyframe-store`,
`use-keyframe-selection`, `use-font-library`, `use-preset-store`, `use-folder`, `use-crop-store`,
`use-download-state`. Top-level `hooks/` (5), `store/` (upload-store, use-scene-store),
`lib/` (types, utils `cn()`, curves/*, media-search/*), `utils/` (24 incl. time/math/captions/
fonts/thumbnail-cache/filmstrip/media-probe/effect-apply-target/get-animations), `constants/`,
`types/`, `interfaces/`, `interchange/`, `inspect/`, `debug/`, `native-export/`,
`motion-presets/` (18 presets), `rotoscope/browser+render/`, `transitions/` (family-map,
pipeline, diagnostics, parity-verified), `ai/` (hooks/runtime/security/skills/store/tools/ui/utils).

## 4. Reuse map — existing Rust engine (no second engine, ever)

* Project/model/history: `octavius-core::{model,commands,history,selectors,time}` ←
  `engine/engine-core.ts` reducer cases, `commands.ts` factories, `selectors.ts`, `shallow-equal.ts`.
  Extend, never fork. 120-step undo stays in `history.rs`.
* App/timeline behavior: `octavius-app::{app_state,timeline,notices,export_manager,snapshot_bridge,
  inspectors}` ← `store/use-store.ts`, `use-layout-store.ts`, `timeline/*` metrics, notices,
  export wiring. `timeline.rs` `ms_to_screen_x` stays the metric authority.
* Media identity: `octavius-media::{registry,asset_id,probe,thumbnail}` ← `media/storage/
  asset-ref,resolver,hashing`, `probe/*`, `kinds.ts`. Replace OPFS/browser probe only at the edges.
* Playback: `octavius-playback::{engine,audio_sink,frame_cache}` ← `player/live-playhead.ts`,
  `media-playhead.ts`, `preview-cache/*` invalidation rules, `audio/preview-mixer.ts` scheduling.
* Execution: `ner-evaluation` (clip eval + transition time model + effect params) ←
  `render/shared/{frame-evaluator,eo-evaluate-dynamic,compile-scene,evaluated-scene}` semantics;
  `ner-render-graph` ← `render/render-graph.ts` + `render/shared/scene-ir.ts` + `engine/render-graph-ir.ts`;
  `ner-renderer` ← `render-orchestrator` + `effect-executor` + `transition-engine` + `compositor.ts`;
  `ner-effects` ← `data/video-effects.ts` + `property-registry.ts` + `grading/*`;
  `ner-gpu` ← `gpu-pipeline/*`, `backends/webgl.ts`, `transition-shaders.ts`, grading shaders;
  `ner-audio` ← `audio/dsp/*`, `graph/*`, `automation/*`, `loudness/*`, `time-stretch/*`;
  `ner-decoder/encoder/muxer/snapshot/protocol/preflight/forensic` ← `export/*`, `export-v2/*`,
  `shared/canonical.ts`, `snapshot*.ts`, validators. Export arch is frozen; only bind UI to it via
  `render/native-export-adapter.ts` behavior ported to `snapshot_bridge.rs`/`export_manager.rs`.

## 5. Direct-conversion dictionary (only mapping that exists)

```text
React component       -> Slint component / Rust UI impl (same hierarchy/props/state)
TS state              -> Rust state (same fields/transitions; engine stays single source of truth)
TS hook               -> Rust behavior fn (same trigger/cleanup; e.g. use-timeline-events ->
                         native event subscription; use-pointer-drag -> winit pointer state machine)
TS handler            -> Rust callback (same command dispatched, same guard conditions)
TS command            -> Rust command (same id/payload/undo semantics in octavius-core)
TS reducer case       -> Rust reducer branch (same mutation + same edge cases)
TS selector           -> Rust selector (same memo inputs/outputs)
TS registry entry     -> Rust registry entry (transcribed 1:1, counts enforced by test)
CSS/Tailwind class    -> Slint layout/property (same spacing/size/flex/grid/scroll behavior)
Lucide SVG            -> existing apps/desktop/ui/icons/*.svg Slint vector (same icon, same size)
Menu/dialog/popover/  -> Slint popup/dialog/menu with same items/shortcuts/enabled rules
  drawer/context-menu    (from menu-bar.tsx + menu-list*.tsx + panels/components/effect-context-menu.tsx)
Drag/resize/scroll/   -> winit pointer handlers ported from use-pointer-drag.tsx,
  zoom behavior           scroll-sync.ts, resizable.tsx, use-zoom.tsx (same thresholds/snapping)
Animation/transition  -> native timer-driven animation with same durations/easings
  preview               (player/transitions/timings/*, curves/easing-catalog.ts)
```

New code is allowed **only** for native I/O shims (file dialog, FS cache, audio sink, wgpu surface,
font loader). Everything else must cite its TS source lines.

## 6. Low-level work graph (node order; traverse strictly in order)

Each node = `sources → destination → behaviors → acceptance`. Do not advance with red acceptance.

* **N0 Harness.** Sources: `tests/` (101), `render/shared/parity*`, `transitions/parity-verified.ts`,
  `specs/`. Destination: per-node checklist in `verify/` + `crates/*/tests` + `NATIVE_PARITY.md`.
  Acceptance: failing-first parity test per N1–N14 exists before conversion starts.
* **N1 Shell.** Sources: `editor.tsx` (import tree first), `navbar.tsx`, `menu-bar.tsx`,
  `menu-list*.tsx`, `media/editing/timeline-toolbar.tsx`, `panel-visibility-context.tsx`,
  `panel-animation-layer.tsx`, `panel-expand-animation.ts`, `genie-animation.ts`,
  `drag-overlay.tsx`, `editor-notice.tsx`, `loading-screen.tsx`, `editor-loader.tsx`.
  Destination: `apps/desktop/ui/main.slint` layout + `menubar.slint` + `app_state.rs` layout state.
  Behaviors: left Source/Project split, center preview/side-panel/timeline, right Effect Controls,
  AI panel, color workspace switch, resizable panels, fullscreen/genie, portal-overlay layering,
  notices/loading states. Acceptance: import-tree walkthrough doc + screenshot parity + panel
  visibility matrix green.
* **N2 UI kit.** Sources: all `components/ui/*`, `color-picker/**/*`, `shared/*`, `uploads.tsx`,
  `theme-provider.tsx`. Destination: `ui/theme.slint` + `ui/primitives.slint` +
  `ui/color-picker.slint` + icon vectors. Behaviors: button/checkbox/dialog/drawer/menu/popover/
  resizable/scroll/select/slider/sonner/switch/tabs/textarea/toggle/tooltip states, color
  alpha/board/ribbon/gradient markers/solid, debounce/validation utils, drag-data/draggable payloads.
  Acceptance: per-primitive interaction test; forbid ad-hoc controls outside this kit afterward.
* **N3 Engine core.** Sources: `engine-core.ts` (every reducer case), `commands.ts`, `selectors.ts`,
  `keyframe-engine.ts`, `property-registry.ts`, `trim-logic.ts`, `snap-engine.ts` (+subsystems),
  `time-scale.ts`, `clip-time.ts`, `track-select.ts`, `transition-context/instance/overlap.ts`,
  `render-graph-ir.ts`, `silence-*.ts`, `ripple-delete/*`, `adjustment-effects.ts`, `lumetri-types.ts`,
  `mappers.ts`, `presentation-clip.ts`, `preview-cache-middleware.ts`, `texture-state-machine.ts`,
  `engine-hooks.ts`, `engine-provider.tsx`, adapters. Destination: extend `octavius-core` +
  `octavius-app::timeline` (metrics only). Behaviors: add/delete/update clips, tracks,
  link/unlink/merge/move/trim, effects/transitions application, selection/playhead/marks/zoom/tools/
  canvas/keyframes/markers/crop/grading/folders/uploads/rotoscope/audio-graph/layout + batch/begin-end,
  memoized selectors, 120 undo. Acceptance: command-by-command test vs TS reducer outputs.
* **N4 Timeline.** Sources: all `timeline/*` (§3) + `timeline-markers.tsx` + `use-timeline-events.ts` +
  `useRippleDelete.ts` + `selection-manager/scroll-sync/clip-clipboard/new-track-drop-resolver/
  track-preview-manager`. Destination: `ui/timeline.slint` + timeline interaction module +
  `timeline.rs` bridge. Behaviors: px-per-ms math, ruler canvas redraw on scrollLeft, lanes/headers/
  ruler/playhead/cache-bar coordinate sharing, snap (magnetic zone/collision/guidelines to
  boundaries/playhead/markers/edges), drag/drop, razor/ripple/rolling/slip/slide/rate-stretch,
  lock/hide/mute, 24–72px track resize, zoom slider/log + fit, timecode `MM:SS:mmm|F:N`,
  mark-in/out loop/clamp/persist/export-range, markers (10 colors + notes), decibel meter,
  waveforms/interactive waveform, fade curves, clip labels ≥40px, transition bridges + resize,
  linked-group move/enable/delete, adjustment/colormatte rendering, cache colors
  (green baked/yellow cached/red uncached), all context menus/modals. Acceptance: scripted edit
  sequence yields identical project JSON + undo depth.
* **N5 Scene + Player.** Sources: all `scene/*` + all `player/*` (§3). Destination: wgpu program +
  source monitors + transport/scale/grid/guides/overlays + `octavius-playback` frame path.
  Behaviors: per-type item rendering (video/image/audio/text/caption+word/motion/shape/overlay/
  adjustment/colormatte/progress/bars/illustration/roto-subject), composition/sequence-item
  assembly, active-clip filtering, source pacing/preload, playhead contexts/overrides, mask/HSL
  overlays, drawing overlay, audio meter feed, transition-series/progress/validation, pacing
  counters, pacing hooks (`use-media-pacing`, `use-current-frame`, `use-cached-playhead-advance`).
  Acceptance: sample project frame parity + in/out insert + loop behavior match.
* **N6 Effects.** Sources: `data/video-effects.ts` + `effects-tab.tsx` + `effect-controls-panel.tsx` +
  `panels/components/*` effect panels + `control-item/*` + `data/audio-effects.ts` (video side only).
  Destination: generated `ner-effects` registry + Effects Browser + Effect Controls UI.
  Chain enforced: registry → browser → add → controls → EditorCommand → eval → renderer.
  Acceptance: registry count test (≥52 video kinds), every entry opens with defaults/controls and renders.
* **N7 Transitions.** Sources: `data/video-transitions.ts` + `data/transitions.ts` + `transitions/`
  (family-map/pipeline/diagnostics) + `player/transitions/**` + `transition-panel.tsx` +
  `menu-item/transitions.tsx` + `render/transition-*.ts` + `render/transition-shaders.ts`.
  Chain enforced: registry → picker → drag/apply → timeline bridge → inspector
  (duration/alignment center-start-end/easing incl. spring/cubic) → render → preview → serialize → undo.
  Acceptance: data (≥39) + shader (106 kinds/13 families) counts + bridge/inspector tests.
* **N8 Text/captions/fonts/animations.** Sources: `text-properties-panel`, `subtitle-panel`,
  `subtitle-edit-panel`, `caption-preview/review-panel`, `panels/components/{text,background,
  effects,animations,appearance,format,layout,spacing,colors,caption-*}`, `control-item/common`
  text/subtitle/* + floating pickers, `player/items/{text,caption,caption-word*}`,
  `caption-animations.ts`, `animated/presets.ts`, `data/{fonts,font-definitions,font-imports,
  caption-templates,template-apply}.ts`, `utils/get-animations.tsx`, `panels/utils/*`.
  Destination: font library UI (12 categories/100+, search/favorites/recent, weight 100–900,
  size 1–1000px), text inspector, per-word overrides (12 axes in Readme), backgrounds
  (solid/gradient/glass), layered shadow/glow/stroke/outline, 30 caption presets, 42+ animations
  (in/loop/out, char/word/line). Acceptance: template + per-word round-trip tests.
* **N9 Color + scopes.** Sources: `color-workspace.tsx` + `color-workspace/*` (20) +
  `video-scopes-panel.tsx` + `video-scopes/*` + `grading/*` + `lumetri-color-panel.tsx`,
  `asccdl-panel.tsx`, `color-balance-panel.tsx`, `color-controls.tsx`. Destination: 5-zone color
  workspace + scopes surface + `ner-gpu` passes. Behaviors: 7 Lumetri modules, ASC-CDL, wheels,
  curves (via `lib/curves/*` + `curves/*`), HSL secondary + eyedropper, qualifier, limiter, LUT,
  node-graph/layer-stack, vignette/creative, transport/mini-timeline/preview-surface/viewer-bar,
  scopes ~30fps. Acceptance: grading round-trip + scopes render test.
* **N10 Audio.** Sources: `audio/**/*` + `audio-graph-panel/mount`, `audio-monitor/scope`,
  `audio-effect-graph.tsx`, `AudioFxCard/primitives/tokens`, `audio-health-banner`,
  `data/audio-effects/presets.ts`, `decibel-meter.tsx`, `use-audio-meter-feed.ts`.
  Destination: audio UI + `ner-audio` binding. Behaviors: graph compile/validate, clip effects,
  automation resolve, loudness normalize, measure/analyze, time-stretch WSOLA, presets, monitor/scope.
  Acceptance: preset apply + graph validation + meter feed tests. WebAudio scheduler is replaced,
  DSP logic is transcribed.
* **N11 Keyframes/curves/masks/crop.** Sources: `keyframe-panel.tsx`, `keyframe-engine.ts`,
  `control-item/keyframes/*`, `effect-keyframe-control.tsx`, `keyframe-timeline-lane.tsx`,
  `curves/**/*`, `lib/curves/*`, `mask-drawing-context.tsx`, `effect-mask-editor.tsx`,
  `hsl-eyedropper-context/overlay`, `use-keyframe-playback.ts`, `crop-modal/*`,
  `store/use-crop-store/use-keyframe-store/use-keyframe-selection.ts`.
  Destination: keyframe lane + curve graph + mask/crop tools. Acceptance: playback-synced eval test.
* **N12 Media/import/probe.** Sources: `media/**/*` + `menu-item/{videos,images,audios,sfx,texts,
  elements,captions,ai-voice,voice-over}.tsx` + `project-panel.tsx` + `uploads.tsx` +
  `store/upload-store/use-scene-store/use-folder/use-data-state.ts` + `utils/{media-extraction,
  media-probe,file,thumbnail-cache,filmstrip,download,upload-service,metadata,id}.ts`.
  Destination: native import pipeline + asset registry + background jobs + filmstrip/thumbnail cache.
  Replace browser-decode/OPFS/URL-blob with native FS + `rfd`. Acceptance: import→probe→timeline
  drop test for mp4/webm/mp3/wav/ogg/jpg/png/svg/gif/webp.
* **N13 Render/export bridge (bind only).** Sources: `render/*` orchestration semantics +
  `export/*` + `export-v2/*` + `preview-cache/*` invalidation + `native-export-adapter.ts` +
  `use-native-runtime.ts` + `native-export-setup-modal.tsx` + `render-queue-panel.tsx` +
  `download-progress-modal.tsx`. Destination: call existing pipeline, do not re-architect.
  Behaviors: bake/cache tiers, segment planner, hash invalidation, queue/progress, work-area range
  export, MP4 mux. Acceptance: sample export byte-behavior + progress/queue tests.
* **N14 Menus/shortcuts/drag/drop/resize.** Sources: `menu-bar.tsx` File/Edit/Clip/Window/Sequence/
  Markers/Graphics/View/Help items + `shortcuts-modal.tsx` + `use-shortcuts.ts` +
  `use-pointer-drag.tsx` + `use-tool-behavior.ts` + `drag-data.ts`/`draggable.tsx` +
  `droppable.tsx` + `resizable.tsx` + all context menus/clipboards. Destination: native menus +
  global shortcut map + pointer state machines. Acceptance: shortcut matrix + drag/resize parity tests.
* **N15 Prototype hardening + pack.** Sources: `verify/`, `scripts/`, `connector/`, `packaging/`.
  Destination: release `.exe` + installer. Acceptance: cold-open sample project, full edit→preview→
  export loop, 60fps timeline interaction, scopes ~30fps, `cargo test` + `verify/` green.

## 7. Roadmap gates (fixed order, no skipping)

Phase 0 N0 → Phase 1 N1+N2 → Phase 2 N3+N4 → Phase 3 N5 → Phase 4 N6+N7 → Phase 5 N8+N9+N10+N11 →
Phase 6 N12+N13+N14 → Phase 7 N15 prototype. Each phase exits only on its acceptance lines above.
Current native gap to close first: registries/pickers (effects, transitions, audio-FX, captions,
fonts, presets, scopes) and menus/shortcuts — audit explicitly confirms these are missing.

## 8. Anti-hallucination protocol (binding)

1. React/TS source is the spec. Cite exact source path + behavior for every native change.
2. Done = entire subsystem (§3 lists) converted, not the visible shell.
3. Registries transcribed 1:1 with count tests; never hand-shorten.
4. Parity checklists are evidence only; work graph is navigation only; neither ships.
5. Reuse engine; second engine or new abstraction fails review.
6. No web runtime in the binary; browser-only modules get native shims with behavior tests.
7. Each turn reports: subsystem node, files touched, checklist boxes closed, remaining gaps.
