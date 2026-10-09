<div align="center">

# 🎬 Octavius Studio Native

**Hybrid NLE — Next.js editor · Rust engine · Tauri desktop shell · Frozen Rust export runtime · FCP7 connector · Agent X (AI + embedded Chromium)**

A timeline-based, GPU-accelerated non-linear editor that runs browser-first, migrates state authority to Rust crate-by-crate, renders exports through a frozen `rust/export` engine, and carries an in-process AI agent plus a **real, visible, owned Chromium** the user can watch and take over.

[![commits](https://img.shields.io/badge/commits-3259-8b5cf6?logo=git)](https://github.com/samm329-ui/Octavius_Studio_Native/commits)
[![tracked files](https://img.shields.io/badge/tracked-2098%20files-4c8bf6)](https://github.com/samm329-ui/Octavius_Studio_Native)
[![tauri commands](https://img.shields.io/badge/IPC-129%20octavius_*%20commands-c0392b)](apps/desktop/src-tauri/src/lib.rs)
[![rust crates](https://img.shields.io/badge/rust-20%20crates%20%2B%20sdk-e36209)](rust)
[![agent tools](https://img.shields.io/badge/agent-185%20tools%20%2F%20188%20capabilities-7c3aed)](apps/editor-ui/src/features/editor/ai)
[![browser](https://img.shields.io/badge/browser-Chromium%20157.0.8090.0-2ea44f)](apps/desktop/src-tauri/browser-runtime)
[![gates](https://img.shields.io/badge/CI-2%20workflows%20%2F%20123%20allow--listed%20surfaces-brightgreen)](verify/bridge-wiring-gate.mjs)

</div>

---

> **Ground truth.** Every `file:line` cite in this document was read from the working tree at commit `f180ca2d`. Where a count is machine-checked it is marked ✅ and the command to re-derive it is given. **Only the source is truth — docs summarize, including this one.**
>
> **`video-editor/` does not exist.** The front-end is `apps/editor-ui/`.

---

## 📑 Contents

| | | |
|---|---|---|
| [🧭 What It Is](#-what-it-is) | [🏛️ System Architecture](#-system-architecture) | [🗺️ Repository Topology](#-repository-topology) |
| [🅰️ Layer A — `apps/editor-ui`](#-layer-a--appseditor-ui-nextjs-browser-editor) | [🅱️ Layer B — `apps/desktop`](#-layer-b--appsdesktop-tauri-shell) | [🅲️ Layer C — `rust/engine`](#-layer-c--rustengine-native-editing-engine) |
| [🅳️ Layer D — `rust/export`](#-layer-d--rustexport-frozen-export-runtime) | [🔌 Connector](#-connector-nle-interchange) | [🎙️ Caption Pipeline](#-power-word-detection-ai-caption-pipeline) |
| [🌐 Browser Agent](#-browser-agent-embedded-chromium) | [🤖 Agent X](#-agent-x-ai-subsystem) | [🔁 Data & Control Flow](#-data--control-flow) |
| [📡 IPC Surface (129)](#-ipc-surface-reference-129-commands) | [🧾 Feature Inventory](#-feature-inventory) | [🧰 Tech Stack](#-tech-stack-pinned) |
| [🚀 Installation & Running](#-installation--running) | [🛡️ Verification & Guards](#-verification--guards) | [📚 Document Index](#-document-index) |
| [🔢 Repo Facts](#-repo-facts) | [⚠️ Known Drift](#-known-drift-do-not-trust) | |

---

## 🧭 What It Is

Octavius Studio Native is **seven coordinated planes** over one shared project model:

| # | Plane | Owns |
|---|---|---|
| 1 | **Web** — `apps/editor-ui` | React UI, the `EngineStore` reducer, WebGL/canvas preview, FFmpeg-WASM client export, bake cache, and the Agent X control plane |
| 2 | **Native engine** — `rust/engine` | `Project` state, the reducer, undo/redo, transport clock, media probe, timeline ops — a TS-exact port of `engine-core.ts` |
| 3 | **Shell** — `apps/desktop/src-tauri` | Additive Tauri wrapper that loads the *exact* editor dev server; hosts one `AppState` and **129 `octavius_*` commands** |
| 4 | **Export** — `rust/export` | Frozen headless `ner-*` engine: decode → evaluate → render → encode → mux. Reused, never forked |
| 5 | **Interchange** — `connector/` | XMEML / manifest / SRT packager for Premiere & Resolve round-trips |
| 6 | **Captions** — `power-word-detection/` | 15-step WhisperX + LLM-judge pipeline for AI captions |
| 7 | **Browser** — `apps/desktop/.../browser/` + `native/cef-host` | An **owned Chromium 157** spawned hidden, reparented into the app window, driven over WebSocket CDP |

### The one architectural idea

> **The UI never changes.** The same React components, the same `EditorCommand` union, the same project JSON — only the *writer* moves. Web mode writes through `EngineStore` in TypeScript; desktop mode writes through `Store` in Rust. The webview becomes a read-only subscriber. That is why this is a migration and not a rewrite.

### Current policy

Per `rust/engine/crates/octavius-app/src/preview_default.rs:86-94` and `docs/system_INFO/NATIVE_MIGRATION_PLAN_V2.md`:

```rust
pub const PREVIEW_DEFAULT: PreviewDefault = PreviewDefault::NativeOnly; // :86
pub const PROOF_RECORDED: bool = false;                                 // :94
```

Native rendering is **opt-in** until the GATE 2 proof run is recorded. Flipping `PROOF_RECORDED` alone is rejected at `preview_default.rs:113-139`.

---

## 🏛️ System Architecture

```mermaid
flowchart TB
    subgraph WEB["🌐 apps/editor-ui — Next.js 16 · React 19"]
        direction TB
        ES["EngineStore<br/>engine-core.ts:1122<br/>MAX_HISTORY=10 :935"]
        RD["reducer()<br/>85 EditorCommand variants :720"]
        UI["React UI<br/>850 files · 29 subsystems"]
        BR["bridge/native-*-client.ts"]
        AX["Agent X control plane<br/>185 tools · 188 capabilities"]
        ES --> RD --> UI
        UI --> ES
    end

    subgraph SHELL["🪟 apps/desktop — Tauri 2 shell"]
        direction TB
        AS["AppState — 24 fields<br/>lib.rs:96-235"]
        IPC["129 octavius_* commands<br/>generate_handler! lib.rs:7773"]
        PV["Preview pipeline<br/>FrameScheduler · PreviewRing"]
        EX["ExportQueue"]
        AI["AI Gateway<br/>vault + SSE + retry"]
        BRS["BrowserRuntimeManager<br/>browser/ — 36 modules"]
        AS --- IPC
    end

    subgraph NATIVE["🦀 rust/engine — 4 crates"]
        direction TB
        CORE["octavius-core<br/>44,839 lines"]
        APP["octavius-app<br/>Store · dispatch.rs:91"]
        MEDIA["octavius-media<br/>probe · hash · thumb"]
        PB["octavius-playback<br/>clock · FrameCache"]
        APP --> CORE
    end

    subgraph EXPORT["🎞️ rust/export — 16 crates + tests (frozen)"]
        direction LR
        EV["evaluation"] --> RG["render-graph"] --> RD2["renderer + gpu"]
        DEC["decoder"] --> ENC["encoder"] --> MUX["muxer"] --> AUD["audio"]
    end

    subgraph SIDECAR["🔌 Sidecars"]
        CON["connector/<br/>XMEML · manifest · SRT"]
        PWD["power-word-detection/<br/>FastAPI :8000 + Next 14"]
    end

    subgraph CHROME["🌐 Owned Chromium 157.0.8090.0"]
        WIN["reparented HWND<br/>real tabs · omnibox · downloads"]
    end

    UI -- "invoke octavius_dispatch" --> IPC
    UI -. "hydrate (read-only)" .-> BR
    AX -- "octavius_ai_stream" --> AI
    AX -- "octavius_browser_*" --> BRS
    IPC --> AS
    AS --> APP
    AS --> PB
    AS --> PV
    AS --> EX
    EX --> EXPORT
    EXPORT --> CON
    UI --> PWD
    BRS -- "tungstenite CDP" --> CHROME

    style WEB fill:#0d1b2a,stroke:#1b98e0,color:#e6f7ff
    style SHELL fill:#1a1423,stroke:#9d4edd,color:#f3e8ff
    style NATIVE fill:#14211a,stroke:#2d6a4f,color:#e9fff4
    style EXPORT fill:#241a10,stroke:#f77f00,color:#fff4e6
    style SIDECAR fill:#101c1c,stroke:#2a9d8f,color:#e0fffb
    style CHROME fill:#1c1c1c,stroke:#adb5bd,color:#f8f9fa
```

### Cross-plane data flow

```mermaid
flowchart LR
    U(["👤 User action"]) --> CMD["EditorCommand<br/>85 variants"]
    CMD --> D{{"Who is<br/>authoritative?"}}
    D -->|"web mode"| WS["EngineStore.dispatch<br/>engine-core.ts:1122"]
    D -->|"desktop mode"| RS["Store::dispatch<br/>dispatch.rs:91"]
    WS --> WRED["reducer → new State"]
    WRED --> WNOTIFY["listeners → useEngineSelector<br/>shallowEqual"]
    RS --> FC["frame_cache.clear()"]
    RS --> PS["preview_snapshot.invalidate()"]
    RS --> EV{{"emit octavius://project-changed<br/>{revision, changed[]}"}}
    EV --> HY["webview hydrates<br/>READ-ONLY"]
    FC --> RENDER["preview re-renders"]
    PS --> RENDER

    style U fill:#fff3cd,stroke:#d39e00,color:#000
    style EV fill:#f8d7da,stroke:#c82333,color:#000
    style HY fill:#d1ecf1,stroke:#0c5460,color:#000
```

> **Transport mirrors never publish.** `octavius_dispatch` validates `changed_slices::is_transport_mirror` (`octavius-app/src/changed_slices.rs:257`) — a `SET_PLAYHEAD` tick does not clear the frame cache and does not emit `project-changed`.

---

## 🗺️ Repository Topology

```mermaid
flowchart LR
    ROOT["📦 Octavius_Studio_Native<br/>2098 tracked files · 3259 commits"]

    ROOT --> A["apps/ 1362"]
    ROOT --> R["rust/ 393"]
    ROOT --> D["docs/ 72"]
    ROOT --> P["power-word-detection/ 69"]
    ROOT --> V["verify/ 65"]
    ROOT --> C["connector/ 63"]
    ROOT --> S["specs/ 53"]
    ROOT --> N["native/ 6"]
    ROOT --> M[".github/ 2"]
    ROOT --> G["packaging/ · tools/ · graft/"]

    A --> A1["editor-ui/<br/>Next 16 · 995 src files"]
    A --> A2["desktop/<br/>Tauri shell · src-tauri"]

    R --> R1["engine/<br/>4 crates"]
    R --> R2["export/<br/>16 crates + tests + sdk"]

    N --> N1["cef-host/<br/>CMake · C++17 · C ABI"]

    style ROOT fill:#1a1a2e,stroke:#e94560,color:#fff
    style A fill:#0d1b2a,stroke:#1b98e0,color:#e6f7ff
    style R fill:#14211a,stroke:#2d6a4f,color:#e9fff4
    style N fill:#2a1a1a,stroke:#e94560,color:#ffe6e6
```

```
Octavius_Studio_Native/
├── apps/
│   ├── editor-ui/                    # Layer A — the real front-end
│   │   ├── package.json              #   next 16, react 19, remotion 4.0.448, ai 7
│   │   ├── biome.json · .npmrc · tsconfig.json
│   │   ├── scripts/                  #   dev-stable.js · build-tauri.mjs · 11 w1-* harnesses
│   │   ├── src/                      #   972 files
│   │   │   ├── app/                  #     3 pages + 15 API route handlers
│   │   │   ├── features/
│   │   │   │   ├── editor/           #     827 files / 29 subsystems
│   │   │   │   ├── browser-agent/    #     12 files — Agent X browser panel
│   │   │   │   └── media-search/
│   │   │   ├── components/ lib/ store/ hooks/ utils/ constants/ public/
│   │   └── tests/                    #   200 top-level .test.ts (208 recursive)
│   └── desktop/                      # Layer B — Tauri shell
│       ├── package.json              #   octavius-tauri-shell (4 scripts)
│       └── src-tauri/
│           ├── Cargo.toml            #   tauri 2 + 4 octavius-* + 8 ner-* path deps
│           ├── tauri.conf.json       #   devUrl :3000 · assetProtocol · offline WebView2
│           ├── capabilities/default.json
│           ├── browser-runtime/      #   pinned Chromium 157.0.8090.0 + manifest.json
│           ├── src/                  #   66 .rs files · 2,440 KB
│   │   ├── lib.rs            #     578.6 KB — AppState + all 129 commands
│           │   ├── browser/          #     36 modules (top-level + perception/)
│           │   ├── ai/               #     gateway · vault · streaming · trace
│           │   ├── preview_pipeline.rs · preview_sink.rs · media_providers.rs
│           │   └── html_dom.rs · media_fetch.rs · research.rs · startup_probe.rs
│           └── tests/smoke_startup.rs
├── rust/
│   ├── engine/                       # Layer C — 4 crates, TS-exact port
│   │   ├── crates/{octavius-core,octavius-app,octavius-media,octavius-playback}
│   │   ├── docs/native/              #   22 inventories + 23 CHECKPOINTS
│   │   └── tools/{audit,migration}/  #   25 extraction & diff scripts
│   └── export/                       # Layer D — frozen, 16 crates + tests
│       ├── crates/{protocol,snapshot,capabilities,evaluation,renderer,gpu,
│       │           decoder,encoder,audio,muxer,effects,preflight,render-graph,forensic,runtime}
│       ├── crates/bootstrap/         #   EXCLUDED — Trimora launcher
│       ├── tests/                    #   24 .rs integration suites
│       ├── sdk/                      #   TypeScript runtime client
│       ├── protocol-schema/ · fixtures/ · docs/
├── connector/                        # Sidecar — XMEML/manifest/SRT packager
├── power-word-detection/             # Sidecar — caption pipeline
│   ├── caption_engine/               #   25 modules
│   ├── backend/                      #   FastAPI + aiosqlite + WebSocket
│   └── frontend/                     #   Next.js 14.2.29
├── native/cef-host/                  # CEF native host — gated deletion (see Known Drift)
├── specs/                            # canonical schema · 20 fixtures · 20 goldens
├── docs/                             # 60 markdown + 11 .docx architecture docs
├── verify/                           # bridge-wiring-gate + upload-store-facade-gate + parity
├── graft/                            # repo code-graph index (gitignored)
├── packaging/                        # build-release.ps1 · Product.wxs
└── Readme.md
```

> **No `services/` directory exists.** The Node browser worker (`services/browser-agent-runtime`) was **retired** and deleted. See [Browser Agent](#-browser-agent-embedded-chromium).
>
> **No `system_INFO/` at the root.** It lives at `docs/system_INFO/`.

### Editor subsystem inventory ✅

`apps/editor-ui/src/features/editor/` — **827 files across 29 directories**:

| Files | Subsystem | Files | Subsystem |
|---:|---|---:|---|
| 117 | `render` | 20 | `bridge` |
| 100 | `panels` | 16 | `scene` |
| 88 | `motion-presets` | 16 | `rotoscope` |
| 87 | `ai` | 16 | `data` |
| 79 | `player` | 16 | `hooks` |
| 50 | `control-item` | 13 | `curves` |
| 43 | `engine` | 13 | `menu-item` |
| 42 | `timeline` | 10 | `store` |
| 6 | `media` | 8 | `transitions` |
| 26 | `utils` | 5 | `constants` |
| 22 | `audio` | 3+3+2+2+1+1+1 | `interfaces` · `interchange` · `drag` · `crop-modal` · `debug` · `types` · `preview-readback` · `native-export` |

---

## 🅰️ Layer A — `apps/editor-ui` (Next.js Browser Editor)

> `apps/editor-ui/package.json:7-21` — `dev: node scripts/dev-stable.js webpack` → `http://localhost:3000`.

### Engine — every verb is a command, every read is a selector

`src/features/editor/engine/engine-core.ts` — **2,859 lines**.

| Symbol | Location | Notes |
|---|---|---|
| `interface Project` | `engine-core.ts:40` | 24 fields incl. `sequences, tracks, clips, transitions, assets, effects, captions, keyframes, markers, ui, uploads, folders, mediaAssets, fonts, keyframesByClip, background, viewTimeline, timelineMarkers, globalGrading` |
| `createEmptyProject()` | `engine-core.ts:491` | seeds **1080×1920** vertical canvas `"Main"` with paired `V1`/`A1` |
| `MAX_HISTORY` | `engine-core.ts:935` | `10` on web — native uses `120` (`octavius-core/src/history.rs:13`) |
| `type EditorCommand` | `engine-core.ts:720-922` | **85 variants**, exhaustively handled in `reducer()` |
| `class EngineStore` | `engine-core.ts:1122` | hand-rolled pub/sub — **not** Zustand/Redux |

The `EngineStore` is deliberately small and deliberately fast:

- `dispatch(cmd) → reducer → newState → listeners`, with `past`/`future` stacks.
- `subscribe(listener, {skipPlayhead})` — stops `SET_PLAYHEAD` ticks from waking 100+ structural selectors.
- `beginBatch` / `endBatch` / `cancelBatch` for coalescing multi-step edits into one history entry.
- Telemetry (`_storePerf`) measures synchronous dispatch cost + listener count.

Selectors (`engine/selectors.ts`) memoize with `shallowEqual`; commands (`engine/commands.ts`) are factory builders; `engine/engine-provider.tsx` and `engine-hooks.ts` bridge the store into React via `useSyncExternalStore`.

### Subsystems

| Subsystem | Location | What it does |
|---|---|---|
| **Timeline** | `timeline/timeline.tsx:228` `Timeline()` | Ordered tracks, clips, transitions, magnetic snap, `planRippleDelete` preview → `RIPPLE_DELETE`, `Shift+Delete`, ruler canvas, markers, link groups |
| **Player** | `player/`, `scene/native-preview-surface.tsx` | Transport clock mirroring, segment cache, `PreviewCache` bar. ⚠️ The Remotion `<Player>` component was **removed in Phase 4** — `NativePreviewSurface` / `PreviewSurface` replaced it |
| **Render** | `render/` (117 files) | `gpu-pipeline/`, `grading/`, `preview-cache/`, `export/`, `shared/` (55), `backends/` |
| **Baking** | `render/render.worker.ts:541` `bakeSegment()` | Segment bake in a worker. ⚠️ There is **no** `bake-engine.ts` / `bakeSegmentFrames` — `preview-cache/` holds `hash,idb,invalidate-rules,manager,opfs-storage,preview-tiers,types` |
| **Panels** | `panels/` (100 files) | Effect controls, color workspace (22), rotoscope (4), video scopes (2), components (42) |
| **AI** | `ai/` (87 files, 874 KB) | See [Agent X](#-agent-x-ai-subsystem) |
| **Motion presets** | `motion-presets/` (88 files) | Animation presets |
| **Bridge** | `bridge/` (19 files) | `native-*-client.ts` — cache, history, content, ingest, waveform, event bridge |
| **Rotoscope** | `rotoscope/browser/` | MediaPipe Selfie Segmentation worker + IndexedDB matte store, fully client-side |

### Data registries ✅

| Registry | Location | Entries | Size | Lines |
|---|---|---:|---:|---:|
| `VIDEO_EFFECTS` | `data/video-effects.ts:1687` | **46** | 82,802 B | 1,707 |
| `VIDEO_TRANSITIONS` | `data/video-transitions.ts:617` | **67** | 32,756 B | 669 |
| `AUDIO_EFFECTS` | `data/audio-effects.ts:1584` | **24** | 91,292 B | 1,791 |
| `FONT_DEFINITIONS` | `data/font-definitions.ts:42` | **124** (15 categories) | 41,494 B | 204 |
| `FONTS` | `data/fonts.ts:15` | **992** | 488,213 B | 12,899 |
| Transition GLSL | `render/transition-shaders.ts` | — | 93,006 B | 2,362 |

Each video effect declares an `executionProfile` — `css` \| `webgl` \| `webglAdvanced` \| `gpu` — so the renderer can fall back when a GPU path is unavailable.

### Routes ✅

**3 pages:** `app/page.tsx`, `app/edit/page.tsx`, `app/edit/[...id]/page.tsx`

**15 API route handlers:** `audio/music` · `audio/sfx` · `caption-backend` · `media-search` · `media-search/test` · `pexels` · `pexels-videos` · `render` · `render/[id]` · `research/download` · `transcribe` · `transcribe/[id]` · `uploads/presign` · `uploads/url` · `voices`

### Tests ✅

**200** top-level `tests/*.test.ts` (**208** recursive). Command: `node --import tsx --test tests/*.test.ts` (`package.json:18`).

> ⚠️ That glob is expanded by the shell, not Node — it works under bash, and fails under PowerShell/cmd. CI invokes individual test files directly instead, so **CI never exercises the `test` script itself**.

---

## 🅱️ Layer B — `apps/desktop` (Tauri Shell)

> `apps/desktop/src-tauri/Cargo.toml` — package `octavius-tauri-shell`, `[[bin]] octavius-tauri-shell` + `[lib] octavius_tauri_shell`, `tauri = { version = "2", features = ["protocol-asset"] }`.

### `AppState` — 24 fields ✅

`apps/desktop/src-tauri/src/lib.rs:96-235`, constructed at `lib.rs:238`.

```
store: Mutex<Store>                            preview_scheduler: FrameScheduler
playback: Mutex<PlaybackEngine>                preview_delivery: PreviewRing
preview: Mutex<PreviewConfig>                  preview_tap: LastFrameTap
audio: Mutex<PreviewAudioSink>                 preview_sink: Mutex<PreviewSinkSelector>
audio_sources: Mutex<Vec<AudioSourceReport>>   preview_snapshot: SnapshotCache
frame_cache: Mutex<FrameCache>                 preview_generation: AtomicU64
export: Mutex<ExportQueue>                    preview_raster_scale_milli: AtomicU32
perf: PerfCounters                             preview_sink_us_ema: AtomicU64
media: MediaProviderCache                      preview_cancel: Mutex<Arc<AtomicBool>>
assets_base: Mutex<PathBuf>                   preview_waker: PreviewWaker
blob_uploads: Mutex<HashMap<..>>               browser: Mutex<BrowserRuntimeManager>
                                               browser_host: BrowserHost
                                               ai: AiGatewayState
```

**Lock discipline:** `playback` and `store` are **never held together** — acquire → compute → release.

### Source files

| File | KB | Role |
|---|---:|---|
| `lib.rs` | **578.6** | `AppState`, all 129 commands, preview wiring, `generate_handler!` at `:7773` |
| `browser/host.rs` | 218.8 | Compatibility facade over `chromium_host` — ⚠️ its WebView2 module docs and COM impl are `cfg(all(windows, test))` only |
| `browser/chromium_host.rs` | 94.7 | **The real substrate** — spawns `chrome.exe`, reparents its HWND, drives WebSocket CDP |
| `preview_pipeline.rs` | 122.3 | Native preview frame render orchestration |
| `ai/gateway.rs` | 72.3 | Request validation, retry/backoff, SSE streaming, 2-turn agent probe |
| `html_dom.rs` | 58.0 | Hand-rolled HTML parser — zero scraper dependency |
| `media_providers.rs` | 45.7 | Frame providers for native preview |
| `preview_sink.rs` | 34.5 | Presentation bridge |

66 `.rs` files, **2,440 KB** total in `src/`.

### Preview pipeline

```mermaid
flowchart TD
    T["transport playTick"] --> FS["FrameScheduler.publish<br/>newest-wins"]
    FS --> G{"is_render_relevant?"}
    G -->|"no"| SKIP["skip — per-tick rebuild avoided"]
    G -->|"yes"| FC{"FrameCache.contains?"}
    FC -->|"hit"| CACHED["reuse cached frame"]
    FC -->|"miss"| RM["render_monitor_with_providers<br/>SnapshotCache + MediaProviderCache"]
    RM --> PR["PreviewRing.deliver(frame)"]
    PR --> PNG["encode PNG base64"]
    PNG --> EV{{"PreviewFrame {transport, png_base64,<br/>skipped_sources, width, height}"}}
    EV --> IMG["img element with data:image/png base64 src"]

    PW["PreviewWaker"] -.->|"parks clock while paused"| T
    SK["skipped_sources exposes<br/>false-green frames"] -.-> EV

    style G fill:#fff3cd,stroke:#d39e00,color:#000
    style FC fill:#fff3cd,stroke:#d39e00,color:#000
    style EV fill:#d1ecf1,stroke:#0c5460,color:#000
    style SK fill:#f8d7da,stroke:#c82333,color:#000
```

`PreviewConfig {enabled, width, height}` is bounded `MIN 16 / MAX 3840` with `PREVIEW_LONGEST_EDGE 640`. `skipped_sources` exists specifically so a frame that silently dropped a source cannot read as healthy.

### Diagnostics — commands added to make silent chains visible

| Command | Explains |
|---|---|
| `octavius_preview_diagnostics` | "monitor stuck on waiting" |
| `octavius_audio_diagnose` | silent audio sink |
| `octavius_preview_decode_diagnosis` | streaming-decode stalls (off by default) |
| `octavius_preview_readback` | clone newest DELIVERED frame as RGBA8 for scopes / AI vision / eyedropper |
| `octavius_cache_{stats,clear,set_capacity,invalidate,tier}` | frame-cache behaviour |
| `octavius_perf_snapshot` | dispatch and render timings |

### Safety bounds

| Bound | Value | Location |
|---|---:|---|
| `MAX_FETCH_BYTES` | 200 MiB | `media_fetch.rs:12` |
| `MAX_PAGE_SOURCE_BYTES` | 500,000 | `research.rs:29` |
| `MAX_PAGE_TEXT_BYTES` | 100,000 | `research.rs:31` |
| `MAX_RESULT_BYTES` | 50,000 | `research.rs:33` |
| `MAX_SCHEMA_FIELDS` | 32 | `research.rs:35` |
| `MAX_SCHEMA_DEPTH` | 6 | `research.rs:37` |

`media_fetch` additionally enforces https-only public hosts and media content-types; `research` validates the schema and result size *before* extraction.

### `tauri.conf.json`

`devUrl: http://localhost:3000` · `frontendDist: ../../editor-ui/out` · `beforeDevCommand: pnpm --dir ../editor-ui dev` · `assetProtocol.enable: true` scoped to `$APPDATA/Octavius/**` + `$HOME/{Videos,Pictures,Music,Downloads}/**` · `bundle.resources: browser-runtime/**/* → browser/` · `webviewInstallMode.type: "offlineInstaller"`.

> ⚠️ `beforeBuildCommand` is only `pnpm --dir ../editor-ui build:tauri`. The Chromium staging step that older docs describe no longer exists.

---

## 🅲️ Layer C — `rust/engine` (Native Editing Engine)

> `rust/engine/Cargo.toml:3-8` — resolver 2, members `octavius-core`, `octavius-app`, `octavius-media`, `octavius-playback`. **`rust/export` is not a member** — reused via path deps (`Cargo.toml:14-16`).

> 📌 `Cargo.toml:9-12` records that the Slint window shell was retired 2026-09-17. The Tauri shell in `apps/desktop` is the one native window; these crates are the backend library it borrows from.

| Crate | Files | Lines | Role |
|---|---:|---:|---|
| `octavius-core` | 26 | **44,839** | TS-exact domain model, commands, reducer, history |
| `octavius-app` | 24 | 11,292 | Stateful `Store`, persistence, export queue, timeline ops |
| `octavius-playback` | 14 | 7,404 | Transport clock, `FrameCache`, audio sink binding |
| `octavius-media` | 7 | 1,389 | Probe, hash, thumbnail, source resolution |
| **Total** | **71** | **64,924** | |

### Key symbols

| Symbol | Location |
|---|---|
| `create_empty_project` | `octavius-core/src/model.rs:941` |
| `enum EditorCommand` | `octavius-core/src/commands.rs:86` |
| `reduce` | `octavius-core/src/reducer.rs:69` |
| `MAX_DEPTH = 120` | `octavius-core/src/history.rs:13` |
| `Store::dispatch` | `octavius-app/src/dispatch.rs:91` |
| `changed_slices` | `octavius-app/src/changed_slices.rs:90` |
| `is_transport_mirror` | `octavius-app/src/changed_slices.rs:257` |
| `commit_external_drop` | `octavius-app/src/timeline_ops.rs:1801` |
| `ExportManager` | `octavius-app/src/export_manager.rs:77` |
| `kind_for_extension` | `octavius-app/src/media_ops.rs:58` |
| `PREVIEW_DEFAULT` / `PROOF_RECORDED` | `octavius-app/src/preview_default.rs:86` / `:94` |
| `evaluate_scene` / `render_monitor` | `octavius-playback/src/scene.rs:647` / `:676` |
| `FrameCache` | `octavius-playback/src/frame_cache.rs:122` |
| `PlaybackEngine` | `octavius-playback/src/engine.rs:90` |
| `probe_file` / `sha256_of_file` | `octavius-media/src/media_probe.rs:38` / `media_hash.rs:14` |

### Integration tests ✅ (6 files)

`octavius-app/tests/{bridge_wire_contract, drop_wire_contract, parity_replay}.rs` · `octavius-media/tests/probe_parity.rs` · `octavius-playback/tests/{export_parity, scene_parity}.rs`

> `octavius-core` has no `tests/` directory — its parity is enforced through `octavius-app`.

### Migration tooling ✅

`rust/engine/docs/native/` holds 22 machine-generated inventories (`COMMAND_INVENTORY.json` 3,751 lines, `FONT_INVENTORY.json` 15,835 lines, `EFFECT_INVENTORY.json`, `TRANSITION_INVENTORY.json`, `MIGRATION_GRAPH_RAW.json` 51,794 lines …) plus 23 `CHECKPOINTS/cycle-NN.md`. `rust/engine/tools/` holds 25 extraction and diff scripts that regenerate them.

---

## 🅳️ Layer D — `rust/export` (Frozen Export Runtime)

> `rust/export/Cargo.toml:3-23` — resolver 2, **16 members + `tests`**, with `crates/bootstrap` explicitly **excluded**.

### The 16 crates ✅

| Crate | Files | Lines | Role |
|---|---:|---:|---|
| `evaluation` | 23 | **30,843** | Frame evaluation — clips, effects, typography, transitions, word animation |
| `gpu` | 8 | 13,859 | wgpu execution + WGSL shader library |
| `renderer` | 6 | 10,112 | CPU compositing, font store, Lumetri, parallel path |
| `runtime` | 20 | 8,335 | Pipeline orchestration, WebSocket + HTTP server, bake, package |
| `decoder` | 4 | 3,628 | Video / audio / image providers, streaming, prefetch |
| `audio` | 4 | 3,346 | Mixing, resampling, rack DSP |
| `forensic` | 8 | 3,007 | Per-stage JSON / RGBA / hash dumps, first-divergence report |
| `preflight` | 5 | 2,316 | Capability registry, snapshot validation, walker |
| `muxer` | 2 | 2,366 | MP4 container |
| `render-graph` | 6 | 2,291 | DAG builder, validator, transition cache |
| `effects` | 4 | 1,913 | Blur, color matrix, effect definitions |
| `snapshot` | 4 | 1,428 | Project → `ExportSnapshot`, normalization, validation |
| `protocol` | 6 | 974 | Wire types |
| `encoder` | 1 | 106 | RGBA → YUV420P + H.264 NAL packaging |
| `capabilities` | 1 | 84 | GPU / hardware detection |
| **Total** | **102** | **84,608** | *(excludes `bootstrap`)* |

**Excluded:** `crates/bootstrap` — `trimora-bootstrap`, a binary-only Trimora runtime launcher with its own dependency set (`zip`, `rand`), deliberately outside the workspace.

### Key symbols

| Symbol | Location |
|---|---|
| `ExportSnapshot` | `crates/protocol/src/snapshot.rs:66` |
| `ProjectState::from_snapshot` | `crates/snapshot/src/project_state.rs:172` |
| `validate_snapshot` | `crates/snapshot/src/validate.rs:104` |
| `evaluate` | `crates/evaluation/src/lib.rs:72` |
| `TimelineRenderer::new` | `crates/renderer/src/lib.rs:233` |
| `RenderGraphExecutor::execute` | `crates/gpu/src/executor.rs:507` |
| `PipelineInput` | `crates/runtime/src/pipeline.rs:41` |
| `bake_inner` | `crates/runtime/src/bake_job.rs:72` |
| `package_inner` | `crates/runtime/src/package_job.rs:59` |
| `Mp4Muxer::mux` | `crates/muxer/src/lib.rs:178` |

### Native export flow

```mermaid
flowchart LR
    CLI(["Export request"]) --> EM["ExportManager<br/>queue · single-flight<br/>cooperative cancel"]
    EM --> SNAP["snapshot::from_snapshot"]
    SNAP --> PI["PipelineInput"]
    PI --> EV["evaluation<br/>clip · effect · grading · typography"]
    EV --> RG["render-graph<br/>build + validate"]
    RG --> RE{"backend"}
    RE -->|"wgpu"| GPU["gpu executor<br/>+ WGSL shaders"]
    RE -->|"fallback"| CPU["renderer<br/>CPU compositing"]
    GPU --> ENC["encoder"]
    CPU --> ENC
    DEC["decoder<br/>frame providers"] --> RE
    ENC --> AUD["audio<br/>mixdown · rubato · symphonia"]
    ENC --> MUX["muxer<br/>mp4 0.14"]
    AUD --> MUX
    MUX --> OUT["native-export/{job}.mp4"]
    OUT --> HTTP["served at<br/>127.0.0.1:{port}/exports/{job}.mp4"]

    EM -.->|"progress"| PE{{"octavius://export-progress"}}
    EM -.->|"exactly once"| DE{{"octavius://export-done"}}

    style RE fill:#fff3cd,stroke:#d39e00,color:#000
    style PE fill:#d1ecf1,stroke:#0c5460,color:#000
    style DE fill:#d1ecf1,stroke:#0c5460,color:#000
```

**Tests:** 15 crate-level integration files + 24 in the `tests` member = **39 `.rs` test files**, plus 62 inline `#[cfg(test)]` modules across 12 crates.

> `ffmpeg-next = "6"` is declared at `rust/export/Cargo.toml:64` but **no crate references it** — a dead workspace dependency.

---

## 🔌 `connector/` (NLE Interchange)

> `connector/src/index.ts` — standalone `type: module` library, consumed by `apps/editor-ui` as `@octavius/connector` via `file:../../connector`.

**18 functions + 1 constant** exported. 17 source files, 6 test suites.

| Stage | Location | Does |
|---|---|---|
| Classify | `src/classifier/classifier.ts` | Per clip/transition decision: `native \| translate \| baked \| manual` with `confidence` + `TransferWarning[]` against a `premiere \| resolve` registry |
| Bake groups | `src/classifier/bake-groups.ts` | Sort by window, two-pass stable overlap merge, resolve `FULL_COMPOSITE > OVERLAY > TRANSITION > CLIP`, emit `R-001, R-002…` |
| Write XMEML | `src/writers/xmeml-writer.ts` | FCP7 XML `sequence`/`track`/`clipitem` with `msToFrames` |
| Write manifest | `src/writers/manifest-writer.ts` | `ConnectorManifest` with media, bakes, objects, warnings, summary, imports, exports |
| Write SRT | `src/writers/srt-writer.ts` | Caption sidecar |
| Package | `src/package/package-builder.ts` | zip rooted at `sanitizeFilename(projectName)` |

**Browser adapter:** `apps/editor-ui/src/features/editor/interchange/adapter.ts:75` `runConnectorExport` stages fetchable sources (`blob:` legacy rows, native asset-protocol URLs) → `runtime://sha256`, submits per-group pruned snapshots, and the runtime bakes real ProRes 4444 (`yuva444p10le`) with an ffmpeg `lavfi` fallback.

```mermaid
flowchart LR
    SNAP(["ExportSnapshot"]) --> CLS["classify"]
    CLS --> PLAN["TransferPlan<br/>native · translate · baked · manual"]
    PLAN --> BG["buildBakeGroups<br/>R-001, R-002…"]
    BG --> PRUNE["buildPrunedSnapshot<br/>transparent isolated scene"]
    PRUNE --> SUB["ConnectorBakeSubmit<br/>prores4444 · alpha · handles"]
    SUB --> BAKE["runtime bake_inner<br/>→ verify_bake_output"]
    BAKE --> PKG["package_inner<br/>sha256 media + baked/*.mov"]
    PKG --> ZIP["project.xml + captions.srt<br/>+ manifest.json + media/ + baked/<br/>→ .zip"]

    style PLAN fill:#fff3cd,stroke:#d39e00,color:#000
    style ZIP fill:#d4edda,stroke:#155724,color:#000
```

---

## 🎙️ `power-word-detection/` (AI Caption Pipeline)

> `caption_engine/main.py:31` `run_pipeline` — the pipeline entry. Python is authoritative for transcription and alignment.

### Pipeline ✅

| Step | Function | Line |
|---:|---|---:|
| pre | `extract_audio` (FFmpeg → `.wav`) | `:54` |
| pre | `apply_fade` — anti-pop, per chunk | `:78` |
| 1 | `measure_audio_quality` + `adaptive_thresholds` — SNR via HPSS, speech rate via onset | `:58` |
| 2 | `overlap_chunk` — 30 s / 2 s normal, 15 s / 3 s when `snr < 10` | `:67` |
| 3 | `transcribe_chunk_with_retry` — Groq `whisper-large-v3` | `:81` |
| 4 | `detect_language` — Unicode script, target `en \| hi \| hinglish` | `:89` |
| 5 | `remove_fillers` | `:103` |
| 6 | `refine_transcript` — Groq `llama-3.3-70b`, temp 0.1 | `:107` |
| 7 | `check_hallucination` — word-count drift + n-grams | `:116` |
| 8 | `determine_confidence_threshold` + `compute_dual_score` — `0.60 ×` semantic (paraphrase-multilingual-MiniLM-L12-v2) `+ 0.40 ×` keyword retention | `:134` / `:141` |
| 9 | `lightweight_lm_check` — LM pre-check `> 0.9` shortcut | `:131` |
| 10 | `merge_chunks` — order-safe dedup | `:171` |
| 11 | *global consistency pass* — **commented out** | `:174` |
| 12 | `split_sentences_v2` — max 10 words | `:182` |
| 13 | `align_text` — WhisperX forced alignment, wav2vec2 | `:210` |
| 14 | `clamp_alignment_drift` — 0.02 s gap | `:221` |
| 15 | `validate_alignment` — `avg ≥ 0.65 && lowRatio ≤ 30%` | `:226` |
| 16 | `detect_power_words` | `:234` |
| — | `generate_srt` / `generate_vtt` — word-level, one entry per word | `:237` / `:238` |

> The docstring calls this a "15-upgrade pipeline", but inline step comments run **1–16** plus a pre-step, and steps 8 and 9 are interleaved. The counts differ because the pipeline has grown past its own label.

### Backend — FastAPI ✅

`backend/main.py` — FFmpeg PATH bootstrap runs **before any other import** (`_setup_ffmpeg_path()` at `:7`, invoked `:31`), because a console-less Windows GUI process has no reliable PATH.

| Method | Path | Handler |
|---|---|---|
| `GET` | `/api/health` | `api/health.py:12` |
| `POST` | `/api/jobs` | `api/jobs.py:25` |
| `GET` | `/api/jobs/` | `api/jobs.py:83` |
| `GET` | `/api/jobs/{job_id}` | `api/jobs.py:114` |
| `GET` | `/api/jobs/{job_id}/segments` | `api/jobs.py:150` |
| `GET` | `/api/jobs/{job_id}/video` | `api/jobs.py:172` |
| `GET` | `/api/jobs/{job_id}/export` | `api/jobs.py:188` |
| `WS` | `/api/jobs/{job_id}/ws` | `api/jobs.py:244` |

CORS is `allow_origins=["*"]`. Progress fans out over WebSocket via `progress.manager`.

> ⚠️ The WebSocket path is **`/api/jobs/{job_id}/ws`**, not `ws://:8000/ws/{job_id}` as older docs state.

### Frontend ✅

Next.js **14.2.29** (exact pin) · React 18.3.1 · Tailwind 3.4.17 · zustand 5 — 18 source files under `frontend/src/`.

---

## 🌐 Browser Agent (embedded Chromium)

> **The Node worker is gone.** `services/browser-agent-runtime` and the entire `services/` directory were deleted (`git log`: *"retire the Node browser worker"*). `apps/editor-ui/tests/browser-perception-contract.test.ts` now **asserts its absence**.
>
> `apps/desktop/scripts/` — `stage-tauri-runtime.mjs`, `fetch-chromium.mjs` — no longer exist. `runtime-resources/` no longer exists.

### The current stack

```mermaid
flowchart TB
    subgraph WEBVIEW["🅰️ Webview — React"]
        ESURF["embedded-surface.ts<br/>React owns layout<br/>reports rect in CSS px"]
        HSTATE["host-state.ts<br/>running derives from host liveness<br/>events, never polling"]
        PANEL["browser-agent-window.tsx<br/>+ activity-feed · ownership<br/>+ perception-projection"]
    end

    subgraph RUST["🅱️ Rust — 36 modules in src/browser/"]
        BRM["BrowserRuntimeManager<br/>runtime.rs:94<br/>request_embedded() :549"]
        ET["EmbeddedTransport<br/>embedded.rs:82"]
        PROTO["WorkerRequest enum<br/>protocol.rs:127<br/>PROTOCOL_VERSION 1.2 :11"]
        BH["BrowserHost<br/>host.rs:599<br/>delegating facade"]
        CH["chromium_host.rs<br/>spawn · reparent · CDP"]
        CDP["cdp_client.rs<br/>tungstenite WebSocket CDP"]
        PERC["perception/<br/>cdp::observe · ax · dom<br/>geometry · PageModel"]
        POL["policy: chord · upload · research_budget"]
    end

    subgraph NATIVE["🌐 Owned Chromium 157.0.8090.0"]
        HWND["reparented HWND<br/>Chrome_WidgetWin_1"]
        UI["real tabs · omnibox<br/>downloads · popup policy"]
    end

    PANEL --> HSTATE
    PANEL --> ESURF
    ESURF -- "octavius_browser_host_set_surface" --> BH
    HSTATE -- "octavius://browser-host-state" --> PANEL
    PANEL -- "octavius_browser_perceive / _act" --> BRM
    BRM --> ET --> PROTO
    PROTO --> BH --> CH --> CDP
    CDP <--> HWND
    CDP --> PERC
    PERC --> PM["PageModel<br/>trust: untrusted-web-content"]
    POL -.->|"authorize / gate"| BRM

    style WEBVIEW fill:#0d1b2a,stroke:#1b98e0,color:#e6f7ff
    style RUST fill:#1a1423,stroke:#9d4edd,color:#f3e8ff
    style NATIVE fill:#1c1c1c,stroke:#adb5bd,color:#f8f9fa
    style PM fill:#fff3cd,stroke:#d39e00,color:#000
```

### How it actually works

1. **Spawn** — `chromium_host.rs` launches `chrome.exe` with `CREATE_NEW_CONSOLE` + `SW_HIDE`, `--user-data-dir`, `--remote-debugging-port`, `--remote-debugging-address=127.0.0.1`.
2. **Locate** — `find_browser_hwnd_by_pid` (`:279`) finds the window by PID **requiring class `Chrome_WidgetWin_1`**.
3. **Reparent** — `attach_browser_window` (`:370`) parents that HWND into the Octavius client area. The browser gets real tabs, a real omnibox, and real downloads for free.
4. **Drive** — `cdp_client.rs` speaks WebSocket CDP via `tungstenite`.
5. **Perceive** — `perception/cdp/observe.rs` builds a `PageModel` tagged `trust: "untrusted-web-content"` with per-tab budget and refs.

Executable resolution order: `OCTAVIUS_BROWSER_EXE` → `<exe-dir>/browser/chrome.exe` → `chromium.exe` → pinned dev path → fail (`chromium_host.rs:179-230`).

### Two halves, two owners

| Rule | Why |
|---|---|
| `embedded-surface.ts` — React owns **layout**, native owns **lifetime** | A `ResizeObserver` misses *position* changes at the `xl` breakpoint; reports were dropped rather than coalesced; bounds and visibility were two separate commands |
| `host-state.ts` — `status()` is **introspection, not a mechanism** | A panel that polls once on mount is the invisible-browser bug. Every liveness edge arrives as an **event**; `running` derives from host liveness |
| `acceptHostView` rejects stale snapshots by `(sessionGeneration, viewSeq)` | A late-arriving snapshot must not resurrect a stale URL |

### Commands ✅ — 33 `octavius_browser_*`

| Group | Count | Commands |
|---|---:|---|
| **Host** | 13 | `host_ensure` `host_set_bounds` `host_set_surface` `host_geometry_proof` `host_set_visible` `host_session_info` `host_destroy` `host_runtime_version` `auth_prompt` `set_popup_policy` `status` `close` `diagnostics` |
| **Window** | 2 | `window_front` `window_minimize` |
| **Agent dialect** | 9 | `open` `command` `perceive` `act` `stop` `authorize` `list_sessions` `clear_session` `import_download` |
| **Research** | 8 | `research_{status,expand,takeover,resume,start,discover,acquire,fulfill}` |
| **Timeline** | 1 | `add_to_timeline` |

`octavius_browser_perceive` is **typed** (returns a Rust-validated `PageModel` with trust tag and budget) while `octavius_browser_command` is an **untyped passthrough** that silently drops those fields. They are deliberately separate — a caller that cannot see the difference will describe an unvalidated model as a checked one.

### The frozen product contract

`docs/browser-architecture-contract.md` records twelve invariants. Nine are live; **#6** (user can browse without the agent) and **#10** (browser survives agent stop) are pending phases 2–3. Ownership model: `None → Agent → User → Paused`, enforced by `OWNERSHIP_LOCKOUT_ACTIONS`.

---

## 🤖 Agent X (AI Subsystem)

A **two-half** system. **The API key never leaves Rust.**

```mermaid
flowchart TB
    MSG(["💬 User message"]) --> PLAN["capability-planner<br/>planRequest(text, slash, attached)"]
    PLAN --> P["Plan {profiles, activeTools,<br/>requiresToolCalling, requiresVision}"]
    P --> PROF["tool-profiles<br/>18 profiles × 32 families"]
    PROF --> TS["ToolSet subset<br/>of 185 registry tools"]
    TS --> GS["gatewayStream({messages, tools, stream:true})"]
    GS --> INV{{"invoke octavius_ai_stream<br/>streamId registered BEFORE first byte"}}
    INV --> VAULT["Rust: vault attaches bearer auth"]
    VAULT --> SSE["provider /chat/completions — SSE"]
    SSE --> CH["Channel&lt;GatewayEvent&gt;<br/>text_delta · reasoning<br/>tool_call_delta · usage · error · done"]
    CH --> RUN["agent-run state machine — 10 states"]
    RUN --> TC{"tool_call_delta?"}
    TC -->|"yes"| PRE["preconditions → approval-policy"]
    PRE --> HANDLER["registry tool handler"]
    HANDLER --> TR["tool_result → next turn"]
    TR --> GS
    TC -->|"no"| DONE["done {finish_reason}"]

    CANCEL(["cancelRun(reason)"]) --> CANC{{"octavius_ai_cancel"}}
    CANC -.->|"ACTION_CANCELLED + channel disposed"| GS

    TRACE["ai-trace.ts webview"] -.-> TRC{{"octavius_ai_trace"}}
    TRC -.-> LOG["ai-trace.log — redacted, 8 MiB ring"]

    style PLAN fill:#fff3cd,stroke:#d39e00,color:#000
    style INV fill:#d1ecf1,stroke:#0c5460,color:#000
    style CH fill:#d1ecf1,stroke:#0c5460,color:#000
    style LOG fill:#f8d7da,stroke:#c82333,color:#000
```

### Counts ✅

| Thing | Count | Location |
|---|---:|---|
| Capabilities | **188** | `ai/capability-map.ts:90-3043` |
| Registry tools | **185** | `ai/tools/registry.ts:226` `buildEditorTools()` — 34 builders |
| Capability families | **32** | `ai/tools/tool-catalog.ts:31-104` |
| Tool profiles | **18** | `ai/tools/tool-profiles.ts:24-97` |
| Agent run states | **10** | `ai/runtime/agent-run.ts:22-39` |
| `GatewayEvent` variants | **7** | `ai/gateway/gateway-client.ts:24-53` |
| AI source files | **87** (874 KB) | `ai/` |

**Capability categories:** `research 52` · `clip 21` · `effect 18` · `grading 13` · `read 12` · `keyframe 8` · `transport 8` · `project 8` · `media 7` · `text 6` · `marker 6` · `track 6` · `sequence 4` · `help 4` · `transition 3` · `motion 3` · `selection 3` · `view 2` · `render 2` · `caption 2`

**Status split:** 185 `implemented`, 3 `ui-only` (`new_project`, `open_project`, `save_project` — excluded from the registry by `CATALOG_EXCLUDED` at `tool-catalog.ts:136-140`).

**Profiles → families:** `editor_core` (11 families) · `web` · `deep_browser` · `media` · `extract` · `caption` · `export` · `keyframe` · `color` · `mask` · `audio` · `media_library` · `vision` · `sequence` · `motion` · `render` · `help` · `research_only`

The planner's job is to make it **structurally impossible** for a plain edit request to receive a browser tool it cannot meaningfully call: browser-flagged tools are dropped from every profile except `deep_browser` and `extract` (`BROWSER_PROFILES`, `tool-profiles.ts:100`).

### The vault

`apps/desktop/src-tauri/src/ai/credentials.rs`:

- `SERVICE_NAME = "studio.octavius.editor"`, `LLM_ACTIVE_META = "llm/active"`.
- A **session** credential (in-memory `Zeroizing<String>`) and a **persisted** credential (OS vault via `keyring 3` + `windows-native` → Windows Credential Manager / DPAPI).
- Without `windows-native` it silently falls back to a per-entry in-memory mock — set succeeds, cross-entry get returns `NoEntry`.
- `configure()` is **write-only**. `activate()` persists a *marker*, never the secret, so a restart restores the active provider without loading the key.

### Security

`ai/security.rs` — `redact_secrets` scans for `SECRET_PREFIXES = ["sk-", "pk-", "rk-", "org-", "AI-", "api-"]`, bearer tokens, and case-insensitive query keys; `MAX_BODY_BYTES = 8 MiB`; `validate_provider_url` blocks bad schemes and embedded credentials. Redaction survives multibyte characters and never panics on dense unicode.

### Retry policy

`MAX_SLEEP = 60 s`. Rate-limit retries **twice** then gives up. Gateway errors and network get **one** retry. Client errors (4xx) **never** retry. Post-stream timeout never retries. `RETRY_MARKER = "__RETRY__"` is injected as a synthetic event so a retried stream stays distinguishable.

> `octavius_ai_stream` registers the `stream_id` **before the first byte**, so `octavius_ai_cancel` is valid immediately. The channel is always disposed on terminal event, error, or cancel. Unknown cancel ids return `false` — a no-op, never an error.

### Why `octavius_ai_trace` exists

The half of a run that decides whether the provider is ever reached — planner mode, tool payload size, the two-turn readiness probe, per-step token usage — executes **entirely in the webview**, where native-only logging cannot observe it. And the previous sink (`println!`) is discarded by a console-less Windows GUI process. Fire-and-forget, never awaited on a request path; writes only `k=v` shape data, never message text or key material.

---

## 🔁 Data & Control Flow

### Edit loop

| Mode | Path | Mechanism |
|---|---|---|
| **Web** | `Component → useEngineDispatch() → EditorCommand → engineStore.dispatch → reducer → new State → subscribers → useEngineSelector(shallowEqual) → re-render` | Pub/sub, `MAX_HISTORY = 10` (`engine-core.ts:935`), `skipPlayhead` subscription option |
| **Desktop** | `React → invoke("octavius_dispatch", {command}) → Store::dispatch → frame_cache.clear() + preview_snapshot.invalidate() + emit("octavius://project-changed", {revision, changed[]}) → UI hydrates read-only` | Tauri IPC; `bridge/native-event-bridge.ts` mirrors `changed` slices so untouched state is not re-read |

### Media import (native-only)

Import is a single path. The retired browser pipeline (WebCrypto hash → `blob:` URL → OPFS copy → WASM probe) is gone: every byte enters through the shell, lands in project-owned content-addressed storage, and is addressed by an asset-protocol URL the Rust resolver can decode.

```mermaid
sequenceDiagram
    participant F as File (webview)
    participant N as Native storage
    F->>N: octavius_ingest_blob_start({fileName})
    N-->>F: {uploadId}
    loop chunks
        F->>N: octavius_ingest_blob_chunk({uploadId, chunkBase64})
    end
    alt success
        F->>N: octavius_ingest_blob_finish({uploadId})
        N-->>F: ImportResult {id, source_name, kind, duration_ms, width, height, fps, path, size_bytes, mime}
    else failure
        F->>N: octavius_ingest_blob_abort({uploadId})
        Note over N: staged bytes deleted<br/>a half-written upload is never finishable
    end
```

`ImportResult.path` is the canonical identity (`<appdata>/projects/project-<id>/assets/<hash16>.<ext>`); `source_name` preserves the user's filename for the panel. Both stores register the identical row under one id — `AddMediaAsset` is idempotent by id on both reducers, so the mirror is never a duplicate. Off-shell, import reports a failure naming the missing desktop app instead of silently producing a `blob:` row that would die on reload anyway.

### Events ✅ — 12 distinct `octavius://` names

| Event | Emitted from |
|---|---|
| `octavius://project-changed` | `lib.rs:507` |
| `octavius://playback-tick` · `-anchor` · `-ended` | `lib.rs:6246` · `:6167` · `:6188` |
| `octavius://export-progress` · `-done` | `lib.rs:5585` · `:5911` |
| `octavius://preview-frame` | `preview_sink.rs:443` |
| `octavius://browser-host-state` | 7 sites |
| `octavius://browser-event` | 4 sites |
| `octavius://browser-tab-event` · `-model` · `-download` | `host.rs` ×3 · `lib.rs:1533` · `runtime.rs:49` |

> `octavius://export-done` fires **exactly once**. `octavius://project-changed` never fires for transport-only mirrors.

---

## 📡 IPC Surface Reference (129 commands)

All **129** are `octavius_*`-prefixed, defined in `lib.rs`, and registered in `tauri::generate_handler![…]` at `lib.rs:7773` (entries `7774-7902`). Verified 1:1 — nothing defined-but-unregistered, nothing registered-but-undefined.

| Domain | Count | Commands |
|---|---:|---|
| **Browser** | **33** | `status` `open` `close` `command` `perceive` `act` `stop` `authorize` `diagnostics` `list_sessions` `clear_session` `import_download` `add_to_timeline` `auth_prompt` `set_popup_policy` `window_front` `window_minimize` `host_{ensure,set_bounds,set_surface,geometry_proof,set_visible,session_info,destroy,runtime_version}` `research_{status,expand,takeover,resume,start,discover,acquire,fulfill}` |
| **AI gateway** | 12 | `status` `configure` `clear` `generate` `stream` `cancel` `discover` `test` `stream_probe` `trace` `trace_path` `activate_provider` |
| **Audio** | 10 | `load` `play` `pause` `seek` `set_volume` `set_fade` `playhead` `is_active` `diagnose` `waveform_bytes` |
| **Playback** | 10 | `play` `pause` `stop` `seek` `step_frame` `set_rate` `set_loop` `get_transport` `tick` `sync_from_store` |
| **Preview** | 5 | `config` `get_config` `diagnostics` `readback` `decode_diagnosis` |
| **Cache** | 5 | `stats` `clear` `set_capacity` `invalidate` `tier` |
| **Media ingest** | 10 | `probe_media` `pick_media` `import_media` `drop_media` `extract_thumbnail` `assets_init` `ingest_blob_{start,chunk,abort,finish}` |
| **Dispatch / history / clipboard / effects** | 14 | `dispatch` `undo` `redo` `undo_redo_state` `batch_{begin,end,cancel}` `clipboard_{copy,paste,cut}` `effect_{copy,copy_all,paste}` `shape_add` |
| **Project I/O** | 4 | `project_{save,load,hydrate}` `pick_project_file` |
| **Export** | 4 | `export_{start,status,cancel,clear}` |
| **Keyframes** | 4 | `keyframe_{add,update,remove,move}` |
| **Search / extract** | 4 | `web_search` `media_search` `media_fetch` `research_extract` |
| **Masks** | 3 | `mask_{add,update,remove}` |
| **Render / scene** | 3 | `render_frame` `evaluate_scene` `evaluate_scene_at_playhead` |
| **Core / diagnostics** | 8 | `ping` `versions` `new_project` `runtime_status` `get_project` `store_revision` `get_media` `perf_snapshot` |

**Total: 129.** ✅ Re-derive with:

```powershell
$h = (Get-Content apps/desktop/src-tauri/src/lib.rs)[7773..7902] -join "`n"
([regex]::Matches($h,'octavius_[a-z_]+') | %{$_.Value} | Sort-Object -Unique).Count   # 129
```

**Off-shell contract:** every command resolves `null` / `false` — never an error — when `invoke` is unavailable (web build, unit tests), so the browser path stays in charge.

---

## 🧾 Feature Inventory

| Domain | Implemented (in code) | Partial / Guarded |
|---|---|---|
| **Timeline** | Video/Audio/Text/Caption/Overlay/MotionGraphic tracks with `TrackGroup.pairedTrackId`; clips with `display`+`trim`+`transform`; linked clips (`linkGroupId`); `RIPPLE_DELETE` with `planRippleDelete` scoping `all-unlocked \| selected-tracks` + `preserveLinkedSync`; `CLONE_CLIP_TO_NEW_LANE`; magnetic snap; Mark In/Out; lock/hide/mute per track; waveforms; preview cache bar; timeline markers | Slip/Slide/Rolling/Razor/RateStretch tools present behind guards |
| **Effects** | 46 video effects with `executionProfile` backend selection; 24 audio effects; per-clip `appliedEffects[]`; mask-aware `apply_effects`; keyframable params | GPU fallback chain `preferred → [webgl, canvas2d]`; some Film Impact FX are param shells pending shader wiring |
| **Transitions** | 67 registered kinds, 2,362 lines of GLSL, ping-pong FBO compositor, placement `IN\|OUT\|BETWEEN`, alignment `center\|start\|end`, handle clamping with warning | VR transitions are parity wrappers |
| **Text / Captions** | `text`+`caption` clips; per-word template styles; 124 font definitions across 15 categories, 992 font records; fill/gradient/glass/stroke/glow/shadow; autocaption → word-level SRT → clip-per-word | 42+ animations, entrance/loop/exit per character |
| **Color** | Lumetri 7 modules via `createColorGradingPipeline`; `GlobalGradingState` + `parse_global_grading` + preflight validators; scopes (waveform/parade/vectorscope/histogram) | DaVinci-style `<workspace color>` toggle |
| **Keyframes / Masks** | `keyframesByClip: Record<clipId, Record<property, KeyframeTrack>>`; `Keyframe{id,value,timeMs,interpolation}`; masks `oval\|rect\|custom` with feather, expansion, inversion | Bulk `SET_KEYFRAME_TRACK/REMOVE/CLEAR`; curve-editor Revert uses `cancelBatch(restore)` |
| **Media / Audio** | Native probe (kind/dims/fps/hash/size/mime), transactional import, native thumbnails, 24 DSP FX, `AudioSink` following transport | `nativeOptIn` gates `pick_media`; browser keeps blob + OPFS when off |
| **Rotoscope** | Clip flags `isRotoscopeSubject/matteSetId/matteVersion/matteQuality`, IndexedDB matte store, MediaPipe Selfie Segmentation worker, `sendTextBehindRotoscopeSubject` lane rule | Fully client-side — no Python dependency |
| **Preview** | Transport clock mirroring, per-frame LRU `FrameCache`, `SnapshotCache` gated by `is_render_relevant`, newest-wins scheduler + `PreviewRing` | Native preview **opt-in** until GATE 2; the Remotion `<Player>` was removed in Phase 4 |
| **Agent X** | 188 capabilities / 185 tools / 18 profiles / 32 families; request scoping; approval cards for destructive tools; 10-state run machine; 2-turn agent probe; vault-authoritative activation; dual trace | Browser tools only in `deep_browser` / `extract`; `inspect_frame` requires vision |
| **Browser agent** | Owned Chromium with real chrome; typed perceive/act with trust tags; one-time session+page-state-bound authorization; ownership lockout; research session; media/search extractors | Contract invariants #6 and #10 pending; `host.rs` still carries dead WebView2 vocabulary |
| **Interchange** | `classify` → `buildBakeGroups` → `buildPrunedSnapshot` → `buildPackage`; runtime `bake_inner` / `package_inner`; ProRes 4444 `yuva444p10le` | OMF/AAF/EDL are placeholders |
| **Captions** | 15-step pipeline; job API + WebSocket progress; autocaption wiring | Global consistency pass is commented out at `main.py:174` |
| **Project I/O** | `project_{save,load,hydrate}` (bare JSON + legacy envelope, loud on shape mismatch); history 10 web / 120 native; `beginBatch`/`endBatch` coalescing | `Save As` / `Save a Copy` / `Save as Template` are placeholders |

---

## 🧰 Tech Stack (pinned)

| Layer | Dependency | Version |
|---|---|---|
| **Web** | `next` | `^16.0.7` |
| | `react` / `react-dom` | `^19.0.0` |
| | `remotion` + `@remotion/{cli,renderer,three,transitions,shapes,paths,media-utils,lottie}` | `4.0.448` |
| | `@ffmpeg/ffmpeg` / `core` / `util` | `^0.12.15` / `^0.12.10` / `^0.12.2` |
| | `ai` / `@ai-sdk/{react,openai-compatible}` | `^7.0.83` / `^4.0.86` / `^3.0.39` |
| | `tailwindcss` / `@tailwindcss/postcss` | `^4` |
| | `zustand` / `zod` / `kysely` / `framer-motion` | `^5.0.14` / `^3.25.3` / `^0.28.2` / `^11.18.2` |
| | `@octavius/connector` | `file:../../connector` |
| | `@biomejs/biome` / `tsx` / `typescript` | `1.9.4` / `^4.20.3` / `^5` |
| **Engine (Rust)** | `serde` / `serde_json` / `uuid` / `thiserror` / `anyhow` / `parking_lot` | `1` / `1` / `1` v4+serde / `1` / `1` / `0.12` |
| | `cpal` (optional, `audio-device` feature) | `0.15` |
| **Export (Rust)** | `wgpu` / `ffmpeg-next` / `symphonia` / `rubato` | `0.19` / `6` / `0.5 all` / `0.14` |
| | `axum` / `reqwest` / `tokio` / `tokio-tungstenite` | `0.7 multipart` / `0.12 blocking` / `1 full` / `0.24` |
| | `mp4` / `ab_glyph` / `image` / `rayon` / `num-rational` | `0.14` / `0.2` / `0.25` / `1.10` / `0.4` |
| **Shell (Rust)** | `tauri` | `2` `protocol-asset` |
| | `tauri-plugin-dialog` / `tauri-plugin-fs` / `@tauri-apps/cli` | `2` / `2` / `^2` |
| | `keyring` / `zeroize` / `rfd` | `3 windows-native` / `1` / `0.14` |
| | `tungstenite` | `0.24` (raw CDP WebSocket) |
| | `png` / `base64` / `sha2` / `hex` | `0.17` / `0.21` / `0.11.0` / `0.4.3` |
| | `webview2-com` / `windows` (Windows only, exact pins) | `=0.38.2` / `=0.61.3` |
| **Browser** | Chromium for Testing | **157.0.8090.0** (pinned + SHA-256, build-failing gate) |
| **Connector** | `typescript` / `tsx` | `^5.9.3` / `^4.23.13` |
| **Caption backend** | `whisperx` · `faster-whisper` · `groq` · `sentence-transformers` · `pyspellchecker` · `librosa` · `soundfile` · `numpy` · `langdetect` · `pydub` · `fastapi` · `uvicorn[standard]` · `aiosqlite` · `python-multipart` · `aiofiles` · `python-dotenv` · `websockets` | 17 packages, **no version pins** |
| **Caption frontend** | `next` / `react` / `tailwindcss` / `zustand` | `14.2.29` (exact) / `^18.3.1` / `^3.4.17` / `^5.0.14` |

> **No root workspace file.** There is no root `package.json`, `pnpm-workspace.yaml`, or `Cargo.toml`. Lockfiles are per-subtree, and there are **three independent Cargo workspaces** (`rust/engine`, `rust/export`, `apps/desktop/src-tauri`) each with its own `Cargo.lock` — `cargo` must be invoked per manifest.
>
> **One toolchain pin exists in the whole repo:** `rust/export/rust-toolchain.toml` (`channel = "stable"`). No `.nvmrc`, no `packageManager`, no `engines` in any `package.json`. Node 20 and pnpm 10 appear **only in CI**.

---

## 🚀 Installation & Running

> **Package manager:** `pnpm`. Do **not** run `npm install` inside `apps/editor-ui` — it creates a conflicting `package-lock.json` next to `pnpm-lock.yaml`.

```bash
# ── 0) Clone ────────────────────────────────────────────────────────────────
git clone https://github.com/samm329-ui/Octavius_Studio_Native.git
cd Octavius_Studio_Native

# ── 1) Web editor — Next.js on http://localhost:3000 ────────────────────────
cd apps/editor-ui
pnpm install
pnpm dev              # webpack (scripts/dev-stable.js) — crash-restarting supervisor
pnpm dev:turbo        # or turbopack
pnpm build            # tsc -p ../../connector/tsconfig.json && next build
pnpm typecheck
pnpm lint             # scoped: browser-agent + 2 tool modules + 3 contract tests
bash -c 'pnpm test'  # 200 suites — needs a bash-like shell for the glob

# ── 2) Desktop shell — Tauri 2 (Rust toolchain required) ───────────────────
cd apps/desktop
pnpm dev:web          # terminal 1 — editor dev server
pnpm dev              # terminal 2 — tauri dev

cd src-tauri
cargo check
cargo test            # incl. tests/smoke_startup.rs

# ── 3) Native engine ───────────────────────────────────────────────────────
cd ../../rust/engine
cargo check
cargo test -p octavius-core -p octavius-app
cargo test -p octavius-app --test lock8_effects_boundary
cargo test -p octavius-app changed_slices
cargo test -p octavius-app preview_default

# ── 4) Frozen export runtime ────────────────────────────────────────────────
cd ../export
cargo test            # 39 test files; needs ffmpeg/ffprobe for the bake suite

# ── 5) Connector ────────────────────────────────────────────────────────────
cd ../../connector
npm install && npm run build && npm test    # 6 suites

# ── 6) AI captions — Python 3.10+, FFmpeg, GROQ_API_KEY ────────────────────
cd ../power-word-detection
pip install -r requirements.txt
cp .env.template .env        # set GROQ_API_KEY and FFMPEG_PATH
python -m uvicorn backend.main:app --reload --port 8000
#   → http://localhost:8000/api/health
# Windows one-click: start.bat

cd frontend && pnpm install && pnpm dev      # Next 14 caption UI
```

**Ports:** web `3000` · caption backend `8000` · export runtime serves `127.0.0.1:{port}/exports/` · connector zip downloads from the same origin.

**Browser runtime:** Chromium 157 lives at `apps/desktop/src-tauri/browser-runtime/`. ⚠️ **Only `manifest.json` and `README.txt` are committed** — the ~350 MB payload is gitignored (`.gitignore:207-209`), so a fresh clone has **no browser binary** until you populate it. `build.rs` fails the build if the staged manifest does not validate. There is no `fetch-chromium.mjs` any more. Resolution order: `OCTAVIUS_BROWSER_EXE` → `<exe-dir>/browser/chrome.exe` → `chromium.exe` → pinned dev path.

**Rotoscope** runs entirely client-side (`rotoscope/browser/` worker + IndexedDB) — no Python dependency.

---

## 🛡️ Verification & Guards

### The tripwire ✅ — passes right now

```bash
node verify/bridge-wiring-gate.mjs --recount
```

```
bridge-wiring gate — ledger §10.5 / App. F.6 / GATE 1.1
-----------------------------------------------------
EditorCommand variants      : 97
Tauri commands defined      : 129
Tauri commands registered   : 129
UI bridge callers           : 125
Allow-listed wired surfaces : 123
-----------------------------------------------------

OK (recount)
```

`verify/bridge-wiring-gate.mjs:325` `run()` enforces **six rules**:

1. Every command in `generate_handler![]` has a matching `fn octavius_*`. The inverse is a **warning** only ("dead endpoint").
2. Every UI invocation is wired — FAILs on an un-allow-listed core-plugin command, a malformed `plugin:`, an unregistered command, or a registered-but-un-allow-listed one.
3. `@tauri-apps/*` imports and `octavius://` event names count as wiring.
4. **Stale** allow-list entries FAIL (an allow-listed command the shell does not register).
5. **Unused** allow-list entries FAIL.
6. **Provability** — each of the 123 entries needs a non-blank `reason`, a non-blank `ledger` anchor, and a `contractTest` that (a) stays inside the repo, (b) matches `/\.(test|spec)\.(ts|tsx|js|jsx|mjs)$/`, (c) **exists**, and (d) actually references the surface as a string literal after comment stripping.

> A gate that has never failed is not a gate — `verify/bridge-wiring-gate.test.mjs` runs the **negative tests first** in CI, proving the tripwire fires.

### Other guards ✅

```bash
node verify/upload-store-facade-gate.mjs
# PASS — the timeline path routes lane/clip through the facade.
```

Guards **Lock 1** (one dispatch facade): `upload-store.ts` may not call `engineStore.dispatch(addTrack(` / `addClip(` directly, and `motion-graphics-tools.ts` may contain **no** bare `engineStore.dispatch(` at all — reads via `getState()` stay legal. Both must still reference `dispatchEditorCommand(s)`.

### Guard matrix

| Check | Command | Guards |
|---|---|---|
| Bridge wiring | `node verify/bridge-wiring-gate.mjs` | Every UI `invoke` / `plugin:` / `octavius://` reaches a registered command + allow-list entry |
| Bridge negative | `node verify/bridge-wiring-gate.test.mjs` | Proves the tripwire actually fires |
| Upload facade | `node verify/upload-store-facade-gate.mjs` | Lock 1 — one dispatch path |
| Lock 8 boundary | `cargo test -p octavius-app --test lock8_effects_boundary` | No effect/transition DSP leaks into Rust |
| Lock 3 slices | `cargo test -p octavius-app changed_slices` | `changed_slices()` names real `Project` fields |
| Lock 6 policy | `cargo test -p octavius-app preview_default` | Native preview stays opt-in until proof |
| Lock 2 authority | `node --import tsx --test apps/editor-ui/tests/native-authority-contract.test.ts` | Rust is sole writer in native mode |
| Browser perception | `node --import tsx --test apps/editor-ui/tests/browser-perception-contract.test.ts` | The retired Node worker **stays** retired |
| Startup smoke | `cargo test -p octavius-tauri-shell --test smoke_startup` | Shell boots and probes |
| Canonical parity | `.github/workflows/canonical-parity.yml` | 4 jobs: `ts-parity`, `rust-parity`, `transition-parity`, `perf-budget` |

### CI workflows (2)

| Workflow | Trigger | Jobs |
|---|---|---|
| `bridge-wiring-gate.yml` | **always** — bare `on: push, pull_request`, **no path filter** (deliberate: a nested `invoke(...)` must not slip past review) | 1 job, 4 steps |
| `canonical-parity.yml` | path-scoped to the canonical schema, render/evaluation sources, GPU executor + shaders, render-graph builder | `ts-parity`, `rust-parity`, `transition-parity`, `perf-budget` (TS ≤ 1000 ms, Rust ≤ 500 ms) |

> The push and pull-request path filters in `canonical-parity.yml` are **not identical** — the PR list adds `transition_parity_18.rs`, `gpu/src/{executor,shaders}.rs`, `evaluation/src/{types,transition_catalog}.rs`, and `render-graph/src/builder.rs`.

---

## 📚 Document Index

| Document | Size | What it is |
|---|---:|---|
| `docs/system_INFO/NATIVE_MIGRATION_PLAN_V2.md` | ~41 KB | **The approved plan.** Eight architectural locks, Phases 0–14. Explicitly out of scope: effect DSP math, transition shader execution |
| `docs/system_INFO/RUST_CONVERSION_LEDGER.md` | ~190 KB | Largest doc. Per-command TS ↔ Rust ledger with `file:line` anchors |
| `docs/NATIVE_PARITY_MEMORY.md` | ~47 KB | Live per-surface ownership, gate results, open/parked scopes |
| `docs/NATIVE_IMPLEMENTATION_MEMORY.md` | ~21 KB | Reread anchor for implementation turns — current position, files touched, gates, rust-core protocol rules |
| `docs/system_INFO/AGENT_X_IMPLEMENTATION_PLAN.md` | ~30 KB | Final plan v4.1, LOCKED — one active provider/credential/model per session |
| `docs/system_INFO/AGENT_X_BROWSER_IMPLEMENTATION_PLAN.md` | ~66 KB | Agent X interactive browser specification |
| `docs/browser-architecture-contract.md` | ~7 KB | The frozen 12-invariant browser contract *(partially stale — see below)* |
| `docs/release/CHROMIUM_CUTOVER_NOTES.md` | ~12 KB | What shipped in the Chromium cutover and what remains |
| `docs/system_INFO/CHROMIUM_CUTOVER_PLAN.md` | ~50 KB | The cutover plan itself |
| `docs/story/history.md` | ~6.5 KB | Why this exists: pure-web export was losing customers |
| `docs/system_INFO/docs/` | 11 `.docx` | Architecture document set (`00_Repository_Architecture_Map` … `10_Editor_Feature_Implementation_Index`) |
| `specs/canonical-text-schema/` | 20 fixtures + 20 goldens | The canonical text schema, feature registry, field inventory, perf budgets |
| `rust/engine/docs/native/` | 22 inventories | Generated by `rust/engine/tools/` — the migration audit trail |

`docs/system_INFO/` holds **40** markdown files, plus `Issues/` (9 audits), `agent-x-implementation-plan/` (11 parts), and `docs/` (11 `.docx`).

---

## 🔢 Repo Facts

| Fact | Value |
|---|---|
| Commits | **3,259** |
| Tracked files | **2,098** |
| Contributor | `samm329-ui` (sole) |
| Active range | 2026-09-14 → 2026-10-09 |
| Tauri commands | **129** (12+ domains, all `octavius_*`) |
| Allow-listed surfaces | **123** |
| `AppState` fields | **24** |
| UI bridge callers | **125** |
| EditorCommand variants (Rust) | **97** · (TS union) **85** |
| Agent X | 188 capabilities · 185 tools · 32 families · 18 profiles · 10 run states |
| Browser commands | 33 `octavius_browser_*` |
| Browser protocol | `PROTOCOL_VERSION = "1.2"` — now an in-process command enum, not a wire protocol |
| Tauri events | 12 distinct `octavius://` names |
| Editor UI | 972 `src/` files · 827 in `features/editor` · 29 subsystems · 200 test suites · 15 API routes |
| Effects / transitions / audio FX | 46 / 67 / 24 |
| Fonts | 124 definitions (15 categories) · 992 records |
| Rust workspaces | 3 (`rust/engine`, `rust/export`, `apps/desktop/src-tauri`) |
| Rust crates | 4 engine + 16 export + `tests` + 1 excluded bootstrap + TS sdk |
| Rust lines | engine 64,924 · export 84,608 · shell 66 files / 2,440 KB |
| Test files | 200 editor-ui · 39 export · 6 connector · 6 engine · python |
| CI workflows | 2 |
| Chromium | 157.0.8090.0 (pinned + SHA-256) |
| Docs | 60 markdown + 11 `.docx` |

---

## ⚠️ Known Drift (Do Not Trust)

Verified defects found while auditing this repository. Listed because a README that hides them is worse than no README.

| # | Issue | Evidence |
|---|---|---|
| 1 | **`packaging/scripts/build-release.ps1` cannot build.** It runs `cargo build --release --bin OctaviusStudio` from `apps/desktop`. The only declared bin is `octavius-tauri-shell` (`src-tauri/Cargo.toml:8`), and there is **no `apps/desktop/Cargo.toml`**. Step 1 fails on both counts. | `build-release.ps1:14-26` |
| 2 | **The MSI omits the browser runtime.** The release script treats a missing Chromium as fatal ("a release whose browser is missing is a release whose entire Agent X browser feature is dead"), stages it into the ZIP — then `Product.wxs` installs only `OctaviusStudio.exe`, `ffmpeg.exe`, `ffprobe.exe`. | `Product.wxs:13-26` |
| 3 | **`pnpm test` is shell-dependent.** The glob `tests/*.test.ts` is expanded by the shell, so it fails under PowerShell/cmd. CI never runs the script — it invokes files directly. | `package.json:18` |
| 4 | **Stale AI counts in code comments.** `tool-catalog.ts:5` and `tool-profiles.ts:15` both say "162 registry tools / 45 reachable / 117 stripped". The registry is **185**. | verified against `registry.ts` |
| 5 | **A cited test does not exist.** `tool-catalog.ts:16` names `tests/tool-catalog.test.ts` as the enforcing test. No such file exists anywhere in the repo. | verified |
| 6 | **`browser/host.rs` carries dead architecture.** Its module docs describe WebView2 in a `WS_CHILD` window, its error codes are `BROWSER_HOST_{ENV_FAILED,RUNTIME_BROKEN,CONTROLLER_FAILED}`, and the entire COM implementation is `#[cfg(all(windows, test))]`. `BrowserHost` is now a one-field newtype (`host.rs:598-601`) delegating to `chromium_host::Shared`. | `host.rs:1-71`, `:598-601`, `:1013` |
| 7 | **`docs/browser-architecture-contract.md` premise is stale.** It states the webpage is native WebView2. Production runs packaged `chrome.exe` with a reparented HWND over WebSocket CDP. Invariants #4 and #5 read differently against that reality. | `browser-architecture-contract.md:5` |
| 8 | **`docs/system_INFO/cef-integration-status.md` is superseded.** Its path line ends `BrowserHost → cef_host → CEF`. No `cef_host` module exists. The C ABI survives in exactly one live reference — `cdp_client.rs` — plus the gated `native/cef-host/` tree. | `mod.rs:1-36` |
| 9 | **`CHROMIUM_CUTOVER_NOTES.md` lists a blocked edit that has landed.** Edit 1 (adding `&self.inner` to `chromium_host::auth_prompt`) is present at `host.rs:872-874`. Edits 2–4 appear unapplied. | `host.rs:872` |
| 10 | **`ffmpeg-next` is a dead workspace dependency** in `rust/export` — declared at `Cargo.toml:64`, referenced by no crate. | `rust/export/Cargo.toml:64` |
| 11 | **`apps/desktop/package.json` description references `../video-editor`** — a path that does not exist. | `package.json:5` |
| 12 | **`octavius_cef.cpp` at the repo root is 0 bytes.** The real source is `native/cef-host/src/octavius_cef.cpp` (1,464 lines). CEF deletion is gated, not done. | `git ls-files` |
| 13 | **Caption pipeline step 11 (global consistency pass) is a deliberate no-op**, commented out with the reason *"passing the entire text through the LLM destroys the exact chunk-level temporal boundaries"* — while the surrounding steps are numbered as if it runs. Steps 8 and 9 are also interleaved (9 executes at `:131`, 8 at `:141`), so the numbering does not match execution order. | `main.py:172-174` |
| 15 | **A fresh clone has no browser binary.** `.gitignore:207-209` excludes `browser-runtime/*` and re-admits only `manifest.json` + `README.txt`. | `.gitignore:207` |
| 14 | **No `LICENSE` file is tracked**, though both Cargo workspaces declare `license = "MIT"`. | `git ls-files` |

---

<div align="center">

**Built for creators who want NLE-grade timeline, GPU effects, AI captions, and a grounded browser agent — without leaving the canvas. Web today, Tauri-native tomorrow, same project JSON either way.**

<sub>Next.js · React · Rust · Tauri · wgpu · ffmpeg · Chromium · WhisperX</sub>

</div>