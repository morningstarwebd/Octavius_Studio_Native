# Octavius Studio Native — Migration Plan V2 (React UI kept, Rust becomes the engine)

> **Verification addendum — 2026-11-09 (audio engine re-audit).** Historical plan; audio phase records below are accurate only as history:
> - "Phase 9 — Audio transport (DSP excluded)" describes the pre-`AudioSession` state: `audio_sink.rs` (cpal render-once, whole-project mix) and TS-transport-only. As of 2026-11-09 the live preview audio is the native `AudioSession` (`audio_session.rs`); the legacy `CpalSink` remains only for the playback clock's legacy drift-check path and its callback is not RT-safe (`audio_sink.rs:458, :511`).
> - "filmstrip/waveform peaks MISSING natively -> port `octavius-media` peaks or keep TS viz (meters stay TS)" — waveforms remain Remotion-`@remotion/media-utils` SVG in the timeline (static, memoized, not GPU), meters stay TS-side (rAF, imperative DOM writes at ~60 Hz, or the 20 Hz native tap); no native peaks pyramid is shipped for the timeline; analysis-drawer pyramids are transient/never persisted.
> - Line "document resampler/device constraint" — done in code: mix is fixed 48 kHz; device renegotiation falls back to device-min rate without resample (documented `audio_session.rs:1856-1864`).
> - Nothing in this plan is authority on current code; use the source and `docs/40_ARCHITECTURE_SURVEYS/system_INFO/audio/PREVIEW_EXPORT_PARITY.md` (re-verified 2026-11-09) instead.

> **Progress and live state:** [`docs/20_SUBSYSTEM_SPECS/native-core/NATIVE_PARITY_MEMORY.md`](../../../20_SUBSYSTEM_SPECS/native-core/NATIVE_PARITY_MEMORY.md)
> (per-surface ownership, parked scopes, lock closures, gate results) and
> [`docs/20_SUBSYSTEM_SPECS/native-core/NATIVE_IMPLEMENTATION_MEMORY.md`](../../../20_SUBSYSTEM_SPECS/native-core/NATIVE_IMPLEMENTATION_MEMORY.md) (build notes).
> Read those first when resuming; this file is the plan, those are the ledger.
>
> Status: approved plan with 8 architectural locks. Supersedes the per-factory wiring in the earlier draft.
> Scope: move the editor's operating system into Rust underneath the exact React/Remotion UI.
> Explicitly OUT of this migration: video/audio effect DSP math, transition shader/family execution,
> WebGL/CSS effect execution, audio rack DSP, export encode/muxer/queue-drain/protocol/sidecar internals.
> Export is excluded because Rust export already exists. Effects/transitions execution gets a later dedicated phase.
>
> rust-core protocol (binding on every Rust change): no `unsafe` without explicit user approval + `// SAFETY:` comment;
> expression-oriented; type-driven `enum` state machines; `thiserror` in libraries, `anyhow::Result` in app shell;
> iterator combinators; `Option`/`Result` combinators; `tokio` for async; `cargo fmt --check` + Clippy `-D warnings` green;
> private struct fields, `pub(crate)` internally, `pub` only on API surface; small `main.rs`, logic in `lib.rs`/submodules.

## 0. Goal and final shape

```text
React / Remotion UI (face + pointer + visuals, unchanged, both products)
  |
  ONE dispatch facade (the only platform branch in TS)
  |-- native desktop -> Tauri bridge -> Rust Store / native services -> React mirrors result
  |-- web build      -> existing TS engine (unchanged product)
```

Final ownership:

```text
Native desktop: state owner Rust, computation Rust, pixels/audio Rust where in scope, React presentation/mirror.
Web build:      state owner TS engine, computation TS systems, React presentation.
Within native mode there is exactly one project-state writer: Rust.
```

Done-definition per surface (ask all four, all must point to Rust except TS-by-design presentation):

1. Who owns the state?
2. Who performs the computation?
3. Who produces the pixels/audio?
4. Is TypeScript only presenting, or secretly doing real work?

## 1. The 8 locks (corrections to the earlier draft)

### Lock 1 — ONE dispatch facade, not per-factory Tauri calls

Replaces: "each `commands.ts` factory calls `invokeNative("octavius_dispatch")`".

Current code grounding:

* `apps/editor-ui/src/features/editor/engine/commands.ts` builds commands once (~115 factories, same names/args as Rust).
* `apps/editor-ui/src/features/editor/bridge/native-content-driver.ts` already routes an already-built
  `EditorCommand` via literal `invoke("octavius_dispatch", { command })` (`createNativeContentRouter`, `mirrorCommandToNative`).
  Today it is additive: caller keeps `engineDispatch(...)` plus a fire-and-forget native mirror.
* `apps/editor-ui/src/features/editor/bridge/native-event-bridge.ts` is the zero-dep Tauri 2 adapter:
  `isNativeShell()`, `invokeNative()` (null off-shell, rejects on Rust error), `listenNativeEvent()` push-only,
  StrictMode-safe, no `@tauri-apps/api` dep.

Required shape:

```text
UI intent -> existing commands.ts factory (builds ONE frozen EditorCommand, unchanged signature)
  -> ONE dispatch facade, e.g. dispatchEditorCommand(command, opts)
       -> isNativeShell() ?
            YES: invokeNative("octavius_dispatch", { command }) -> Rust Store authoritative
                 -> mirror revision/changed slices back (Lock 3) -> React re-reads
            NO:  existing TS EngineStore.dispatch (web product unchanged)
```

Rules:

* No platform branch inside individual factories. Factories stay pure builders.
* The facade is the only file allowed to import both the TS store path and `native-content-driver`.
* Command string stays a literal so `verify/bridge-wiring-gate.mjs` keeps seeing it.
* Effect/transition DSP commands keep building state objects but their execution stays TS (Lock 8);
  the facade routes their generic project semantics only where required, never their kernels.
