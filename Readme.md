# Octavius Studio Native

**Hybrid NLE — Next.js editor + Rust engine + Tauri desktop shell + Native Export Runtime + FCP7 Connector + AI Caption Pipeline.** A timeline-based, GPU-accelerated non-linear editor that runs browser-first, migrates state authority to Rust crate-by-crate, and renders exports through a frozen `rust/export` engine reused by both the web path and the desktop shell.

> This README is ground-truth derived from the current codebase via `graft` graph analysis — not from stale docs. All `file:line` cites are authoritative. `video-editor/` does not exist; the actual front-end is `apps/editor-ui/`.

---

## Table of Contents

- [What It Is](#what-it-is)
- [High-Level Architecture](#high-level-architecture)
- [Low-Level Structure](#low-level-structure)
  - [apps/editor-ui — Browser Editor (source of truth today)](#appseditor-ui--browser-editor-source-of-truth-today)
  - [rust/engine — Native Editing Engine](#rustengine--native-editing-engine)
  - [rust/export — Frozen Export Runtime (reused, never forked)](#rustexport--frozen-export-runtime-reused-never-forked)
  - [apps/desktop — Tauri Shell (stateful host)](#appsdesktop--tauri-shell-stateful-host)
  - [connector — NLE Interchange (Premiere / Resolve)](#connector--nle-interchange-premiere--resolve)
  - [power-word-detection — AI Caption Pipeline (Python)](#power-word-detection--ai-caption-pipeline-python)
- [What It Can Do — Verified Feature Inventory](#what-it-can-do--verified-feature-inventory)
- [How It Is Connected — Data & Control Flow](#how-it-is-connected--data--control-flow)
- [Project Structure (verified on disk)](#project-structure-verified-on-disk)
- [Tech Stack (pinned versions from manifests)](#tech-stack-pinned-versions-from-manifests)
- [How It Works — End-to-End Flows](#how-it-works--end-to-end-flows)
- [Installation & Running](#installation--running)
- [Verification & Guards](#verification--guards)

---

## What It Is

Octavius Studio Native is not one app — it is **four coordinated planes** over a shared project model:

1. **Web plane** — `apps/editor-ui` owns the pixel-identical React UI, the `EngineStore` reducer, `Remotion`/`WebGL` preview, and the `IndexedDB`/`FFmpeg WASM` client export & bake cache.
2. **Native plane** — `rust/engine` (`octavius-core` / `octavius-app` / `octavius-media` / `octavius-playback`) is a TS-exact port of `apps/editor-ui/src/features/editor/engine/engine-core.ts:35-913` (`model.rs:2-8` declares the 1:1 mirroring). It owns `Project` state, the reducer, undo/redo, transport clock, media probing, and timeline ops. The web and native `create_empty_project` are byte-identical (`model.rs:924-1007`).
3. **Shell plane** — `apps/desktop/src-tauri/src/lib.rs:1-18` is an *additive* Tauri wrapper that loads the **exact** `apps/editor-ui` dev server (`devUrl` → Next dev). It does not rebuild UI. It hosts one authoritative `AppState { store, playback, preview, frame_cache, media, preview_scheduler }` (`lib.rs:72-131`) and exposes ~30 `octavius_*` Tauri commands delegating to the engine crates.
4. **Export/Interchange/Caption planes** — `rust/export` (headless `ner-*` engine), `connector/` (XMEML/manifest/SRT packager), and `power-word-detection/` (15-step WhisperX pipeline) sit as sidecars; all consume the same `ExportSnapshot`/`Project` JSON shape.

**Current policy:** per `rust/engine/crates/octavius-app/src/preview_default.rs` + `NATIVE_MIGRATION_PLAN_V2.md` *Lock 6*, native preview is **opt-in** until the GATE 2 proof run is recorded — `PreviewConfig::default()` (`lib.rs:414-426`) reads `default_preview_enabled()` so `enabled=false` during migration. Native rendering phases 11–14 are not started.

---

## High-Level Architecture

```
                ┌─────────────────────────────────────────┐
                │        apps/editor-ui (Next.js 16)      │
                │  EngineStore  ──►  Reducer  ──►  UI     │
                │  Player (Remotion)  Timeline  Panels    │
                │  WebGL pipelines  FFmpeg WASM  IndexedDB│
                └──────────┬──────────────┬───────────────┘
                           │ invoke / emit│  exportSnapshot
                           ▼              ▼
                ┌─────────────────────────────────────────┐
                │    apps/desktop Tauri shell (lib.rs)    │
                │  AppState{ store:Store, playback:       │
                │   PlaybackEngine, frameCache, preview_  │
                │   scheduler, mediaProviders }            │
                │  30+ octavius_* commands                │
                └────┬──────────────┬─────────────────────┘
                     │              │ render_monitor
                     ▼              ▼
        ┌──────────────────┐  ┌──────────────────────────┐
        │ rust/engine crates│  │ rust/export crates       │
        │ octavius-core     │  │ ner-evaluation/renderer/ │
        │  model,reducer,   │◄─┤ decoder/gpu/encoder/     │
        │  commands,        │  │ audio/muxer/snapshot/    │
        │  selectors        │  │ protocol/capabilities    │
        │ octavius-app      │  │ runtime (WS + HTTP)      │
        │  Store,dispatch,  │  └────────┬─────────────────┘
        │  history,timeline │           │ bake/package
        │ octavius-media    │           ▼
        │  probe/hash/thumb │  ┌──────────────────────────┐
        │ octavius-playback │  │ connector/src/index.ts   │
        │  Transport,scene, │  │ classify→ bake-groups →  │
        │  frameCache       │  │ XMEML+SRT+manifest→zip   │
        └──────────────────┘  └──────────────────────────┘
                                     │
        ┌─────────────────────────────────────────────────┐
        │ power-word-detection (Python FastAPI :8000)     │
        │ caption_engine/main.py:31 run_pipeline 15-step  │
        │ Groq Whisper → LLM judge → WhisperX align → SRT │
        │ web_ui/ (CDN React) + Next frontend adapter     │
        └─────────────────────────────────────────────────┘
```

**Workspace membership (verified):**

- `rust/engine/Cargo.toml:3-8` — members: `octavius-core`, `octavius-app`, `octavius-media`, `octavius-playback` ( `rust/export` is *not* a member — reused via `path = "../export/crates/..."` per comment `rust/engine/Cargo.toml:14-16`).
- `rust/export/Cargo.toml:3-20` — members: `protocol`, `runtime`, `decoder`, `renderer`, `gpu`, `encoder`, `audio`, `muxer`, `snapshot`, `capabilities`, `evaluation`, `effects`, `preflight`, `render-graph`, `forensic`, `tests`; `crates/bootstrap` excluded.
- `apps/desktop/src-tauri/Cargo.toml:40-60` — reuses `octavius-*` + `ner-*` as path deps (`protocol-asset` feature required by `tauri.conf.json`).
- `connector/package.json:1-3` — standalone `type: module` library, `main: dist/index.js`, consumed as `file:../../connector` by `apps/editor-ui`.

---

## Low-Level Structure

### apps/editor-ui — Browser Editor (source of truth today)

> Entry: `apps/editor-ui/package.json:6-18` — scripts `dev: node scripts/dev-stable.js webpack` → `http://localhost:3000`; build `tsc -p ../../connector/tsconfig.json && next build`.

**Engine — `src/features/editor/engine/`** — *every verb is a command; every read is a selector*.

- `engine-core.ts:35-913` — **Canonical project model.** `Project { id, name, version, rootSequenceId, sequences, tracks, clips, transitions, assets, effects, captions, keyframes, markers, ui, uploads, folders, mediaAssets, fonts, keyframesByClip, background, viewTimeline, timelineMarkers, globalGrading }` + `Sequence`, `Track { pairedTrackId }`, `Clip { display{from,to}, trim{from,to}, transform{opacity 0-1}, details, appliedEffects, linkGroupId, isRotoscopeSubject, insertionIn/Out, label, isMerged }`, `Transform`, `Transition { placement IN|OUT|BETWEEN, alignment, easing, handles }`, `TimelineMarker`, `UIState { selection, playheadTime, isPlaying, playbackRate, markIn/Out, zoom, activeTool, workspace edit|color, guides{composition,aspectRatio,safeZone,customOverlay} }`. `createEmptyProject()` (`engine-core.ts:484-615`) seeds **1080×1920 vertical** canvas `"Main"` with paired `V1`/`A1`. `clampPlayheadToContent()` (`engine-core.ts:654`) is the single upper-bound for every playhead write.
- `engine-core.ts:711-913` — **`EditorCommand` union** (~75 variants, exhaustively handled in `reducer()`): tracks (`ADD_TRACK`, `INSERT_TRACK_*`, `CLONE_CLIP_TO_NEW_LANE`), clips (`ADD_CLIP`, `DELETE_CLIP`, `MOVE_CLIP`, `CLEAR_ALL`, `SPLIT_CLIP`, `CLONE_CLIP`, `LINK/UNLINK_CLIPS`, `MERGE/UNMERGE_CLIP`, `UPDATE_CLIP`, `TRIM_CLIP`, `TRIM_CLIP_EDGE{edge,ripple,recovery}`), effects (`APPLY/REMOVE/UPDATE/TOGGLE_EFFECT`), transitions (`APPLY/REMOVE/UPDATE_TRANSITION`), UI (`SET_SELECTION`, `SET_PLAYHEAD`, `SET_PLAYING`, `SET_MARK_IN/OUT`, `SET_ZOOM`, `SET_SCROLL`, `SET_CANVAS`, `SET_FPS`), history (`UNDO/REDO`), labels (`SET_CLIP_LABEL`), `LOAD_PROJECT`, layout/grading/rotoscope/crop/export/folder/tool/upload/font/keyframe/marker/cache/guide/ripple-delete. Tests enforce every builder has a reducer case.
- `engine-core.ts:1026-1165` — **`EngineStore` class** — hand-rolled pub/sub (not Zustand/Redux) with `dispatch(cmd)→ reducer → newState → listeners`, `past/future` stacks capped `MAX_HISTORY=10` web / `120` native, `beginBatch/endBatch/cancelBatch`, `subscribe(listener, {skipPlayhead})` to avoid waking 100+ structural selectors on `SET_PLAYHEAD` ticks. Telemetry (`_storePerf`) measures synchronous dispatch cost + active listener count at `dbg("store")`.
- Selectors / commands / hooks: `engine/selectors.ts` memoizes with `shallowEqual`; `engine/commands.ts` factory builders; `engine/engine-provider.tsx:96-122 useEngineDispatch`, `engine-hooks.ts:32 useEngineState/useEngineSelector` via `useSyncExternalStore`; `legacy-state-adapter.ts:270 getState()` snapshots legacy shape.
- Timeline subsystems: `transition-overlap.ts:computeAvailableOutgoingHandle`, `trim-logic.ts:computeTrimEdge`, `ripple-delete.ts:planRippleDelete/applyRippleDeletePlan` — shared by web reducer and native `octavius-core`.

**Player — `src/features/editor/player/`** — `player/player.tsx:301` `Player()` reads `selectDuration`, `selectNaturalEndMs`, `selectFps`, `selectCanvasSize`, `isPlaying`, `playheadTime`; computes `safeDurationInFrames = round(safeDuration/1000*fps)`, drives `Remotion Player` + `segment-cache` (`isBaking`, `useSegmentCache`) with `cachedVideoRef` / `livePlayerRef` handoff and `PreviewCache` bar (green baked / yellow cached / red not-cached). `native-preview-driver.ts`, `native-preview-scrub.ts`, `native-transport-driver.ts` mirror transport when `isNativeShell()` (`bridge/native-event-bridge.ts:79`).

**Timeline — `src/features/editor/timeline/timeline.tsx:183` `Timeline()`** — `selectOrderedTracks`, `selectAllClips`, `selectTransitions`, `snapEngine`, `planRippleDelete` preview → `RIPPLE_DELETE` dispatch, `Shift+Delete` binding, playhead sampled via `engineStore.getState().ui.playheadTime` (not subscribed to ticks), drag-drop `drag-data.ts:setDragData`, ruler canvas, clip items, transition bridges, link groups, markers.

**Render — `src/features/editor/render/`** — `gpu-pipeline/pipeline.ts`, `color-grading-pipeline.ts:568 createColorGradingPipeline`, `effect-executor.ts`, `transition-engine.ts` (ping-pong FBO), `color-grading-engine.ts`, `shared/pipeline-instrumentor.ts`, `shared/features/effects-feature.ts`, `preview-cache/bake-engine.ts:303 bakeSegmentFrames` (canvas `captureStream(0)` + manual `requestFrame` → `MediaRecorder` 8 Mbps, hidden `<video>` per clip, paced at `fps Hz`). Four backends per effect (`video-effects.ts` `executionProfile: css|webgl|webglAdvanced|gpu`).

**Panels — `src/features/editor/panels/`** — `effect-controls-panel.tsx`, `effects-tab.tsx`, `color-workspace/grading-bridge.ts`, per-effect panels (`lumetri-color-panel.tsx`, `gaussian-blur-panel.tsx`, etc.), `project-panel.tsx:677` `ProjectPanel` with native opt-in (`createNativeMediaOptIn` → `native-media-client` pick/probe/import), `animations-section.tsx`, `video-scopes` (waveform/parade/vectorscope/histogram ~30fps, `framer-motion`), subtitles, rotoscope (`rotoscope/browser/` MediaPipe Selfie Segmentation worker + IndexedDB matte store, `player/items/roto-subject.tsx` compositing, `isRotoscopeSubject` / `rotoscopeMatteSetId` / `rotoscopeMatteQuality`).

**Data — `src/features/editor/data/`** (verified counts on disk):

- `video-effects.ts` 82,802 B — **46 video effects** across Adjust (Extract `extract`, Levels `levels`, Lighting Effects `lighting-effects`, ProcAmp `procamp`), Blur & Sharpen (Camera Blur, Directional Blur, Gaussian Blur, Sharpen, Unsharp Mask, Reduce Flicker), Channel (Invert), Color Correction (ASC CDL `asc-cdl`, Brightness & Contrast, Color Balance, **Lumetri `lumetri-color` 7 modules**, Tint, Video Limiter, Brightness/Contrast/Saturation standalone), Distort (Lens Distortion, Magnify, Mirror, Offset, Spherize, Turbulent Displace, Twirl, Wave Warp), Film Impact Essential/Motion/Lights packages, Stylize (Posterize, Sepia, Glow). 19 kinds GPU-capable (`lumetri-color`, `asc-cdl`, `gaussian-blur`, etc. via `isGpuCapable()`).
- `video-transitions.ts` 32,756 B — **~105 transitions** in 13 families: Dissolve(7), Iris(4), Page Peel(2), Slide(5), Wipe(16), Zoom(1), Film Impact Animation(9)/Distortions(9)/Essentials(17)/Lights & Blurs(11)/Smart Tools(4)/Transformers(12), VR/Immersive(8). Most with GLSL shaders (`render/transition-shaders.ts` 3,600+ lines).
- `audio-effects.ts` 91,292 B — **22 audio effects/FX** (`amplify-gain`, `normalize`, `loudness-normalize`, `bass-treble`, `parametric-eq`, `compressor`, `limiter`, `noise-gate`, `expander`, `de-esser`, `de-hum`, `noise-reduction`, `speech-focus`, `stereo-tools`, `reverb`, `delay`, `chorus`, `flanger`, `phaser`, `audio-saturation`, `pitch-shift`, `time-stretch`) + meters (`loudness-meter`, `spectrum-analyzer`), presets/racks (`audio-presets.ts`, `getAutomationBindings()`, `isAudioEffectChainable()`).
- `caption-templates.ts` / `font-definitions.ts` / `fonts.ts` 488,213 B (100+ fonts, 12 categories), `language.ts` 38,587 B, `transitions.ts` (legacy `none|fade|slide|wipe|flip...`), motion presets (`motion-presets/`).

**Other subsystems:** `src/features/editor/hooks/` (19 hooks, `use-media-query.ts:22 useIsLargeScreen`), `store/` (`upload-store.ts:10 addFileToTimeline` wires `addVideoWithAudioExtraction`), `utils/` (`utils.ts:4 cn`), `media/pipeline/import-pipeline.ts`, `constants/`, `interchange/adapter.ts:75 runConnectorExport`, `bridge/native-*-client.ts` (cache, history, content), `scene/guides/types.ts` (`PreviewGuideState`).

### rust/engine — Native Editing Engine

> `rust/engine/Cargo.toml:1-32` workspace resolver 2.

- **`octavius-core`** — TS-exact domain: `model.rs:1-1359` (every type above with serde `rename_all=camelCase/kebab-case`, `skip_serializing_if` for TS-optional fields to byte-match `JSON.stringify`, `create_empty_project("Untitled") → 1080×1920 "Main" + paired V1/A1`), `commands.rs:889 set_workspace`, `effects_registry.rs` / `effects.rs` (46-entry parity), `reducer.rs:4639 store_local_commands_are_reducer_noops` (Copy/Cut/Paste are store-local no-ops for reducer), `history.rs` (120 cap natively), `changed_slices.rs:334` (`changed_slices()` returns over-approximated `Project` field names for `is_render_relevant` / `RENDER_SLICES`), `media/` probe/hash/thumb, `ripple_delete.rs`, `transition_interval_ms()` (`model.rs:357-380`), `volume_percent()` (`details.volume` 100=unity).
- **`octavius-app`** — Stateful `Store` (`dispatch.rs:91 dispatch(&mut self, cmd: EditorCommand)->bool`) with history/batch/clipboard/undo-redo, `app_state.rs:168 default_workspace()="edit"`, `dispatch_transient()`, `changed_slices` logic shared with shell to keep `is_transport_mirror` consistent (`lib.rs:779`), `timeline_ops::DropIntent` + `commit_external_drop`, `persistence_ops` (bare JSON + legacy envelope), `export_manager` (`ExportJob` queue ownership — execution in `ner-runtime`), `media_ops` (`kind_for_extension`, `file_size_bytes`, `import_media_file`), `shell_bindings.rs:327 bind_shell()`.
- **`octavius-media`** — `media_probe.rs:4 probe_file`, `media_hash.rs:6 sha256_of_file`, `source.rs:6 resolve_media_source`, `media_thumb::extract_thumbnail` (ffmpeg resolver divergence #5 closed).
- **`octavius-playback`** — `PlaybackEngine` per-frame clock (separate lock from `Store`; mirrored via `SET_PLAYHEAD/SET_PLAYING/SET_PLAYBACK_RATE`), `scene.rs:21 render_monitor + evaluate_scene`, `frame_cache.rs:183 FrameCache` + `frame_cache.rs:L183 contains`, prediction, `PreviewAudioSink` (cpal `audio-device` or `NullSink`), `clamp_playback_rate`, `TransportState`.

### rust/export — Frozen Export Runtime (reused, never forked)

> `rust/export/Cargo.toml:1-133` — tokio `full`, `tokio-tungstenite`, `wgpu 0.19`, `ffmpeg-next 6`, `symphonia 5`, `rubato`, `axum 0.7`, `reqwest`, `mp4`, `ab_glyph`.

- **`protocol`** — `snapshot::ExportSnapshot` (`version:2`, `evaluator_version:1`, `scene_revision:1`, `fps`, `width`, `height`, `duration_ms`, `total_frames`, `background`, `tracks`, `clips`, `transitions`, `keyframes_by_clip`, `fonts`, `global_grading`), `messages::ConnectorPackageSubmit` + `ConnectorBakeSubmit { bake_settings: {bake_id,width,height,fps,window_ms,handles,alpha,codec:ProRes4444} }`.
- **`evaluation`** — `lib.rs:42 evaluate()`, clip evaluation, transition time model, `grading.rs:193 parse_global_grading`, `types.rs:318 EffectParams` / `629 from_browser`, `text_renderer.rs:39`.
- **`renderer`** — `lib.rs:39 new`, `lib.rs:1434 apply_effects` (per-effect `match` on `blur|brightness|contrast|...` with `color_matrix` + `masks`, checksum before/after on representative frames), `pipeline.rs:28 with_backend`, compositing/blend, `apply_transition_pixel`.
- **`gpu`** — `texture.rs:167 format` (325 refs, hotspot), `executor.rs:507 execute` + `new`, wgpu paths.
- **`audio`** — `automation.rs:367 collect` (293 refs), `dsp.rs:260 lowpass`, `render_audio`, rack pipeline, `symphonia` decode + `rubato` resample.
- **`decoder`** — `lib.rs:22 new`, `lib.rs:85 kill_child_tree` (Windows `taskkill /PID /T /F`), ffprobe/ffmpeg resolver.
- **`render-graph`** — `builder.rs:32 build`, `cache.rs:202 test_structure_check`, validation.
- **`preflight`** — `lib.rs:21 with_default_registry`, `validators.rs:38 warn`, manifest checks (`snapshot/validate.rs:19 validate_snapshot`).
- **`snapshot`** — `project_state.rs:46 from_snapshot`, conversions `project → ExportSnapshot`.
- **`runtime`** — `pipeline.rs:41 PipelineInput {job_id,snapshot,state,settings,assets_dir,output_path}`, `bake_job.rs:72 bake_inner` (real `render_bake_to_prores` → fallback `lavfi color=black@0 + prores_ks 4444 yuva444p10le`, verification with `ffprobe`), `package_job.rs:59 package_inner` (sha256 assets → zip `format!("{}.zip", sanitize_package_name())`), WebSocket server + session + HTTP file serving (`axum`, exports at `127.0.0.1:{port}/exports/`), bootstrap health/launcher.
- **`capabilities`**, **`effects`** (color_matrix), **`forensic`** (`lib.rs:53 glyph_level_enabled`, property trace), etc.

### apps/desktop — Tauri Shell (stateful host)

> `apps/desktop/src-tauri/src/lib.rs:72-152 AppState` — 10 fields: `store:Mutex<Store>`, `playback:Mutex<PlaybackEngine>`, `preview:Mutex<PreviewConfig>`, `audio:Mutex<PreviewAudioSink>`, `frame_cache:Mutex<FrameCache>`, `export:Mutex<ExportQueue>`, `perf:PerfCounters`, `media:MediaProviderCache`, `preview_scheduler:FrameScheduler`, `preview_snapshot:SnapshotCache`, `preview_waker:PreviewWaker`, `preview_delivery:DeliverySlot`.

- Commands are **thin `Store::dispatch` wrappers** — one architecture (`dispatch_content()` pattern, `lib.rs:946`). Lock discipline: `playback` and `store` never held together (acquire→compute→release).
- **Lifecycle:** `octavius_new_project` / `octavius_project_load` / `octavius_project_hydrate` (boot swap from `localStorage` JSON — loud on shape mismatch per Lock 7; clears `frame_cache`), `octavius_probe_media` (reports `kind` via `kind_for_extension` + `fps/sample_rate/channels/hash/size_bytes/mime`), `octavius_import_media` (transactional `ADD_MEDIA_ASSET`), `octavius_dispatch` (validates `changed_slices::is_transport_mirror` — transport mirrors never publish `octavius://project-changed` nor flush `FrameCache`), `octavius_drop_media` (`DropIntent` → lane resolution → `commit_external_drop` + `emit_project_changed`), `octavius_batch_{begin,end,cancel}`.
- **Clipboard/keyframe/mask/shape:** `octavius_clipboard_copy/paste/cut`, `octavius_effect_copy/copy_all/paste`, `octavius_keyframe_{add,update,remove,move}`, `octavius_mask_{add,update,remove}`, `octavius_shape_add` (rejects non-Shape loudly), `octavius_undo/redo` + `octavius_undo_redo_state`, `octavius_get_project/media/runtime_status`.
- **Playback (Phase 6):** `transport_*` bodies on `AppState` (`play/pause/seek/step/stop/tick` mirroring `PlaybackEngine` → `Store` `SET_*`; `content_upper_ms` via `select_duration`, `content_fps` via `select_fps`), single-writer invariant `lib.rs:4539 transport_commands_never_leave_engine_and_store_disagreeing_on_playing`. **Preview pipeline (Phases 2–4, 9, 11–13):** `preview_size_for_canvas()` letterbox-free sizing (`lib.rs:443` table 1920×1080→640×360, 1080×1920→360×640), `PreviewConfig {enabled,width,height}` with `MIN 16 / MAX 3840` + `PREVIEW_LONGEST_EDGE 640`, `is_render_relevant()` (`lib.rs:745 RENDER_SLICES = clips,tracks,sequences,transitions,effects,keyframesByClip,fonts,mediaAssets,background,globalGrading,project`), `FrameScheduler` (newest-wins publish), `DeliverySlot`, `SnapshotCache` (`Arc<Project>` + provider map reuse), `PreviewWaker` (parks clock while paused), `FrameKey` cache `FrameCache` (cleared on content edits / hydrate / load), `PreviewFrame { transport, width, height, png_base64, skipped_sources }` (PNG+base64 for IPC, `skipped_sources` exposes false-green).
- Startup probe: `startup_probe::mark_global(IpcReady)` on `octavius_ping`, `versions` (`shell` + `protocol`).
- `verify/bridge-wiring-gate.mjs:325` tripwire: every `invoke("octavius_*")` / `plugin:` / `octavius://` must be allow-listed — one surface per change (I.10.2).

### connector — NLE Interchange (Premiere / Resolve)

> `connector/src/index.ts:15-53` — standalone public API `classify`, `buildPackage`, `buildBakeGroups`, `buildXmeml`, `buildSrt`, `buildManifest`, `buildMediaMap`, `buildPrunedSnapshot`.

- **Classifier `classifier/classifier.ts`** — evaluates each clip/transition against `destination: "premiere"|"resolve"` registry: decisions `native | translate | baked | manual` with `confidence` and `TransferWarning[]`. Bake candidates carry `bakeType: CLIP_BAKE|TRANSITION_BAKE|OVERLAY_BAKE|FULL_COMPOSITE_BAKE`.
- **Bake groups `classifier/bake-groups.ts:26 buildBakeGroups`** — sorts by `windowMs`, merges overlapping windows (two-pass stable merge), resolves `FULL_COMPOSITE > OVERLAY > TRANSITION > CLIP`, emits `R-001, R-002…` with `windowMs:[number,number]`, `clipIds/transitionIds`, `alpha`, `handles`.
- **Writers** — `writers/xmeml-writer.ts:4 buildXmeml` (FCP7 XML `sequence`/`track`/`clipitem` with `msToFrames` via `utils/time.ts:4`, `escapeXml`), `writers/manifest-writer.ts:2 buildManifest` (`ConnectorManifest { connector, timeline, media:ManifestMediaEntry[], bakes:ManifestBakeEntry[], objects, text, warnings, summary{native,translate,baked,manual}, imports, exports }`), `writers/srt-writer.ts`.
- **Package `package/package-builder.ts:3 buildPackage`** + `package-builder.ts` runtime mirror `runtime/package_job.rs:59` + `media-map.ts:2 buildMediaMap` + `media-naming.ts:3 sanitizeFilename` → zip `{packageRoot}/project.xml + captions.srt + manifest.json + media/{hash} + baked/R-*.mov`, media entries `runtime://sha256:abc...`, download URLs `http://127.0.0.1:{port}/exports/{file}`.
- **Browser adapter `apps/editor-ui/src/features/editor/interchange/adapter.ts:75 runConnectorExport`** — optionally stages `blob:→runtime://sha256` via `runtime-client:stageConnectorAssets`, submits per-group pruned snapshots as `connector_bake_submit` (`adapter.ts:120-150` pruned snapshot + `PREVIEW` sizing), `connector/buildPrunedSnapshot`, runtime `bake_inner` → real Prores or lavfi fallback.

### power-word-detection — AI Caption Pipeline (Python)

> `power-word-detection/README.md:1-415` + `caption_engine/main.py:31 run_pipeline` — **15-step deterministic pipeline**, decoupled transcription / alignment.

**Flow `power-word-detection/caption_engine/main.py:31-265` + `backend/pipeline_runner.py:57 run_pipeline_sync`:**

`Video → FFmpeg `.wav` (`caption_engine/audio.py`) → librosa `measure_audio_quality` (SNR via HPSS + speech_rate via onset) → `adaptive_thresholds` → `overlap_chunk` (normal 30s/2s overlap, strict 15s/3s when `snr<10`) → per-chunk `apply_fade` → `transcribe_chunk_with_retry` (Groq `whisper-large-v3`) → `detect_language` (Unicode) / override `target_lang en|hi|hinglish` → `remove_fillers` → `refine_transcript` (Groq `llama-3.3-70b` temp 0.1) → `hallucination_guard` (word-count drift + n-grams) → `confidence` gating → `dual_scorer` (`0.60*semantic similarity (paraphrase-multilingual-MiniLM-L12-v2) + 0.40*keyword_retention`, LM pre-check `>0.9` shortcut) → chunk merge dedup → `sentence_splitter` (max 10 words) → WhisperX forced alignment `wav2vec2` (EN `WAV2VEC2_ASR_BASE_960H`, Hindi/Bengali `theainerd/Wav2Vec2-large-xlsr-hindi` → `words:{word,start,end,score}`) → `drift_clamp` (0.02 s gap) → `alignment_validator` (`avg>=0.65 && lowRatio<=30%`) → `renderer` → word-level `SRT+VTT` (each word one entry). **Progress fan-out:** `pipeline_runner.py:57` sync wrapper bridges async `manager.broadcast_progress(job_id,status,percent,details)` (WebSocket) + `update_job_status` (aiosqlite).

**Backend `power-word-detection/backend/`:** FastAPI `main.py`, `api/jobs.py` (CRUD + WebSocket), `database.py` (SQLite `aiosqlite`), `progress.py` (manager), `pipeline_runner.py` thread bridge. **Frontends:** `power-word-detection/web_ui/` (CDN React/Tailwind/Babel, no build) + `power-word-detection/frontend/src/` (Vite+React, `lib/api.ts:createJob`, `components/ProcessingScreen:fetchSegments`, `lib/template-utils:getTemplateTextStyles`, etc.) — the Next editor embeds a subset of this flow.

---

## What It Can Do — Verified Feature Inventory

| Domain | Implemented (in code) | Partial / Guarded | Placeholder (menu exists, handler = toast/coming-soon) |
|---|---|---|---|
| **Timeline** | Video/Audio/Text/Caption/Overlay/MotionGraphic tracks + `TrackGroup` pairing `pairedTrackId` (not name); clips with `display`+`trim`+`transform`; linked clips (`linkGroupId` move/enable/delete together); `RIPPLE_DELETE` (`Shift+Delete`, `timeline.tsx:doRipple`) with `planRippleDelete` scoping `all-unlocked|selected-tracks` + `preserveLinkedSync`; `CLONE_CLIP_TO_NEW_LANE` (above/below); snap `magneticSnap` with guidelines; Mark In/Out `I/O` + `Shift+P` clear; lock/hide/mute per track; color matte/adjustment layers; waveforms; preview cache bar; 10 `MarkerColor` timeline markers with `TimelineMarker{ label,color,type,clipId}` | Slip/Slide/Ripple/Rolling/Razor/RateStretch tools (`editing-toolbar.tsx` ids `select|trackSelect|rippleEdit|razor|pen|rectangle|hand|text`) — edit modes present, some hedged behind guards | `timeline-toolbar` `cut/slip` ids are toolbar-local, not engine `ActiveTool` (`model.rs:435`) |
| **Effects** | 46 video effects (82,802 B registry) with `executionProfile` backend selection (CSS/WebGL/WebGL Advanced/GPU); 22 audio effects + 2 meters; per-clip `appliedEffects[] {id,kind,params,enabled}` with `effectIds` indirection; mask-aware `apply_effects` pipeline (`renderer/lib.rs:1434`); keyframable params (`EffectControl.animatable`) | GPU fallback chain `preferred→[webgl,canvas2d]` etc.; preset save/copy-paste via `octavius_effect_*` | Some `Film Impact` FX are param shells pending shader wiring |
| **Transitions** | ~105 kinds, 3,600+ lines GLSL, ping-pong FBO compositor, placement `IN|OUT|BETWEEN`, alignment `center|start|end`, easing including `ease-in-out-cubic`, handles `left/rightAvailableMs` with warning clamping | WebGL vs CSS per-kind selection | VR transitions are parity wrappers |
| **Text/Captions** | `text`+`caption` clips; templates `caption-templates.ts`, per-word `getTemplateTextStyles`; 100+ fonts (font-definitions/fonts.ts), 12 categories; text styling (fill/gradient/glass background, stroke, glow, shadow), autocaption→word-level SRT→clip-per-word flow via `power-word-detection` | Animations 42+ (`animations-section.tsx`) entrance/loop/exit per-character | |
| **Color** | Lumetri Color 7 modules (Basic/Creative/Curves/Color Wheels/HSL Secondary/Vignette/Mask) via `createColorGradingPipeline`; global grading `GlobalGradingState {enabled, params{}}` + `parse_global_grading()` + preflight validators; scopes panel (waveform/parade/vectorscope/histogram @ ~30fps) | | DaVinci-Resolve `<workspace color>` toggle (`workspace edit|color` via `setWorkspace`) |
| **Keyframes/Masks** | Per-clip `keyframesByClip: Record<clipId, Record<property, KeyframeTrack>>` with `Keyframe{ id,value,timeMs,interpolation:linear|bezier|hold|ease* }`, `KeyframeHandle`; masks `Mask {shape oval|rect|custom, centerX/Y, radiusX/Y, points[], handleIn/Out, feather,opacity,expansion,inverted}` + `CustomMaskSegment`; ports via `octavius_keyframe_*/mask_*` | `SET_KEYFRAME_TRACK/REMOVE/CLEAR` bulk commands | Curve editor Revert uses `cancelBatch(restore)` |
| **Media/Audio** | Native probe `octavius_probe_media` (kind/dims/fps/hash/size/mime), `octavius_import_media` (`ADD_MEDIA_ASSET` + sha256), native thumb `octavius_extract_thumbnail`, audio graph panel (`audioGraphPanelOpen`), 22 DSP FX + meters, `AudioSink` following transport | `nativeOptIn` toggle gates `pickMedia` (browser keeps blob+OPFS when off) | |
| **Rotoscope** | `octavius_core` clip flags `isRotoscopeSubject/matteSetId/matteVersion/matteQuality`, IndexedDB matte store + MediaPipe Selfie Segmentation worker, `roto-subject.tsx` compositing, `sendTextBehindRotoscopeSubject` lane rule | First-frame matte `first_frame_mask` + brush `refine` Python endpoints additive | |
| **Preview** | Remotion live player + `bakeSegmentFrames` (`MediaRecorder` 8 Mbps `webm`), transport clock mirroring (`engine playing == store is_playing` invariant `lib.rs:4539`), `FrameCache` per-frame LRU, `SnapshotCache` (`Arc<Project>` clone per frame) gated by `is_render_relevant`, newest-wins scheduler + DeliverySlot | Native preview opt-in `default_preview_enabled()==false` until GATE 2 | Screen capture overlay / custom guides `PreviewGuideState` |
| **Interchange** | Connector `classify`→`buildBakeGroups`→`buildPrunedSnapshot`→`buildPackage` (`project.xml` XMEML + `captions.srt` + `manifest.json` + `media/` + `baked/R-*.mov`); runtime `package_inner`/`bake_inner` (Prores 4444 `yuva444p10le`, handles=0, alpha flag); `runConnectorExport` staging `blob:→runtime://sha256` | Handles = user `handles` knob; bake windows merge overlap deterministically | OMF/AAF/EDL listed as placeholders |
| **Captions** | 15-step pipeline (see power-word-detection section); job API + WebSocket progress; `power-word-detection/frontend` `createJob`/`PlaybackController`; editor auto-caption modal wiring `ai/` | | |
| **Project I/O** | `octavius_project_save/load/hydrate` (bare JSON + legacy envelope, loud on shape mismatch), `Store.replace_project` (drops history+ bumps revision, emits `project-changed`), `FileDialog` pickers, history 10 (web) / 120 (native) with `beginBatch/endBatch` coalescing | | `Save As / Save a Copy / Save as Template` placeholders |

---

## How It Is Connected — Data & Control Flow

**Authoritative state:** exactly one of `apps/editor-ui` `EngineStore` (web) or `apps/desktop` `AppState.store: Store` (desktop) writes the project at a time.

| Flow | Path | Mechanism |
|---|---|---|
| **Edit (web)** | `Component → useEngineDispatch() → EditorCommand → engineStore.dispatch → reducer → new State → subscribers → useEngineSelector(shallowEqual) → re-render` | Pub/sub `engine-core.ts:1026 EngineStore` (`MAX_HISTORY`, `skipPlayhead` opts), `dispatch.rs:91` is the native mirror |
| **Edit (desktop)** | `React → invoke("octavius_dispatch", {command}) → AppState.dispatch_content → frameCache.clear + preview_snapshot.invalidate + emit(octavius://project-changed{revision, changed[]}) → UI hydrates` | Tauri IPC + `emit_project_changed()`; `bridge/native-event-bridge.ts`, `native-history-client.ts` mirror `changed` slices to avoid re-reading untouched state |
| **Phases 11 preview** | `transport playTick → FrameScheduler.publish(key) → render worker: if key!=inFlight drop → render_monitor_with_providers(Arc<Project>) → DeliverySlot overwrite → encode PNG base64 → emit PreviewFrame{transport,png_base64,skipped_sources,width,height} → <img src="data:image/png;base64...">` | `SnapshotCache` + `MediaProviderCache` (`lib.rs:101-130`), `dispatch` `is_render_relevant()` gate (`lib.rs:744`) avoids per-tick rebuild; `FrameCache.contains()` short-circuits |
| **Playback clock** | `PlaybackEngine.play(upper)` where `upper = select_duration(project)`; tick every ~16 ms; after each tick `store.dispatch(SET_PLAYHEAD)`; `anchor = {playhead_ms, epoch_ms, rate, playing}`; browser `rAF` interpolates `current = anchor.playhead + (now-anchor.epoch)*rate` | `lib.rs:1306 transport_play()` + `lib.rs:328 PlaybackAnchor`, `native-transport-driver.ts`; never holds `playback`+`store` together |
| **Export (web)** | `createExportSnapshot() → runConnectorExport` **or** legacy `MediaRecorder` / `remotion/renderer` streaming | `remotion/renderer` + `gpu-pipeline/pipeline.ts` |
| **Export (native)** | `Store → snapshot crate (project→ExportSnapshot) → ner-runtime pipeline (PipelineInput → evaluation → renderer+gpu → decoder → encoder → audio mixer → muxer mp4) → temp native-export/{job}.mp4 → http port /exports/` | `octavius-app/export_manager::ExportManager` queue (single-flight) + `rust/export/crates/runtime` |
| **Connector interchange** | `ExportSnapshot → classify(destination, handles) → TransferPlan{warnings, summary} → buildBakeGroups(windowMs merge) → per-group buildPrunedSnapshot → submitBakeJob(prores4444, alpha, window_ms) → package_inner(assets→manifest→xmeml→srt→zip)` | `connector/src/*` + `ner-runtime/bake_job.rs:72 + package_job.rs:59` |
| **Caption pipeline** | `Next /api/captions → FastAPI POST /api/job (upload) → run_pipeline_sync → WebSocket /ws/{job_id} progress → SRT/VTT → editor imports as caption clips` | `backend/pipeline_runner.py:57`, `caption_engine/main.py:31`, `progress.py:manager` — `GROQ_API_KEY` + `FFMPEG_PATH` in `.env` |

---

## Project Structure (verified on disk)

```
Octavius_Studio_Native/
├── apps/
│   ├── editor-ui/                 # ← The real front-end (NOT video-editor/)
│   │   ├── package.json           # next 16, react 19, remotion 4, zustand 5, tailwind 4, ffmpeg wasm, @google/genai
│   │   ├── next.config.ts / tailwind 4 / postcss
│   │   └── src/
│   │       ├── app/               # App Router, 14 route handlers, /edit pages
│   │       └── features/editor/
│   │           ├── engine/        # engine-core, commands, selectors, hooks, provider, legacy adapter, ripple/trim/overlap
│   │           ├── player/        # Remotion player, native-preview/scrub/transport drivers, composition/styles
│   │           ├── timeline/      # Multi-track UI, ruler, clip/transition items, snap, markers
│   │           ├── render/        # gpu-pipeline, color-grading pipeline/engine, effect executor, transition shaders, bake/cache
│   │           ├── panels/        # effect controls, color workspace, scopes, subtitles, project panel
│   │           ├── data/          # video-effects 82kB, video-transitions 32kB, audio-effects 91kB, fonts 488kB, caption-templates
│   │           ├── hooks/ store/ utils/ media/ bridge/ interchange/ scene/ ai/ rotoscope/ debug/
│   │           └── tests/         # 150 suites: history-depth, lock8, native-authority, audio-visualization contracts
│   └── desktop/
│       └── src-tauri/
│           ├── Cargo.toml         # tauri 2 protocol-asset, octavius-core/app/media/playback, ner-* path deps
│           ├── tauri.conf.json    # assetProtocol on, devUrl → Next dev server (no UI rebuild)
│           ├── src/{lib.rs, preview_pipeline.rs, media_providers.rs, startup_probe.rs}
│           └── tests/smoke_startup.rs
├── rust/
│   ├── engine/
│   │   ├── Cargo.toml             # resolver 2; members core/app/media/playback; ner-* via ../export path
│   │   └── crates/
│   │       ├── octavius-core/     # model, reducer, commands, selectors, effects_registry, history, media_ops
│   │       ├── octavius-app/      # Store, dispatch, changed_slices, timeline_ops, persistence, export_manager
│   │       ├── octavius-media/    # probe, hash, thumb, source
│   │       └── octavius-playback/ # PlaybackEngine, frame_cache, scene, audio_sink
│   └── export/                    # Frozen runtime — reused, never forked
│       ├── Cargo.toml             # resolver 2; wgpu 0.19, ffmpeg-next 6, symphonia, tokio, axum, etc.
│       └── crates/
│           ├── protocol/ snapshot/ capabilities/ evaluation/ renderer/ gpu/ decoder/ encoder/ audio/ muxer/
│           ├── effects/ preflight/ render-graph/ forensic/ bootstrap/ runtime/
│           └── tests/             # 28 feature_coverage / end_to_end / representation_audit suites
├── connector/                     # Standalone interchange library
│   ├── package.json               # type:module, dist/index.js, tsx 4.23
│   ├── src/{index.ts, types/, classifier/{classifier.ts,bake-groups.ts}, writers/{xmeml,manifest,srt}, package/, utils/}
│   └── tests/                     # classifier, manifest, compatibility-matrix suites
├── power-word-detection/
│   ├── caption_engine/            # 24 modules: main, transcriber, aligner, llm_judge, dual_scorer, quality_estimator ...
│   ├── backend/                   # FastAPI + aiosqlite + pipeline_runner WebSocket bridge
│   ├── web_ui/                    # CDN React (no build)
│   ├── frontend/                  # Vite React (createJob, ProcessingScreen, template utils)
│   └── requirements.txt / .env.template / data/{uploads,logs,database.sqlite}
├── verify/                        # bridge-wiring-gate.mjs, parity/_scene-bundle.js, PARITY_REPORT.md
├── graft/                         # graph index (1480 files, 13875 symbols, 27116 edges); map / ask / grep / skeleton / callers
├── docs/ system_INFO/ specs/      # NATIVE_PARITY_MEMORY.md, NATIVE_IMPLEMENTATION_MEMORY.md, etc.
├── NATIVE_MIGRATION_PLAN_V2.md    # 8 architectural locks, Phases 0–14
├── packaging/ shape/ story/ verify/
└── Readme.md                      # this file
```

Counts: `graft map` reports **1480 indexed files**, hubs `dispatch:122←` (`rust/engine/crates/octavius-app/src/dispatch.rs:91`), `cn:152←`, `format:325←` (`rust/export/crates/gpu/src/texture.rs:167`), `collect:293←` (`rust/export/crates/audio/src/automation.rs:367`).

---

## Tech Stack (pinned versions from manifests)

| Layer | Deps | Version |
|---|---|---|
| **Web** | `next` | `^16.0.7` (`apps/editor-ui/package.json:119`) |
| | `react` / `react-dom` | `^19.0.0` |
| | `typescript` | `^5` |
| | `remotion` / `@remotion/*` | `4.0.448` (player, renderer, lottie, transitions, shapes, media-utils) |
| | `tailwindcss` / `@tailwindcss/postcss` | `^4` / `^4` |
| | `@ffmpeg/ffmpeg` / `core` / `util` | `^0.12.15` / `^0.12.10` / `^0.12.2` |
| | `@google/genai` | `^1.6.0` |
| | `zustand` | `^5.0.14` |
| | `@tanstack/react-query` | `^5.81.5` |
| | `framer-motion` / `motion` | `^11.18.2` / `^12.12.1` |
| | `@radix-ui/*` | 11 primitives (accordion/dialog/tabs/slider/etc.) |
| | `kysely` / `pg` | `^0.28.2` / `^8.16.3` |
| | `zod` | `^3.25.3` |
| **Engine (Rust)** | `serde/serde_json` | `1` |
| | `uuid` | `1` v4 serde |
| | `parking_lot` | `0.12` |
| | `tokio` | `1` full |
| | `wgpu` | `0.19` |
| | `ffmpeg-next` | `6` |
| | `symphonia` | `0.5 all` |
| | `ab_glyph` | `0.2` |
| | `axum` | `0.7 multipart` |
| | `tauri` | `2` protocol-asset |
| **Connector** | `typescript` | `^5.9.3` dev (`connector/package.json:32`) |
| **Caption** | `groq` (whisper-large-v3 + llama-3.3-70b) + `whisperx` + `wav2vec2` + `sentence-transformers paraphrase-multilingual-MiniLM-L12-v2` + `librosa` + `pydub` + `fastapi`/`uvicorn`/`aiosqlite` | `requirements.txt` |

---

## How It Works — End-to-End Flows

### 1. Creating / Loading a Project
Web: `createEmptyProject()` → `EngineStore` seeded → UI reads `selectAllClips` etc. — vertical `1080×1920 "Main"` with paired V1/A1. Native: `AppState::new() → Store::new("Untitled video")` identical (`model.rs:924`). Load: `persistence_ops::load_project_from_file` handles bare JSON and legacy envelope; `Store::replace_project` drops history, bumps `revision` (monotonic `u64`), stores derive `revision_and_changed()` atomically, `octavius_project_hydrate` is the reload bridge from `localStorage` JSON (loud on shape mismatch, `lib.rs:659`).

### 2. Timeline Edits
Every gesture builds an `EditorCommand` → single `dispatch`. `TRIM_CLIP_EDGE` carries `{edge, newTrim, ripple, recovery:"soft"|"full"}` with soft bounds `[insertionIn, insertionOut]` vs hard `[0, sourceDuration×1000]`; ripple shifts all downstream clips + shrinks touching transition handles. `RIPPLE_DELETE` compacts gaps and re-links split link groups via `re_link_split_groups` (`octavius-core/ripple_delete.rs:1316` ↔ web parity `verify/parity/_scene-bundle.js:2244`). Web history 10, native 120; `beginBatch/endBatch` coalesces a drag into one undo entry.

### 3. Playback & Preview
`engineStore` `SET_PLAYHEAD` drives both the HTML `<video>` elements and the `PlaybackEngine` clock (desktop). `isBaking` gates `segment-cache`: `bakeSegmentFrames` draws each frame at `stepMs=1000/fps`, `captureStream(0)` + `requestFrame()` → `MediaRecorder` webm, paced at `fps Hz` from `performance.now()` anchor. Desktop native path validates single-writer (`lib.rs:4539`) and uses anchor-derived playhead (`PreviewAnchor {anchor_playhead_ms, anchor_epoch_ms, playback_rate, playing}`) so browser `rAF` interpolates between sparse 8 ms Rust ticks.

### 4. Native Export (headless)
`ExportManager` (queue) → snapshot crate `from_snapshot(project)` → `PipelineInput {snapshot, state:ProjectState, settings, assets_dir, output_path}` → `runtime` orchestrates: `evaluation` (clip/grading/effect params), `render-graph` builder+validation, `renderer+gpu` (CPU→wgpu dispatch via `with_backend`), `decoder` (frame providers), `encoder` (`ffmpeg-next` or wgpu encode), `audio` (mixdown + `rubato` + `symphonia`), `muxer` (`mp4 0.14`) → file served at `http://127.0.0.1:{port}/exports/{job}.mp4`.

### 5. NLE Interchange (Premiere / Resolve)
`createExportSnapshot()` → `classify(snapshot, {destination, handles}) → TransferPlan` (native/translate/baked/manual per object) → `buildBakeGroups()` (sorted + stable two-pass overlap merge) → per-group `buildPrunedSnapshot()` (transparent isolated scene) → `ConnectorBakeSubmit{width,height,fps,window_ms,alpha,codec:prores4444}` → `bake_inner()` → `verify_bake_output` → `package_inner()` sha256 `media[]` + `baked/R-*.mov` → `buildXmeml()/buildManifest()/buildSrt() → buildPackage() → .zip` rooted at `sanitizeFilename(projectName)`.

### 6. AI Captions
Python side is authoritative; the Next editor calls `power-word-detection` `POST /api/jobs` then polls/broadcasts via `ws://:8000/ws/{job_id}`. Pipeline covers init→audio extraction→quality/adaptive thresholds→profile-aware chunking→anti-pop fade→Whisper retry→language detect→filler strip→LLM refine (critical vs normal by SNR)→hallucination guard→dual scoring→chunk merge→sentence split→WhisperX wav2vec2 alignment→drift clamp→validation→SRT/VTT. First-frame rotoscope mattes are a separate `rotomask-web-main` worker + IndexedDB store, not the Python service.

---

## Installation & Running

> **Package manager:** `pnpm` for the editor workspace. Do **not** run `npm install` inside `apps/editor-ui` — it creates a conflicting `package-lock.json`.

```bash
# 0) Clone
git clone https://github.com/samm329-ui/AutoCaptionSoftware.git
cd Octavius_Studio_Native

# 1) Web editor — Next.js (http://localhost:3000)
cd apps/editor-ui
pnpm install
pnpm dev            # webpack stable (scripts/dev-stable.js)
# or pnpm dev:turbo
pnpm build          # tsc -p ../../connector/tsconfig.json && next build
pnpm lint && pnpm typecheck

# 2) Desktop shell — Tauri (loads apps/editor-ui at devUrl; Rust must be installed)
cd apps/desktop/src-tauri
cargo check         # or: cargo tauri dev  (when tauri-cli is installed)
cargo test

# 3) Native engine crates
cd rust/engine
cargo check
cargo test -p octavius-core -p octavius-app
# isolated guards:
cargo test -p octavius-app --test lock8_effects_boundary
cargo test -p octavius-app changed_slices
cargo test -p octavius-app preview_default
cd ../export
cargo test          # 28 suites incl. bake_generates_prores_mov_with_correct_structure (needs ffmpeg/ffprobe)

# 4) Connector (standalone, built as part of editor build)
cd connector
npm run build       # tsc -p tsconfig.json → dist/
npm test            # classifier / manifest / compatibility matrix

# 5) AI caption backend + frontend (requires Python 3.10+, FFmpeg, GROQ_API_KEY)
cd power-word-detection
pip install -r requirements.txt
cp .env.template .env   # set GROQ_API_KEY=gsk_... and FFMPEG_PATH
python -m uvicorn backend.main:app --reload --host 0.0.0.0 --port 8000  # http://localhost:8000/docs
# Windows one-click: start.bat  (installs deps + starts both backend & CDN frontend)
# Vite frontend (separate):
cd frontend
pnpm install && pnpm dev   # or: npm run dev
```

**Ports:** web `3000`, caption backend `8000`, native export runtime `9876 WS + 9877 HTTP` (when sidecar running), connector zip download `127.0.0.1:{port}/exports/`.

**Rotoscope:** runs entirely client-side (`src/features/editor/rotoscope/browser/` worker + IndexedDB) — menu `Rotoscope Subject…` / Window ▸ Rotoscope Panel / navbar Rotoscope button all open `RotoscopePanel`; no Python dependency.

---

## Verification & Guards

All runnable; all expected to pass on `main`:

| Check | Command | Guards |
|---|---|---|
| Bridge wiring tripwire | `node verify/bridge-wiring-gate.mjs` | Every UI `invoke`/`plugin:`/`octavius://` reaches a registered Tauri command + allow-list entry (I.10.2) |
| Lock 8 boundary | `cargo test -p octavius-app --test lock8_effects_boundary` | No effect/transition DSP leaks into Rust |
| Lock 3 slices | `cargo test -p octavius-app changed_slices` | `changed_slices()` names real `Project` fields |
| Lock 6 policy | `cargo test -p octavius-app preview_default` | Native preview stays opt-in until proof |
| Lock 2 authority | `node --import tsx --test apps/editor-ui/tests/native-authority-contract.test.ts` | Rust is sole writer in native mode |
| Parity | `verify/parity/` harness + `RUST_CONVERSION_LEDGER.md` | Web vs native project JSON byte-identical (58 diffs closed) |

**Plan docs (read before picking up native work):** `NATIVE_MIGRATION_PLAN_V2.md` (8 locks, Phases 0–14), `docs/NATIVE_PARITY_MEMORY.md` (live per-surface ownership & gate results), `docs/NATIVE_IMPLEMENTATION_MEMORY.md` (D3 blob-vs-native decisions, unpark log), plus `graft/INDEX.md` for the indexed graph. Only the source is truth — docs summarize.

---

*Built for creators who want NLE-grade timeline, GPU effects, and AI captions without leaving the canvas — web today, Tauri-native tomorrow, same project JSON either way.*

