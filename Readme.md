# Octavius Studio Native

**Hybrid NLE — Next.js editor + Rust engine + Tauri desktop shell + Native Export Runtime + FCP7 Connector + Agent X (AI + Browser).** A timeline-based, GPU-accelerated non-linear editor that runs browser-first, migrates state authority to Rust crate-by-crate, renders exports through a frozen `rust/export` engine, and carries an in-process AI agent (176 capabilities / 162 tools) plus a controlled real-browser runtime (CDP).

> Ground-truth derived from the current codebase via `graft` graph analysis. All `file:line` cites are authoritative. `video-editor/` does not exist; the actual front-end is `apps/editor-ui/`.

## Contents

- [What It Is](#what-it-is)
- [System Architecture](#system-architecture)
- [Repository Topology](#repository-topology)
- [Layer A — `apps/editor-ui` (Next.js Browser Editor)](#layer-a--appseditor-ui-nextjs-browser-editor)
- [Layer B — `apps/desktop` (Tauri Shell)](#layer-b--appsdesktop-tauri-shell)
- [Layer C — `rust/engine` (Native Editing Engine)](#layer-c--rustengine-native-editing-engine)
- [Layer D — `rust/export` (Frozen Export Runtime)](#layer-d--rustexport-frozen-export-runtime)
- [Sidecar 1 — `connector/` (NLE Interchange)](#sidecar-1--connector-nle-interchange)
- [Sidecar 2 — `power-word-detection/` (AI Caption Pipeline)](#sidecar-2--power-word-detection-ai-caption-pipeline)
- [Sidecar 3 — `services/browser-agent-runtime/` (Browser Agent)](#sidecar-3--servicesbrowser-agent-runtime-browser-agent)
- [Data & Control Flow Diagrams](#data--control-flow-diagrams)
- [IPC Surface Reference (114 commands)](#ipc-surface-reference-114-commands)
- [Feature Inventory](#feature-inventory)
- [Tech Stack (pinned)](#tech-stack-pinned)
- [Installation & Running](#installation--running)
- [Verification & Guards](#verification--guards)
- [Repo Facts](#repo-facts)

---

## What It Is

Octavius Studio Native is **six coordinated planes** over a shared project model:

1. **Web plane** — `apps/editor-ui` owns the React UI, the `EngineStore` reducer, `Remotion`/`WebGL` preview, `IndexedDB`/FFmpeg WASM client export & bake cache, and the Agent X webview half (capability planner, tool catalog, chat UI).
2. **Native plane** — `rust/engine` (`octavius-core` / `octavius-app` / `octavius-media` / `octavius-playback`) is a TS-exact port of `apps/editor-ui/src/features/editor/engine/engine-core.ts`. It owns `Project` state, the reducer, undo/redo, transport clock, media probing, and timeline ops. Web and native `create_empty_project` are byte-identical.
3. **Shell plane** — `apps/desktop/src-tauri` is an *additive* Tauri wrapper that loads the **exact** `apps/editor-ui` dev server (`devUrl` → Next dev). It does not rebuild UI. It hosts one authoritative `AppState` (22 fields) and registers **114 `octavius_*` Tauri commands** across 12 domains, plus the AI gateway vault and the browser runtime manager.
4. **Export plane** — `rust/export` (headless `ner-*` engine), a frozen runtime reused by both the web path and the desktop shell — never forked.
5. **Interchange plane** — `connector/` (XMEML/manifest/SRT packager) for Premiere / Resolve round-trips.
6. **Caption plane** — `power-word-detection/` (15-step WhisperX pipeline) for AI captions.

**Browser agent:** `services/browser-agent-runtime/` is a dependency-free Node worker (CDP over a spawned Chromium/Edge) that the Tauri shell launches as a child process. It gives Agent X a *visible* real-browser session for grounded web search, media search, research extraction, and page interaction.

**Current policy:** per `rust/engine/crates/octavius-app/src/preview_default.rs` + `NATIVE_MIGRATION_PLAN_V2.md` *Lock 6*, native preview is **opt-in** until the GATE 2 proof run is recorded — `PreviewConfig::default()` reads `default_preview_enabled()` so `enabled=false` during migration. Native rendering phases 11–14 are not started.

## System Architecture

```
   ┌───────────────────────────────────────────────────────────────────────────┐
   │                    apps/editor-ui  (Next.js 16 · React 19)              │
   │  EngineStore ──► Reducer ──► UI        Agent X webview half:            │
   │  Player (Remotion)  Timeline  Panels   capability-planner → tool catalog  │
   │  WebGL pipelines  FFmpeg WASM  IndexedDB  → 17 profiles / 162 tools     │
   │  BrowserAgentWindow (Agent X panel)                                   │
   └───────┬──────────────────────────────────┬──────────────────────────────┘
           │ invoke("octavius_*")  /  emit()  │ invoke("octavius_ai_stream")
           ▼                                  ▼
   ┌───────────────────────────────────────────────────────────────────────────┐
   │              apps/desktop  Tauri shell (src-tauri/src/lib.rs)           │
   │  AppState { 22 fields }: store, playback, preview, audio, audio_sources,│
   │  frame_cache, export, perf, media, assets_base, blob_uploads,           │
   │  preview_scheduler/delivery/tap/sink/snapshot/generation/raster_scale_  │
   │  milli/sink_us_ema/waker, browser, ai                                 │
   │  114 octavius_* commands · AI gateway vault · BrowserRuntimeManager     │
   └──────┬──────────────┬───────────────────────┬──────────────────────────┘
          │ render_monitor │ invoke                │ spawn node worker
          ▼              ▼                       ▼
   ┌──────────────┐ ┌──────────────────┐  ┌──────────────────────────────┐
   │ rust/engine  │ │ rust/export      │  │ browser-agent-runtime worker │
   │ octavius-    │ │ ner-* crates     │  │ adapter.mjs → cdp/transport  │
   │  core        │ │ protocol/snapshot│  │ → perception → actions       │
   │  app         │ │ /decoder/renderer│  │ (CDP over Chromium/Edge)     │
   │  media       │ │ /gpu/encoder/    │  └──────────────┬───────────────┘
   │  playback    │ │ audio/muxer/…    │                 │ CDP ws://
   └──────────────┘ └────────┬───────┘                 ▼
                            │ bake/package      Visible browser (tabs,
                            ▼                   DOM, media, auth)
                  ┌──────────────────┐
                  │ connector/src    │
                  │ classify→bake-   │
                  │ groups→XMEML+SRT │
                  │ +manifest→zip    │
                  └──────────────────┘
                            │
   ┌───────────────────────────────────────────────────────────────────────────┐
   │ power-word-detection  (Python FastAPI :8000)                          │
   │ caption_engine/main.py run_pipeline — 15-step:                        │
   │ FFmpeg→librosa→Groq Whisper→LLM judge→dual scorer→WhisperX align→SRT  │
   │ backend/ (aiosqlite jobs + WebSocket progress) · frontend/ (Next.js 14) │
   └───────────────────────────────────────────────────────────────────────────┘
```

**Workspace membership (verified from manifests):**

- `rust/engine/Cargo.toml:3-8` — members: `octavius-core`, `octavius-app`, `octavius-media`, `octavius-playback`. `rust/export` is *not* a member — reused via `path = "../export/crates/..."` (`rust/engine/Cargo.toml:14-16`, plan §4: reuse engine as-is, never fork, no second engine).
- `rust/export/Cargo.toml:3-23` — members: `protocol`, `runtime`, `decoder`, `renderer`, `gpu`, `encoder`, `audio`, `muxer`, `snapshot`, `capabilities`, `evaluation`, `effects`, `preflight`, `render-graph`, `forensic`, `tests`; `crates/bootstrap` **excluded**.
- `apps/desktop/src-tauri/Cargo.toml:59-79` — reuses `octavius-*` + `ner-*` as path deps (`protocol-asset` feature required by `tauri.conf.json`).
- `connector/package.json:1-3` — standalone `type: module` library, `main: dist/index.js`, consumed as `@octavius/connector: file:../../connector` by `apps/editor-ui`.
- `services/browser-agent-runtime/package.json` — `@octavius/browser-agent-runtime`, zero runtime deps, Node ≥ 22.

## Repository Topology

```
Octavius_Studio_Native/
├── apps/
│   ├── editor-ui/                # Layer A — the real front-end
│   │   ├── package.json          #   next 16, react 19, remotion 4.0.448, ai 7, @ffmpeg 0.12
│   │   ├── next.config.ts · tailwind 4 · postcss · biome
│   │   ├── src/
│   │   │   ├── app/              #   App Router: /edit, 14 API route handlers
│   │   │   ├── features/
│   │   │   │   ├── editor/       #   845 files across 30 subsystem dirs
│   │   │   │   ├── browser-agent/#   Agent X browser panel
│   │   │   │   └── media-search/
│   │   │   ├── components/ lib/ store/ hooks/ utils/ public/ scripts/
│   │   │   └── tests/            #   197 test suites
│   │   └── scripts/              #   dev-stable.js (webpack|turbopack), build-tauri.mjs
│   └── desktop/                  # Layer B — Tauri shell
│       ├── package.json          #   octavius-tauri-shell
│       ├── src-tauri/
│       │   ├── Cargo.toml        #   tauri 2 protocol-asset, octavius-*/ner-* path deps
│       │   ├── tauri.conf.json   #   devUrl→:3000, assetProtocol on, resources/
│       │   ├── src/              #   lib.rs (412 KB), preview_pipeline.rs, ai/, browser/…
│       │   ├── runtime-resources/  # staged copy of services/browser-agent-runtime + node.exe + chromium/
│       │   └── tests/smoke_startup.rs
│       └── scripts/              #   stage-tauri-runtime.mjs (sha256 drift guard), fetch-chromium.mjs
├── rust/
│   ├── engine/                   # Layer C — native editing engine (4 crates)
│   └── export/                   # Layer D — frozen export runtime (17 crates + sdk)
├── services/
│   └── browser-agent-runtime/    # Sidecar 3 — CDP browser worker (zero-dep Node)
├── connector/                    # Sidecar 1 — Premiere/Resolve interchange library
├── power-word-detection/         # Sidecar 2 — Python AI caption pipeline
│   ├── caption_engine/           #   24 pipeline modules
│   ├── backend/                  #   FastAPI + aiosqlite + pipeline_runner
│   └── frontend/                 #   Next.js 14.2.29 + React 18 + Tailwind 3
├── specs/                        # canonical schema, feature registry, perf budgets, template goldens
├── system_INFO/                  # migration plan V2, conversion ledger, implementation checklists,
│   │                           #   Agent X plans, architecture .docx set, issue audits
├── verify/                       # bridge-wiring gate + allowlist + parity harness
├── graft/                        # repo graph index (map / ask / grep / skeleton / callers)
├── .github/workflows/            # bridge-wiring-gate.yml · canonical-parity.yml
├── packaging/                    # build-release.ps1 · Product.wxs (WiX)
├── scripts/ tools/ story/ docs/  # audits, plan checkers, history
└── Readme.md
```

**Indexed size (graft map, refreshed this analysis):** **1691 files · 16497 symbols · 32202 edges** (javascript, python, tsx, typescript). Rust is analyzed directly from source.

**Global hotspots (by inbound references):**

| Symbol | Location | Inbound |
|---|---|---|
| `format` | `rust/export/crates/gpu/src/texture.rs:167` | 444 |
| `collect` | `rust/export/crates/audio/src/automation.rs:367` | 351 |
| `lock` | `apps/desktop/src-tauri/src/ai/trace.rs:32` | 286 |
| `join` | `apps/desktop/src-tauri/src/ai/providers.rs:80` | 201 |
| `find` | `apps/desktop/src-tauri/src/browser/runtime.rs:1254` | 165 |
| `cn` | `apps/editor-ui/src/lib/utils.ts:4` | 151 |
| `dispatch` | `rust/engine/crates/octavius-app/src/dispatch.rs:91` | 123 |

## Layer A — `apps/editor-ui` (Next.js Browser Editor)

> Entry: `apps/editor-ui/package.json:6-18` — `dev: node scripts/dev-stable.js webpack` → `http://localhost:3000`; `build: tsc -p ../../connector/tsconfig.json && next build`.

**Source layout** — `src/features/editor/` holds **845 files across 30 subsystem directories**:

```
render (116)  panels (100)  motion-presets (88)  ai (85)  player (79)
control-item (50)  engine (43)  timeline (42)  media (26)  utils (26)
audio (22)  bridge (20)  data (16)  scene (16)  rotoscope (16)
hooks (16)  curves (13)  menu-item (13)  store (10)  transitions (8)
constants (5)  interfaces (3)  interchange (3)  drag (2)  crop-modal (2)
debug (1)  types (1)  preview-readback (1)  native-export (1)
```

**Routes** (`src/app/`): `layout.tsx`, `page.tsx`, `edit/page.tsx`, `edit/[...id]/page.tsx`, plus **14 API route handlers**:

`audio/music` · `audio/sfx` · `caption-backend` · `media-search` · `media-search/test` · `pexels` · `pexels-videos` · `render` · `render/[id]` · `research/download` · `transcribe` · `transcribe/[id]` · `uploads/presign` · `uploads/url` · `voices`

**Engine — `src/features/editor/engine/`** — *every verb is a command; every read is a selector*.

- `engine-core.ts:35-913` — **Canonical project model.** `Project { id, name, version, rootSequenceId, sequences, tracks, clips, transitions, assets, effects, captions, keyframes, markers, ui, uploads, folders, mediaAssets, fonts, keyframesByClip, background, viewTimeline, timelineMarkers, globalGrading }` + `Sequence`, `Track { pairedTrackId }`, `Clip { display{from,to}, trim{from,to}, transform{opacity 0-1}, details, appliedEffects, linkGroupId, isRotoscopeSubject, insertionIn/Out, label, isMerged }`, `Transform`, `Transition { placement IN|OUT|BETWEEN, alignment, easing, handles }`, `TimelineMarker`, `UIState { selection, playheadTime, isPlaying, playbackRate, markIn/Out, zoom, activeTool, workspace edit|color, guides{composition,aspectRatio,safeZone,customOverlay} }`. `createEmptyProject()` (`engine-core.ts:484-615`) seeds **1080×1920 vertical** canvas `"Main"` with paired `V1`/`A1`. `clampPlayheadToContent()` (`engine-core.ts:654`) is the single upper bound for every playhead write.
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
- `caption-templates.ts` / `font-definitions.ts` / `fonts.ts` 488,213 B (100+ fonts, 12 categories), `language.ts` 38,587 B, `transitions.ts` (legacy `none|fade|slide|wipe|flip...`), motion presets (`motion-presets/` 88 files).

**Agent X (AI) — `src/features/editor/ai/`** — 85 files, 775 KB. **See [AI Gateway subsystem](#agent-x-ai-subsystem) for the full tool catalog and capability taxonomy.**

**Other subsystems:** `src/features/editor/hooks/` (19 hooks, `use-media-query.ts:22 useIsLargeScreen`), `store/` (`upload-store.ts:10 addFileToTimeline` wires `addVideoWithAudioExtraction`), `utils/` (`utils.ts:4 cn`), `media/pipeline/import-pipeline.ts`, `constants/`, `interchange/adapter.ts:75 runConnectorExport`, `bridge/native-*-client.ts` (cache, history, content, ingest, waveform), `scene/guides/types.ts` (`PreviewGuideState`), `native-export/`, `preview-readback/`.

**Browser Agent panel — `src/features/browser-agent/`** (9 files): `browser-agent-window.tsx:44-606 BrowserAgentWindow()`, `browser-agent-client.ts`, `activity-feed.ts`, `browser-context.ts`, `grouping.ts`, `ownership.ts`, `perception-projection.ts`, `types.ts`.

**Tests** — `apps/editor-ui/tests/` = **197 suites** (`node --import tsx --test tests/*.test.ts`): history-depth, lock8, native-authority, audio-visualization contracts, canonical-schema, gateway-conformance, ai-trace-contract, browser-open-intent, tool-execution-regression, native-{media,history,persistence,clipboard,paste,drop,export,cache,readback,waveform,audio-transport,asset-ingest,revision-mirror,keyframe-mask}-contract, etc.

## Layer B — `apps/desktop` (Tauri Shell)

> `apps/desktop/src-tauri/Cargo.toml:1-92` — package `octavius-tauri-shell`, `[[bin]] octavius-tauri-shell` + `[lib] octavius_tauri_shell`, `tauri = { version = "2", features = ["protocol-asset"] }`.

**Source files** (`src-tauri/src/`):

| File | Size | Role |
|---|---|---|
| `lib.rs` | 412 KB | `AppState` (22 fields), 114 commands, preview wiring, `invoke_handler` |
| `preview_pipeline.rs` | 125 KB | native preview frame render orchestration |
| `preview_sink.rs` | 35 KB | WebView2 live presentation bridge (`webview2-com` + `windows-core`, one audited `unsafe`) |
| `html_dom.rs` | 59 KB | hand-rolled HTML parser (`inner_text`, `parse_open_tag`, `first_block`, `all_blocks`, `all_tags`) — zero scraper dep |
| `media_providers.rs` | 45 KB | media frame providers for native preview |
| `media_search.rs` | 28 KB | Pexels normalization (`normalize_pexels_video`, `clamp_page_size`, `clean_query`) |
| `research.rs` | 18 KB | Makra JS extraction with strict bounds (see below) |
| `startup_probe.rs` | 11 KB | boot probes (`mark_global(IpcReady)`, `versions`) |
| `media_fetch.rs` | 8.3 KB | server-side download (https-only, public hosts, media types, 200 MiB cap) |
| `main.rs` | 188 B | binary entry |

**`AppState` (22 fields, `lib.rs:92-113`)** — the single authoritative host:

```
store: Mutex<Store>                        playback: Mutex<PlaybackEngine>
preview: Mutex<PreviewConfig>              audio: Mutex<PreviewAudioSink>
audio_sources: Mutex<Vec<AudioSourceReport>>  frame_cache: Mutex<FrameCache>
export: Mutex<ExportQueue>                 perf: PerfCounters
media: MediaProviderCache                  assets_base: Mutex<PathBuf>
blob_uploads: Mutex<HashMap<String, BlobUpload>>  preview_scheduler: FrameScheduler
preview_delivery: PreviewRing             preview_tap: LastFrameTap
preview_sink: Mutex<PreviewSinkSelector>   preview_snapshot: SnapshotCache
preview_generation: AtomicU64              preview_raster_scale_milli: AtomicU32
preview_sink_us_ema: AtomicU64             preview_waker: PreviewWaker
browser: Mutex<browser::runtime::BrowserRuntimeManager>
ai: ai::credentials::AiGatewayState
```

**Lifecycle & lock discipline:** commands are thin `Store::dispatch` wrappers (one `dispatch_content()` pattern, `lib.rs:946`). `playback` and `store` are **never held together** (acquire→compute→release). Startup probe: `startup_probe::mark_global(IpcReady)` on `octavius_ping`, `versions` (`shell` + `protocol`).

**Lifecycle commands:** `octavius_new_project` / `octavius_project_load` / `octavius_project_hydrate` (boot swap from `localStorage` JSON — loud on shape mismatch per Lock 7; clears `frame_cache`), `octavius_probe_media` (reports `kind` via `kind_for_extension` + `fps/sample_rate/channels/hash/size_bytes/mime`), `octavius_import_media` (transactional `ADD_MEDIA_ASSET`), `octavius_dispatch` (validates `changed_slices::is_transport_mirror` — transport mirrors never publish `octavius://project-changed` nor flush `FrameCache`), `octavius_drop_media` (`DropIntent` → lane resolution → `commit_external_drop` + `emit_project_changed`), `octavius_batch_{begin,end,cancel}`.

**Blob ingest (Phase 0):** `octavius_assets_init` points the shell at project-owned storage once per boot and repoints the provider cache; `octavius_ingest_blob_start/chunk/abort/finish` stage webview-side bytes (fresh File drops + legacy OPFS rows) in chunks so a whole video never crosses IPC as one payload. `octavius_ingest_blob_finish` moves staged bytes into project storage, probes and registers through the normal import path.

**Clipboard/keyframe/mask/shape:** `octavius_clipboard_copy/paste/cut`, `octavius_effect_copy/copy_all/paste`, `octavius_keyframe_{add,update,remove,move}`, `octavius_mask_{add,update,remove}`, `octavius_shape_add` (rejects non-Shape loudly), `octavius_undo/redo` + `octavius_undo_redo_state`, `octavius_get_project/media/runtime_status`, `octavius_store_revision`.

**Playback (Phase 6):** `transport_*` bodies on `AppState` (`play/pause/seek/step/stop/tick/set_rate/set_loop/get_transport/sync_from_store` mirroring `PlaybackEngine` → `Store` `SET_*`; `content_upper_ms` via `select_duration`, `content_fps` via `select_fps`), single-writer invariant `lib.rs:4539 transport_commands_never_leave_engine_and_store_disagreeing_on_playing`.

**Preview pipeline (Phases 2–4, 9, 11–13):** `preview_size_for_canvas()` letterbox-free sizing (`lib.rs:443` table 1920×1080→640×360, 1080×1920→360×640), `PreviewConfig {enabled,width,height}` with `MIN 16 / MAX 3840` + `PREVIEW_LONGEST_EDGE 640`, `is_render_relevant()` (`lib.rs:745 RENDER_SLICES = clips,tracks,sequences,transitions,effects,keyframesByClip,fonts,mediaAssets,background,globalGrading,project`), `FrameScheduler` (newest-wins publish), `PreviewRing` delivery, `SnapshotCache` (`Arc<Project>` + provider map reuse), `PreviewWaker` (parks clock while paused), `LastFrameTap`, `PreviewSinkSelector`, `FrameKey` cache `FrameCache` (cleared on content edits / hydrate / load), `PreviewFrame { transport, width, height, png_base64, skipped_sources }` (PNG+base64 for IPC, `skipped_sources` exposes false-green).

**Diagnostics commands (read-only, all added to make silent chains visible):** `octavius_preview_diagnostics` (native clip count + duration + blob-URL clip ids — explains "monitor stuck on waiting"), `octavius_audio_diagnose` (per-clip media resolution — explains silent sink), `octavius_preview_decode_diagnosis` (arms/discards streaming-decode stall counters, off by default), `octavius_cache_stats/clear/set_capacity/invalidate/tier`, `octavius_perf_snapshot`, `octavius_preview_readback` (clone newest DELIVERED frame as base64 RGBA8 for scopes/AI vision/eyedropper — `NO_DELIVERED_FRAME` rejection).

**Audio:** `octavius_audio_{load,play,pause,seek,set_volume,set_fade,playhead,is_active,diagnose,waveform_bytes}` — cpal sink (`audio-device` feature) or `NullSink`; `waveform_bytes` reads the native-stored file over IPC (≤32 MiB) instead of the asset-protocol `details.src` the protocol can refuse with 403.

**Export bridge (N13):** `octavius_export_start/status/cancel/clear` — queue a native export; progress on `octavius://export-progress`, outcome (exactly-once) on `octavius://export-done`; off-shell resolves `null` so the browser export path stays in charge.

**Media search / fetch (GATE 10):** `octavius_media_search(query,page_size,page,api_key)` — transient per-call BYOK, empty key falls back to keyless browser-first Pexels discovery; `octavius_media_fetch(url,file_name,source_page_url)` — server-side download (https-only, public hosts, media content-types, 200 MiB cap) committed through the shared import tail. Both precede the `/api/*` dev fallbacks.

**Web search / research (GATE 8 / A30):** `octavius_web_search(query,count)` — owned Chromium serves DDG primary + Bing fallback, no key, `SearchCards` tagged `untrusted-web-content`; `octavius_research_extract` — optional Makra JavaScript extraction against an explicit URL and bounded schema.

**Research bounds (`research.rs`):** `MAX_PAGE_SOURCE_BYTES = 500_000`, `MAX_PAGE_TEXT_BYTES = 100_000`, `MAX_RESULT_BYTES = 50_000`, `MAX_SCHEMA_FIELDS = 32`, `MAX_SCHEMA_DEPTH = 6`; `validate_schema` + `check_result_bytes` reject before extraction; `ExtractionMethod` enum.

**Media fetch bounds (`media_fetch.rs`):** `MAX_FETCH_BYTES = 200 * 1024 * 1024`; `validate_fetch_url` (public https only), `check_content_type` (media only), `check_content_length` (reject before bytes flow), `sanitize_filename`, `fetch_to_file`, `staging_path`.

**Browser (Agent X):** see [Browser Agent subsystem](#browser-agent-subsystem).

**AI Gateway:** see [AI Gateway subsystem](#agent-x-ai-subsystem).

**Tripwire:** `verify/bridge-wiring-gate.mjs:325` — every `invoke("octavius_*")` / `plugin:` / `octavius://` must be allow-listed — one surface per change (I.10.2). The allow-list carries **108 entries**, each with `reason` + `ledger` anchor + `contractTest` file that exists and references the surface.

**tauri.conf.json:** `devUrl: http://localhost:3000`, `frontendDist: ../../editor-ui/out`, `beforeDevCommand: pnpm --dir ../editor-ui dev`, `beforeBuildCommand: pnpm --dir ../editor-ui build:tauri && pnpm stage:tauri-runtime`, CSP with `asset:`/`ipc:`/`wss:`/`ws://localhost:3000`, `assetProtocol.enable: true` scoped to `$APPDATA/Octavius/**` + `$HOME/{Videos,Pictures,Music,Downloads}/**`, `bundle.resources: runtime-resources/ → resources/`, Windows offline WebView2 installer.

## Layer C — `rust/engine` (Native Editing Engine)

> `rust/engine/Cargo.toml:1-47` — workspace resolver 2, members `octavius-core`, `octavius-app`, `octavius-media`, `octavius-playback`. **NOTE (`Cargo.toml:9-16`):** the Slint window shell was retired — the Tauri shell in `apps/desktop` is the one native window; these crates are the backend library it borrows from. `rust/export` is **not** a member — reused via path deps (plan §4).

**`octavius-core`** — TS-exact domain:

- `model.rs:1-1359` — every type above with serde `rename_all=camelCase/kebab-case`, `skip_serializing_if` for TS-optional fields to byte-match `JSON.stringify`, `create_empty_project("Untitled") → 1080×1920 "Main" + paired V1/A1`, `transition_interval_ms()` (`model.rs:357-380`), `volume_percent()` (`details.volume` 100=unity).
- `commands.rs:889 set_workspace`, `effects_registry.rs` / `effects.rs` (46-entry parity), `reducer.rs:4639 store_local_commands_are_reducer_noops` (Copy/Cut/Paste are store-local no-ops for reducer), `history.rs` (120 cap natively), `changed_slices.rs:334` (`changed_slices()` returns over-approximated `Project` field names for `is_render_relevant` / `RENDER_SLICES`), `media/` probe/hash/thumb, `ripple_delete.rs` (`re_link_split_groups` at `ripple_delete.rs:1316`).

**`octavius-app`** — Stateful `Store` (`dispatch.rs:91 dispatch(&mut self, cmd: EditorCommand)->bool`) with history/batch/clipboard/undo-redo, `app_state.rs:168 default_workspace()="edit"`, `dispatch_transient()`, `changed_slices` logic shared with shell to keep `is_transport_mirror` consistent (`lib.rs:779`), `timeline_ops::DropIntent` + `commit_external_drop`, `persistence_ops` (bare JSON + legacy envelope), `export_manager` (`ExportJob` queue ownership — execution in `ner-runtime`), `media_ops` (`kind_for_extension`, `file_size_bytes`, `import_media_file`), `shell_bindings.rs:327 bind_shell()`, `preview_default.rs` (`default_preview_enabled()`).

**`octavius-media`** — `media_probe.rs:4 probe_file`, `media_hash.rs:6 sha256_of_file`, `source.rs:6 resolve_media_source`, `media_thumb::extract_thumbnail` (ffmpeg resolver divergence #5 closed).

**`octavius-playback`** — `PlaybackEngine` per-frame clock (separate lock from `Store`; mirrored via `SET_PLAYHEAD/SET_PLAYING/SET_PLAYBACK_RATE`), `scene.rs:21 render_monitor + evaluate_scene`, `frame_cache.rs:183 FrameCache` + `frame_cache.rs:L183 contains`, prediction, `PreviewAudioSink` (cpal `audio-device` or `NullSink`), `clamp_playback_rate`, `TransportState`.

**Engine integration tests** (`rust/engine/crates/*/tests/`): `octavius-app/tests/{bridge_wire_contract,drop_wire_contract,parity_replay}.rs`, `octavius-media/tests/probe_parity.rs`, `octavius-playback/tests/{export_parity,scene_parity}.rs`.

## Layer D — `rust/export` (Frozen Export Runtime)

> `rust/export/Cargo.toml:1-133` — resolver 2; tokio `full`, `tokio-tungstenite 0.24`, `wgpu 0.19`, `ffmpeg-next 6`, `symphonia 0.5 all`, `rubato 0.14`, `axum 0.7 multipart`, `reqwest 0.12 blocking`, `mp4 0.14`, `ab_glyph 0.2`, `image 0.25`, `rayon 1.10`, `parking_lot 0.12`, `sha2 0.10`, `uuid >=1.10 <1.12 v4`, `tempfile >=3.10 <3.15`, `clap 4 derive`, `num-rational 0.4`.

**17 member crates:**

| Crate | Role | Key symbols |
|---|---|---|
| `protocol` | wire types | `snapshot::ExportSnapshot` (`version:2`, `evaluator_version:1`, `scene_revision:1`, `fps`, `width`, `height`, `duration_ms`, `total_frames`, `background`, `tracks`, `clips`, `transitions`, `keyframes_by_clip`, `fonts`, `global_grading`), `messages::ConnectorPackageSubmit` + `ConnectorBakeSubmit { bake_settings: {bake_id,width,height,fps,window_ms,handles,alpha,codec:ProRes4444} }` |
| `snapshot` | project→snapshot | `project_state.rs:46 from_snapshot`, `validate.rs:19 validate_snapshot` |
| `capabilities` | feature detection | capability registry |
| `evaluation` | clip/grading/effect eval | `lib.rs:42 evaluate()`, `grading.rs:193 parse_global_grading`, `types.rs:318 EffectParams` / `629 from_browser`, `text_renderer.rs:39`, `canonical.rs`, `word_resolve.rs`, `typography_eval.rs`, `transition_eval.rs`, `clip_eval.rs`, `transition_catalog.rs` |
| `renderer` | CPU compositing | `lib.rs:39 new`, `lib.rs:41 split`, `lib.rs:1434 apply_effects` (per-effect `match` with `color_matrix` + `masks`, checksum before/after on representative frames), `pipeline.rs:28 with_backend`, `apply_transition_pixel`, `build_font_store` / `used_families_for` |
| `gpu` | wgpu compute | `texture.rs:167 format` (**444 inbound — top hotspot**), `executor.rs:507 execute` + `new`, `shaders.rs` |
| `decoder` | frame providers | `lib.rs:22 new`, `lib.rs:85 kill_child_tree` (Windows `taskkill /PID /T /F`), `streaming.rs:151 StreamingVideoProvider` (frame cache + stall diagnosis), ffprobe/ffmpeg resolver |
| `encoder` | video encode | ffmpeg-next / wgpu encode |
| `audio` | DSP + mixdown | `automation.rs:367 collect` (**351 inbound**), `dsp.rs:260 lowpass`, `render_audio`, rack pipeline, `symphonia` decode + `rubato` resample |
| `muxer` | container | `lib.rs:10 mux`, `mp4 0.14`, `find_ffmpeg` |
| `effects` | color_matrix | `lib.rs:4 new`, `color_matrix.rs` (`apply_brightness`, `apply_hue_rotate`) |
| `preflight` | validation | `lib.rs:21 with_default_registry`, `validators.rs:38 warn` |
| `render-graph` | DAG build | `builder.rs:32 build`, `validate.rs:13 validate`, `types.rs:9 node_id`, `cache.rs:202 test_structure_check` |
| `forensic` | provenance | `lib.rs:53 glyph_level_enabled`, `property_trace.rs:12 store`, `validators.rs:42 warn` |
| `runtime` | orchestration | `pipeline.rs:41 PipelineInput {job_id,snapshot,state,settings,assets_dir,output_path}`, `bake_job.rs:72 bake_inner` (real `render_bake_to_prores` → fallback `lavfi color=black@0 + prores_ks 4444 yuva444p10le`, verification with `ffprobe`), `package_job.rs:59 package_inner` (sha256 assets → zip `format!("{}.zip", sanitize_package_name())`), WebSocket server + session + HTTP file serving (`axum`, exports at `127.0.0.1:{port}/exports/`), `export_diag.rs` |
| `tests` | integration | 23 suites incl. `bake_generates_prores_mov_with_correct_structure` (needs ffmpeg/ffprobe), `canonical_parity_test`, `transition_parity_18`, `feature_coverage_test`, `end_to_end_test`, `representation_audit_test` |

**Excluded:** `crates/bootstrap` (health/launcher: `health.rs:2 check_connection`, `launcher.rs:2 is_process_alive`, `read_service_json`).

**`rust/export/sdk/`** — TS client: `runtime-client.ts` (`handleMessage`), `package.json`.

**Native export flow:** `ExportManager` (queue, single-flight, EventSink progress, cooperative cancellation) → `snapshot::from_snapshot(project)` → `PipelineInput` → `runtime` orchestrates: `evaluation` → `render-graph` build+validate → `renderer`+`gpu` (CPU→wgpu via `with_backend`) → `decoder` frame providers → `encoder` → `audio` mixdown → `muxer` mp4 → temp `native-export/{job}.mp4` → served at `http://127.0.0.1:{port}/exports/{job}.mp4`.

## Sidecar 1 — `connector/` (NLE Interchange)

> `connector/src/index.ts:15-53` — standalone public API `classify`, `buildPackage`, `buildBakeGroups`, `buildXmeml`, `buildSrt`, `buildManifest`, `buildMediaMap`, `buildPrunedSnapshot`.

**Structure:** `src/classifier/{classifier.ts, bake-groups.ts, rules.ts}`, `src/package/{package-builder.ts, media-map.ts, media-naming.ts, bake-helpers.ts}`, `src/writers/{xmeml-writer.ts, manifest-writer.ts, srt-writer.ts}`, `src/types/{manifest.ts, snapshot.ts, transfer-plan.ts}`, `src/utils/{time.ts, validation.ts, xml.ts}`, `fixtures/{premiere-reference.xml, resolve-reference.xml}`, 6 test suites (`classifier`, `manifest`, `compatibility-matrix`, `bake-helpers`, `xmeml`, `m1-gate`).

- **Classifier `classifier/classifier.ts`** — evaluates each clip/transition against `destination: "premiere"|"resolve"` registry: decisions `native | translate | baked | manual` with `confidence` and `TransferWarning[]`. Bake candidates carry `bakeType: CLIP_BAKE|TRANSITION_BAKE|OVERLAY_BAKE|FULL_COMPOSITE_BAKE`.
- **Bake groups `classifier/bake-groups.ts:26 buildBakeGroups`** — sorts by `windowMs`, merges overlapping windows (two-pass stable merge), resolves `FULL_COMPOSITE > OVERLAY > TRANSITION > CLIP`, emits `R-001, R-002…` with `windowMs:[number,number]`, `clipIds/transitionIds`, `alpha`, `handles`.
- **Writers** — `writers/xmeml-writer.ts:4 buildXmeml` (FCP7 XML `sequence`/`track`/`clipitem` with `msToFrames` via `utils/time.ts:4`, `escapeXml`), `writers/manifest-writer.ts:2 buildManifest` (`ConnectorManifest { connector, timeline, media:ManifestMediaEntry[], bakes:ManifestBakeEntry[], objects, text, warnings, summary{native,translate,baked,manual}, imports, exports }`), `writers/srt-writer.ts`.
- **Package `package/package-builder.ts:3 buildPackage`** + runtime mirror `rust/export/crates/runtime/package_job.rs:59` + `media-map.ts:2 buildMediaMap` + `media-naming.ts:3 sanitizeFilename` → zip `{packageRoot}/project.xml + captions.srt + manifest.json + media/{hash} + baked/R-*.mov`, media entries `runtime://sha256:abc...`, download URLs `http://127.0.0.1:{port}/exports/{file}`.
- **Browser adapter `apps/editor-ui/src/features/editor/interchange/adapter.ts:75 runConnectorExport`** — optionally stages `blob:→runtime://sha256` via `runtime-client:stageConnectorAssets`, submits per-group pruned snapshots as `connector_bake_submit` (`adapter.ts:120-150` pruned snapshot + `PREVIEW` sizing), `connector/buildPrunedSnapshot`, runtime `bake_inner` → real Prores or lavfi fallback.

## Sidecar 2 — `power-word-detection/` (AI Caption Pipeline)

> `power-word-detection/caption_engine/main.py:31 run_pipeline` — **15-step deterministic pipeline**, decoupled transcription / alignment.

**Structure:** `caption_engine/` (24 modules: `main`, `audio`, `quality_estimator`, `transcriber`, `lang_detector`, `preprocessor`, `llm_judge`, `lm_check`, `dual_scorer`, `confidence`, `chunk_merger`, `sentence_splitter`, `aligner`, `alignment_models`, `alignment_validator`, `drift_clamp`, `renderer`, `power_detector`, `normalizer`, `cache`, `retry`, `logger`, `config`), `backend/` (`main.py`, `api/jobs.py`, `api/health.py`, `database.py`, `models.py`, `pipeline_runner.py`, `progress.py`), `frontend/` (**Next.js 14.2.29 + React 18 + Tailwind 3 + zustand** — `src/app/{layout,page}.tsx`, `src/components/{UploadScreen,ProcessingScreen,ResultsScreen,VerticalPreviewPage}.tsx` + `preview/{CaptionRenderer,PlaybackController,PreviewHeader,TemplateGallery,VerticalPreviewFrame}.tsx`, `src/lib/{api,templates,template-utils,types,utils}.ts`, `src/store/previewStore.ts`), `tests/test_power_detector.py`, `start.bat`, `requirements.txt`, `.env.template`.

> **Correction vs prior README:** there is **no `web_ui/` directory** and `frontend/` is **Next.js**, not Vite+React.

**Flow `caption_engine/main.py:31-265` + `backend/pipeline_runner.py:57 run_pipeline_sync`:**

`Video → FFmpeg .wav (audio.py) → librosa measure_audio_quality (SNR via HPSS + speech_rate via onset) → adaptive_thresholds → overlap_chunk (normal 30s/2s overlap, strict 15s/3s when snr<10) → per-chunk apply_fade → transcribe_chunk_with_retry (Groq whisper-large-v3) → detect_language (Unicode) / override target_lang en|hi|hinglish → remove_fillers → refine_transcript (Groq llama-3.3-70b temp 0.1) → hallucination_guard (word-count drift + n-grams) → confidence gating → dual_scorer (0.60*semantic similarity (paraphrase-multilingual-MiniLM-L12-v2) + 0.40*keyword_retention, LM pre-check >0.9 shortcut) → chunk merge dedup → sentence_splitter (max 10 words) → WhisperX forced alignment wav2vec2 (EN WAV2VEC2_ASR_BASE_960H, Hindi/Bengali theainerd/Wav2Vec2-large-xlsr-hindi → words:{word,start,end,score}) → drift_clamp (0.02 s gap) → alignment_validator (avg>=0.65 && lowRatio<=30%) → renderer → word-level SRT+VTT (each word one entry)`. **Progress fan-out:** `pipeline_runner.py:57` sync wrapper bridges async `manager.broadcast_progress(job_id,status,percent,details)` (WebSocket) + `update_job_status` (aiosqlite). `power_detector.detect_power_words` surfaces power words.

**Backend `backend/`:** FastAPI `main.py`, `api/jobs.py` (CRUD + WebSocket), `api/health.py`, `database.py` (SQLite `aiosqlite`), `models.py`, `progress.py` (manager), `pipeline_runner.py` thread bridge.

## Sidecar 3 — `services/browser-agent-runtime/` (Browser Agent)

> `services/browser-agent-runtime/package.json` — `@octavius/browser-agent-runtime`, `type: module`, **zero runtime dependencies**, Node ≥ 22. `src/index.mjs` is a JSON-RPC worker over stdio; the Tauri shell (`apps/desktop/src-tauri/src/browser/runtime.rs`) spawns `node.exe` from `runtime-resources/` and speaks the protocol over pipes.

**Structure (34 source files + 26 test files):**

```
src/
├── index.mjs (17.5 KB)   # worker entry: handle(request) dispatch, respond/fail, safeObservation
├── adapter.mjs (50 KB)   # CDP adapter: #tab, observe (13 inbound refs), connect/disconnect
├── observe.mjs           # observation entry
├── cdp/                  # transport.mjs (WebSocket CDP), targets.mjs (target discovery)
├── perception/           # index.mjs (20.9 KB orchestrator), ax.mjs (a11y tree), normalize.mjs,
│                         #   classify.mjs, diff.mjs, dom.mjs, entities.mjs, geometry.mjs,
│                         #   links.mjs, page-model.mjs, page-types.mjs, refs.mjs, relations.mjs,
│                         #   source.mjs, text.mjs, actions.mjs, auth.mjs
│   └── extractors/       # generic.mjs, media.mjs, pexels.mjs, search.mjs, index.mjs
├── actions/              # act.mjs (19.5 KB), forms.mjs (16.6 KB), verify.mjs, resolve.mjs,
│                         #   settle.mjs (8.6 KB), drag.mjs
└── session/research.mjs  # research session (14 KB)
```

**Protocol v1.2** (`src/browser/protocol.rs` + `src/index.mjs` handle dispatch) — `hello` / `roundtrip` handshake, then command tags:

| Domain | Commands |
|---|---|
| session | `session.open` `session.close` `session.pause` `session.resume` `session.status` `session.take_control` |
| tab | `tab.create` `tab.close` `tab.list` `tab.switch` |
| page | `page.navigate` `page.back` `page.forward` `page.reload` `page.observe` `page.perceive` `page.links` `page.source` |
| input | `input.click` `input.doubleClick` `input.hover` `input.type` `input.keyboard` `input.press` `input.select` `input.scroll` `input.drag` `input.upload` `input.check` `input.radio` `input.act` `input.setDate` `input.slider` |
| download | `download.request` `download.status` |

**Invariants (enforced by tests):** every documented command deserializes; every ref-taking mutating command requires a page state (`page_state_id`); the two tag lists (ref-taking vs not) are disjoint and cover every variant; `act_kind` serialises in camelCase and maps to its tag; the `ref` field is wire-named `ref`; `v1.2` adds twelve tags.

**Perception model** — `perception/index.mjs` builds a `PageModel` with `trust: "untrusted-web-content"` tagging, per-tab budget, `elements[]` with `ref`s, `relevant_text`, `delta {added, removed, textChanged}`, `changed_since_previous_state`. `safeObservation()` (`index.mjs:116-133`) returns a fully-shaped empty observation when the adapter is disconnected (no throw path).

**Action pipeline** — `actions/act.mjs` (chord policy, click/type/drag), `actions/forms.mjs` (select/checkbox/radio/date/slider/upload), `actions/settle.mjs` (wait for settle), `actions/verify.mjs` (post-action verification evidence), `actions/resolve.mjs` (ref resolution), `actions/drag.mjs` (two-ref drag). Mutation checks (`test/mutation-check.mjs`, `chord-policy-mutation.mjs`, `upload-policy-mutation.mjs`) prove the worker never mutates outside policy.

**Test harness** — `test/harness.mjs` provides `createFakeCdp` + `FakeWebSocket` so the whole perception/action stack runs against a fake CDP with no real browser; `test/fixtures/site/` is a local fixture site (login, search, forms, interactive, captcha frames, item pages).

**Staging / drift guard** — `apps/desktop/scripts/stage-tauri-runtime.mjs`:
1. `findRuntimeDrift()` sha256-compares `services/browser-agent-runtime/src` against the staged `src-tauri/runtime-resources/browser-agent-runtime/src` (both directions — missing + orphaned files are drift).
2. `OCTAVIUS_REQUIRE_RUNTIME_SYNC=1` makes any drift a **hard build failure** (a release must never ship a worker that differs from the source it was tested against).
3. Re-stages surgically — only `browser-agent-runtime`, `node.exe`, `chromium.manifest.json` are replaced; the downloaded `chromium/` cache (~350 MB) is a *convenience* and is never deleted, so removing it cannot destroy the staged browser.
4. Copies `resources/` → `target/release/resources/` (no-bundle path).

**Chromium** — `apps/desktop/scripts/fetch-chromium.mjs` downloads the owned Chromium into `chromium/`; until it runs the browser reports `BROWSER_RUNTIME_UNAVAILABLE`.

**Rust manager** — `apps/desktop/src-tauri/src/browser/runtime.rs` (90 KB): `BrowserRuntimeManager` spawns the worker (`spawn(script)`), `request(value)` with `WORKER_REQUEST_TIMEOUT_MS = 30_000`, `DIAGNOSTICS_LIMIT = 200`, `MAX_SCROLL_DELTA = 2000.0`; `BrowserObservation` / `BrowserStatus`; `REF_TAKING_ACTIONS`, `OWNERSHIP_LOCKOUT_ACTIONS`, `CURSOR_ACTIONS` (`input.click`, `input.act`, `input.doubleClick`, `input.hover`) with `CURSOR_STEPS = 12` × `CURSOR_STEP_DELAY_MS = 8` for a visible OS pointer move (`cursor.rs` 43 KB); `AuthorizationBinding` + `consume_authorization` / `authorize` (one-time native capabilities bound to session + page state); `research_budget.rs` (24 KB), `upload_policy.rs` (21 KB), `chord_policy.rs` (18 KB), `window_state.rs` (37 KB), `policy.rs` (25 KB), `model.rs` (26 KB), `cache.rs`, `path_policy.rs`, `downloads.rs`, `session.rs`, `chromium.rs` (11.6 KB).

## Agent X AI Subsystem

The AI agent is a **two-half** system: a Rust gateway (transport + credential vault) in `apps/desktop/src-tauri/src/ai/` and a webview control plane (capability planner + tool catalog + chat) in `apps/editor-ui/src/features/editor/ai/`. **The API key never leaves Rust.**

### Rust gateway — `apps/desktop/src-tauri/src/ai/`

| File | Size | Role |
|---|---|---|
| `gateway.rs` | 74 KB | request validation, chat body, retry/backoff, SSE streaming, 2-turn agent probe |
| `credentials.rs` | 32 KB | OS credential vault + session credential store |
| `streaming.rs` | 27 KB | SSE frame parsing → `GatewayEvent` |
| `security.rs` | 9.5 KB | secret redaction + provider URL validation |
| `providers.rs` | 8.3 KB | provider presets + endpoint resolution + capability flags |
| `trace.rs` | 7.3 KB | structured `ai-trace.log` (see below) |
| `mod.rs` | 109 B | module root |

**Credential vault (`credentials.rs`):**

- `SERVICE_NAME = "studio.octavius.editor"`, `LLM_ACTIVE_META = "llm/active"`.
- `CredentialStore` holds a **session** credential (in-memory `Zeroizing<String>`) and a **persisted** credential (OS vault via `keyring 3` with `windows-native` → Windows Credential Manager / DPAPI; without `windows-native` it silently falls back to a per-entry in-memory mock — set succeeds, cross-entry get ⇒ `NoEntry`).
- `AiStatus { connected, provider, model, persisted }` — never carries key material.
- `configure(provider, model, key, persist)` — write-only; the key travels one way into the vault. Empty provider/key rejected. Empty key + `persist` promotes the session credential.
- `activate_provider(provider, model)` — P0-C vault-authoritative switch: promotes an already-stored OS credential into the session slot without retyping the key. Unknown provider or missing entry ⇒ `AI_PROVIDER_CREDENTIAL_REQUIRED`; UI state must not change.
- `activate` persists a marker (`llm/active`) so a restart keeps the active provider/model **without loading the secret**; a session-only credential leaves no marker.
- `service_set / service_secret_for / service_clear` — a **separate namespace** (`service_account(name)`) from LLM credentials (`llm_account(provider)`).
- `AiGatewayState { vault, … }`, `PENDING_CANCEL_TTL = 300 s` (pre-registration cancel parking).
- `clear(wipe_vault)` — drops the session credential; `wipe_vault=true` also removes the OS entry.

**Security (`security.rs`):** `redact_secrets` scans for `SECRET_PREFIXES = ["sk-", "pk-", "rk-", "org-", "AI-", "api-"]` with sufficient length, bearer tokens, and case-insensitive query keys; `MAX_BODY_BYTES = 8 MiB`; `validate_provider_url` blocks bad schemes and embedded credentials. Redaction survives multibyte characters and never panics on dense unicode.

**Providers (`providers.rs`):** `PRESETS: &[ProviderPreset]` (fixed URLs; a preset override must match exactly), `resolve_endpoint(provider_id, base_url) → ResolvedEndpoint`, `normalize_base`, `capabilities_for(provider_id) → ProviderCapabilities` (streaming / tool-calling / vision flags that drive `stream_options`).

**Gateway request/response (`gateway.rs`):**

- `LlmRequest { provider_id, model, messages, tools?, base_url?, headers?, stream, stream_options? }`, `LlmUsage { input_tokens, output_tokens }`, `LlmResponse`, `ConnectionTest { ok, category, rate_limited }`.
- `validate_request` (empty model/messages rejected; oversized tool payloads rejected with a byte breakdown), `chat_body(request, stream)`.
- `categorize(status, message) → (retryable, category, rate_limited)`; `error_message`; `error_code_of` extracts a structured code prefix.
- **Retry policy** (`retry_decision`, `send_with_retry`, `backoff`, `sleep_or_cancelled`): `MAX_SLEEP = 60 s`; `parse_retry_after_secs` honors `Retry-After` (seconds only) with a cap; rate-limit retries twice then gives up; gateway errors and network get one retry; client errors (4xx) **never** retry; post-stream timeout never retries. `sleep_or_cancelled` honors a cooperative `Arc<AtomicBool>` cancel.
- `StreamFault { code, status, retry_after_secs }`, `first_transport_error(events)` (falls back to a message prefix), `RETRY_MARKER = "__RETRY__"` injected as a synthetic event so a retried stream is distinguishable.

**Streaming (`octavius_ai_stream`, `stream_into_sink`):** the caller generates a `stream_id` that is **registered before the first byte** so `octavius_ai_cancel` is valid immediately. Events flow over a Tauri `Channel<GatewayEvent>`; the channel is always disposed on terminal event, error, or cancel. `StreamStats` tracks tokens/latency. `octavius_ai_cancel(stream_id)` sets the cancellation flag — the in-flight task emits `ACTION_CANCELLED` and the channel is disposed; unknown ids return `false` (no-op, never an error).

**2-turn agent probe (`octavius_ai_stream_probe`, `gateway_agent_probe`):** P0-B proof that the provider can run the *real agent contract* server-side — not just reachability. Runs streaming + tool-call emission + side-effect-free `ping` tool execution + tool-result round-trip + final text, and returns a per-step `ProbeReport { steps: ProbeSteps, … }` with `ping_tool_schema`, `find_ping_call`, `execute_ping` (echoes `v` as `pong`, rejects non-JSON), `turn2_messages` (links a result to the observed call id), `missing_id_is_synthesized_deterministically`, `pre_registration_cancel_is_parked_then_consumed`. Backs the settings "agent-path probe".

**Non-streaming** `octavius_ai_generate` — the OpenAI-compatible body is forwarded verbatim and the vault attaches bearer auth server-side. Serves the V3 adapter's `doGenerate`.

**Discovery / test:** `octavius_ai_discover(provider_id, base_url)` — vault-authenticated `/models` listing (model ids only; auth failures surface as categorized `AI_AUTH` errors without exposing the key). Replaces a deleted browser-side discovery that carried the key in fetch headers. `octavius_ai_test(provider_id, base_url, model)` — vault-authenticated minimal inference probe (single-word OK) backing Test Connection; returns `ok/category/rate_limited` so the UI distinguishes auth vs rate-limit vs model errors.

**Trace (`trace.rs`):** `ai-trace.log`, `MAX_BYTES = 8 MiB` ring, `LOCK` (a `OnceLock<Mutex<()>>` — the file's `lock` fn is the repo's #3 hotspot at 286 inbound refs), `PATH` (`OnceLock<Option<PathBuf>>`), `iso_utc(epoch_ms)`, `one_line` (newlines cannot forge extra records), `append`, `emit(layer, level, event, detail)`, `ai_trace(event, detail)`, `ai_debug_log(label, body)`, `ai_trace_from_webview(event, detail)`, `ai_trace_path()`. **Secrets are redacted before write** (`redact_secrets_for_test` proves it); the trace never panics and always writes a record.

> Why `octavius_ai_trace` exists: the half of a run that decides whether the provider is ever reached — planner mode, tool payload size, the two-turn readiness probe, per-step token usage — executes entirely in the webview, where native-only logging cannot observe it, and the previous sink (`println!`) is discarded by a console-less Windows GUI process. Fire-and-forget, never awaited on a request path; writes only `k=v` shape data, never message text or key material.

### Webview control plane — `apps/editor-ui/src/features/editor/ai/`

**Gateway client (`gateway/gateway-client.ts`):** `GatewayEvent` union — `text_delta`, `reasoning` (live thinking from reasoning-first models; never part of the answer), `tool_call_delta {index, id?, name?, arguments}`, `usage {input_tokens, output_tokens}`, `error {message, code?, status?, retry_after_secs?}`, `done {finish_reason}`, `unknown {rawType, keys[]}` (locally produced by `registerChannel` normalization when the IPC payload has no known `type` — the raw shape is captured as metadata only, discriminator string + top-level keys, values never retained, so the next `AI_EMPTY_RESPONSE` names the dropped shape; never terminal, never progress). `GatewayTransport` abstraction (`invoke<T>(command, args)` + `registerChannel(onEvent)`) with a `nativeTransport` default; off-shell (web build, unit tests) resolves `null`. `gatewayStream` arms a **grace timer** (`__setGraceTimingsForTests`, `settle`, `armGraceTimer`, `tick`) so a stalled stream settles instead of hanging.

**Gateway model (`gateway/gateway-model.ts`, 35 KB):** typed request/response/model metadata mirroring of the Rust shapes.

**Capability taxonomy** — three layers:

1. **`capability-map.ts` (64 KB) — 176 capabilities**, each `{ id, category, status, approval, destructive, nl, resolver }`. Category distribution: `research 40`, `clip 21`, `effect 18`, `grading 13`, `read 12`, `keyframe 8`, `transport 8`, `project 8`, `media 7`, `marker 6`, `track 6`, `text 6`, `sequence 4`, `help 4`, `selection 3`, `transition 3`, `motion 3`, `caption 2`, `view 2`, `render 2`.
2. **`tool-catalog.ts` — 32 capability families** (the taxonomy the control plane reasons in): `project_read`, `project_validate`, `visual_inspection`, `clip_edit`, `timeline_edit`, `track_edit`, `transform`, `keyframe`, `color`, `mask`, `text`, `audio`, `effect`, `transition`, `marker`, `selection`, `transport`, `view`, `web_search`, `media_search`, `browser`, `extraction`, `transcription`, `captions`, `render`, `export`, `media_library`, `sequence`, `motion`, `skills`, `help`, `agent_meta`. Every registry tool is assigned to ≥1 family (unless `CATALOG_EXCLUDED` — `save_project`/`new_project`/`open_project` are ui-only). Derives per-tool flags: `readOnly`, `mutatesEditor`, `mutatesBrowser`, `approval`, `browserRelated`, `mediaRelated`, `requiresVision`, `requiresToolCalling`, `abortable`, `nl`.
3. **`tool-profiles.ts` — 17 generated profiles** (GATE 6, locked plan §9): `editor_core`, `web`, `deep_browser`, `media`, `extract`, `caption`, `export`, `keyframe`, `color`, `mask`, `audio`, `media_library`, `vision`, `sequence`, `motion`, `render`, `help`. `PROFILE_FAMILIES` maps a profile → families; `TOOL_PROFILES` is generated from the catalog (the audited "162 registry / 45 reachable / 117 stripped" condition is structurally impossible — adding a tool to the registry puts it in a family, and every family belongs to a profile). Browser-flagged tools are dropped from every profile except `deep_browser`/`extract`, so a plain edit request never receives a browser tool it cannot meaningfully call.

**Registry (`tools/registry.ts`):** `buildEditorTools() → ToolSet` — **162 registry tools**. 30+ tool modules: `agent-tools`, `ai-tools`, `animation-tools`, `approval-describe`, `approval-policy`, `audio-tools` (17.8 KB), `browser-tools` (28.4 KB), `capability-planner` (22.5 KB), `caption-tools`, `clip-ops-tools`, `control-tools`, `effects-tools`, `export-tools`, `help-tools`, `keyframe-tools` (19.4 KB), `lumetri-tools` (16.8 KB), `marker-tools`, `mask-tools`, `media-search-tools` (18.5 KB), `media-tools`, `motion-graphics-tools`, `placement`, `preconditions`, `project-ops-tools`, `project-tools`, `render-tools`, `research-tools`, `resolve`, `run-tool`, `semantic-resolve`, `sequence-tools`, `silence-modes`, `skill-tools`, `style-tools`, `text-tools`, `timeline-tools`, `tool-catalog`, `tool-profiles`, `track-tools`, `transform-tools`, `transition-tools`, `verification`, `view-tools`, `visual-tools`, `web-search-tools`.

**Capability planner (`tools/capability-planner.ts`):** `Capability = "edit" | "web" | "deep_browser" | "media" | "extract" | "caption" | "export" | "keyframe" | "color" | "mask" | "audio" | "media_library" | "vision" | "sequence" | "motion" | "render" | "help"`. `planCapabilities(text, slash) → Plan`, `slashPlan(slash)`, `planActiveTools`, `planRequest(text, slash, attached, opts) → Plan & { activeTools }`, `composeToolNames(profiles)`, `withCarrier` (interim deep_browser carrier), `finalize`, `mediaScore`, `browserWorthyResearch`, `grantBrowserForMedia`, `isTrivialIntent`, `isActionableRequest`, `noToolsNotice`, `extractPlanningText`. The planner decides **which profile(s)** a request needs, so the LLM only ever sees the tools for the job.

**Agent run state machine (`runtime/agent-run.ts`):** `AgentRunState = "planning" | "streaming" | "tool-executing" | "awaiting-approval" | "awaiting-clarification" | "awaiting-selection" | "awaiting-user-auth" | "verifying" | "done" | "cancelled"`. `AgentRun`, `beginRun` (returns `{runId, generation}`), `cancelRun(reason)`, `onTransition(runId, to)`, `isCurrentRun`, `getRunTelemetry`, `getCancelReason`, `useAgentRunState()` (React), `__resetAgentRunForTests`. A parameter decision the agent must not invent (mode, language, …) keeps the run live in `awaiting-clarification` so the next user message resumes the same task.

**Runtime modules:** `agent-tasks.ts` (24 KB), `pending-tasks.ts`, `task-context.ts`, `context-plan.ts`, `context-digest.ts`, `capability-grant.ts`, `frame-capture.ts`, `model-capabilities.ts`, `agent-readiness.ts`, `usage-store.ts`, `ai-trace.ts` (webview half of the trace — `octavius_ai_trace`), `agent-readiness`.

**Chat / UI:** `hooks/use-agent-chat.ts` (25.6 KB), `ui/ai-panel.tsx` (36.9 KB), `ui/ai-input.tsx` (21 KB), `ui/ai-settings-dialog.tsx` (27.5 KB), `ui/ai-model-menu.tsx`, `ui/model-selection.tsx`, `ui/agent-icons.tsx`, `ui/agent-busy.ts`, `ui/cancel-parts.ts`, `ui/message-mapper.ts`, `ui/tool-approval-card.tsx`, `ui/web-search-panel.tsx`, `store/ai-store.ts`, `security/credentials.ts`, `skills/skills-store.ts`, `slash-commands.ts` (18 KB), `provider-registry.ts` (13.7 KB), `types.ts`, `transport.ts`, `model-client.ts`, `index.ts`, `export-bridge.ts`, `file-picker-bridge.ts`, `utils/transcribe.ts`.

**Provider registry (`provider-registry.ts`):** the webview-side list of providers (ids, labels, default base URLs) shown in the settings/model pickers; the authoritative endpoint resolution lives in Rust (`providers.rs`).

**AI store (`store/ai-store.ts`):** holds the returned `AiStatus` only — never key material. `submitKey` → `gatewayConfigure`; `forgetKey` → `gatewayClear`; provider switch → `gatewayActivateProvider`.

## Browser Agent Subsystem

The browser agent gives Agent X a **visible, real browser** — not a headless one — so a user can watch the agent search, navigate, log in, and pull media. It spans three layers:

```
  BrowserAgentWindow (React panel)          apps/editor-ui/src/features/browser-agent/
    │  browserService.{status,perceive,act,listen,run}
    │  invoke("octavius_browser_*")  /  listen("octavius://browser-event")
    ▼
  BrowserRuntimeManager (Rust)              apps/desktop/src-tauri/src/browser/
    │  spawn(node.exe) → stdio JSON-RPC (protocol v1.2)
    │  authorize / consume_authorization (one-time capabilities)
    │  cursor.rs: visible OS pointer move (12 steps × 8 ms) for click/act/doubleClick/hover
    ▼
  browser-agent-runtime worker (Node)       services/browser-agent-runtime/src/
    │  adapter.mjs → cdp/transport.mjs (WebSocket) → cdp/targets.mjs
    ▼
  Owned Chromium / Edge (visible window)    runtime-resources/chromium/
```

**Rust surface (`apps/desktop/src-tauri/src/browser/`)** — 16 files, `runtime.rs` (90 KB) the hub. Commands (18 `octavius_browser_*` + 5 window):

- `octavius_browser_status` — status incl. `observation` and `running`.
- `octavius_browser_open` — starts the controlled visible Chromium/Edge session and its isolated CDP worker.
- `octavius_browser_close` — closes the browser session without affecting the editor process.
- `octavius_browser_command` — routes constrained navigation, observation, interaction, ownership, and download commands to the worker (untyped passthrough).
- `octavius_browser_perceive` — **typed** perception surface: returns a `PageModel` Rust has already validated, including the `trust` tag and per-tab budget, so the panel cannot be handed a model the worker never checked. Kept separate from `octavius_browser_command` because the untyped passthrough silently drops those fields.
- `octavius_browser_act` — **typed** action surface: returns a `BrowserCommandResult` carrying the verification evidence for what the action actually did, plus a cursor report distinguishing a visible OS pointer move from a CDP fallback. A caller that cannot see that difference will describe a fallback as an interaction the user watched.
- `octavius_browser_stop` — stops the current action while preserving the visible browser session.
- `octavius_browser_authorize` — issues one-time native authorization capabilities bound to the current browser session and page state.
- `octavius_browser_list_sessions`, `octavius_browser_clear_session` (clears the session + pending authorizations).
- `octavius_browser_import_download` — imports a validated browser download into the authoritative native media store.
- `octavius_browser_add_to_timeline` — imports and places a browser download through native drop semantics as one revision-aware transaction.
- `octavius_browser_diagnostics` — worker stderr snapshot + diagnostics ring.
- `octavius_browser_window_{set_bounds,minimize,maximize,close,front}` — Rust/Tauri single-writer control of the visible native browser window (bounds, lifecycle, z-order).

**React panel (`browser-agent-window.tsx:44-606`):** `BrowserAgentWindow()` holds `status`, `model` (`PageModel`), `tabs`, `address`, `typeText`, `selectedRef`, `intent` (`PerceptionIntent`), `error`, `busy`, `minimized`, `hidden`, `cursor` (`"os" | "cdp-fallback" | null` until the first action reports one), and an `activity` feed. `perceive(nextIntent)` calls `browserService.perceive({level: 2, intent})`; `run(message, operation)` pushes a user activity entry, executes the operation, and folds any `observation` back into status. Boot: `browserService.status()` then best-effort `perceive()` (a failed first perceive leaves the panel showing the legacy observation rather than nothing), and `browserService.listen(observation)` updates status + address live.

**Supporting modules:** `browser-agent-client.ts` (20.4 KB — the `invoke`/`listen` client), `activity-feed.ts`, `browser-context.ts`, `grouping.ts` (groups page elements), `ownership.ts` (ownership/lockout state), `perception-projection.ts` (projects a `PageModel` for display), `types.ts` (18.3 KB), `index.ts`.

**Research session (`session/research.mjs`, 14 KB):** a multi-step research flow over the same worker — open, search, navigate, perceive, extract — used by the `research_extract` tool and `web_search` grounding.

**Media extractors (`perception/extractors/`):** `generic.mjs`, `media.mjs`, `pexels.mjs` (Pexels video normalization), `search.mjs` (search-result cards), `index.mjs`. These let Agent X pull stock media and page media into the editor through `octavius_browser_import_download` / `octavius_media_fetch`.

## Data & Control Flow Diagrams

### 1. Authoritative state

Exactly one of `apps/editor-ui` `EngineStore` (web) **or** `apps/desktop` `AppState.store: Store` (desktop) writes the project at a time.

```
  WEB (authoritative = EngineStore)                DESKTOP (authoritative = AppState.store)
  ──────────────────────────────                  ──────────────────────────────────────────
  Component → useEngineDispatch()                React → invoke("octavius_dispatch", {command})
    → EditorCommand                                → AppState.dispatch_content()
    → engineStore.dispatch(cmd)                    → Store::dispatch(cmd)
    → reducer → new State                          → frame_cache.clear()
    → subscribers                                  → preview_snapshot.invalidate()
    → useEngineSelector(shallowEqual) → re-render  → emit(octavius://project-changed {revision, changed[]})
                                                    → UI hydrates (READ-ONLY subscribe)
```

### 2. Edit loop (web vs native)

| Flow | Path | Mechanism |
|---|---|---|
| **Edit (web)** | `Component → useEngineDispatch() → EditorCommand → engineStore.dispatch → reducer → new State → subscribers → useEngineSelector(shallowEqual) → re-render` | Pub/sub `engine-core.ts:1026 EngineStore` (`MAX_HISTORY`, `skipPlayhead` opts), `dispatch.rs:91` is the native mirror |
| **Edit (desktop)** | `React → invoke("octavius_dispatch", {command}) → AppState.dispatch_content → frameCache.clear + preview_snapshot.invalidate + emit(octavius://project-changed{revision, changed[]}) → UI hydrates` | Tauri IPC + `emit_project_changed()`; `bridge/native-event-bridge.ts`, `native-history-client.ts` mirror `changed` slices to avoid re-reading untouched state |

### 3. Native preview frame pipeline (Phases 11–13)

```
  transport playTick
    → FrameScheduler.publish(key)                      [newest-wins]
    → render worker: if key != inFlight → drop
    → render_monitor_with_providers(Arc<Project>)      [SnapshotCache + MediaProviderCache]
    → PreviewRing.deliver(frame)
    → encode PNG base64
    → emit PreviewFrame { transport, png_base64, skipped_sources, width, height }
    → <img src="data:image/png;base64,...">
  Gates:
    dispatch → is_render_relevant() (lib.rs:745 RENDER_SLICES) avoids per-tick rebuild
    FrameCache.contains() short-circuits an already-cached frame
    PreviewWaker parks the clock while paused
```

### 4. Playback clock

`PlaybackEngine.play(upper)` where `upper = select_duration(project)`; tick every ~16 ms; after each tick `store.dispatch(SET_PLAYHEAD)`; `anchor = {playhead_ms, epoch_ms, rate, playing}`; browser `rAF` interpolates `current = anchor.playhead + (now-anchor.epoch)*rate` (`lib.rs:1306 transport_play()` + `lib.rs:328 PlaybackAnchor`, `native-transport-driver.ts`). **Never holds `playback` + `store` together.** Single-writer invariant `lib.rs:4539`.

### 5. Agent X turn (AI agent loop)

```
  User message
    → capability-planner.planRequest(text, slash, attached)
        → Plan { profiles, activeTools, requiresToolCalling, requiresVision }
    → buildToolsForProfile(profile) → ToolSet (subset of 162 registry tools)
    → gatewayStream({ messages, tools: activeTools, stream: true })
        → invoke("octavius_ai_stream", { providerId, model, messages, tools, streamId, runId, generation })
        → Rust: vault attaches bearer → provider /chat/completions (SSE)
        → Channel<GatewayEvent>: text_delta | reasoning | tool_call_delta | usage | error | done
    → on tool_call_delta:
        → run-tool.ts: preconditions.ts → approval-policy.ts (approval card if destructive)
        → registry tool handler (e.g. add_clip, apply_color_grading, browser_perceive)
        → result → next turn (tool_result message)
    → done { finish_reason } → AgentRunState "done"
  Cancellable at any point: cancelRun(reason) → octavius_ai_cancel(streamId)
  Observability: ai-trace.ts (webview) → octavius_ai_trace → ai-trace.log (Rust, redacted)
```

### 6. Browser agent loop

```
  Agent tool: browser_perceive({ level: 2, intent })
    → invoke("octavius_browser_perceive")
    → BrowserRuntimeManager.request({ cmd: "page.perceive", … })
    → worker: adapter.observe() → perception/index.mjs → PageModel { trust, elements[], refs }
    → Rust validates model → BrowserAgentWindow.setModel
  Agent tool: browser_act({ action: "click", ref })
    → invoke("octavius_browser_act")
    → authorize(action, target) → one-time AuthorizationBinding (session + page_state bound)
    → worker: actions/act.mjs → resolve ref → cursor.rs (visible OS pointer, 12×8 ms) → CDP Input
    → actions/verify.mjs → BrowserCommandResult { observation, verification, cursor: "os"|"cdp-fallback" }
  Agent tool: web_search({ query })
    → invoke("octavius_web_search") → owned Chromium → DDG primary / Bing fallback → SearchCards
  Agent tool: media_fetch({ url, file_name, source_page_url })
    → invoke("octavius_media_fetch") → Rust server-side download (https, media types, ≤200 MiB)
    → shared import tail → native media store
```

### 7. Native export (headless)

`ExportManager` (queue, single-flight) → `snapshot::from_snapshot(project)` → `PipelineInput {snapshot, state:ProjectState, settings, assets_dir, output_path}` → `runtime` orchestrates: `evaluation` (clip/grading/effect params) → `render-graph` builder+validation → `renderer`+`gpu` (CPU→wgpu dispatch via `with_backend`) → `decoder` (frame providers) → `encoder` (`ffmpeg-next` or wgpu encode) → `audio` (mixdown + `rubato` + `symphonia`) → `muxer` (`mp4 0.14`) → `native-export/{job}.mp4` → served at `http://127.0.0.1:{port}/exports/{job}.mp4`. Progress on `octavius://export-progress`, exactly-once outcome on `octavius://export-done`.

### 8. NLE interchange (Premiere / Resolve)

`createExportSnapshot()` → `classify(snapshot, {destination, handles}) → TransferPlan` (native/translate/baked/manual per object) → `buildBakeGroups()` (sorted + stable two-pass overlap merge) → per-group `buildPrunedSnapshot()` (transparent isolated scene) → `ConnectorBakeSubmit{width,height,fps,window_ms,alpha,codec:prores4444}` → `bake_inner()` → `verify_bake_output` → `package_inner()` sha256 `media[]` + `baked/R-*.mov` → `buildXmeml()/buildManifest()/buildSrt() → buildPackage() → .zip` rooted at `sanitizeFilename(projectName)`.

### 9. AI captions

Python side is authoritative; the Next editor calls `power-word-detection` `POST /api/jobs` then polls/broadcasts via `ws://:8000/ws/{job_id}`. Pipeline covers init→audio extraction→quality/adaptive thresholds→profile-aware chunking→anti-pop fade→Whisper retry→language detect→filler strip→LLM refine (critical vs normal by SNR)→hallucination guard→dual scoring→chunk merge→sentence split→WhisperX wav2vec2 alignment→drift clamp→validation→SRT/VTT. First-frame rotoscope mattes are a separate client-side worker (`rotoscope/browser/`) + IndexedDB store, not the Python service.

### 10. Blob ingest (Phase 0)

`bridge/native-ingest.ts streamFileToNativeStorage` → `octavius_ingest_blob_start({fileName})` → `{uploadId}` → loop `octavius_ingest_blob_chunk({uploadId, chunkBase64})` → `octavius_ingest_blob_finish({uploadId})` → returns the import row whose path the caller writes into `details.src`. On any failure `octavius_ingest_blob_abort({uploadId})` deletes staged bytes so a half-written upload is never finishable.

## IPC Surface Reference (114 commands)

All 114 `octavius_*` commands registered in `apps/desktop/src-tauri/src/lib.rs:5718` `tauri::generate_handler![…]`, grouped by domain (each with its allow-list reason + contract test in `verify/bridge-wiring-allowlist.json`):

| Domain | Count | Commands |
|---|---|---|
| **Lifecycle / diagnostics** | 8 | `octavius_ping`, `octavius_versions`, `octavius_new_project`, `octavius_runtime_status`, `octavius_get_project`, `octavius_store_revision`, `octavius_get_media`, `octavius_perf_snapshot` |
| **Project I/O** | 4 | `octavius_project_save`, `octavius_project_load`, `octavius_project_hydrate`, `octavius_pick_project_file` |
| **Media ingest** | 10 | `octavius_probe_media`, `octavius_pick_media`, `octavius_import_media`, `octavius_drop_media`, `octavius_extract_thumbnail`, `octavius_assets_init`, `octavius_ingest_blob_start`, `octavius_ingest_blob_chunk`, `octavius_ingest_blob_abort`, `octavius_ingest_blob_finish` |
| **Dispatch / history / clipboard** | 21 | `octavius_dispatch`, `octavius_undo`, `octavius_redo`, `octavius_undo_redo_state`, `octavius_batch_begin`, `octavius_batch_end`, `octavius_batch_cancel`, `octavius_clipboard_copy`, `octavius_clipboard_paste`, `octavius_clipboard_cut`, `octavius_effect_copy`, `octavius_effect_copy_all`, `octavius_effect_paste`, `octavius_keyframe_add`, `octavius_keyframe_update`, `octavius_keyframe_remove`, `octavius_keyframe_move`, `octavius_mask_add`, `octavius_mask_update`, `octavius_mask_remove`, `octavius_shape_add` |
| **Playback** | 10 | `octavius_playback_play`, `octavius_playback_pause`, `octavius_playback_stop`, `octavius_playback_seek`, `octavius_playback_step_frame`, `octavius_playback_set_rate`, `octavius_playback_set_loop`, `octavius_playback_get_transport`, `octavius_playback_tick`, `octavius_playback_sync_from_store` |
| **Preview / render** | 8 | `octavius_preview_diagnostics`, `octavius_preview_config`, `octavius_preview_get_config`, `octavius_preview_readback`, `octavius_preview_decode_diagnosis`, `octavius_render_frame`, `octavius_evaluate_scene`, `octavius_evaluate_scene_at_playhead` |
| **Audio** | 10 | `octavius_audio_load`, `octavius_audio_play`, `octavius_audio_pause`, `octavius_audio_seek`, `octavius_audio_set_volume`, `octavius_audio_set_fade`, `octavius_audio_playhead`, `octavius_audio_is_active`, `octavius_audio_diagnose`, `octavius_audio_waveform_bytes` |
| **Cache** | 5 | `octavius_cache_stats`, `octavius_cache_clear`, `octavius_cache_set_capacity`, `octavius_cache_invalidate`, `octavius_cache_tier` |
| **Export** | 4 | `octavius_export_start`, `octavius_export_status`, `octavius_export_cancel`, `octavius_export_clear` |
| **Browser** | 13 | `octavius_browser_status`, `octavius_browser_open`, `octavius_browser_close`, `octavius_browser_command`, `octavius_browser_perceive`, `octavius_browser_act`, `octavius_browser_diagnostics`, `octavius_browser_stop`, `octavius_browser_authorize`, `octavius_browser_list_sessions`, `octavius_browser_clear_session`, `octavius_browser_import_download`, `octavius_browser_add_to_timeline` |
| **Browser window** | 5 | `octavius_browser_window_set_bounds`, `octavius_browser_window_minimize`, `octavius_browser_window_maximize`, `octavius_browser_window_close`, `octavius_browser_window_front` |
| **Search / extract** | 4 | `octavius_web_search`, `octavius_media_search`, `octavius_media_fetch`, `octavius_research_extract` |
| **AI gateway** | 12 | `octavius_ai_status`, `octavius_ai_configure`, `octavius_ai_clear`, `octavius_ai_generate`, `octavius_ai_stream`, `octavius_ai_cancel`, `octavius_ai_discover`, `octavius_ai_test`, `octavius_ai_stream_probe`, `octavius_ai_trace`, `octavius_ai_trace_path`, `octavius_ai_activate_provider` |

**Events** (`octavius://`): `octavius://project-changed` (Lock 3 sync `{revision, changed}` after every applied content mutation — transport-only mirrors never publish), `octavius://export-progress` (`ExportProgress {job_id, name, progress_0_1, stage, done_frames, total_frames}`), `octavius://export-done` (exactly-once `ExportDone {job_id, name, ok, cancelled, output, error}`), `octavius://browser-event` (compact browser session events).

**Off-shell contract:** every command resolves `null`/`false` (never errors) when `invoke` is unavailable (web build, unit tests), so the browser path stays in charge.

## Feature Inventory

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
| **Preview** | Remotion live player + `bakeSegmentFrames` (`MediaRecorder` 8 Mbps `webm`), transport clock mirroring (`engine playing == store is_playing` invariant `lib.rs:4539`), `FrameCache` per-frame LRU, `SnapshotCache` (`Arc<Project>` clone per frame) gated by `is_render_relevant`, newest-wins scheduler + `PreviewRing` delivery | Native preview opt-in `default_preview_enabled()==false` until GATE 2 | Screen capture overlay / custom guides `PreviewGuideState` |
| **Agent X (AI)** | 176 capabilities / 162 tools / 17 profiles / 32 families; capability-planner request scoping; approval cards for destructive tools; agent run state machine (10 states); streaming + non-streaming; 2-turn agent probe; vault-authoritative provider activation; webview+native dual trace | Browser tools only in `deep_browser`/`extract` profiles; `inspect_frame` requires vision | |
| **Browser agent** | Visible Chromium/Edge session via CDP worker; typed perceive/act with trust tags + verification evidence; visible OS cursor (12×8 ms) with CDP-fallback report; one-time session+page-state-bound authorization; ownership lockout; research session; media/search extractors | | OMF/AAF/EDL listed as placeholders |
| **Interchange** | Connector `classify`→`buildBakeGroups`→`buildPrunedSnapshot`→`buildPackage` (`project.xml` XMEML + `captions.srt` + `manifest.json` + `media/` + `baked/R-*.mov`); runtime `package_inner`/`bake_inner` (Prores 4444 `yuva444p10le`, handles=0, alpha flag); `runConnectorExport` staging `blob:→runtime://sha256` | Handles = user `handles` knob; bake windows merge overlap deterministically | |
| **Captions** | 15-step pipeline (see Sidecar 2); job API + WebSocket progress; `power-word-detection/frontend` `createJob`/`PlaybackController`; editor auto-caption modal wiring `ai/` | | |
| **Project I/O** | `octavius_project_save/load/hydrate` (bare JSON + legacy envelope, loud on shape mismatch), `Store.replace_project` (drops history+ bumps revision, emits `project-changed`), `FileDialog` pickers, history 10 (web) / 120 (native) with `beginBatch/endBatch` coalescing | | `Save As / Save a Copy / Save as Template` placeholders |

## Tech Stack (pinned)

| Layer | Deps | Version |
|---|---|---|
| **Web** | `next` | `^16.0.7` |
| | `react` / `react-dom` | `^19.0.0` |
| | `typescript` | `^5` |
| | `remotion` / `@remotion/*` | `4.0.448` (player, renderer, lottie, transitions, shapes, media-utils, three, paths, cli) |
| | `tailwindcss` / `@tailwindcss/postcss` | `^4` / `^4` |
| | `@ffmpeg/ffmpeg` / `core` / `util` | `^0.12.15` / `^0.12.10` / `^0.12.2` |
| | `@google/genai` | `^1.6.0` |
| | `ai` / `@ai-sdk/openai-compatible` / `@ai-sdk/react` / `@ai-sdk/provider` | `^7.0.83` / `^3.0.39` / `^4.0.86` / `4.0.8` |
| | `zustand` | `^5.0.14` |
| | `@tanstack/react-query` (+devtools) | `^5.81.5` |
| | `framer-motion` / `motion` | `^11.18.2` / `^12.12.1` |
| | `@radix-ui/*` | 11 primitives (accordion/avatar/checkbox/collapsible/dialog/dropdown-menu/label/popover/progress/scroll-area/select/separator/slider/slot/switch/tabs/toast/toggle/toggle-group/tooltip) |
| | `kysely` / `pg` | `^0.28.2` / `^8.16.3` |
| | `zod` | `^3.25.3` |
| | other | `twgl.js ^7`, `mediainfo.js ^0.3.7`, `@mediapipe/tasks-vision 0.10.18`, `comlink ^4`, `jszip ^3`, `shiki 1`, `lucide-react ^0.511`, `next-themes ^0.4.6`, `vaul ^1.1.2`, `cmdk ^1.1.1`, `culori ^4`, `tinycolor2 ^1.6`, `remeda 2`, `lottie-web ^5.13`, `cheerio ^1.2`, `axios ^1.10`, `idb-keyval ^6`, `@stripe/stripe-js ^4.10`, `@vercel/analytics ^1.4`, `socket.io-client ^4.8.1`, `react-resizable-panels ^3`, `react-dropzone ^14`, `react-markdown 10`, `remark-gfm 4`, `biome 1.9.4`, `tsx ^4.20.3` |
| **Engine (Rust)** | `serde/serde_json` | `1` |
| | `uuid` | `1` v4 serde |
| | `parking_lot` | `0.12` |
| | `tokio` | `1` (time/fs/io-util in shell; full in export) |
| | `cpal` | `0.15` |
| **Export (Rust)** | `wgpu` | `0.19` |
| | `ffmpeg-next` | `6` |
| | `symphonia` | `0.5 all` |
| | `rubato` | `0.14` |
| | `axum` | `0.7 multipart` |
| | `reqwest` | `0.12 blocking` |
| | `mp4` | `0.14` |
| | `ab_glyph` / `image` / `rayon` | `0.2` / `0.25` / `1.10` |
| | `tokio-tungstenite` | `0.24` |
| **Shell (Rust)** | `tauri` | `2` protocol-asset |
| | `tauri-plugin-dialog` / `tauri-plugin-fs` | `2` |
| | `reqwest` | `0.12 json+stream+multipart` |
| | `keyring` | `3` windows-native |
| | `zeroize` | `1` |
| | `rfd` | `0.14` |
| | `png` / `base64` | `0.17` / `0.21` |
| | `webview2-com` / `windows` (Windows only) | `=0.38.2` / `=0.61.3` |
| **Connector** | `typescript` | `^5.9.3` dev |
| **Browser runtime** | (none) | zero runtime deps, Node ≥ 22 |
| **Caption** | `groq` (whisper-large-v3 + llama-3.3-70b) + `whisperx` + `wav2vec2` + `sentence-transformers paraphrase-multilingual-MiniLM-L12-v2` + `librosa` + `pydub` + `fastapi`/`uvicorn`/`aiosqlite` | `requirements.txt` |
| **Caption frontend** | `next` / `react` / `tailwindcss` / `zustand` | `14.2.29` / `^18.3.1` / `^3.4.17` / `^5.0.14` |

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
pnpm test           # node --import tsx --test tests/*.test.ts  (197 suites)

# 2) Desktop shell — Tauri (loads apps/editor-ui at devUrl; Rust must be installed)
cd apps/desktop
pnpm dev:web        # terminal 1: editor dev server
pnpm dev            # terminal 2: tauri dev (spawns editor + browser runtime)
pnpm stage:tauri-runtime   # re-stage worker + node.exe + chromium (sha256 drift guard)
cd src-tauri
cargo check
cargo test          # incl. tests/smoke_startup.rs

# 3) Owned Chromium for the browser agent (one-time, ~350 MB)
cd apps/desktop
node scripts/fetch-chromium.mjs
# until run, browser reports BROWSER_RUNTIME_UNAVAILABLE

# 4) Native engine crates
cd rust/engine
cargo check
cargo test -p octavius-core -p octavius-app
# isolated guards:
cargo test -p octavius-app --test lock8_effects_boundary
cargo test -p octavius-app changed_slices
cargo test -p octavius-app preview_default
cd ../export
cargo test          # 23 suites incl. bake_generates_prores_mov_with_correct_structure (needs ffmpeg/ffprobe)

# 5) Connector (standalone, built as part of editor build)
cd connector
npm run build       # tsc -p tsconfig.json → dist/
npm test            # classifier / manifest / compatibility matrix

# 6) Browser agent runtime (zero-dep Node worker)
cd services/browser-agent-runtime
node --test "test/**/*.test.mjs"   # 26 suites against a fake CDP

# 7) AI caption backend + frontend (requires Python 3.10+, FFmpeg, GROQ_API_KEY)
cd power-word-detection
pip install -r requirements.txt
cp .env.template .env   # set GROQ_API_KEY=gsk_... and FFMPEG_PATH
python -m uvicorn backend.main:app --reload --host 0.0.0.0 --port 8000  # http://localhost:8000/docs
# Windows one-click: start.bat  (installs deps + starts both backend & frontend)
# Vite→Next frontend (separate):
cd frontend
pnpm install && pnpm dev   # or: npm run dev
```

**Ports:** web `3000`, caption backend `8000`, native export runtime `9876 WS + 9877 HTTP` (when sidecar running), connector zip download `127.0.0.1:{port}/exports/`.

**Rotoscope:** runs entirely client-side (`src/features/editor/rotoscope/browser/` worker + IndexedDB) — menu `Rotoscope Subject…` / Window ▸ Rotoscope Panel / navbar Rotoscope button all open `RotoscopePanel`; no Python dependency.

## Verification & Guards

All runnable; all expected to pass on `main`:

| Check | Command | Guards |
|---|---|---|
| Bridge wiring tripwire | `node verify/bridge-wiring-gate.mjs` | Every UI `invoke`/`plugin:`/`octavius://` reaches a registered Tauri command + allow-list entry (I.10.2). Runs in CI on **every** push/PR (no path filter — a nested `invoke(...)` must not slip past review). Each of the 108 allow-list entries needs `reason` + `ledger` anchor + a `contractTest` file that exists and references the surface. |
| Bridge wiring negative tests | `node verify/bridge-wiring-gate.test.mjs` | Proves the tripwire actually fires (a gate that has never failed is not a gate) |
| Lock 8 boundary | `cargo test -p octavius-app --test lock8_effects_boundary` | No effect/transition DSP leaks into Rust |
| Lock 3 slices | `cargo test -p octavius-app changed_slices` | `changed_slices()` names real `Project` fields |
| Lock 6 policy | `cargo test -p octavius-app preview_default` | Native preview stays opt-in until proof |
| Lock 2 authority | `node --import tsx --test apps/editor-ui/tests/native-authority-contract.test.ts` | Rust is sole writer in native mode |
| Canonical text parity | `.github/workflows/canonical-parity.yml` (path-scoped) | TS + Rust + transition-GPU parity gates + perf budgets (TS golden writer ≤ 1000 ms, Rust parity gate ≤ 500 ms) |
| Parity | `verify/parity/` harness + `RUST_CONVERSION_LEDGER.md` | Web vs native project JSON byte-identical |
| Runtime drift | `node apps/desktop/scripts/stage-tauri-runtime.mjs` (`OCTAVIUS_REQUIRE_RUNTIME_SYNC=1`) | Staged browser worker is byte-identical to `services/browser-agent-runtime/src` |
| Startup smoke | `cargo test -p octavius-tauri-shell --test smoke_startup` | Shell boots, probes logs |

**CI workflows (`.github/workflows/`):**

- `bridge-wiring-gate.yml` — **always-on** (no path filter). Negative tests first, then the real invariant + the A11 recount (command-surface counts printed on every run so drift is visible in the log).
- `canonical-parity.yml` — path-scoped to `specs/canonical-text-schema/**`, `canonical*.ts`, `caption-*-evaluator.ts`, `caption-layout.ts`, `rust/export/crates/evaluation/src/{canonical,word_resolve,typography_eval,transition_eval,clip_eval}.rs`, `canonical_parity_test.rs`, `transition_parity_18.rs`, `gpu/src/{executor,shaders}.rs`, `render-graph/src/builder.rs`. Four jobs: `ts-parity` (golden write + parity gate + schema validation), `rust-parity` (`canonical_parity_test` + `ner-evaluation` lib), `transition-parity` (`transition_parity_18`, GPU preferred / CPU fallback), `perf-budget` (needs ts+rust; TS ≤ 1000 ms, Rust ≤ 500 ms).

**Plan docs (read before picking up native work):** `system_INFO/NATIVE_MIGRATION_PLAN_V2.md` (8 locks, Phases 0–14), `docs/NATIVE_PARITY_MEMORY.md` (live per-surface ownership & gate results), `docs/NATIVE_IMPLEMENTATION_MEMORY.md` (D3 blob-vs-native decisions, unpark log), `system_INFO/RUST_CONVERSION_LEDGER.md` (per-command ledger anchors), `system_INFO/AGENT_X_BROWSER_IMPLEMENTATION_PLAN.md` + `system_INFO/agent-x-implementation-plan/` (11-part Agent X plan), `graft/INDEX.md` for the indexed graph. Only the source is truth — docs summarize.

## Repo Facts

| Fact | Value |
|---|---|
| Commits | 2651 |
| Contributor | samm329-ui (sole) |
| Active range | 2026-09-14 → 2026-10-02 |
| Graft-indexed | 1691 files · 16497 symbols · 32202 edges |
| Rust workspaces | 3 (`rust/engine`, `rust/export`, `apps/desktop/src-tauri`) |
| Rust crates | 4 engine + 17 export + 1 shell + 1 excluded bootstrap + sdk |
| Tauri commands | 114 (12 domains) |
| Allow-list entries | 108 |
| AppState fields | 22 |
| Agent X | 176 capabilities · 162 tools · 17 profiles · 32 families |
| Browser protocol | v1.2 · 6 session + 4 tab + 8 page + 15 input + 2 download commands |
| Browser runtime | zero-dep Node worker · 26 test suites · fake-CDP harness |
| Editor UI | 845 files / 30 subsystem dirs · 197 test suites · 14 API routes |
| Effects / transitions / audio FX | 46 / ~105 / 22 (+2 meters) |
| Fonts | 100+ in 12 categories |
| Test suites (total) | 197 editor-ui + 26 browser + 23 export + 6 engine + 6 connector + 2 python + 1 smoke |
| CI workflows | 2 (bridge-wiring-gate always-on; canonical-parity path-scoped) |
| Indexing | `graft/` — `graft map` / `ask` / `grep` / `skeleton` / `callers` |

---

*Built for creators who want NLE-grade timeline, GPU effects, AI captions, and a grounded browser agent without leaving the canvas — web today, Tauri-native tomorrow, same project JSON either way.*