* Existing `mirrorCommandToNative` call sites (~17 + drop/transport/preview sites) collapse onto the facade;
  do not leave two parallel routing styles.

Files to touch: `engine/commands.ts` (keep pure), new or consolidated facade next to
`bridge/native-content-driver.ts`, `engine/engine-provider.tsx` (`useEngineDispatch` calls facade),
`hooks/use-timeline-events.ts` (intents call facade), `verify/bridge-wiring-allowlist.json` (one entry per surface).

### Lock 2 — Native vs web authority, stated once

* Native mode: Rust `Store` (`rust/engine/crates/octavius-app/src/dispatch.rs`) is the writer.
  TS engine becomes a hydrated mirror. Never two independent writers in native mode.
* Web mode: existing `engine/engine-core.ts` (`MAX_HISTORY=10`) stays the authority. No Rust dependency, no bridge import.
* Undo: adopt Rust `history.rs` `MAX_DEPTH=120` in native mode; update any UI copy saying 10. Web keeps 10.
* Selectors (`octavius-core/src/selectors.rs` vs `engine/selectors.ts`): fix the three known divergences
  (overlap first-hit vs latest-start; ordered-tracks group-rank sort; track-clips membership) so mirrors agree.

### Lock 3 — Explicit Rust -> React state-sync contract

Current grounding: hydration today is `octavius_get_project` at gesture boundaries; per-frame paths already avoid
project serialization (`PreviewFrame` = PNG + six scalars; `playback-tick` = transport only; scrub uses
on-demand `octavius_render_frame` -> same single mirror `publishNativePreviewImage`).

Contract (binding):

```text
Rust Store mutation -> revision++ (+ changed slices / invalidation range)
  -> native event: { revision, changed, transport? }   // small, never whole project unless needed
  -> React mirror applies -> selectors/UI re-read
```

Rules:

* Drag motion = transient local state, no dispatch per mousemove. Committed drop = one dispatch, one history entry.
* Slider movement = parameter mutation events at commit granularity, not per-pixel full snapshots.
* Playhead tick = transport event only (`octavius://playback-tick`), never whole-project serialization.
* Cache-affecting edits trigger `frame_cache.clear()` / `octavius_cache_invalidate(from_ms)` (already in
  `dispatch_content:593-599` for content edits; extend to every content path, never to transport-only mirrors).
* Payload shapes pinned both sides: Rust `preview_frame_payload_matches_the_ui_contract`,
  `render_frame_view_payload_matches_the_ui_contract`, `preview_frame_png_is_a_paintable_data_url_body`
  + TS `NATIVE_PREVIEW_FRAME_FIELDS` / `NATIVE_PREVIEW_IMAGE_FIELDS`. `data:` prefix added only in
  `nativePreviewDataUrl`, never in Rust body.

### Lock 4 — Threading / job rule (never hold Store lock over expensive work)

Current grounding (`apps/desktop/src-tauri/src/lib.rs`):

* `AppState` holds independent `parking_lot::Mutex`s: `store`, `playback`, `preview`, `audio`, `frame_cache`,
  `export` (`lib.rs:60-89`). Comment at L66: playback and store are independent, never held together. L856 repeats it.
* Good pattern already: `spawn_render_loop:1934` clones the project then releases the lock before `render_monitor`;
  `spawn_export_worker:1715` clones project out of the lock. `cached_frame_png:1883` takes only the cache lock.
* Cheap today (hold briefly): `dispatch_content:594`, `transport_play:900`, `seek:961`, `tick:1035`,
  `preview_configure:1081`, `render_frame_png:1112`, `octavius_undo:562`/`redo:573`, `get_project:808`.

Binding rule:

```text
lock Store -> clone/derive minimal state -> unlock -> expensive native work -> return result/event
```

* Expensive (never under Store lock): media probe, thumbnail generation, decode/prefetch, `render_monitor`,
  audio load, proxy generation, large project load, cache fill, filesystem walks.
* Long-running: Tauri command starts a `tokio` job -> progress events -> cancellation token -> completion/error event.
  Single-flight where the engine requires it (export queue pattern is the reference, without pulling export into preview).
* `parking_lot::Mutex` is NOT reentrant: one lock per statement; never nest `store` inside `playback` or vice versa.
* rust-core specifics: `thiserror` error enums per library crate; `anyhow::Result` at command boundary;
  iterators over manual push-loops; `Send + Sync` asserted (`app_state_is_send_sync`).

Applies to: `octavius_probe_media`, `import_media`, `extract_thumbnail`, `project_save/load` (file IO off-lock),
`render_frame`/`evaluate_scene` (clone-then-render), `audio_load`, background jobs, thumbnail batch.

### Lock 5 — Preview reuses shared render/eval libraries, never the export service

Current grounding:

* Shared, preview-safe: `rust/export/crates/evaluation/` (engine, `clip_eval`, `keyframe_eval`,
  `transition_eval` time model, typography/word/text IR), `render-graph/` (builder chain
  source->transform->crop->masks->effects->composite, `effective_opacity`), `renderer/` (`render_frame`,
  `render_media_clip`, `render_text_clip`, `render_colormatte`, `render_shape`, `composite_*`, `sample_bilinear`),
  `snapshot/` (normalize/validate), `protocol/` wire schema v1 (types only), `preflight/` gates, `forensic/`,
  `capabilities/`, `decoder/` read path.
* Export-only, keep out of preview: `encoder/`, `muxer/`, `ExportQueue` drain + `spawn_export_worker`,
  export WebSocket protocol (`export_submit`/`export_progress`), runtime sidecar server (`runtime/` file server,
  `bootstrap/` launcher), `output_path`/download URL flow.
* `run()` today spawns `spawn_playback_clock` + `spawn_render_loop`; export worker spawns only from
  `octavius_export_start`. Keep that separation.

Rule:

```text
Shared native render core (evaluation + render-graph + renderer + snapshot + decoder-read + fonts)
  ^                    ^
  |                    |
Preview loop      Export worker (out of scope, untouched)
```

* `octavius-playback/src/scene.rs::project_to_state` stays the live-project bridge. There is no
  `snapshot_bridge.rs`; do not create a second bridge. Extend `scene.rs`.
* If a preview need drags in an export-specific type, split a shared type crate rather than depending on export.
* Encoder/muxer/protocol-submit must not appear in the preview call graph. CI: `graft callers render_frame`
  must not reach `encoder|muxer|export_submit`.

### Lock 6 — Native preview becomes the desktop default (after proof)

Current grounding: `PreviewConfig` off by default (`lib.rs:68-71`) so verified transport behavior is unchanged
until the UI opts in; `scene/native-preview-toggle.tsx` (`applyNativePreviewToggle`) and
`player/native-preview.ts` single-mirror + `NativePreviewOverlay` null-when-no-pixels implement the opt-in.

Migration sequence:

1. During migration: toggle stays (diagnostic + fallback switch). Default off. Remotion Composition is normal.
2. Proof gate: sample-project frame parity + in/out + loop + scrub + seek all green via `verify/capture-preview.mjs`.
3. Exit: flip desktop default to native preview authoritative; toggle becomes diagnostic/fallback/recovery.
   Web build keeps TS rendering as default permanently.

Record the flip as an explicit Phase 4/10 exit condition, not a silent default change.

### Lock 7 — Fallback means explicit recovery, never silent normal operation

Current grounding: `invokeNative` returns null off-shell and rejects on Rust error; `mirrorCommandToNative`
forces an `onError`/console.error path (never pretend success); `player/native-execution-proof.ts`,
`scene/native-execution-readout.tsx`, `forensic/` + `preflight/` + `UNSUPPORTED_*` loud errors exist.

Final native rule:

```text
Native capability available -> Rust authoritative.
Native capability unavailable -> explicit degraded mode + visible diagnostic, never quiet TS takeover.
```

* Map every fallback to one of: `not-in-shell` (web, expected), `driver-not-installed` (native, surface off),
  `degraded:{reason}` (native, visible banner + forensic record), `failed:{actionable message}` (block + tell user).
* Keep web no-op behavior (null mirror) but in native mode surface failures in UI, not console-only.
* Especially: playback, rendering, media, audio transport, state mutation. No silent dissolve/skip in native paths;
  preflight messages must say what to do next.

### Lock 8 — Effects/transitions boundary (state may travel, execution stays TS)

Binding sentence: this migration may move effect/transition state, parameters, placement, keyframes, and generic
project semantics into Rust where the core editor requires it, but their DSP/shader/render execution remains
TypeScript until a later dedicated native-rendering phase.

Concretely parked (do not alter math/pixels): `ner-effects` kernels + `renderer/apply_effects` + `apply_css_fx`,
`ner-audio/rack.rs` DSP stages, `renderer/apply_transition_pixel` + `apply_transition_frame` + WGSL/GLSL families,
`GPU_CAPABLE_EFFECTS` routing, Remotion transition map, canvas fallback, WSOLA/time-stretch, loudness DSP.
Allowed now: command/param/placement/keyframe plumbing that the Store needs to stay coherent
(e.g. `UPDATE_EFFECT`-shaped params ride `UPDATE_CLIP`; transition placement math for BETWEEN/IN/OUT windows),
without changing any kernel output.

## 2. Work phases (full scope, effects/transitions execution and export excluded)

### Phase 0 — Harness and gates

Sources: `apps/editor-ui/tests/` (~120), `render/shared/parity*`, `specs/`, `verify/bridge-wiring-gate.mjs`,
`verify/bridge-wiring-allowlist.json`, `verify/capture-preview.mjs`.
Destinations: `rust/engine/crates/*/tests/`, `rust/export/tests/`, `apps/desktop/.../lib.rs` tests module, per-phase checklists.
Do: one-surface-per-change allowlist discipline; failing-first contract tests both sides (Rust payload-shape +
TS `native-*-contract.test.ts`); shared seeded fixtures (empty, 1-track-1-clip, linked pair, marked, keyframed,
masked, text, caption) driving TS reducer and Rust `Store` equally.
Verify: `cargo test`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `node verify/bridge-wiring-gate.mjs`.
Acceptance: harness green, zero product behavior changed.

### Phase 1 — Project / Store authority + facade + sync contract

TS: `engine/engine-core.ts` (86-variant union, `EngineStore`, history 10), `engine/commands.ts` (115 factories),
`engine/engine-provider.tsx` (`EngineProvider`, `useEngineSelector` skipPlayhead, `useEngineDispatch`),
`engine/selectors.ts`, `shallow-equal.ts`, `migration-adapter.ts`, `legacy-state-adapter.ts`, `engine-hooks.ts`,
`store/use-store.ts`, `use-data-state.ts`, `use-layout-store.ts`, `use-keyframe-store.ts`,
`use-keyframe-selection.ts`, `use-font-library.ts`, `use-preset-store.ts`, `use-folder.ts`, `use-crop-store.ts`,
`use-download-state.ts`, `hooks/use-timeline-events.ts`, `bridge/native-event-bridge.ts`,
`bridge/native-content-driver.ts`, `bridge/native-drop-client.ts`.
Rust: `octavius-core/src/commands.rs` (99 renames incl. 13 extension), `reducer.rs` (`reduce`, `is_undoable`,
store-local no-ops, per-key/mask arms), `history.rs` (120, drop-oldest), `selectors.rs`, `model.rs`, `time.rs`,
`octavius-app/src/dispatch.rs` (`Store`, `dispatch`, `dispatch_transient`, batch, undo/redo),
`app_state.rs`, `timeline.rs` metrics, `notices.rs`, `inspectors.rs`;
shell `lib.rs`: `octavius_ping:332`, `versions:338`, `new_project:349`, `dispatch:502`, `dispatch_content:593`,
`undo:561`, `redo:572`, `undo_redo_state:797`, `get_project:807`.
Wire (Lock 1+2+3): build the ONE facade; factories stay pure; facade branches once on `isNativeShell()`;
native path: `octavius_dispatch` with verbatim `{type,payload}` -> `Store::dispatch` (+history unless
non-undoable/batched) -> revision event -> React mirror; web path: TS dispatch unchanged.
Batch paste/drag to one entry (`paste-12-costs-1` contract). Adopt 120 undo in native UI copy.
Verify: Rust dispatch/batching/history-cap/selector-parity tests; TS facade routing tests (native vs web),
payload-byte tests, gate entries for `octavius_dispatch/undo/redo/undo_redo_state/get_project`;
manual seeded edit sequence -> identical JSON + history in both modes.
Acceptance: native mode has exactly one writer (Rust); TS reducer never independently mutates wired commands.

### Phase 2 — Timeline operations engine (visuals stay React)

TS: `timeline/timeline.tsx` (drag machine, trim, razor, mirrors ~L1749/1790/1979/2377/2399),
`selection-manager.ts`, `trim-logic.ts`, `engine/subsystems/snap-engine.ts` + `engine/snap-engine.ts`,
`clip-clipboard.ts`, `new-track-drop-resolver.ts`, `scroll-sync.ts`, `engine/time-scale.ts`,
`header.tsx`, `track-headers.tsx`, `ruler.tsx`, `playhead.tsx`, `track-preview-lane.tsx`,
`track-preview-manager.ts`, `preview-cache-bar.tsx`, `clip-context-menu.tsx`, `context-menu.tsx`,
`add-tracks-modal.tsx`, `delete-track-modal.tsx`, `decibel-meter.tsx` + `fade-curve.tsx` +
`interactive-waveform.tsx` (display only), `types.ts`, `controls/*`, `items/*`, `auto-cut-silence-panel.tsx`,
`auto-caption-modal.tsx`, `engine/track-select.ts` (port `compute_track_forward_selection`, currently MISSING),
`engine/ripple-delete/*` + `hooks/useRippleDelete.ts` + `panels/ripple-delete-preview-panel.tsx`,
`engine/clip-time.ts`, `transition-overlap/context/instance.ts` (placement math only),
`scene/droppable.tsx:134`, `timeline-toolbar.tsx:110`, `editing-toolbar.tsx:106`, `menu-bar.tsx:806/849`.
Rust: `octavius-app/src/timeline_ops.rs` (`commit_move_full`, `commit_trim`, `compute_trim_edge`, snap L50-432,
selection, clipboard fns, `add_shape_at`, new `compute_track_forward_selection`; fix rectangle fake-shape ->
real `ClipType::Shape` with size/color; pen strokes persist via `MASK_ADD` seam),
`octavius-core/src/ripple_delete.rs`, `reducer.rs` trim/ripple arms, `timeline.rs` geometry authority;
shell `octavius_clipboard_copy:604`, `paste:611`, `cut:617`, `octavius_shape_add:782`, `octavius_drop_media:534`.
Wire: React computes intent `{clipId,toTrack,toTime,lane}` then facade dispatch/drop; Rust does linked fan-out,
snap, clamp, `js_round` parity (shared helper for snap/trim/razor/grid), destination-lane single pass;
TS clipboard buffer becomes view-only.
Verify: snap order/clamp, trim rounding, razor .5-delta, linked fan-out, ripple determinism, track-forward,
real-shape, mask canonicalization; TS drop/trim contracts + gate entries; manual scripted
drag/trim/split/ripple/paste -> identical JSON, one undo per gesture.
Acceptance: every timeline commit mutates Rust; visuals unchanged.

### Phase 3 — Playback authority (clock, transport, tick)

TS: `player/live-playhead.ts`, `media-playhead.ts`, `hooks/use-cached-playhead-advance.ts`,
`player/use-media-pacing.ts`, `player/hooks/use-current-frame.ts`, `player-bus.ts`,
`hooks/use-player-engine-sync.ts`, `hooks/use-player-events.ts`, `player/native-transport.ts`
(`octavius://playback-tick`), `player/native-transport-driver.ts`, `player/native-preview-driver.ts`,
`scene/preview-transport.tsx:100/147`, `scene/scale-control.tsx`, `scene/monitor-grid.tsx`,
`preview-cache/*` invalidation rules.
Rust: `octavius-playback/src/engine.rs` (play/pause/stop/seek/step/rate/loop/tick/sync; rate clamp 0.1-4 once;
stop->zero+pause; play-at-end restarts; seek clamps+pauses; tick pauses at end; loop persists),
`frame_cache.rs` hooks; shell `octavius_playback_play:1128` through `sync_from_store:1190`,
`spawn_playback_clock:1824`, `preview_configure`, `PreviewConfig` clamp (longest 640, min 16, max 3840).
Wire: finish unwired `stop/set_rate/set_loop/get_transport/tick/sync_from_store` (zero product callers today);
buttons call `driveNativeTransport`; clock emits ticks, TS mirrors playhead, TS 10 Hz throttle disabled when
native clock active; `transport_sync_from_store` after every content edit.
Verify: existing transport matrix tests + new stop/loop/get coverage; TS driver/StrictMode tests; gate entries
for all playback commands + tick event; manual play/pause/seek/step/rate/loop matrix.
Acceptance: TS clock never independently advances in native mode.

### Phase 4 — Scene evaluation + preview rendering (shared core only)

TS: `render/shared/frame-evaluator.ts`, `evaluate-dynamic.ts`, `compile-scene.ts`
(`zIndex=trackOrder*1000`, `crop:null` always, `execution:"css"` always), `scene-ir.ts`, `compositor.ts`,
`preview-evaluation.ts`, `sample-clip-values.ts`, `filter-active-clips.ts`, `merge-boundaries.ts`,
`clip-transition-visibility.ts`, `get-clip-source.ts`, `incoming-preload.ts`, `renderer-selector.ts`,
`playback-resource-counters.ts`; `player/composition.tsx`, `sequence-item.tsx`, `base-sequence.tsx`,
`media-background.tsx`, `mask-overlay.tsx`, `preview-drawing-overlay.tsx`, `playhead-context.tsx`,
`transform-override-context.tsx`, `effect-param-override-context.tsx`, `adjustment-layer-context.tsx`;
`player/items/*` viewers stay as fallback; `player/native-preview.ts` (single mirror),
`native-preview-scrub.ts`, `native-preview-overlay.tsx`, `native-preview-driver.ts`,
`scene/native-preview-toggle.tsx`, `scene/native-execution-readout.tsx`, `player/native-execution-proof.ts`;
`scene/scene.tsx`, `board.tsx`, `interactions.tsx`, `droppable.tsx`, `empty.tsx`, `guides/*` (UI-only);
`render/render-graph.ts`, `engine/render-graph-ir.ts`, `render/effect-executor.ts` (orchestration only).
Rust (Lock 5): `evaluation/` (engine, `clip_eval` half-open windows, `keyframe_eval`, `transition_eval` time-only,
typography/word/text IR, `text_renderer` ab_glyph + Inter fallback), `render-graph/` (chain + effective opacity),
`renderer/` (`render_frame`, media/text/colormatte/shape/adjustment/merged, `composite_*`, bilinear),
`snapshot/` + `protocol/` types + `preflight/` + `forensic/` + `capabilities/` + `decoder/` read path;
`octavius-playback/src/scene.rs` (`project_to_state:335`, canonical crop/masks, `active_clips_at:624`,
`evaluate_scene:654`, `render_monitor:683`, font store/dir); shell `octavius_evaluate_scene:1367`,
`evaluate_scene_at_playhead:1377`, `octavius_render_frame:1421` (no transport),
`preview_config:1443`/`get_config:1454`, `spawn_render_loop:1921` (only while enabled+playing),
`cached_frame_png:1882` (encode once, serve bytes), `preview_size_for_canvas:302`.
Wire: keep toggle during migration; stream PNG+scalars (never project per frame); scrub on demand through same
mirror; fix data gaps without touching DSP (emit flip tracks; caption scale/rotate block; real crop via
`scene.rs`; masks/shapes nodes; caption layout beyond fixed `straight`); guides stay UI-only.
Verify: scene empty/playhead/determinism, RGBA size, preview-config clamp/boundary, payload contracts,
paintable-body, canvas-follow-zero tests; TS field/overlay/toggle/scrub tests; `capture-preview.mjs` frame parity.
Acceptance + Lock 6 exit: monitor shows Rust pixels on play+scrub when enabled; flip desktop default to native
after proof; Remotion becomes fallback; web keeps TS default.

### Phase 5 — Keyframes / curves / masks / crop ops

TS: `engine/keyframe-engine.ts` (clip-local ms, outgoing-wins, hold/discrete/color, LUT),
`engine/property-registry.ts`, `control-item/keyframes/keyframe-row.tsx`, `panels/keyframe-panel.tsx`,
`panels/components/effect-keyframe-control.tsx`, `keyframe-timeline-lane.tsx`, `hooks/use-keyframe-playback.ts`,
`curves/*` + `lib/curves/*` (UI stays React; missing `circIn/circInOut/elasticInOut` + bounce/spring: wire or record),
`control-item/common/mask-editor.tsx`, `ai/tools/mask-tools.ts`, `render/mask-geometry.ts` (SEGMENTS 32),
`mask-canonicalize.ts`, `mask-drawing-context.tsx`, `panels/components/effect-mask-editor.tsx`,
`player/mask-overlay.tsx`, `crop-modal/crop-modal.tsx`, `element-crop.tsx`, `store/use-crop-store.ts`,
HSL eyedropper overlay/context (TS).
Rust: `octavius-core/src/keyframes.rs`, `masks.rs` (SEGMENTS 32, flatten, canonicalize, coverage, blend-back),
`octavius-app/src/keyframe_ops.rs` (extend whole-track helpers to full per-key wrappers:
update/setInterpolation/setHandle/preset); `commands.rs` + `reducer.rs` per-key/mask arms
(+ `keyframe_commands_guard_missing_clip_and_missing_key`); shell `octavius_keyframe_add:641`,
`update:665`, `remove:687`, `move:705`, `octavius_mask_add:725`, `update:743`, `remove:763`,
`octavius_shape_add:782`; fix handle `{x,y}` vs `[x,y]`, rect denominator, per-effect canvas size.
Wire: panel rows commit per-key commands (no whole-track rewrite); staging commits same path; playback eval reads
Rust tracks; mask strokes persist; crop writes fields consumed by `scene.rs` canonical crop.
Verify: endpoint round-trip/canonical/real-shape/guard tests + `new_structural_commands_are_edit_mutations`;
TS row/mask/crop contracts; manual mask-persist, key-move-curve, crop-match.
Acceptance: single-key edits never rewrite whole tracks on wired surfaces.

### Phase 6 — Text / captions / fonts

TS: `menu-item/texts.tsx`, `captions.tsx`, `panels/text-properties-panel.tsx`, `subtitle-panel.tsx`,
`subtitle-edit-panel.tsx`, `caption-preview/review-panel.tsx`, `panels/subtitle-*.tsx`,
`panels/components/{text,background,animations,appearance,format,layout,spacing,colors,caption-*}`,
`control-item/common/{text,subtitle-*,caption-*,typography,outline,shadow,speed,transform,volume}` + pickers,
`panels/utils/caption-text.ts`, `per-word-effects.ts`, `player/items/text.tsx` (browser layout),
`caption-word-renderer.tsx`, `caption-word.tsx`, `caption-animations.ts`, `render/shared/caption-*.ts`,
`control-item/common/caption-words.tsx`, `data/fonts.ts` (gstatic previews), `font-definitions.ts`,
`font-imports.ts`, `data/caption-templates.ts` (30), `caption-template-apply/types.ts`, `data/language.ts`,
`utils/get-animations.tsx`, `player/animated/*`, toolbar text payload (5s, T1, Inter 80).
Rust: `octavius-core/src/text.rs` (5000ms, defaults, `create_text_clip`), `caption_templates.rs`
(`template_details_patch`), registries (captions/text-anims/fonts), evaluation text stack
(`text_renderer`, `typography_eval`, `word_resolve`, `word_animation`, `text_render_ir`, `canonical`),
`renderer/fonts.rs`, `scene.rs` fonts + cache dir, `validateCaptionDetails` warn-only; via generic dispatch
(`UPDATE_CLIP` + template patch).
Wire: insert -> Rust defaults; template apply -> Rust patch -> `UPDATE_CLIP`; per-word 12 axes in details;
ship exact faces via snapshot fonts (goldens 71/71 + 30/30); font identity inference once for new snapshots,
Rust recovers legacy; generation pipeline (Python + Next + TS orchestration) stays, Rust validates warn-only.
Verify: template/per-word/font-identity/IR-color-error tests; TS apply/words/catalog tests; manual apply/persist.
Acceptance: text/caption state in Rust; browser layout only fallback when native preview off.

### Phase 7 — Media ingest and asset identity (decision parked, paths parallel)

TS: `media/capabilities/*`, `media/decode/decode-session.ts`, `media/detect/*`,
`media/probe/*` (`browser-probe`, `media-info-mapper/probe`, `native-probe`, `probe-manager/provider`,
`mediainfo-runtime`), `media/pipeline/*`, `media/storage/*` (`asset-ref`, `resolver`, `background-jobs`,
`hashing`, `opfs-media-store`), `media/kinds/types/events/telemetry/diagnostics.ts`;
`menu-item/{videos,images,audios,sfx,texts,elements,captions,ai-voice,voice-over}.tsx`,
`panels/project-panel.tsx`, `components/uploads/uploads.tsx`, `store/upload-store.ts`,
`store/use-scene-store.ts`, `use-folder.ts`, `utils/media-extraction/media-probe/file/thumbnail-cache/filmstrip/download/upload-service/metadata/id.ts`,
`media-toolbar.tsx` (snapshot L621 noop kept/deleted; volume/meter to Rust volume where applicable).
Rust: `octavius-media/` (probe, registry, thumbnail, hash, asset_id), `decoder/` (ffmpeg-next),
`capabilities/` (HW probe); shell `octavius_probe_media:365`, `octavius_pick_media:405` (rfd),
`octavius_import_media:455`, `octavius_extract_thumbnail:473`, `octavius_get_media:814`,
`octavius_drop_media:534`.
Wire (Lock 4, no blob cutover now): one surface at a time behind toggle:
picker -> probe -> import -> thumbnail -> drop -> `ADD_CLIP`/`ADD_MEDIA_ASSET`; keep `blob:`+OPFS fully working,
add `nativePath`/`runtime://sha256:` alongside `src`; thumbnails land as files, canvas extractor stays fallback;
filmstrip/waveform peaks MISSING natively -> port `octavius-media` peaks or keep TS viz (meters stay TS).
Verify: missing-file no-panic, import round-trip, thumbnail, registry/hash, `probe-diff.json` 6/6; TS per-extension
import->probe->drop + LRU tests + gate entries; manual drag Project Media -> timeline in both modes.
Acceptance: native ingest usable on >=1 surface with blob path unbroken; final cutover stays in memory file.

### Phase 8 — Persistence, frame cache, native services

TS: `preview-cache/*` (17 files: idb, opfs-storage, bake-scheduler, bar, manager, frame-cache),
`render/background-scheduler.ts`, `local-render.ts`, `proxy-generator.ts`, `hooks/use-proxy-generator.ts`,
`raf-monitor.ts`, `phase-timer.ts`, `media-monitor/source.ts`, `render/render-queue.ts`, `queue-monitor.ts`,
`panels/render-queue-panel.tsx`, `native-export-setup-modal.tsx`, `download-progress-modal.tsx`,
`utils/download.ts` (browser URLs -> rfd in native), `app/*` + api routes (sidecars stay).
Rust: `octavius-app/src/persistence_ops.rs` (file IO, legacy envelope read-only, `PROJECT_STORAGE_KEY`),
`export_manager.rs` (state only, no encode), `octavius-playback/src/frame_cache.rs` (60 FIFO RGBA, tiers,
revision/invalidation, `clear` on load/content-edit; memory-only, FS backing later),
`bootstrap/` + `runtime/` + `forensic/` + `preflight/`; shell `project_save:423`, `project_load:437`,
`cache_stats:1560`, `clear:1566`, `set_capacity:1572`, `invalidate:1580`, `tier:1587`,
`perf_snapshot:2039`, `runtime_status:833`, font shipping via snapshot.
Wire: save/load buttons -> native FS + rfd; keep debounced `localStorage` autosave (`editor.tsx:243/1519`)
until native autosave-to-file explicitly enabled; cache bar reads native stats/tier; invalidate on edits;
`cached_frame_png` encode-once; `ExportManager` lands as data type + tests only.
Verify: save/load incl. legacy envelope, encode-once, invalidation-stops-serving, queue-state, perf tests;
TS autosave-preserved + tier-mapping + gate entries; manual save->file, reload identical, bar sane.
Acceptance: file save/load + cache stats native; web storage untouched; no encode wiring.

### Phase 9 — Audio transport (DSP excluded)

TS transport shell only: `audio/audio-engine.ts`, `preview-mixer.ts` (scheduling edge replaced; DSP inside stays),
`diagnostics.ts`, `automation/*` (resolve stays), `loudness/normalize.ts` + `measure/*` (logic kept once),
`graph/*` (compile/validate UI stays), `data/audio.ts`, `audio-presets.ts`,
`panels/audio-graph-mount/panel.tsx`, `audio-monitor/scope.tsx`, `audio-effect-graph.tsx`, `audio-fx/*`,
`audio-health-banner.tsx`, `decibel-meter.tsx`, `player/lib/audio-data.ts`, `lib/use-audio-meter-feed.ts`.
Rust transport only: `octavius-playback/src/audio_sink.rs` (cpal 48kHz render-once, sample-accurate seek,
`NullSink`), `audio_chain.rs`, `audio_export.rs` (types); shell `audio_load:1478`, `play:1497`, `pause:1503`,
`seek:1509`, `set_volume:1515`, `playhead:1521`, `is_active:1527` (all six zero callers today).
Wire: transport + timeline play call native audio alongside video; volume slider -> `set_volume`; meters stay TS;
document resampler/device constraint; fade ramps (`audio-renderer.ts:334-345`) implemented natively or formally
recorded (transport gain, in scope; rack DSP stays parked).
Verify: sink-inactive-survives, load/play/seek/volume/playhead round-trip, fade-ramp-or-recorded-gap; TS driver +
gate entries; manual sound-follows-playhead, seek-accurate, volume 0-200.
Acceptance: position/volume native; meters TS; zero rack DSP touched.

### Phase 10 — Bridge hardening, memory file, exit gates

* Gate every phase: `cargo test`, `cargo fmt --check`, `cargo clippy -- -D warnings`,
  `node verify/bridge-wiring-gate.mjs`, new Rust + TS contract tests, seeded parity run, manual
  cold-open -> edit -> play -> scrub -> save -> reload.
* Register-then-allowlist: every `generate_handler!` entry resolves; every UI invoke allowlisted with reason +
  ledger anchor; stale entries pruned.
* Push-only, StrictMode-safe, `Send + Sync` asserted, actionable `UNSUPPORTED_*`/preflight errors.
* Lock 6 exit: flip desktop default to native preview after proof; toggle becomes diagnostic/fallback.
* Memory file (build-mode write, spec only here): create `docs/20_SUBSYSTEM_SPECS/native-core/NATIVE_PARITY_MEMORY.md` with M1 blob-vs-native
  OPEN decision, E1/E2/T1/X1 parked lists, 120-undo record, per-surface done-definitions; link from
  `Readme.md` or `agent.md`. Also note: user explicitly asked that the blob-vs-native choice never be forgotten.

## Amendment A — native-rendering completion (added after review, 2026-09-19)

Phases 0–10 stay intact as the foundation. They are necessary but no longer sufficient: the end goal is
"everything except UI runs natively", so effects and transitions cannot remain permanently parked, and the
final proof must show the whole native chain working together. Export stays parked throughout (already built).

Final native ownership rule (all seven must hold per feature; a feature is NOT migrated when only its data
lives in Rust):

1. UI — React owns it.
2. Intent — React detects the user's action.
3. State — Rust owns the committed state.
4. Computation — Rust performs the semantic computation.
5. Evaluation — Rust evaluates the result.
6. Rendering/audio — Rust/native engine produces the actual pixels/audio.
7. React — React only displays the native result.

Kill-switch standard (the migration is finished when this is true): with the TypeScript
rendering/computation path turned off in the native application, the editor remains functionally usable and
visually correct. React is the interface, never the engine.

### Phase 11 — Native effects execution

Unparks effect execution only (state plumbing from Phases 1–2 is reused, not rebuilt).
Scope: CSS-equivalent effects, WebGL effects, effect stacks, multiple instances of the same kind with
independent parameters per instance (no same-kind instance collision — see `effect-multipass-chain` tests),
effect ordering/stacking, effect keyframes + curves, enable/disable, removal/reorder, GPU resource lifecycle
(shader/program caching, uniform binding, texture/sampler management).
Rust: `rust/export/crates/effects/` kernels, `renderer/apply_effects` + `apply_css_fx`,
`evaluation/effect_eval.rs` (+ `keyframe_eval` for animated params), `render-graph` EffectStack nodes;
`octavius-core/effects.rs` + `effects_registry.rs` stay the catalog authority.
Wire: Effect Controls panel stays React; every param/keyframe/order commit goes through the ONE facade
(Lock 1) into Rust state, then Rust evaluation -> native GPU/render graph -> native preview.
Verify: per-kind render tests incl. same-kind multi-instance isolation, param-per-instance independence,
ordering tests, animated-param tests (keyframe at time T visibly changes pixels), enable/disable/remove tests;
`capture-preview.mjs` effect parity.
Acceptance: every effect-capable control visibly changes native-rendered output; zero WebGL-path dependence
in native mode.

### Phase 12 — Native transitions execution

Unparks transition rendering only (placement math from Phase 2 is reused).
Scope: all transition families, progress, easing, direction, duration, per-kind params, stacking/ordering,
native preview output.
Rust: `renderer/apply_transition_pixel` + `apply_transition_frame`, `evaluation/transition_eval.rs` +
`transition_catalog.rs`, `render-graph` Transition nodes, `octavius-core/transitions.rs` +
`transitions_registry.rs` catalog authority.
Wire: transition picker/inspector stay React; apply/param/easing commits via facade; Rust composes and renders.
Verify: per-family progress/easing/direction tests, boundary p==0/1 tests, pair-resolution tests, preview parity.
Acceptance: transitions render natively with correct timing and look; Remotion transition map is fallback only.

### Phase 13 — Keyframe/curve end-to-end rendering verification (proof phase, minimal new architecture)

Strengthens Phase 5 acceptance from "curve updates natively" to: every keyframe-capable property must visibly
change native-rendered output at the correct interpolated time. Properties: position, scale, rotation, opacity,
crop, effect parameters, masks where applicable, transform properties. Curves: linear, ease, easeIn, easeOut,
easeInOut, custom/preset (incl. `circIn/circInOut/elasticInOut` already in `easing_catalog.rs` + `keyframes.rs`).
Chain under test per property: keyframe UI -> Rust command -> Rust state -> Rust evaluator -> native renderer
-> visible pixel change (never state-only).
Verify: per-property render-at-time tests + preset-curve formula tests (extend `circ_family_matches_ts_formulas`
pattern); TS curve-evaluator parity tests; manual scrub-to-keyframe pixel checks.
Acceptance: all keyframed properties interpolate and render correctly; no "panel changes, video doesn't move".

### Phase 14 — Native playback/preview integration proof

Proves Phases 3 + 4 + 11 + 12 + 13 operate together during real playback (fixes the observed
`preview-raster: native / transport: unreached / playhead: typescript` split).
Required live chain: Rust transport -> Rust clock -> Rust scene evaluation -> Rust effects -> Rust transitions
-> Rust compositor -> native preview pixels -> React displays result.
Wire: extend `player/native-execution-proof.ts` + `scene/native-execution-readout.tsx` to assert the full chain,
not pixels alone; any link falling back to TS in native mode is explicit degraded mode (Lock 7), never silent.
Verify: integration test playing a seeded project (clips + keyframes + stacked effects incl. same-kind pair +
transition) asserting every link reports native; `capture-preview.mjs` during playback.
Acceptance: native playback end-to-end with zero TS computation/rendering on the path; execution-proof green.

### Status corrections folded in (verified 2026-09-19, were stale "MISSING" notes)

* `compute_track_forward_selection` exists: `timeline_ops.rs:1258-1292` (`track_forward_selection`,
  `select_track_forward:1315`, `select_track_forward_from_time:1324`) with tests. Remaining work is facade
  wiring + TS toggle-semantics unification, not a port.
* `js_round` exists: `octavius-core/src/time.rs:13` (+ `ripple_delete.rs:823` local copy), used by snap/razor/
  trim (`timeline_ops.rs:419/532/712`). Remaining work is TS-side adoption in snap/trim/razor/grid, not creation.
* `circIn/circInOut/elasticInOut` evaluate in Rust (`easing_catalog.rs:163-166`, `keyframes.rs:650-652`,
  `EVALUATOR_ONLY_PRESET_IDS`); TS `keyframe-engine.ts:212` still linear-fallbacks them. Remaining work is the
  TS finalize-or-record decision, not the math.
* Effect clipboard exists in Rust Store (`dispatch.rs:99-117`, `copy_effects_to_clipboard`,
  `paste_effects_from_clipboard:207`); shell `octavius_effect_copy/copy_all/paste:623-635` defined.
  Remaining work is facade wiring + fresh-id/force-enabled parity tests through the bridge.
* Gate healthy: `bridge-wiring-gate.mjs` PASS (97 variants, 63/63 commands, 14 callers, 12 surfaces).
* Landing order: Phases 0–10 first (with the ONE facade from Lock 1 as the first code change), then 11, 12,
  13, 14. Phase 13 needs 11–12 for effect-param chains; Phase 14 needs everything.

## 3. What stays TS / Python (not debt)

React components, panels, menus, toolbars, dialogs, popovers, drawers, context menus, tooltips, resizable,
sliders, color pickers, uploads UI, theme, icons, drag/ruler/lane visuals, guide layer, meter/waveform visuals,
layout, UI animations, presentational React state; `connector/` XMEML/SRT/package; `power-word-detection`
Python + Next sidecar; web IDB/OPFS/localStorage/blob; Remotion fallback when native preview off/unavailable.

## 4. Test matrix (every phase)

`cargo test` per touched crate; `cargo fmt --check`; `cargo clippy -- -D warnings`;
`node verify/bridge-wiring-gate.mjs`; new Rust unit tests at new logic lines; new
`apps/editor-ui/tests/native-*-contract.test.ts`; seeded-fixture TS-vs-Rust JSON equality;
`verify/capture-preview.mjs` where pixels move; manual checklist. Red gate blocks advance.

## 5. File index (where to implement)

* Facade + bridge: `apps/editor-ui/src/features/editor/bridge/native-event-bridge.ts`,
  `bridge/native-content-driver.ts`, `bridge/native-drop-client.ts`, new facade beside them,
  `engine/commands.ts`, `engine/engine-core.ts`, `engine/engine-provider.tsx`, `hooks/use-timeline-events.ts`.
* Shell: `apps/desktop/src-tauri/src/lib.rs` (commands L332-1817, loops L1824-2004, `run` L2050-2127, tests L2130-3330).
* Core: `rust/engine/crates/octavius-core/src/{commands,reducer,history,selectors,model,time,masks,keyframes,text,
  transitions,effects,lumetri,fonts,caption_templates,scopes}.rs`.
* App: `rust/engine/crates/octavius-app/src/{dispatch,app_state,timeline,timeline_ops,keyframe_ops,
  persistence_ops,export_manager,notices,inspectors}.rs`.
* Playback: `rust/engine/crates/octavius-playback/src/{engine,scene,frame_cache,audio_sink,audio_chain}.rs`.
* Media: `rust/engine/crates/octavius-media/src/{probe,registry,thumbnail,media_hash,asset_id}.rs`.
* Shared render core: `rust/export/crates/{evaluation,render-graph,renderer,snapshot,decoder,
  capabilities,preflight,forensic}/src/**` (preview path only).
* UI surfaces: `timeline/*`, `player/*`, `scene/*`, `panels/*`, `control-item/*`, `menu-item/*`, `curves/*`,
  `crop-modal/*`, `media/*`, `audio/*` (transport shell), `render/shared/*` + `preview-cache/*`,
  `store/*`, `hooks/*`, `data/{fonts,caption-templates,language}.ts`.
* Gates: `verify/bridge-wiring-gate.mjs`, `verify/bridge-wiring-allowlist.json`, `verify/capture-preview.mjs`.
* Memory (build mode): `docs/20_SUBSYSTEM_SPECS/native-core/NATIVE_PARITY_MEMORY.md`, link from `Readme.md` or `agent.md`.
