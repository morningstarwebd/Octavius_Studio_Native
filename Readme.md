<div align="center">

# 🎬 Octavius Studio Native

**Hybrid NLE — Next.js editor · Rust engine · Tauri desktop shell · Frozen Rust export runtime · FCP7 connector · Agent X (AI + owned Chromium)**

A timeline-based non-linear editor with a browser-derived UI and Rust-authoritative project state, rendered natively through Tauri, exporting through a frozen `rust/export` engine, and carrying an in-process AI agent plus a real, visible, owned Chromium the user can watch and take over.

[![commits](https://img.shields.io/badge/commits-9417-e8d9e8e?logo=git)](https://github.com/samm329-ui/Octavius_Studio_Native/commits)
[![tracked files](https://img.shields.io/badge/tracked-6559%20files-e8d9e8e)](https://github.com/samm329-ui/Octavius_Studio_Native)
[![tauri commands](https://img.shields.io/badge/IPC-249%20commands%20defined%20%3D%20249%20registered-e8d9e8e)](apps/desktop/src-tauri/src/app.rs)
[![rust crates](https://img.shields.io/badge/rust-12%20engine%20%2B%2018%20export%20%2B%201%20tests-e8d9e8e)](rust)
[![commands](https://img.shields.io/badge/EditorCommand-112%20Rust%20%2F%2089%20TS-e8d9e8e)](rust/engine/crates/octavius-core/src/commands.rs)
[![agent tools](https://img.shields.io/badge/agent-187%20capabilities%20%2F%20184%20tools-e8d9e8e)](apps/editor-ui/src/features/editor/ai)
[![browser](https://img.shields.io/badge/browser-Chromium%20157.0.8090.0-2ea44f)](apps/desktop/src-tauri/browser-runtime)
[![gate](https://img.shields.io/badge/bridge--wiring-gate%3A%20FAIL%2056%20problems-red)](verify/bridge-wiring-gate.mjs)

</div>

---

> **Ground truth for this revision.** Every number below was re-derived from the working tree at commit
> `8e384f78f828908450b3d1e4ba1522684ad63483` (`2026-11-25`). Counts marked ✅ were measured with the
> command shown. **The source is truth — docs summarize, including this one.**
>
> **`video-editor/` does not exist.** The front-end is `apps/editor-ui/`.
> **`services/` does not exist.** The Node browser worker was retired and deleted.
> **Three uncommitted working-tree items are unrelated user work and were not touched by this README
> revision:** `docs/00_INDEX.md`, `docs/STRUCTURE.md`, and the untracked `docs/70_ULTIMATE_STRESS_TEST/`.

### Re-derive the headline numbers (PowerShell from repo root)

```powershell
git rev-list --count HEAD                       # 9417 commits
git ls-files | Measure-Object -Line              # 6559 tracked files
node verify/bridge-wiring-gate.mjs --recount     # 112 / 249 / 249 / 193 / 157 — currently FAIL
node verify/upload-store-facade-gate.mjs         # PASS
```

---

## 📑 Contents

| Orientation | Architecture | Subsystems |
|---|---|---|
| [🎯 Verification Methodology](#-verification-methodology) | [🧭 What It Is](#-what-it-is) | [🏛️ System Architecture](#-system-architecture) |
| [🗺️ Repository Topology](#-repository-topology) | [🧭 The One Write Path](#-the-one-write-path--bridgedispatch-facadets) | [🎛️ Native Preview Pipeline](#-the-native-preview-pipeline) |
| [🔗 Decoder Cursor Isolation](#-decoder-cursor-isolation) | [🎨 The Transition Contract](#-the-transition-contract) | [🌳 Version Control Subsystem](#-version-control-subsystem) |
| [🧩 Editor Panel Map](#-editor-panel-map) | [🅰️ Layer A — editor-ui](#-layer-a--appseditor-ui-nextjs-browser-editor) | [🅱️ Layer B — desktop](#-layer-b--appsdesktop-tauri-shell) |
| [🅲️ Layer C — rust/engine](#-layer-c--rustengine-native-editing-engine) | [🅳️ Layer D — rust/export](#-layer-d--rustexport-frozen-export-runtime) | [🔌 Connector](#-connector-nle-interchange) |
| [🎙️ Caption Pipeline](#-power-word-detection-ai-caption-pipeline) | [🌐 Browser Agent](#-browser-agent-owned-chromium) | [🤖 Agent X](#-agent-x-ai-subsystem) |
| [🔁 Data & Control Flow](#-data--control-flow) | [📡 IPC Surface](#-ipc-surface-reference-249-commands) | [🧾 Feature Inventory](#-feature-inventory) |
| [🧰 Tech Stack](#-tech-stack-pinned) | [🚀 Installation & Running](#-installation--running) | [🛡️ Verification & Guards](#-verification--guards) |
| [⚠️ Known Drift](#-known-drift-do-not-trust) | [🔢 Repo Facts](#-repo-facts) | [📚 Document Index](#-document-index) |
| [📋 Audit Report](#-audit-report-evidence-and-limits) | [🧱 Part II — Code-First Deep Dive](#-part-ii--code-first-deep-dive) | |

---

## 🎯 Verification Methodology

This README was rewritten by reading source first and treating earlier documentation as **claims to check**. Five independent subtree audits covered `apps/editor-ui`, `apps/desktop/src-tauri`, `rust/engine`, `rust/export`, and all sidecars (`connector/`, `power-word-detection/`, `verify/`, `packaging/`, `.github/`, `specs/`, `native/`, root manifests). Every number is anchored to a file path and, where useful, a line number.

**Honest scope statement:** the repository has 6,559 tracked files. The audit was exhaustive at the level of *subtrees, modules, commands, registries, constants, call paths and gates*; it did not literally re-read every one of the 6,559 files line by line. Claims that were not re-measured in this revision are explicitly labelled **historical baseline**.

Per the project's engineering standard, a report distinguishes eight states:

`Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented`

A green suite is not evidence of production integration; a function's existence is not evidence that a production call path reaches it. This document keeps that distinction everywhere — see especially [VCS](#-version-control-subsystem) and [Known Drift](#-known-drift-do-not-trust).

---

## 🧭 What It Is

Octavius Studio Native is **seven coordinated planes** over one shared project model:

| # | Plane | Owns |
|---|---|---|
| 1 | **Web** — `apps/editor-ui` | React UI, the `EngineStore` reducer, panels, the Agent X control plane, and the client bridge to native services |
| 2 | **Native engine** — `rust/engine` | `Project` state, reducer, undo/redo, transport clock, media probe, timeline ops, persistence, VCS — 12 crates |
| 3 | **Shell** — `apps/desktop/src-tauri` | Additive Tauri 2 wrapper that loads the exact editor dev server; one `AppState` (**54 fields**) and **249 `octavius_*` commands** |
| 4 | **Export** — `rust/export` | Frozen headless `ner-*` engine: snapshot → preflight → decode → evaluate → render-graph → GPU/CPU → encode → mux. 18 crates + 1 tests member |
| 5 | **Interchange** — `connector/` | XMEML / manifest / SRT packager for Premiere & Resolve round-trips |
| 6 | **Captions** — `power-word-detection/` | WhisperX + LLM-judge word-timing pipeline and FastAPI job service |
| 7 | **Browser** — `apps/desktop/.../browser/` + `native/cef-host/` | An **owned Chromium 157.0.8090.0**, spawned hidden, reparented into the app window, driven over WebSocket CDP |

### The one architectural idea

> **The UI never changes.** The same React components, command payloads and project JSON — the only thing that moved was the *writer*. Rust is now the sole writer inside the shell; the TypeScript store is the screen's optimistic preview and a read-only subscriber to Rust truth. That is why this was a migration and not a rewrite.

### Current policy

`rust/engine/crates/octavius-app/src/preview_default.rs:86,94`:

```rust
pub const PREVIEW_DEFAULT: PreviewDefault = PreviewDefault::NativeOnly; // :86
pub const PROOF_RECORDED: bool = false;                                 // :94
```

Native rendering is active by default but the **GATE 2 parity proof is not recorded**; flipping `PROOF_RECORDED` alone is rejected by the guard tests at `preview_default.rs:115-198`.

---

## 🏛️ System Architecture

```mermaid
flowchart TB
    subgraph WEB["apps/editor-ui - Next.js 16 / React 19"]
        direction TB
        ES["EngineStore / engine-core/store.ts / MAX_HISTORY = 10"]
        RD["reducer / engine-core/reducer.ts / 89 TS command variants"]
        UI["React UI / features/editor / panels + timeline + scene"]
        BR["bridge/dispatch-facade.ts / ONE write path"]
        AX["Agent X control plane / 187 capabilities / 184 tools"]
        ES --> RD --> UI
        UI --> BR --> ES
    end

    subgraph SHELL["apps/desktop/src-tauri - Tauri 2"]
        direction TB
        AS["AppState - 54 fields / state/core.rs:43"]
        IPC["249 octavius_* commands / app.rs generate_handler!"]
        PV["Preview pipeline / scheduler + ring + delivery"]
        FS["FrameStream Tauri channel / ORPV v2"]
        EX["Export queue - single flight"]
        AI["AI gateway / vault + SSE + retry + trace"]
        BRS["BrowserRuntimeManager / 37 top-level modules"]
        AS --- IPC
    end

    subgraph NATIVE["rust/engine - 12 crates / 155204 lines"]
        direction TB
        CORE["octavius-core / 56427 lines / model + commands + reducer"]
        APP["octavius-app / Store + persistence + timeline ops"]
        VCS["octavius-vcs / 46760 lines / DAG + merge + adapters"]
        PB["octavius-playback / clock + FrameCache + fast path"]
        FMT["octavius-format / atomic write + recovery"]
        APP --> CORE
    end

    subgraph EXPORT["rust/export - 18 crates + tests member (frozen)"]
        direction LR
        SNAP["snapshot + preflight"] --> EV["evaluation"] --> RG["render-graph"] --> GPU["gpu + WGSL"]
        RG --> CPU["renderer CPU mirror"]
        GPU --> ENC["encoder"]
        CPU --> ENC
        DEC["decoder + cursor windows"] --> GPU
        ENC --> AUD["audio mixer"] --> MUX["muxer"]
    end

    subgraph SIDECAR["Sidecars"]
        CON["connector / XMEML + manifest + SRT"]
        PWD["power-word-detection / FastAPI + Next"]
    end

    subgraph CHROME["Owned Chromium 157.0.8090.0"]
        WIN["reparented HWND / real tabs / omnibox / downloads"]
    end

    UI -->|invoke octavius_dispatch| IPC
    AX -->|octavius_ai_stream| AI
    AX -->|octavius_browser_*| BRS
    IPC --> AS
    AS --> APP
    AS --> VCS
    AS --> PB
    AS --> PV --> FS
    AS --> EX
    EX --> SNAP
    MUX --> CON
    UI --> PWD
    BRS -->|tungstenite CDP| CHROME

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
    U["User action"] --> CMD["EditorCommand"]
    CMD --> FAC["dispatch-facade / local leg FIRST"]
    FAC --> WS["local EngineStore.dispatch / optimistic preview"]
    WS --> WRED["new State -> listeners -> useEngineSelector"]
    FAC -->|inside Tauri| RS["Store::dispatch / Rust reducer"]
    RS --> FC["frame_cache.clear + snapshot.invalidate"]
    RS --> EV["emit octavius://project-changed / revision + changed[]"]
    EV --> HY["webview hydrates READ-ONLY"]
    FC --> RENDER["preview re-renders"]

    style EV fill:#f8d7da,stroke:#c82333,color:#000
    style HY fill:#d1ecf1,stroke:#0c5460,color:#000
```

> **Transport mirrors never publish.** `octavius_dispatch` classifies transport mirrors with
> `changed_slices::is_transport_mirror` (`octavius-app/src/changed_slices.rs:284-295`, 7 variants)
> plus an explicit `SetPlayhead|SetPlaying|SetPlaybackRate` match (`commands/dispatch.rs:133-169`).
> A playhead tick does not clear the frame cache and does not emit `project-changed`.

---

## 🗺️ Repository Topology

✅ `git ls-files` at `8e384f78f`: **6,559 tracked files, 9,417 commits**.

```mermaid
flowchart LR
    ROOT["Octavius_Studio_Native / 6559 tracked files / 9417 commits"]
    ROOT --> R["rust/ 2886"]
    ROOT --> A["apps/ 1813"]
    ROOT --> D["docs/ 1424"]
    ROOT --> V["verify/ 219"]
    ROOT --> PWD["power-word-detection/ 69"]
    ROOT --> C["connector/ 63"]
    ROOT --> S["specs/ 53"]
    ROOT --> N["native/ 6"]
    ROOT --> PKG["packaging/ 2 · .github/ 2 · tools/ 7 · scripts/ 1 · dev/ 4"]

    A --> A1["editor-ui/ - the real front-end"]
    A --> A2["desktop/ - Tauri shell + pinned Chromium + FFmpeg"]
    R --> R1["engine/ - 12 crates"]
    R --> R2["export/ - 18 crates + tests member"]
    N --> N1["cef-host/ - gated C++17 C ABI"]

    style ROOT fill:#1a1a2e,stroke:#e94560,color:#fff
    style A fill:#0d1b2a,stroke:#1b98e0,color:#e6f7ff
    style R fill:#14211a,stroke:#2d6a4f,color:#e9fff4
    style N fill:#2a1a1a,stroke:#e94560,color:#ffe6e6
```

```
Octavius_Studio_Native/
├── apps/
│   ├── editor-ui/                    # Layer A — the real front-end (Next 16 / React 19)
│   │   ├── package.json              #   dev: node scripts/dev-stable.js webpack
│   │   ├── scripts/                  #   dev-stable.js · build-tauri.mjs · migration scripts
│   │   ├── src/app/                  #   3 pages + 15 API route handlers
│   │   ├── src/features/editor/      #   engine/ data/ panels/ timeline/ render/ bridge/ ai/ ...
│   │   └── tests/                    #   280 test files (278 top-level + 2 nested goldens)
│   └── desktop/                      # Layer B — Tauri 2 shell
│       └── src-tauri/
│           ├── Cargo.toml            #   octavius-tauri-shell + 8 octavius-* + 10 ner-* path deps
│           ├── app.rs                #   generate_handler![249 commands] :136-386
│           ├── state/core.rs         #   AppState 54 fields :43-304
│           ├── browser/              #   37 top-level .rs / 82 recursive (perception/, runtime/, host/)
│           ├── ai/                   #   gateway, credentials, security, streaming, trace
│           ├── preview_pipeline/ · preview_loop/ · frame_stream.rs · preview_render/
│           ├── media_providers/ · commands/ · playback_clock.rs · research.rs · html_dom.rs
│           ├── browser-runtime/      #   pinned Chromium 157 (payload gitignored)
│           └── ffmpeg-9.0.2-essentials_build/
├── rust/
│   ├── engine/                       # Layer C — 12 crates, 155204 physical lines
│   │   ├── crates/                   #   core, app, vcs, playback, media, format, captions, ...
│   │   ├── docs/native/              #   generated inventories + 23 CHECKPOINTS
│   │   └── tools/                    #   12 extraction .cjs + audit scripts
│   └── export/                       # Layer D — frozen, 18 crates + tests member
│       ├── crates/                   #   protocol, evaluation, renderer, gpu, decoder, audio, ...
│       ├── tests/                    #   28 integration entry files + fixtures/goldens
│       ├── sdk/ · protocol-schema/ · docs/
│       └── rust-toolchain.toml       #   stable (second toolchain pin in the repo)
├── connector/                        # Sidecar — XMEML / manifest / SRT
├── power-word-detection/             # Sidecar — caption pipeline + FastAPI + Next UI
├── native/cef-host/                  # C++17 C ABI (gated; 1617-line implementation)
├── specs/canonical-text-schema/      # 21 fixtures + 21 goldens
├── docs/                             # architecture, specs, maintenance records
├── verify/                           # bridge-wiring gate + facade gate + negative tests
├── .github/workflows/                # 2 workflows
├── Cargo.toml                        # tracked but EMPTY (0 bytes)
├── package.json                      # root pnpm pass-through scripts
├── rust-toolchain.toml               # stable + rustfmt/clippy + win64-msvc target
└── Readme.md
```

---

## 🧭 The One Write Path — `bridge/dispatch-facade.ts`

> Every mutation of editor state crosses **one** boundary. This is the most load-bearing
> architectural fact in the editor, enforced by a ratchet test rather than by convention.

```mermaid
flowchart TB
    UI["Any panel / toolbar / AI tool / drag"] --> FCT["engine/commands.ts / typed payload builders"]
    FCT --> HOOK["useEngineDispatch() / engine-provider.tsx"]
    HOOK --> FACADE["createEditorDispatcher / bridge/dispatch-facade.ts"]
    FACADE --> L1["1 local dispatch - SYNCHRONOUS, FIRST"]
    L1 --> SCOPE{"isNativelyRoutable?"}
    SCOPE -->|no| DONE["return null / UI-only command / web product"]
    SCOPE -->|yes| SHELL{"isNativeShell?"}
    SHELL -->|no| DONE
    SHELL -->|yes| ROUTE["router.dispatch(command)"]
    ROUTE --> INV["invoke octavius_dispatch / native-content-driver.ts:186,204 - the literal"]
    INV --> RUST["Rust commands/dispatch.rs:106-204 / store.dispatch"]
    RUST --> DECL{"applied?"}
    DECL -->|false, render-affecting| ERR["Error + reconcileDecline + native batch rollback"]
    DECL -->|true| REV["revision++"]
    REV --> EV["emit octavius://project-changed"]
    EV --> HY["webview re-hydrates READ-ONLY"]
    ERR --> HY

    style L1 fill:#d1ecf1,stroke:#0c5460,color:#000
    style EV fill:#f8d7da,stroke:#c82333,color:#000
    style ERR fill:#fff3cd,stroke:#d39e00,color:#000
```

### The six behaviours the facade owns

| # | Behaviour | Where | Why it matters |
|---|---|---|---|
| 1 | **Historical-preview guard** | `dispatch-facade.ts:148-160`; native mirror `commands/dispatch.rs:113-124` with `PREVIEW_ALLOWED` = 5 view commands | Editing during a replay of an old version returns `false` without touching the store |
| 2 | **Local leg first, always, synchronously** | `:161-169` | A broken shell can never break the web editor |
| 3 | **Authority mode → non-undoable optimistic local leg** | `:161-169`; `isNativeAuthority` in `native-authority.ts` | Rust owns undo in the shell, so TS history must not grow in parallel |
| 4 | **UI-only commands stop after the local leg** | `:171-181`; scope in `native-command-scope.ts:68-106` (one UI-only command: `SET_SCENE_MOVEABLE_REF`) | No pointless IPC for view-only state |
| 5 | **Decline ≠ success** | `:185-212`; `HARMLESS_DECLINE_TYPES` at `:79-88` (8 entries) | A `false` from Rust on a render-affecting command becomes an `Error`, is reported and reconciled — a decline publishes no `project-changed`, so the mirror would diverge forever |
| 6 | **Ordered batch with native rollback** | `:251-344` | Every command is applied locally in order, then replayed sequentially in one native batch. A decline ⇒ `batchCancel(true)` + loud report + reconcile |

### The ratchet — current state

✅ `apps/editor-ui/tests/editor-dispatch-authority.test.ts:44-87`:

| Metric | Current | Note |
|---|---:|---|
| Allow-listed files with direct `engineStore.dispatch(` | **19** | TIER A 4 files / 5 sites, TIER B 15 files / 32 sites |
| Total audited direct dispatch sites | **37** | Per-file **exact** counts — a file may reduce its count but never add one |
| Historical baseline | 264 repo-wide | The ratchet made the number a hard ceiling |
| Not scanned | `src/store/upload-store.ts` (~10 direct calls) | It sits outside `src/features/editor`; guarded instead by `verify/upload-store-facade-gate.mjs` |

> **Nuance the old README missed:** `native-content-driver.ts:175-183` openly documents that several
> call sites import the native router directly rather than going through the facade. The facade is the
> *intended* single write path, not an enforced physical singleton.

---

## 🎛️ The Native Preview Pipeline

> The desktop Program Monitor is **not** rendered by React. `scene/scene.tsx:157` mounts
> `NativePreviewSurface`; every pixel comes from Rust (wgpu or CPU) and reaches the compositor over a
> **WebView2 shared buffer** or a **Tauri channel**. The browser-side `RenderOrchestrator`,
> `effect-executor`, `webgl-transition-compositor` and `transition-shaders.ts` **do not exist in the
> current source tree** — a comment at `transitions/uniform-defaults.ts:4-9` records their removal.
> Their GLSL-derived constants survive only as snapshot-default data.

### The four execution contexts

```mermaid
flowchart TB
    subgraph CLOCK["playback_clock.rs - 8 ms internal tick"]
        C1["1 sample transport anchor"] --> C2["2 pause-at-end"]
        C2 --> C3["3 publish desired frame"]
        C3 --> C4["4 store mirror - 10 Hz / STORE_WRITE_INTERVAL_MS = 100"]
        C4 --> C5["4b emit playback-anchor"]
        C5 --> C6["5 audio drift > 15 ms -> clamp correction to +-0.5 ms"]
        C6 --> C7["6 emit playback-tick / 30 Hz"]
    end

    C3 --> W1

    subgraph WORKER["preview_loop/render.rs - 33 ms at 30 fps"]
        W1["1 desired -> target plus LEAD / FrameScheduler newest-wins"] --> W2["2 raster scale + GOVERNOR"]
        W2 --> W3["3 frame-cache probe"]
        W3 --> W4["4 snapshot - stale-while-revalidate / 8 s budget"]
        W4 --> W5["4a fast path or 4b generic render"]
        W5 --> W6["5 failure gates"]
        W6 --> W7["6 cache insert - ONE hold / era check"]
        W7 --> W8["7 governor update + 7b bounded priority prime"]
    end

    W9["ring publish"] --> D1

    subgraph DELIVERY["preview_loop/delivery.rs - blocking"]
        D1["PreviewRing.publish / 4 slots, newest-wins"] --> D2["preview tap for scopes and AI vision"]
        D2 --> D3["sink.present"]
    end

    subgraph SUPPORT["supporting threads"]
        S1["snapshot-rebuilder / SETTLE 40 ms / coalesces edit bursts"]
        S2["decode-warmer / drains WarmRequestQueue into prime_for"]
    end

    S1 -.-> W4
    S2 -.-> W5
    W8 --> W9
    D3 --> CANVAS["WebGPU canvas / native-preview-surface.tsx"]
    D3 -.-> IMG["PNG + base64 fallback / sticky, rate-limited"]

    style CLOCK fill:#14211a,stroke:#2d6a4f,color:#e9fff4
    style WORKER fill:#1a1423,stroke:#9d4edd,color:#f3e8ff
    style DELIVERY fill:#241a10,stroke:#f77f00,color:#fff4e6
    style SUPPORT fill:#0d1b2a,stroke:#1b98e0,color:#e6f7ff
```

> **Frame delivery is a Tauri channel, not an event.** `frame_stream.rs:1-26` declares "one and only
> path" (ORPV v2, 72-byte header, `preview_identity.rs:38-40`); attach via
> `octavius_preview_attach_stream` (`commands/preview_stream.rs:28-79`). `octavius://preview-frame`
> appears only in stale comments — no emit exists. `preview_sink.rs` is likewise absent; the sink
> lives in `preview_loop/delivery.rs` and `frame_stream.rs`.

### The render worker, stage by stage

```mermaid
flowchart TD
    A["1 desired -> target / target = desired + LEAD frames"] --> B["2 raster scale / quality x display-need x governor"]
    B --> C["3 frame-cache probe / FrameKey index, w, h, raster_w, raster_h"]
    C -->|hit| PUB
    C -->|miss| D["4 snapshot - stale-while-revalidate / 8 s / FONT_REUSE_MIN_REMAINING 500 ms"]
    D --> E{"4a fast path? one plain video clip, no fx, no keyframes, identity transform"}
    E -->|yes| F["render_fast() / try_get_frame - NEVER blocks"]
    E -->|no| G["4b generic render / evaluate -> graph -> wgpu or CPU"]
    F --> H{"5 failure gates"}
    G --> H
    H -->|hard fetch failure| HOLD1["HOLD last published frame / clock keeps moving"]
    H -->|live underrun| HOLD2["HOLD + COLLAPSE lead to 0"]
    H -->|superseded by seek or edit| DROP["DROP - never publish stale pixels"]
    H -->|clean| PUB["publish to PreviewRing"]
    PUB --> I["6 cache insert - ONE hold / era check + insert atomically"]
    I --> J["7 governor update"]
    J --> K["7b priority prime - cache-insert only, NEVER published"]

    style HOLD1 fill:#fff3cd,stroke:#d39e00,color:#000
    style HOLD2 fill:#fff3cd,stroke:#d39e00,color:#000
    style DROP fill:#f8d7da,stroke:#c82333,color:#000
```

### The latency lead

Pixels paint *after* render, post and marshal, so a frame rendered "now" lands slightly after its media
time. Leading the render target by the pipeline delay `D` puts the presented frame back on the playhead.

```text
D = render_ema_us + sink_us_ema + PRESENT_SLACK_US      (16_000 µs, preview_loop/types.rs:108)

render_ema_us = 1/8 EMA of the render stage
sink_us_ema   = 1/8 EMA of SUCCESSFUL presentations only
lead_frames   = floor(lead_us / frame_ms)              (quantized DOWN to whole frames)
                capped at MAX_LEAD_FRAMES = 4          (preview_loop/types.rs:112, ~133 ms at 30 fps)
```

Two rules make the lead safe: whole frames only (a fractional lead names no cache key), and **collapsed
to 0 while starved** (asking for undecoded lead positions would freeze the picture permanently). Near the
tail `leaded_target_index` drops the lead so the monitor never renders past the duration.

### The resolution governor

| Bound | Value | Source |
|---|---:|---|
| `MIN_RASTER_SCALE` | 0.4 | `preview_loop/types.rs:95-99` — **dead**, `#[allow(dead_code)]`, documentation only |
| `DRAG_MIN_RASTER_SCALE` | 0.25 | `:105`, used live at `preview_loop/render.rs:370,374` |
| `GOVERNOR_DOWN_STEPS` | 3 | `preview_loop/governor.rs:4` |
| `GOVERNOR_UP_STEPS` | 45 | `:7` (~1.5 s of clean renders) |
| `GOVERNOR_LADDER` | `1.0 → 0.75 → 0.55 → 0.4` | `:9` |
| Decision thresholds | down at >80 % of budget, up at <50 % | `:57-78` |
| `LIVE_MAX_DECODE_EDGE` | 1920 | `render.rs:384` |

The **asymmetry is the anti-oscillation design**: a scene that cannot hold the frame budget degrades to a
lower internal resolution (softer, same rate) instead of dropping frames. Quality policy: Half during
motion, Full for a paused still.

### The degradation ladder

```mermaid
flowchart TD
    L0{"L0 shared buffer present?"} -->|yes| S0["raw RGBA, zero encode"]
    L0 -->|3 consecutive failures| S0B["LATCH to PNG + base64 / re-probe every 30 frames"]
    S0 --> L1
    S0B --> L1
    L1{"L1 GPU available?"} -->|yes| S1["wgpu executor"]
    L1 -->|device lost / no adapter| S2["CPU TimelineRenderer"]
    S1 --> L2
    S2 --> L2
    L2{"L2 frame in FrameCache?"} -->|yes| S3["publish RGBA"]
    L2 -->|no| L3
    L3{"L3 decoder has the frame?"} -->|yes| S4["try_get_frame -> present"]
    L3 -->|no| L4
    L4{"L4 live underrun?"} -->|yes| S5["HOLD last frame / lead collapses to 0"]
    L4 -->|no| L5
    L5{"L5 hard fetch failure?"} -->|yes| S6["HOLD last frame / issue streak warning"]
    L5 -->|no| L6
    L6{"L6 superseded?"} -->|yes| S7["DROP - never publish stale pixels"]
    L6 -->|no| L7
    L7{"L7 over budget?"} -->|yes| S8["GOVERNOR steps raster down"]
    L7 -->|no| L8
    L8{"L8 snapshot build timed out?"} -->|yes| S9["SERVE previous snapshot"]
    L8 -->|no| L9
    L9{"L9 snapshot never built?"} -->|yes| S10["HOLD last frame / warn"]

    style S5 fill:#fff3cd,stroke:#d39e00,color:#000
    style S6 fill:#fff3cd,stroke:#d39e00,color:#000
    style S7 fill:#f8d7da,stroke:#c82333,color:#000
```

> **Design principle, repeated throughout the source:** *the monitor keeps its last frame.* The clock
> never stops; the picture degrades to a freeze rather than to black. The lead-collapse exists precisely
> to stop that freeze from becoming permanent.

### Caching, honesty and diagnostics

- `FrameCache` defaults: capacity **60** frames / byte budget **128 MiB** (`octavius-playback/src/frame_cache.rs:118,135`). The shell **adapts at process start** from physical RAM: ≥14 GB → 120 frames / 512 MB, ≥7 GB → 60 / 256 MB (`state/core.rs:332-349`).
- Cache era: revision == snapshot revision; `invalidate_render_caches` takes `publish_gate` so generation/revision transitions cannot race a publish (`state/core.rs:482-499`). `live_cache_insert` holds one lock across era check + insert — `parking_lot::Mutex` is non-reentrant, so the helper `cache_insert_is_current_holding` exists deliberately (`:823-873`).
- `skipped_sources` rides on the wire frame and the UI shows an *"N clips not shown"* badge. Combined with the black-frame detector (`visible > 0 && rendered_clips == 0`), it distinguishes *"the project is black"* from *"the pipeline failed"*.
- `preview_diag.rs` stamps a correlated quadruple `(frame_index, transport.sequence, tick_generation, tick_revision, time_ms)` at every stage. `active_stage` names the stage the worker is **in** — this is how a wedged worker gets *named, not inferred*. Page-side counters stop at the WebView2 boundary: `diag.render_requests` climbing with `diag.ring_published` flat means "alive and dropping"; both flat means "never ran".

---

## 🔗 Decoder Cursor Isolation

> A decoder that keeps a **cursor** (a persistent ffmpeg child or seekable handle) can serve one source
> position at a time. Two clips of the same file, live at the same instant and needing different source
> positions, must not share a cursor — otherwise one clip reads the other's timestamp. That is the wrong
> picture, which the preview contract forbids.

### One implementation, two runtimes

```mermaid
flowchart TB
    subgraph CAND["candidates per source"]
        C1["clip A / display 0 to 2000 ms"]
        C2["clip B / display 1000 to 3000 ms"]
    end

    CAND --> CONF{"clips_conflict A B? / display overlap OR transition pair"}
    CONF -->|yes| S1["slot 0 - cursor for A / token src_0"]
    CONF -->|yes| S2["slot 1 - cursor for B / token src_1"]
    CONF -->|no| S0["slot 0 - one cursor for both"]
    S1 --> KEY["provider_key = provider_key_for src, clip_id"]
    S2 --> KEY
    S0 --> KEY
    KEY --> MAP["routes: provider_key -> slot token / cursors: token -> decoder"]

    style CONF fill:#fff3cd,stroke:#d39e00,color:#000
```

The rule lives in **one** place — `rust/export/crates/evaluation/src/cursor_slots.rs:128-199` — over
neutral `CursorCandidate` inputs, because the shell and the export runtime carry different project
models. A rule written twice is a rule that will drift, and a drift here is a wrong picture in preview
but a correct export.

| Runtime | Cursor class | Consequence |
|---|---|---|
| **Desktop** (`media_providers/slots.rs:82-112` delegates to `allocate_cursor_slots`) | `StreamingVideoProvider` — persistent ffmpeg child with a real cursor | Conflict → independent provider instances |
| **Export** (`runtime/provider_map.rs:12-18`) | One ffmpeg spawn per request, seeking to the timestamp (no cursor) | Sharing is safe, but the map still uses clip-specific keys so the renderer never falls back to the bare `src` alias |

Every consumer resolves the clip's **own** key: CPU renderer, GPU executor (`last_good_media` keyed by
provider key), fast path (`fast_path.rs:349,384-394`), decode warmer (`scene/warming.rs:181-196`), and
`invalidate_held_media()` on device/session change. `provider_key_for` trims `src` *inside* the function
(`evaluation/src/types/frame.rs:147-160`) so every site derives the same key.

### Capacity exhaustion is explicit

`MAX_LIVE_STREAMS = 2` (`decoder/src/streaming/types.rs:333`). When the live pool is full, the request is
**DEFERRED** with the stable typed prefix `decoder-cursor-capacity-exhausted` (`types.rs:341`, enforced
at `windows.rs:489-508`) — never served by evicting a cursor another consumer may still be reading.

```mermaid
flowchart LR
    REQ["prime_for t"] --> POOL{"live windows under MAX_LIVE_STREAMS?"}
    POOL -->|yes| SPAWN["spawn a window"]
    POOL -->|no| TYPED["typed deferral + capacity_deferrals counter++ / NO eviction"]
    TYPED --> DEFER["render path opens the window it needs on its own terms"]

    style TYPED fill:#fff3cd,stroke:#d39e00,color:#000
```

---

## 🎨 The Transition Contract

> A transition is the most expensive frame in the timeline: two decodes, two A/B clip chains, an extra
> render target, a blend pass. It is where preview and export most easily disagree.

```mermaid
flowchart TB
    P["panel control"] --> CMD["ADD_TRANSITION / UPDATE_TRANSITION"]
    CMD --> VAL["validation, in order"]
    VAL --> V1["outgoing clip exists?"]
    V1 --> V2["visual target? video or image only"]
    V2 --> V3["same track?"]
    V3 --> V4["duplicate out, in, placement?"]
    V4 --> V5["overlap with another transition?"]
    V5 --> V6["handles available?"]
    V6 --> V7["clamp duration / MIN_TRANSITION_DURATION_MS = 0.5"]
    V7 --> V8["dust rejection < 0.5 ms"]
    V8 --> STORE["store - clip display ranges are NOT modified"]
    STORE --> EVAL["Rust evaluate_transitions / transition_eval.rs:386"]
    EVAL --> EASE["apply_easing raw, easing / :857-874"]
    EASE --> KIND{"transition kind?"}
    KIND -->|cross-dissolve, additive-dissolve, fade| DISS["two-layer opacity path / NO Transition node"]
    KIND -->|everything else| NODE["A/B Transition node + WGSL fragment shader"]
    DISS --> GPU
    NODE --> GPU
    GPU["gpu executor / WGSL"] --> CPU["renderer/src/transitions.rs / CPU mirror"]
    GLSL["GLSL parity data / uniform-defaults.ts / snapshot defaults only"] -.-> NODE

    style VAL fill:#fff3cd,stroke:#d39e00,color:#000
    style GLSL fill:#f8d7da,stroke:#c82333,color:#000
```

### The one easing contract

`transitions/easing.ts` is the canonical TypeScript module; Rust `apply_easing`
(`evaluation/src/transition_eval.rs:857-874`) mirrors it. Six easings:

| Easing | Formula |
|---|---|
| `linear` | `t` |
| `ease-in` | `t²` |
| `ease-out` | `1 − (1−t)²` |
| `ease-in-out` | `3t² − 2t³` (**smoothstep**; 0.15625 at `t = 0.25`) |
| `ease-in-out-cubic` | `4t³` / `1 − (−2t+2)³/2` |
| `spring` | `1 − cos(2.5πt)·e^(−4t)` |

> The old CSS `cubic-bezier()` approximation was wrong: `ease-in` at `t = 0.5` is exactly `0.25`, the
> bezier gives ≈0.3154. Cross-language golden vectors pin the implementations together.

### Boundaries that used to silently drop controls

- **Softness band, applied ONCE:** `s_band = clamp(s_ui,0,100)/100 × 0.15`
  (`transition_eval.rs:846-855`; TS mirror `transitions/params.ts:78-84`). Before the fix, the panel and
  the shader both divided by 100, producing a feather hundreds of times too wide.
- **Canonical uniform map:** `transitions/params.ts` (`encodeTransitionParams`, `:183-245`) +
  `transitions/uniform-defaults.ts` (69 kinds). `uniform-names.ts` **does not exist** in the current tree.
  Colors cross as 0..1 `<key>R/G/B`; select → option **index**; toggle → 1/0.
- **Structural keys never become uniforms:** `duration`, `easing`, `alignment`, `reverse`, `placement`
  are filtered by `STRUCTURAL_KEYS` in `params.ts:51-57` and mirrored in `octavius-core/src/transitions.rs:374-394`.
- **Placement:** `IN` on the selected clip's head, `OUT` on its tail, `BETWEEN` on the cut —
  `transitionIntervalMs` at `engine-core/types/part_01.ts:285-308`. `IN` was previously unreachable.

### Never a silent wrong picture

| Situation | Before | Now |
|---|---|---|
| Unknown transition kind | degraded to cross-dissolve | typed `RenderGraphBuildError::UnsupportedTransitionKind` (`render-graph/src/types.rs:310`) + GPU second line of defence |
| Missing `BETWEEN` partner | panicked the graph builder | typed `RenderGraphBuildError::MissingTransitionPair` (`:294`) |
| CPU/GPU geometry drift | different shapes | CPU mirror uses pixel centres `(x+0.5)/w`, linear-light colour; WGSL parity |
| Window boundaries | frames at the cut skipped | inclusive ±0.5 ms check (`transition_eval.rs:646,692`) |

> **Open contradiction, not a fixed feature:** `runtime/src/pipeline.rs:11-14` still says unsupported
> transitions "degrade with a loud warning and continue", while `render-graph/src/builder.rs:206-224`
> and `gpu/src/executor/transitions.rs:35-53` fail loudly. The pipeline comment is stale; the build-error
> path is what the current code executes. See [Known Drift](#-known-drift-do-not-trust).

---

## 🌳 Version Control Subsystem

> This is the newest and largest subsystem in `rust/engine`: **218 files / 46,760 physical lines**, with
> **73 top-level integration-test binaries** (98 `.rs` files under `tests/`, 546 `#[test]` attributes).
> It owns content-addressed snapshots, a commit DAG, branches, diffs, three-way combine, milestones,
> conflict transactions, crash recovery and a 17-adapter publication gate.

### Object model and history

```mermaid
flowchart LR
    subgraph OBJECTS["immutable, content-addressed"]
        SNAP["snapshot / SHA-256 verified on read"]
        COMM["commit / points to snapshot + parents"]
        REF["refs.json / mutable pointer to immutable commit / monotonic"]
    end
    subgraph WORK["mutable working state"]
        PROJ["active Project / project file on disk"]
        CAND["candidate Project / clone for validation"]
    end
    PROJ -->|clone| CAND
    CAND -->|validate| GATE{"publication gate"}
    GATE -->|pass| COMM
    COMM --> REF
    REF -->|restore| PROJ
    style GATE fill:#fff3cd,stroke:#d39e00,color:#000
```

### Candidate-project pipeline — mandatory for every subsystem mutation

```mermaid
flowchart TD
    A["active project"] --> B["clone into candidate"]
    B --> C["SubsystemRegistry.write_candidate / adapters in write_order"]
    C --> D["validate_publication_gate / operations/mod.rs:365-388"]
    D --> E{"severity?"}
    E -->|Error or Fatal| F["REJECT / discard candidate / active project bit-for-bit unchanged"]
    E -->|Warning or Info| G["publish / save_version / save_merge_commit"]
    G --> H["atomic write: write -> fsync -> rename -> dir-sync"]
    style F fill:#f8d7da,stroke:#c82333,color:#000
    style G fill:#d4edda,stroke:#155724,color:#000
```

- `write_candidate` applies mutations in ascending **`write_order`, not caller order** (`adapter/registry.rs:215-259`).
- Single owner per canonical property: duplicate subsystem id or duplicate schema path is a programming error that panics (`adapter/mod.rs:78-105`). **17 adapters** are registered in `create_core_subsystem_registry`.
- `validate_publication_gate` runs **relationship closure first**, adapter validation second. Warning/Info do not block; Error/Fatal block before any transaction opens or bytes hit disk.
- All three publication paths (`save_version`, `save_merge_commit`, `save_candidate_version`) call the same gate.

### Merge and conflict handling

```mermaid
flowchart TB
    OUR["our head"] --> MCA["find_unique_merge_base / combine.rs:81"]
    SRC["source commit"] --> MCA
    MCA -->|AmbiguousMergeBase| FAIL1["FAIL CLOSED / refuse an arbitrary base"]
    MCA -->|UnrelatedHistories| FAIL2["FAIL CLOSED / refuse merge without common ancestor"]
    MCA -->|unique base| MERGE["three_way_merge / authoritative whole-project engine"]
    MERGE --> RECON["reconstruct dual projections / Track.clip_ids authoritative"]
    RECON --> VAL["validate_project_relationships"]
    VAL --> GATE{"publication gate"}
    GATE -->|clean| PUB["publish merge commit"]
    GATE -->|conflict| CONF["typed conflict / partial_project returned / NOTHING published"]

    style FAIL1 fill:#f8d7da,stroke:#c82333,color:#000
    style FAIL2 fill:#f8d7da,stroke:#c82333,color:#000
    style CONF fill:#fff3cd,stroke:#d39e00,color:#000
```

> The legacy `dag::find_merge_base` (`dag.rs:306-309`, LCA tie-break by generation then smallest id at
> `:193-200`) still exists for graph/bench APIs — its only production-ish caller is `src/bin/scale_bench.rs:150`.
> **Production combine uses the unique MCA.** This corrects an older "R4 open" claim.

### Crash safety and recovery

- Transaction journal with real **subprocess crash tests** (`tests/subprocess_crash_test.rs`, `subprocess_crash_post_publication.rs`) — these prove *process-crash* guarantees, **not** physical power-loss guarantees.
- Recovery writes **candidate snapshots under `assets_base`**, not the authoritative project file, until `recover_candidate` hydrates + `atomic_write`s the real path and deletes the candidate dir (`commands/vcs.rs:465-521`; debounce 5 s / max wait 30 s).
- `combine_branches` publishes only on `Success`; conflict returns `CombineResponse::Conflict { conflicts, partial_project }` with no store/file write (`commands/vcs.rs:371-400`). Revert/cherry-pick conflicts likewise publish nothing (`:678-745`).
- `abandon_conflict` never overwrites newer refs (`:919-939`).
- OS kernel lock (share_mode 0 / flock), cryptographic hash verification on every object read, bounded reads, symlink/path hardening (`tests/n1_symlink_hardening_test.rs`, `input_hardening_test.rs`).

### Shell integration — status, honestly

| Layer | State | Evidence |
|---|---|---|
| `octavius-vcs` library | **Implemented · Unit-tested · Contract-tested · Integration-tested** | 73 integration-test binaries, 546 tests, crash and E2E lifecycle suites |
| Publication gate in library | **Implemented · Integration-tested** | `operations/mod.rs:365-388`; invoked by `save_version` (`operations/save.rs:65`) and `save_merge_commit` (`operations/combine.rs:175`) |
| `save_candidate_version` + `write_candidate` | **Implemented · Unit-tested · Contract-tested** — **library-only** | `octavius-vcs/src/lib.rs:179-193`; grep over `apps/desktop/src-tauri/src` finds **no** caller |
| Tauri shell VCS | **Compiled but disabled by default**: `VCS_ENABLED: bool = false` (`state/core.rs:34`); `ensure_vcs_engine` returns `"Octavius built-in VCS is disabled in this build."` (`:437-441`) | **34 VCS commands are registered** (`app.rs:137-170`) but error out when called |
| Crash-recovery commands | **Live** — `scan_recovery`, `recover_candidate`, `discard_recovery_candidate`, `trigger_recovery_snapshot` do not call `ensure_vcs_engine` (`commands/vcs.rs:467,479,525,549`) | Exception to the disabled switch |
| Historical preview | **Does not hydrate the live store** (`historical_preview.rs:6`, builds its own cache/context at `:60-90`) | An older "preview hydrates live store" finding is stale |

> Report rule: the library is mature and heavily tested; the **production UI path is gated off and the
> candidate pipeline is not wired into the shell**. Do not call the feature "integrated" on the strength
> of the library tests.

---

## 🧩 Editor Panel Map

> Every panel in `apps/editor-ui/src/features/editor/`, with the numeric contracts it owns. The numbers
> are the contract: a change has to keep them.

```mermaid
flowchart TB
    subgraph STATE["state model - engine-core/types/part_01.ts:8-48"]
        P["Project / 25 fields: id, name, version, rootSequenceId, sequences, tracks, clips, assets, effects, transitions, captions, keyframes, markers, ui, uploads, folders, mediaAssets, showUploadModal, fonts, keyframesByClip, background, viewTimeline, timelineMarkers, globalGrading, masterVolume"]
        KF["keyframesByClip / Record of clipId -> property -> KeyframeTrack"]
    end
    subgraph TIME["time model - no start_ms or duration_ms fields"]
        T1["Clip.time.display from,to on the TIMELINE / trim from,to in SOURCE"]
        T2["start_ms = display.from / end_ms = display.to / duration_ms = max 0, to-from"]
    end
    P --> KF
    P --> T1
    BUS["ONE command bus / commands.ts -> useEngineDispatch -> dispatch-facade"]
    T2 --> BUS
    BUS --> HIST["undo/redo / TS MAX_HISTORY = 10 / native = 120 / one entry per batch"]

    style BUS fill:#e8f0fe,stroke:#1a73e8,color:#000
    style TIME fill:#fff3cd,stroke:#d39e00,color:#000
```

```mermaid
flowchart TB
    subgraph SHELLUI["editor shell - layout/sidebar-panels.tsx"]
        TL["TIMELINE / timeline/timeline.tsx - frozen by contract"]
        SC["PROGRAM MONITOR / scene/native-preview-surface.tsx"]
        INSP["INSPECTOR / control-item + effect-controls-panel"]
    end
    subgraph PANELS["the panels"]
        direction LR
        PFX["Effects controls / 1829 lines after extraction"]
        PTX["Text properties"]
        PTR["Transitions / tab + keyframes"]
        PCOL["Colour workspace / 5 zones"]
        PIMP["Media / project-panel + effects-tab"]
        PAU["Audio workspace / scopes"]
        PROTO["Rotoscope"]
        PKEY["Keyframe panel"]
        PEXP["Render queue"]
    end
    TL --> SC
    TL --> INSP
    INSP --> PFX
    INSP --> PTX
    INSP --> PTR
    INSP --> PAU
    INSP --> PKEY
    PFX --> PCOL
    PIMP --> TL
    PEXP -.->|export| SC

    style SC fill:#d1ecf1,stroke:#0c5460,color:#000
```

### The timeline — numbers it owns

| Contract | Value | Where |
|---|---:|---|
| `px_per_ms` | `zoom / 10` ⇒ zoom is pixels per 100 ms | `engine/time-scale.ts:144` |
| Zoom reducer floor | `0.00005`, no upper bound | engine-core reducer |
| Zoom UI clamp | `ZOOM_MIN = 0.01`, `ZOOM_MAX = 1`; slider 21 log stops | `timeline/header.tsx` |
| Track lane height | 36 px default, 24–72 resizable; label column 140 px | `timeline.tsx` |
| Ruler height / labels | 28 px, `MM:SS`, ladder `[0.01…60] s`, tiers 7/18/56 px | `timeline/timeline-constants.ts`, `ruler.tsx` |
| Magnetic snap | pull 20 px · lock 2 px · release 6 px · quadratic falloff | `octavius-app/src/timeline_ops/snapping.rs`, `snap-engine.ts` |
| `MIN_CLIP_MS` | 100 ms | `octavius-core/src/ripple_delete/types.rs:5` |
| Ripple-delete confirmation | ≥10 s OR ≥20 clips OR ≥4 tracks | `ripple_delete/types.rs:99-104` |
| Playhead / marker drag threshold | 3 px | `playhead.tsx`, `timeline-markers.tsx` |
| Waveform | 2 samples/px, min 32; path quantised to 4 px buckets | `audio-waveform.tsx`, `timeline.tsx` |
| Auto Cut Silence | −60…−10 dB, default −38, step 0.5 | `auto-cut-silence-panel.tsx` |
| Decibel meter | −60…0 dB, peak hold 30 frames | `decibel-meter.tsx` |

### Registries ✅ — re-derived by importing the modules with `node --import tsx`

| Registry | Exact count | Where |
|---|---:|---|
| `VIDEO_EFFECTS` | **122** | `data/video-effects/registry.ts:5-9`; base catalogue `base-catalog.ts:39-64` |
| `VIDEO_TRANSITIONS` | **67** (+3 `ADOPTED_VIDEO_TRANSITIONS`) | `data/video-transitions/transitions-extended.ts:131-149,178-227` |
| `AUDIO_EFFECTS` | **46** | `data/audio-effects/registry.ts:91-103` |
| `FONT_DEFINITIONS` | **124** (15 categories) | `data/font-definitions.ts:42-190` |
| `FONTS` | **997** | `data/fonts/index.ts:19-26` (6+70+37+27+198+659) |
| `RUST_ADOPTED_EFFECT_KINDS` | **105** | `data/video-effects/constants.ts:75-104` |
| `GPU_CAPABLE_EFFECTS` | **23** | `constants.ts:36-60` |
| `EFFECT_CAPABILITY_MANIFEST` | **175** kinds | `data/effect-capability-manifest.ts:69-198` |
| Transition default uniforms / family entries / parity-verified kinds | **69 / 69 / 68** | `transitions/uniform-defaults.ts`, `family-map.ts`, `parity-verified.ts` |

`executionProfile` keys are `css | webgl | webglAdvanced | gpu` (`data/video-effects/profiles.ts:24-53`);
animatable controls are **opt-out** (`animatable !== false`).

### The colour workspace — five zones, not four tabs

```mermaid
flowchart LR
    RAIL["1 Tool rail / 8 tools: primary, wheels, curves, hsl, qualifier, lut, asc-cdl, vignette"] --> V
    V["2 Viewer / preview + compare"] --> S
    S["3 Scopes / waveform, parade, vectorscope, histogram"] --> I
    I["4 Inspector / 8 accordion sections"] --> M
    M["5 Mini timeline / clips, nodes, grades"]

    style RAIL fill:#fff3cd,stroke:#d39e00,color:#000
```

The **grading bridge** (`panels/color-workspace/grading-bridge.ts:80`) is the only translation boundary
between flat workspace paths and per-clip nested effect paths. The native compare view carries an
honest badge: there is no second ungraded raster behind `NativePreviewSurface`, so an "Original" half
would actually show graded pixels ([drift item](#-known-drift-do-not-trust)).

| Scope | Buffer | Scale |
|---|---|---|
| Waveform | `Uint16Array` 320×256 | 256 bins over 0–100 IRE |
| RGB parade | 3 × `Uint16Array` 320×256 | 0–255 raw channel values |
| Vectorscope | 2 × `Float32Array` 8192 | U,V in normalised Rec.709 YUV |
| Histogram | 4 × `Uint32Array` 256 | 0–255 X, each channel by its own peak |

Capture is throttled to 80 ms with one shared in-flight promise, downscaled to 320×180.

### The keyframe engine

```mermaid
flowchart LR
    SEG["segmentProgress k0, k1, u / the SINGLE entry point"] --> HOLD["hold -> 0 / caller holds k0.value"]
    SEG --> BEZ["bezier -> cubicBezier u, outHandle, inHandle"]
    SEG --> PRE["preset -> evaluatePresetProgress"]
    SEG --> EASE["ease-in / out / in-out -> fixed beziers"]
    SEG --> LIN["linear -> u"]
    SEG --> SOLVE["Newton-Raphson / 8 iterations max / tol 1e-6 / derivative guard 1e-12"]

    style SEG fill:#e8f0fe,stroke:#1a73e8,color:#000
```

- LEFT keyframe wins: `k0.outgoingInterpolation ?? k0.interpolation`.
- Default handles out `[0.42,0]`, in `[0.58,1]`; time is clip-local (`max(0, playhead − clip.display.from)`).
- **36 easing presets** (`curves/easing-catalog.ts`), each with a declared parameter contract; property
  ids are frozen (`effect.{effectInstanceId}.{paramPath}`) and dotted paths survive the round trip.
- Native keyframe math is authoritative in `rust/export/crates/curves` (+ a `curves-wasm` numeric-ABI facade).

### The audio chain

`buildChain(params) → AudioChainSpec` is pure and must not mutate params. One compiler targets an
`AudioContext` (preview) or `OfflineAudioContext` (export). The Rust `AudioSink` mixes the whole project
through `ner_audio::AudioMixer` and streams via `cpal`; with `audio-device` off it is a `NullSink`. A
separate `octavius-audio-session` crate provides a zero-copy Project view for native effect automation
(`octavius-audio-transit` renders offline through the Transit DSP adapter).

---

## 🅰️ Layer A — `apps/editor-ui` (Next.js Browser Editor)

> `package.json:7` — `dev: node scripts/dev-stable.js webpack` → `http://localhost:3000`.
> Test runner is **Node's built-in `node:test`** (`node --import tsx --test tests/*.test.ts`, `:18`),
> not Vitest (which is present but unused).

### Engine — every verb is a command, every read is a selector

`src/features/editor/engine/engine-core/` is a modularized domain package behind a compatibility facade:

| File | Lines | Responsibility |
|---|---:|---|
| `types/part_01.ts` | 493 | `Project` (25 fields, `:8-48`), Sequence/Track/Clip/Transform, Transition + placement helpers |
| `types/part_02.ts` | 143 | Masks, ID minting, **`MAX_HISTORY = 10` at `:131`**, `EDIT_MUTATION_COMMANDS` (29) |
| `commands.ts` | 222 | **`EditorCommand` union — 89 variants** at `:10-221` |
| `reducer.ts` | 1820 | Pure switch with 89 cases + exhaustive `never` default (`:1815-1818`) |
| `factories.ts` | 235 | `createEmptyProject()` — 1080×1920 @30 fps, paired V1/A1 |
| `store.ts` | 557 | `EngineStore` pub/sub, `skipPlayhead`, batches, `_storePerf` telemetry |
| `index.ts` | 5 | Barrel export |

> **Divergence to know:** the facade `engine/engine-core.ts:18-225` re-declares the same 89-variant
> `EditorCommand`; the Rust port declares **112 variants** (`octavius-core/src/commands.rs:86-674`).
> The extra 23 are native-only commands (VCS, masks, mattes, recording, etc.). The bridge wiring gate
> reads the Rust count.

`EngineStore` internals worth knowing: `dispatch` is a bound arrow property (`:243-261`) so callbacks
cannot lose `this`; batches collapse to a `param_diff` entry unless `keyframesByClip` changed (`:358-362`);
`_storePerf` tracks per-listener cost with `_TOP_LISTENERS = 8` and exposes `window.__storePerf`;
`skipPlayhead` listeners are skipped only for `SET_PLAYHEAD` (`:333-345`).

### Bridge — 35 files

`dispatch-facade.ts`, `native-command-scope.ts`, `native-authority.ts`, `native-authority-hydrate.ts`,
`native-event-bridge.ts`, `native-invoke.ts`, `native-content-driver.ts`, `native-ingest.ts`,
`native-migration.ts`, `native-gesture-batch.ts`, `native-history-*`, `native-revision-mirror.ts`,
`native-readback-client.ts`, `native-preview-render-client.ts`, `native-persistence-client.ts`,
`native-media-client.ts`, `native-asset-url.ts`, `native-drop-client.ts`, `native-cache-client.ts`,
`native-recording-client.ts`, `native-vcs-client.ts`, `native-waveform-client.ts`,
`native-mask-tracking-client.ts`, `native-audio-analysis-client.ts`, `native-audio-transport.ts`,
`native-audio-errors.ts`, `media-reconciliation.ts`, `audio-param-sync.ts`,
`audio-range-effect-reconciler.ts`, `preview-perf-*`, `preview-diag.ts`.

`native-event-bridge.ts:4-14` is a zero-dependency Tauri 2 adapter over `window.__TAURI_INTERNALS__` —
`package.json` has **no `@tauri-apps/api` dependency**. `native-authority.ts` now has a single
function: `isNativeAuthority()` is true whenever the Tauri host is present; there is no
selectable `mirror` mode and no URL/console override. Invoke timeout is 60 s (`native-invoke.ts:44`).

### Routes ✅ and tests ✅

- **3 pages:** `app/page.tsx`, `app/edit/page.tsx`, `app/edit/[...id]/page.tsx`.
- **15 API handlers:** `audio/music`, `audio/sfx`, `caption-backend`, `media-search`, `media-search/test`,
  `pexels`, `pexels-videos`, `render`, `render/[id]`, `research/download`, `transcribe`, `transcribe/[id]`,
  `uploads/presign`, `uploads/url`, `voices`.
- **280 test files** recursively (278 top-level + 2 under `tests/transitions/golden/`). The `package.json`
  glob `tests/*.test.ts` runs **only the 278**; CI invokes files directly. No `.skip`/`.todo` markers
  were found in the suite.

---

## 🅱️ Layer B — `apps/desktop` (Tauri Shell)

> `Cargo.toml:1-17` — `octavius-tauri-shell` 0.1.0, `[[bin]] octavius-tauri-shell` from `src/main.rs`,
> `[lib] octavius_tauri_shell` from `src/lib.rs`, `default-run` set because a second bin
> (`src/bin/chrome_launch_probe.rs`) exists. 8 `octavius-*` + 10 `ner-*` path deps.

### `AppState` — 54 fields ✅

`src/state/core.rs:43-304` (not `lib.rs`) — grouped by responsibility:

| Group | Fields |
|---|---|
| Project + history | `store`, `playback`, `transport_gate`, `current_project_path`, `saved_revision` |
| Preview config + timing | `preview`, `preview_scheduler`, `preview_desired_stamp`, `preview_delivery`, `preview_tap`, `preview_sink_us_ema`, `preview_snapshot`, `preview_generation`, `preview_raster_scale_milli`, `preview_waker`, `preview_cancel`, `live_cancel`, `publish_gate`, `paused_preview_context`, `preview_matte`, `shared_gpu_device`, `preview_surface`, `frame_stream`, `still_executor`, `still_request_seq`, `monitor_state`, `presentation_sidecar`, `deadline_counters`, `initial_still_pending`, `preview_render`, `historical_preview`, `playback_preroll` |
| Frames + cache | `frame_cache`, `warm_requests`, `preview_perf` counters |
| Audio | `audio`, `audio_session`, `audio_session_epoch`, `audio_sources` |
| Export + media | `export`, `media`, `assets_base`, `blob_uploads`, `import_slot`, `import_cancel`, `matte_staging`, `mask_track_cancels` |
| Browser + AI | `browser`, `browser_host` (not a `Mutex`; internally synchronised), `ai` |
| VCS + recovery | `vcs_engine`, `last_recovery_save`, `recovery_first_dirty`, `recovery_session` |
| Diagnostics | `perf`, `preview_diag` registry |

**Lock discipline:** `playback` and `store` are never held together; `(revision, changed)` is read under a
single store hold and `emit_project_changed` is called only *after* the lock is released
(`models.rs:174-198`). Provider opening happens outside the store lock. `import_slot` is the outermost lock.

### `octavius_dispatch` — exact behaviour

`src/commands/dispatch.rs:106-204`:

1. `:112-124` — fail-closed read-only gate during historical preview; only 5 view commands admitted.
2. `:125-126` — parse `EditorCommand`, typed error on bad payload.
3. `:133-139` — classify transport mirrors.
4. `:140-146` — **one store lock hold**: read revision, dispatch, capture `(after, changed)`.
5. `:147-169` — transport mirror re-sync, no cache flush, no event.
6. `:185-198` — render-relevant edits call `note_preview_content_edit()`.
7. `:199-202` — log applied/DECLINED, emit `project-changed` only when revision advanced.

### Preview pipeline surface

- `PreviewConfig {enabled,width,height}` bounded **16…3840** (`models.rs:304-320`), default 640×360.
- Ring capacity 4 default / 8 max (`preview_pipeline/ring.rs:12,15`).
- Delivery via a Tauri channel (`frame_stream.rs`), not an event. PNG+base64 is a sticky fallback.
- `skipped_sources` makes a dropped source impossible to read as healthy.
- Diagnostic commands: `octavius_preview_diagnostics`, `octavius_preview_decode_diagnosis`,
  `octavius_preview_readback`, `octavius_preview_attach_stream`, `octavius_preview_render_*`,
  `octavius_compute_scopes`, `octavius_perf_snapshot`, `octavius_cache_{stats,clear,set_capacity,invalidate,tier}`.

### Safety bounds ✅

| Bound | Value | Location |
|---|---:|---|
| `MAX_FETCH_BYTES` | 200 MiB | `media_fetch.rs:12` |
| `MAX_BLOB_UPLOAD_BYTES` | 2 GiB | `models.rs:119` |
| `MAX_PAGE_SOURCE_BYTES` | 500,000 | `research.rs:29` |
| `MAX_PAGE_TEXT_BYTES` | 100,000 | `research.rs:31` |
| `MAX_RESULT_BYTES` | 50,000 | `research.rs:33` |
| `MAX_SCHEMA_FIELDS` / `MAX_SCHEMA_DEPTH` | 32 / 6 | `research.rs:35,37` |
| `MAX_BODY_BYTES` (AI) | 8 MiB | `ai/security.rs:95` |
| `MAX_UPLOAD_BYTES` | 200 MiB | `browser/upload_policy.rs:56` |

`media_fetch` enforces https-only public hosts (blocks loopback/private ranges) and media content types,
failing closed on documents; `research` checks schema and result size before extraction and tags results
`untrusted-web-content`. `html_dom.rs` is a hand-rolled dependency-free parser.

### `tauri.conf.json`

`devUrl: http://localhost:3000` · `frontendDist: ../../editor-ui/out` ·
`beforeDevCommand: pnpm --dir ../editor-ui dev` · `beforeBuildCommand: pnpm --dir ../editor-ui build:tauri` ·
`assetProtocol.enable: true` with **7 scope entries** · `bundle.resources` maps `browser-runtime` → `browser/`
(directory source, not a glob — a glob collides Chromium's four `manifest.json` files into one MSI
component, ICE30) · `webviewInstallMode.type: "offlineInstaller"`.

`build.rs:3-18` fails the build if the pinned Chromium tree or FFmpeg is incomplete.

---

## 🅲️ Layer C — `rust/engine` (Native Editing Engine)

> `Cargo.toml:1-31` — resolver 3; **12 crates**; vendored Transit crates + `craft-docpath` are also members.
> `rust/export` is **not** a member — it is reused through 16 path deps (`:48-63`).
> The Slint window shell was retired 2026-09-17; the Tauri shell is the one native window.

### The 12 crates ✅ (physical lines of all `.rs` files)

| Crate | Files | Lines | Responsibility |
|---|---:|---:|---|
| `octavius-core` | 149 | **56,427** | TS-exact domain model, 112 commands, reducer directory (20 files), history, timebase, ripple delete, registries |
| `octavius-vcs` | 218 | **46,760** | Content-addressed snapshots, DAG, branches, 3-way combine, 17 adapters, crash safety |
| `octavius-playback` | 30 | 22,749 | Transport, scene projection/evaluation bridge, FrameCache, fast path, audio sink/session |
| `octavius-app` | 35 | 13,259 | Stateful `Store`, persistence, export queue, timeline ops, preview default |
| `octavius-preview-cache` | 15 | 5,317 | Persistent content-addressed preview **artifact** cache — explicitly "NOT a renderer" |
| `octavius-captions` | 38 | 3,930 | Offline word-timed caption engine (no network at inference, no SRT writer) |
| `octavius-media` | 8 | 1,982 | probe, SHA-256, thumbnail, canonical format table |
| `octavius-plugins` | 3 | 1,604 | Canonical Transit DSP plugin contract + `NerAudioProcessor` wrapper |
| `octavius-audio-session` | 6 | 1,204 | Zero-copy Project view: timebase math, fingerprints, session views; `#![deny(unwrap_used, expect_used, panic)]` |
| `octavius-format` | 4 | 1,142 | Bare Project JSON primary, legacy envelopes, `TooNew` fail-closed, atomic write, recovery |
| `octavius-compat` | 4 | 496 | FilmCraft donor boundary conversions: ids, pixels, time |
| `octavius-audio-transit` | 1 | 334 | Octavius→Transit offline bounce adapter (not a second app or server) |
| **Total** | **511** | **155,204** | |

### Key symbols

| Symbol | Location |
|---|---|
| `Project` struct (25 fields) | `octavius-core/src/model.rs:949-998` |
| `create_empty_project` | `octavius-core/src/model.rs:1011` |
| `enum EditorCommand` (112 variants) | `octavius-core/src/commands.rs:86-674` |
| `reduce` | `octavius-core/src/reducer/reduce.rs:9` |
| `MAX_DEPTH = 120` | `octavius-core/src/history.rs:13` |
| `Store::dispatch` | `octavius-app/src/dispatch.rs:91` |
| `changed_slices` / `is_transport_mirror` | `octavius-app/src/changed_slices.rs:90` / `:284` |
| `commit_external_drop` | `octavius-app/src/timeline_ops/drop.rs:395` |
| `PREVIEW_DEFAULT` / `PROOF_RECORDED` | `octavius-app/src/preview_default.rs:86` / `:94` |
| `evaluate_scene` | `octavius-playback/src/scene/projection.rs:686` |
| `FrameCache` | `octavius-playback/src/frame_cache.rs:139` |
| `FastPathPlan` / `compile_fast_plan` | `octavius-playback/src/fast_path.rs:111` / `:257` |
| `probe_file` / `sha256_of_file` | `octavius-media/src/media_probe.rs:69` / `media_hash.rs:20` |
| `validate_publication_gate` | `octavius-vcs/src/operations/mod.rs:365` |
| `find_unique_merge_base` | `octavius-vcs/src/operations/combine.rs:81` |

### Tests and tooling ✅

- `octavius-vcs/tests/`: **73 top-level integration-test binaries**, 98 `.rs` files, 546 `#[test]` attributes — crash, subprocess-crash, GC, migration, adapter contracts, durability, E2E lifecycle, three-representation agreement.
- `octavius-core`: 11 test files under `src/reducer/tests/` + 159 inline tests; no top-level `tests/` dir (parity enforced through `octavius-app`).
- `octavius-app/tests/`: `bridge_wire_contract` (11), `drop_wire_contract` (7), `parity_replay` (1), `transition_visual_guard` (2).
- `octavius-playback/tests/`: 7 files (audio-session no-rerender, export parity, scene parity, track chain, compatibility, MP4 audio validation, perf bench).
- `rust/engine/tools/migration/`: 12 `.cjs` extractors; `rust/engine/docs/native/`: inventories + 23 `CHECKPOINTS/cycle-NN.md`.
- Line-limit checker `crates/octavius-vcs/scripts/check_line_limits.py` (max 400, warn 320) scans **VCS only**; other crates contain deliberate large files (e.g. `octavius-playback/src/audio_session.rs` 7,987 lines).

---

## 🅳️ Layer D — `rust/export` (Frozen Export Runtime)

> `Cargo.toml:3-26` — **19 workspace members** (18 crates + `tests`), `exclude = ["crates/bootstrap"]`
> (Trimora launcher, its own dependency set). No `ffmpeg-next` dependency exists — only two stale
> comments in `capabilities/src/lib.rs:79,83`; ffmpeg is an external binary resolved by `ner_decoder::resolve_tool`.

### The crates ✅ (physical lines)

| Crate | Files | Lines | Responsibility |
|---|---:|---:|---|
| `evaluation` | 115 | 44,626 | Frame evaluation, typography, transitions, cursor allocation |
| `renderer` | 100 | 42,631 | CPU compositing, font store, Lumetri, GPU-first orchestration |
| `gpu` | 43 | 17,092 | wgpu executor + WGSL shader library |
| `audio` | 50 | 15,348 | Mixing, resampling, rack DSP |
| `decoder` | 35 | 11,503 | Video/audio/image providers, streaming cursor windows |
| `runtime` | 28 | 9,502 | Canonical in-process export library + legacy standalone shim |
| `mask-intel` | 37 | 7,519 | Logical mask contract + intelligence engine |
| `render-graph` | 18 | 5,576 | DAG builder, validator, typed build errors |
| `preflight` | 14 | 4,574 | Capability registry, snapshot validation, walker |
| `muxer` | 5 | 3,336 | MP4 container + ffmpeg/profile rulebook |
| `protocol` | 10 | 2,921 | Wire types; `ExportSnapshot` (v2) |
| `forensic` | 8 | 2,810 | Per-stage JSON/RGBA/hash dumps, first-divergence report |
| `effects` | 4 | 2,527 | Blur, colour matrix, effect definitions (zero deps) |
| `snapshot` | 4 | 1,493 | Project → `ExportSnapshot`, normalization, validation |
| `curves` | 7 | 1,228 | Authoritative keyframe/Bézier/easing/time conversion |
| `capabilities` | 1 | 72 | GPU detection — **orphan member**, no consumers |
| `curves-wasm` | 1 | 121 | Numeric-ABI WebAssembly facade of `ner-curves` |
| `encoder` | 1 | 91 | In-memory RGBA frame buffer (ffmpeg does the encoding) |
| `tests` member | 45 | 17,504 | Golden/canonical/transition/E2E parity suites |
| **Total** | **518** | **190,474** | |

### Native export flow

```mermaid
flowchart TB
    REQ["Export request / ExportManager single-flight queue"] --> SNAP["snapshot::from_snapshot / SNAPSHOT_VERSION = 2"]
    SNAP --> PRE["preflight / capability + snapshot + project validation"]
    PRE --> PI["PipelineInput / runtime/pipeline.rs:45"]
    PI --> AUD["AudioMixer 48000 Hz stereo / render_audio"]
    AUD --> EV["evaluation::evaluate / clips, effects, grading, typography, transitions"]
    EV --> RG["render-graph build + validate"]
    RG --> SEL{"backend"}
    SEL -->|GPU| GPU["gpu executor / WGSL"]
    SEL -->|CPU fallback| CPU["renderer CPU mirror"]
    DEC["decoder / per-clip provider map + cursor slots"] --> GPU
    DEC --> CPU
    GPU --> ENC["encoder / RGBA frames"]
    CPU --> ENC
    ENC --> MUX["muxer / temp write -> validate -> atomic promote"]
    MUX --> OUT["native-export/job.mp4"]
    OUT --> HTTP["legacy HTTP / 127.0.0.1:9877/exports/"]
    MUX -.->|progress| EVT["EventSink stages / exactly one terminal outcome"]

    style SEL fill:#fff3cd,stroke:#d39e00,color:#000
```

`run_export_job` is at `runtime/src/pipeline.rs:151`; `service.rs:98` enforces single-flight and exactly
one terminal `Outcome`. Progress: Preflighting 1 %, Preparing 3 %, Decoding 5 %, Rendering 10→80 %,
Readback 80 %, Encoding 82 %, Muxing 85 %, Finalizing 100 %. Stages are
`preparing → loading-fonts → rendering-frames → rendering-audio → muxing-mp4 → done/error`.

**Legacy WebSocket/HTTP shim** (the library is the intended host boundary): WS default port **9876**
(`config.rs:2`), HTTP port **9877** (`main.rs:150-162`), 4 allowed dev origins, idle timeout 300 s in
config but **86,400 s** from the CLI default (`main.rs:40-42`) — a live mismatch. Origin-check helper
exists but is deliberately not enforced (`server.rs:49-97`).

### Key symbols

| Symbol | Location |
|---|---|
| `ExportSnapshot` / `SNAPSHOT_VERSION = 2` | `protocol/src/snapshot.rs:70` / `:6` |
| `ProjectState::from_snapshot` | `snapshot/src/project_state.rs:177` |
| `validate_snapshot` | `snapshot/src/validate.rs:108` **and** duplicate `preflight/src/validator.rs:42` |
| `EvaluationEngine::evaluate` | `evaluation/src/lib.rs:74` |
| `TimelineRenderer::new` | `renderer/src/timeline/core.rs:140` |
| `RenderGraphExecutor::execute` | `gpu/src/executor/core.rs:325` |
| `PipelineInput` / `run_export_job` | `runtime/src/pipeline.rs:45` / `:151` |
| `bake_inner` / `package_inner` | `runtime/src/bake_job.rs:72` / `package_job.rs:59` |
| `Mp4Muxer::mux` | `muxer/src/lib.rs:172` |
| `clips_conflict` / `provider_key_for` | `evaluation/src/cursor_slots.rs:128` / `types/frame.rs:147` |

### Tests and parity ✅

- 46 crate-level integration entry files + 28 top-level files in the `tests` member; **109 `.rs` files** under all `tests/` trees; **143 inline `#[cfg(test)]`** modules.
- Canonical text goldens: **21 fixtures + 21 goldens** in `specs/canonical-text-schema/`; deep comparison with 1e-6 numeric tolerance (`canonical_parity_test.rs:21-39,108-120`).
- CI `canonical-parity.yml` has **3 jobs**: `rust-parity`, `transition-parity`, `perf-budget` (500 ms Rust gate). The old "4 jobs incl. ts-parity / TS ≤1000 ms" claim is stale — the TS evaluator mirror was removed.

---

## 🔌 `connector/` (NLE Interchange)

> `src/index.ts` — standalone `type: module` library consumed by `apps/editor-ui` as
> `"@octavius/connector": "link:../../connector"` (`editor-ui/package.json:63`, transpiled via
> `next.config.ts:14`). **It is `link:`, not `file:`** — the change was made because pnpm snapshotted
> before `dist/` existed.

**17 source files; 27 function declarations / 23 public functions + 1 constant; 6 test suites / 38 cases.**

```mermaid
flowchart LR
    SNAP["ExportSnapshot"] --> CLS["classify / classifier.ts:36"]
    CLS --> PLAN["TransferPlan / native, translate, baked, manual + confidence + warnings"]
    PLAN --> BG["buildBakeGroups / R-001... / two-pass stable overlap merge"]
    BG --> PRUNE["buildPrunedSnapshot / validateBakeIsolation"]
    PRUNE --> SUB["ConnectorBakeSubmit / ProRes 4444 yuva444p10le + alpha"]
    SUB --> BAKE["runtime bake_inner / verify_bake_output"]
    BAKE --> PKG["buildPackage / in-memory files map"]
    PKG --> ZIP["JSZip in editor-ui/interchange/adapter.ts:42-72 -> project.xml + captions.srt + manifest.json + media/ + baked/ -> .zip"]

    style PLAN fill:#fff3cd,stroke:#d39e00,color:#000
    style ZIP fill:#d4edda,stroke:#155724,color:#000
```

Per-clip/transition classification uses a `premiere | resolve` registry with `confidence` and
`TransferWarning[]`; `assertPlanCoverage` throws on duplicate, missing or extra decisions
(`utils/validation.ts:5-25`). Writers: `xmeml-writer.ts:24`, `srt-writer.ts:16`, `manifest-writer.ts:21`.
**`buildPackage` does not itself produce a zip** — it returns an in-memory map; zipping happens in the UI
adapter.

---

## 🎙️ `power-word-detection/` (AI Caption Pipeline)

> `caption_engine/main.py:31` `run_pipeline` — Python is authoritative for transcription and alignment.

```mermaid
flowchart LR
    AUD["extract_audio + apply_fade"] --> Q["measure_audio_quality / adaptive thresholds"]
    Q --> CH["overlap_chunk / 30 s + 2 s or 15 s + 3 s when SNR < 10"]
    CH --> TR["transcribe_chunk_with_retry / Groq whisper-large-v3"]
    TR --> LANG["detect_language / en, hi, hinglish"]
    LANG --> REF["remove_fillers -> refine_transcript -> check_hallucination"]
    REF --> DUAL["LM pre-check then dual score / 0.60 semantic + 0.40 keyword"]
    DUAL --> MERGE["merge_chunks / order-safe dedup"]
    MERGE --> SKIP["step 11 global consistency: DELIBERATELY SKIPPED"]
    SKIP --> SPLIT["split_sentences_v2 / max 10 words"]
    SPLIT --> ALIGN["align_text / WhisperX wav2vec2"]
    ALIGN --> CLAMP["clamp_alignment_drift / 0.02 s gap"]
    CLAMP --> VAL["validate_alignment / avg >= 0.65, lowRatio <= 30 percent"]
    VAL --> PWR["detect_power_words -> SRT + VTT"]

    style SKIP fill:#fff3cd,stroke:#d39e00,color:#000
```

16 numbered steps + a pre-step; the docstring still says "15-upgrade". Step 11 is imported but never
called (`:173-175`: passing the entire text through the LLM destroys chunk-level temporal boundaries).
Steps 8 and 9 execute out of numeric order: LM pre-check at `:131`, dual score at `:141`.

**Backend:** FastAPI 2.0.0, CORS `["*"]`, 9 route decorators (8 HTTP + 1 WS):
`GET /api/health`, `POST /api/jobs`, `GET /api/jobs/`, `GET /api/jobs/{id}`, `/segments`, `/video`,
`/export`, `WS /api/jobs/{id}/ws`. FFmpeg PATH bootstrap runs before FastAPI/ dotenv imports
(`backend/main.py:4-31`). Progress fans out over WebSocket via `progress.manager`.

**Frontend:** Next **^16.0.7**, React **^19.0.0**, Tailwind **^4**, zustand ^5 — 18 source files.
(The old "Next 14.2.29 exact / React 18 / Tailwind 3" claim is stale.)

**Requirements:** 19 packages, only lower-bound constraints (numpy additionally `<2.2.0`), no `==` pins.

---

## 🌐 Browser Agent (Owned Chromium)

> The Node worker (`services/browser-agent-runtime` and the entire `services/` directory) is gone;
> `apps/editor-ui/tests/browser-perception-contract.test.ts` asserts its absence.
> `apps/desktop/scripts/stage-tauri-runtime.mjs` and `fetch-chromium.mjs` no longer exist.

```mermaid
flowchart TB
    subgraph WEBVIEW["Webview - React"]
        ESURF["embedded-surface.ts / React owns layout / reports rect in CSS px"]
        HSTATE["host-state.ts / liveness arrives as EVENTS, never polling"]
        PANEL["browser-agent-window.tsx + perception projection"]
    end
    subgraph RUST["Rust - browser/ 37 top-level modules"]
        BRM["BrowserRuntimeManager / runtime/types.rs:76 / request_embedded / perceive / act / authorize"]
        ET["EmbeddedTransport / embedded.rs:82"]
        PROTO["command enum / protocol.rs / PROTOCOL_VERSION 1.2 :11"]
        BH["BrowserHost / host/facade.rs:15 / one-field newtype over chromium_host::Shared"]
        CH["chromium_host.rs -> lifecycle, process, win32_window, tabs_cdp"]
        CDP["cdp_client.rs / blocking tungstenite WebSocket CDP"]
        PERC["perception/ / cdp::observe -> PageModel tagged untrusted-web-content"]
    end
    subgraph NATIVE["Owned Chromium 157.0.8090.0"]
        HWND["reparented HWND / Chrome_WidgetWin_1"]
        UI["real tabs / omnibox / downloads / popup policy"]
    end
    PANEL --> HSTATE
    PANEL --> ESURF
    ESURF --> BH
    PANEL --> BRM --> ET --> PROTO --> BH --> CH --> CDP
    CDP <--> HWND
    CDP --> PERC
    style WEBVIEW fill:#0d1b2a,stroke:#1b98e0,color:#e6f7ff
    style RUST fill:#1a1423,stroke:#9d4edd,color:#f3e8ff
    style NATIVE fill:#1c1c1c,stroke:#adb5bd,color:#f8f9fa
```

### How it actually works

1. **Spawn** — `chromium_host/process.rs:518` `spawn_for_session` launches `chrome.exe`; resolution order:
   `OCTAVIUS_BROWSER_EXE` → `<exe dir>/browser/chrome.exe` → `chromium.exe` → exactly one pinned dev path
   (`process.rs:49-130`). Every candidate must be a complete runtime (`chrome.dll`, `resources.pak`,
   `icudtl.dat`, `locales/en-US.pak`).
2. **Locate** — `win32_window.rs:44` `find_browser_hwnd_by_pid` picks the largest-area window.
3. **Reparent** — `win32_window.rs:137-177` `attach_browser_window` strips `WS_CAPTION`, sets
   `WS_CHILD|WS_CLIPCHILDREN|WS_CLIPSIBLINGS|WS_VISIBLE`, calls `SetParent` at `:159`. Tabs, omnibox and
   downloads come for free. `verify_attachment` (`:327-373`) repairs a lost parent.
4. **Drive** — `cdp_client.rs` speaks WebSocket CDP via `tungstenite`; `PROTOCOL_VERSION = "1.2"` now
   describes an **in-process command enum**, not a wire protocol.
5. **Perceive** — `perception/cdp/observe.rs` builds a `PageModel` tagged `untrusted-web-content` with
   per-tab budget (`MAX_PERCEPTION_LEVEL = 3`, `MAX_ELEMENTS_EMITTED = 200`).

**38 `octavius_browser_*` commands** are registered (`app.rs:312-354`): host/window, agent dialect
(`open`, `command`, `perceive`, `act`, `stop`, `authorize`, …), research session/acquisition, plus two
adjacent non-prefixed `octavius_track_mask*` commands. `octavius_browser_perceive` returns a Rust-validated
`PageModel`; `octavius_browser_command` is an untyped passthrough — deliberately separate so an
unvalidated model is never described as checked.

Ownership model: `None → Agent → User → Paused`, enforced by `OWNERSHIP_LOCKOUT_ACTIONS`. The frozen
12-invariant contract (`docs/20_SUBSYSTEM_SPECS/browser-agent/browser-architecture-contract.md`) has
9 invariants live; #6 (browse without agent) and #10 (survive agent stop) are still pending.

---

## 🤖 Agent X (AI Subsystem)

A **two-half** system. **The API key never leaves Rust.**

```mermaid
flowchart TB
    MSG["User message"] --> PLAN["capability-planner / planRequest"]
    PLAN --> PROF["tool-profiles / 17 profiles x 31 families"]
    PROF --> TS["ToolSet subset / 184 registry tools"]
    TS --> GS["gatewayStream / ACTION_CANCELLED + channel disposed"]
    GS --> INV["invoke octavius_ai_stream / streamId registered BEFORE first byte"]
    INV --> VAULT["Rust vault attaches bearer auth"]
    VAULT --> SSE["provider /chat/completions SSE"]
    SSE --> CH["GatewayEvent / 7 variants: text_delta, reasoning, tool_call_delta, usage, error, done, unknown"]
    CH --> RUN["agent-run state machine / 10 states"]
    RUN --> TC{"tool_call_delta?"}
    TC -->|yes| PRE["preconditions -> approval policy -> tool handler"]
    PRE --> TR["tool_result -> next turn"]
    TR --> GS
    TC -->|no| DONE["done finish_reason"]
    CANCEL["cancelRun(reason)"] --> CANC["octavius_ai_cancel"]
    CANC -.-> GS
    TRACE["ai-trace.ts"] -.-> TRC["octavius_ai_trace"]
    TRC -.-> LOG["ai-trace.log / redacted 8 MiB ring"]

    style INV fill:#d1ecf1,stroke:#0c5460,color:#000
    style CH fill:#d1ecf1,stroke:#0c5460,color:#000
```

### Counts ✅ — re-derived by importing the actual modules

| Thing | Exact count | Derivation |
|---|---:|---|
| Capabilities | **187** | `ai/capability-map/registry.ts:8-14` (50+44+8+33+52) |
| Registry tools | **184** | `Object.keys(buildEditorTools())` / `TOOL_CATALOG` |
| Capability families | **31** | `tool-catalog.ts:31-68,70-102` |
| Tool profiles | **17** | `tool-profiles.ts:24-49,178-191` |
| Agent run states | **10** | `runtime/agent-run.ts:22-39` |
| `GatewayEvent` variants | **7** | `gateway/gateway-client/part_01.ts:24-53` |

The planner makes it structurally impossible for a plain edit request to receive a browser tool:
browser-flagged tools are dropped from every profile except `deep_browser` and `extract`.

**Vault** (`ai/credentials.rs`): `SERVICE_NAME = "studio.octavius.editor"` (`:25`),
`LLM_ACTIVE_META = "llm/active"` (`:29`); session credential is `Zeroizing<String>`, persisted credential
uses `keyring 3 windows-native` → Windows Credential Manager/DPAPI. `configure()` is write-only by
default; `activate_provider` persists only a non-secret marker. With `windows-native` off, the store
silently falls back to an in-memory mock.

**Security** (`ai/security.rs`): `redact_secrets` scans `sk-`, `pk-`, `rk-`, `org-`, `AI-`, `api-`,
bearer tokens and query keys; UTF-8 safe; `MAX_BODY_BYTES = 8 MiB`; `validate_provider_url` requires
https or loopback http and blocks embedded credentials.

**Retry policy** (`gateway/http.rs:105-138`): no retry after any semantic delta; 429 retries twice with
`Retry-After` capped by `MAX_SLEEP = 60 s`; gateway/network errors get one retry; 4xx never retry;
`RETRY_MARKER = "__RETRY__"` injects a synthetic event so a retried stream stays distinguishable.
Unknown cancel ids return `false` (no-op, not an error).

**Why `octavius_ai_trace` exists:** the half of a run that decides whether the provider is ever reached —
planner mode, tool payload size, the 2-turn readiness probe, per-step token usage — executes entirely in
the webview, where native-only logging cannot see it, and `println!` is discarded by a console-less
Windows GUI process. Fire-and-forget; `k=v` shape data only, never message text or key material.

---

## 🔁 Data & Control Flow

| Mode | Path | Mechanism |
|---|---|---|
| **Local optimistic leg (inside the native app)** | `Component → useEngineDispatch → dispatch-facade → engineStore.dispatch → reducer → new State → useEngineSelector → re-render` | Immediate paint only; `skipHistory = true` in the shell (Rust owns undo), `skipPlayhead`, local leg synchronous and first |
| **Desktop** | `React → facade → engineStore.dispatch (local, first) → invoke("octavius_dispatch") → Store::dispatch → frame_cache.clear + preview_snapshot.invalidate + emit("octavius://project-changed", {revision, changed[]}) → UI hydrates read-only` | Tauri IPC; decline on render-affecting command becomes an Error and is reconciled |

### Media import (native-only)

```mermaid
sequenceDiagram
    participant F as File webview
    participant N as Native storage
    F->>N: octavius_ingest_blob_start fileName
    N-->>F: uploadId
    loop chunks
        F->>N: octavius_ingest_blob_chunk uploadId, chunkBase64
    end
    alt success
        F->>N: octavius_ingest_blob_finish uploadId
        N-->>F: ImportResult id, source_name, kind, duration_ms, width, height, fps, path, size_bytes, mime
    else failure
        F->>N: octavius_ingest_blob_abort uploadId
        Note over N: staged bytes deleted / half-written upload never finishable
    end
```

`ImportResult.path` is canonical identity (`<appdata>/projects/project-<id>/assets/<hash16>.<ext>`);
`source_name` preserves the user's filename. `AddMediaAsset` is idempotent by id on both reducers.
Off-shell, import reports a failure naming the missing desktop app instead of producing a `blob:` row
that would die on reload.

### Events — 16 emitted names ✅

| Event | Emitted from |
|---|---|
| `octavius://project-changed` | `models.rs:194-197` (helper; callers throughout `commands/`) |
| `octavius://playback-anchor` · `-ended` · `-tick` | `playback_clock.rs:365` · `:389-396` · `:429` |
| `octavius://export-progress` · `-done` | `commands/export.rs:137-138` · `:544` (exactly once) |
| `octavius://browser-host-state` | 7 sites in `browser/chromium_host/lifecycle.rs`, `host/imp/windows_imp`, runtime policy, `commands/browser_cmd/host.rs` |
| `octavius://browser-tab-event` · `-model` · `-event` · `-download` | `browser/host/imp/windows_imp/lifecycle.rs`, `commands/browser_cmd/control.rs`, `browser/runtime/types.rs` |
| `octavius://vcs-changed` | `commands/vcs.rs` — 15 sites |
| `octavius://mask-track-progress` | `commands/dispatch.rs:257-260`, `commands/mask_intel.rs:346` |
| `octavius://recording-state` | `commands/recording.rs:23` |
| `octavius://preview-render-status` | `preview_render/status.rs:149` |
| `octavius://preview-surface-state` | `preview_surface/mod.rs:107` |

> Frames are **not** an event — see [Frame delivery](#-the-native-preview-pipeline).

---

## 📡 IPC Surface Reference (249 commands)

✅ **249 defined = 249 registered, 1:1.** Definitions live across `src/commands/**` and `src/ai/gateway/**`;
the single registration is `tauri::generate_handler![…]` at `app.rs:136-386`. There are 259
`fn octavius_*` occurrences but 10 are non-`#[tauri::command]` gateway helpers wrapped by thin endpoints
in `commands/ai_cmd.rs:9-109` — not duplicate registrations.

| Family | Count | Representative commands |
|---|---:|---|
| VCS | **34** | `vcs_current_state`, `vcs_save_version`, `vcs_get_graph`, `vcs_create_branch`, `vcs_combine_branches`, `vcs_conflict_resolve`, 4 recovery commands |
| Core / project / media / dispatch / undo | **33** | `ping`, `versions`, `new_project`, `project_{save,load,hydrate}`, `probe_media`, `ingest_blob_{start,chunk,abort,finish}`, `dispatch`, `undo`, `redo`, `batch_{begin,end,cancel}`, `snap_{begin,evaluate,end}` |
| Playback / preview / render | **29** | `playback_*` (10), `preview_attach_stream`, `preview_detach_stream`, `preview_ack`, `preview_render_*`, `preview_readback`, `compute_scopes`, `evaluate_scene`, `render_frame` |
| Audio (legacy sink + native session) | **32** | `audio_{load,play,pause,seek,set_volume,…}`, `audio_session_{create,play,seek,set_effect_param,tap,dispose,…}`, `audio_analyze` |
| Transit audio | **3** | `transit_bounce_check`, `transit_live_devices`, `transit_live_session_info` |
| Perf / cache / diagnostics | **16** | `preview_perf_{snapshot,export,reset}`, `resource_telemetry_*`, `cache_{stats,clear,set_capacity,invalidate,tier}`, `perf_snapshot`, `preview_diag`, `preview_decode_diagnosis` |
| Matte staging / mask intelligence | **9** | `matte_stage_{begin,append,finish,abort}`, `matte_preview_sync`, `mask_{segment_frame,refine_matte,track_sequence,invalidate_range}` |
| Export | **5** | `export_{start,status,cancel,clear,save}` |
| Clipboard / effect / keyframe / mask / shape | **14** | `clipboard_{copy,paste,cut}`, `effect_{copy,copy_all,paste}`, `keyframe_{add,update,remove,move}`, `mask_{add,update,remove}`, `shape_add` |
| Browser | **38** | `browser_{status,open,close,command,perceive,act,stop,authorize,…}`, `browser_host_*` (8), `browser_research_*` (8) |
| Adjacent web / track / research | **6** | `web_search`, `media_search`, `media_fetch`, `track_mask`, `track_mask_cancel`, `research_extract` |
| AI gateway | **12** | `ai_{status,configure,clear,generate,stream,cancel,discover,test,stream_probe,trace,trace_path,activate_provider}` |
| Recording | **12** | `recording_{capabilities,sources,audio_devices,start,pause,resume,stop,cancel,status,discard,diagnostics,save_diagnostics}` |
| Preview surface | **6** | `preview_surface_{status,attach,set_bounds,set_visible,detach,geometry_proof}` |
| **Total** | **249** | |

**Off-shell contract:** every command resolves `null` / `false` — never an error — when `invoke` is
unavailable (web build, unit tests), so the browser path stays in charge.

> Re-derivation: the old README's `Get-Content lib.rs[7773..7902]` recipe is obsolete — `lib.rs` no
> longer defines commands. Use the gate recount (`node verify/bridge-wiring-gate.mjs --recount`) or read
> `app.rs:136-386`.

---

## 🧾 Feature Inventory

| Domain | Implemented (in code) | Partial / Guarded |
|---|---|---|
| **Timeline** | Paired video/audio/text/caption tracks, clips with `display`+`trim`+`transform`, link groups, ripple delete with plan scoping, magnetic snap, waveforms, markers, 8 editing tools | Slip/Slide/Rolling/Razor/RateStretch behind guards; timeline.tsx frozen by contract |
| **Effects** | 122 video effects with `executionProfile`, 46 audio effects, per-clip `appliedEffects`, mask-aware `apply_effects`, keyframable params | GPU fallback chains; some Film Impact FX are param shells |
| **Transitions** | 67 registered kinds, 69 default-uniform entries, placement `IN\|OUT\|BETWEEN`, handle clamping | GLSL library removed; parity data only; "VR" kinds are wrappers |
| **Text / Captions** | text + caption clips, 124 font definitions / 997 records, word-level SRT/VTT | Bulk animations partially wired |
| **Colour** | Lumetri modules via `createColorGradingPipeline`, global grading + preflight, 4 scopes | No genuine ungraded compare half on the native path |
| **Keyframes / Masks** | `keyframesByClip`, 36 easing presets, frozen property ids, oval/rect/custom masks, Matte Intelligence | Bulk track commands; revert via `cancelBatch(restore)` |
| **Media / Audio** | Native probe, transactional import, SHA-256 identity, thumbnails, 24 DSP FX, native audio session | `pick_media` gated by native opt-in |
| **Rotoscope** | MediaPipe Selfie Segmentation worker + IndexedDB matte store, fully client-side | Real-time tracking partially native (`octavius_mask_track*`) |
| **Preview** | 8 ms clock, FrameCache, SnapshotCache gated by render relevance, newest-wins ring, channel delivery | Native preview default is on; GATE 2 parity proof unrecorded |
| **Agent X** | 187 capabilities / 184 tools / 17 profiles / 31 families / 10 run states, approval cards, vault-authoritative activation | Browser tools only in 2 profiles; `inspect_frame` requires vision |
| **Browser agent** | Owned Chromium, typed perceive/act, trust-tagged PageModel, ownership lockout, research sessions | Contract invariants #6 and #10 pending; `host.rs` carries dead WebView2 vocabulary |
| **Version control** | Content-addressed snapshots, unique-MCA merge, 17 adapters, gate, crash tests, recovery | Shell switch off; candidate pipeline not wired into shell |
| **Interchange** | classify → bake groups → pruned snapshot → bake → package | OMF/AAF/EDL placeholders; bake has a synthetic transparent fallback |
| **Captions** | 16-step pipeline, job API + WebSocket progress | Step 11 deliberately no-op; steps 8/9 interleaved |
| **Project I/O** | Bare JSON + legacy envelope, loud shape mismatch, atomic write, autosave/recovery | Save As / Save a Copy / Save as Template are placeholders |

---

## 🧰 Tech Stack (pinned)

| Layer | Dependency | Version |
|---|---|---|
| **Web** | `next` / `react` | `^16.0.7` / `^19.0.0` |
| | `remotion` + 8 `@remotion/*` | `4.0.448` exact |
| | `@ffmpeg/{ffmpeg,core,util}` | `^0.12.15` / `^0.12.10` / `^0.12.2` |
| | `ai` / `@ai-sdk/*` | `^7.0.83` / `^4.0.86` / `^3.0.39` |
| | `tailwindcss` / `@tailwindcss/postcss` | `^4` |
| | `zustand` / `zod` / `framer-motion` | `^5.0.14` / `^3.25.3` / `^11.18.2` |
| | `@octavius/connector` | **`link:../../connector`** |
| | `typescript` / `tsx` / `@biomejs/biome` | `^5` / `^4.20.3` / `1.9.4` |
| **Engine (Rust)** | `serde` / `serde_json` / `uuid` / `thiserror` / `anyhow` / `parking_lot` | `1` / `1` / `1` / `1` / `1` / `0.12` |
| | `cpal` | `=0.16.0`, patched to vendored Transit WASAPI fork |
| **Export (Rust)** | `wgpu` / `symphonia` / `rubato` / `tokio` / `axum` | `0.19` / `0.5` / `0.14` / `1` / `0.7` |
| | `mp4` / `ab_glyph` / `rayon` / `num-rational` | `0.14` / `0.2` / `1.10` / `0.4` — `num-rational` is unused |
| **Shell (Rust)** | `tauri` / `tauri-plugin-{dialog,fs}` | `2` (`protocol-asset`) / `2` / `2` |
| | `keyring` / `zeroize` / `tungstenite` | `3 windows-native` / `1` / `0.24` |
| | `webview2-com` / `windows` (Windows only) | `=0.38.2` / `=0.61.3` |
| **Browser** | Chromium for Testing | `157.0.8090.0` (pinned + SHA-256, build-failing gate) |
| **Connector** | `typescript` / `tsx` | `^5.9.3` / `^4.23.13` |
| **Caption backend** | 19 packages (whisperx, faster-whisper, groq, sentence-transformers, fastapi, …) | lower bounds only, no `==` pins |
| **Caption frontend** | `next` / `react` / `tailwindcss` / `zustand` | `^16.0.7` / `^19.0.0` / `^4` / `^5.0.14` |

> **Root files:** a tracked but **empty** `Cargo.toml` (0 bytes) and a tracked `package.json` with pnpm
> pass-through scripts both exist. Workspaces are per-subtree (`rust/engine`, `rust/export`,
> `apps/desktop/src-tauri`) with three independent `Cargo.lock` files.
> **Two** toolchain pins exist: root `rust-toolchain.toml` (stable + rustfmt/clippy + win64-msvc target)
> and `rust/export/rust-toolchain.toml` (stable, default profile).

---

## 🚀 Installation & Running

> **Package manager:** `pnpm`. Do **not** run `npm install` inside `apps/editor-ui` — it creates a
> conflicting `package-lock.json` next to `pnpm-lock.yaml`.

```bash
# 0) Clone
git clone https://github.com/samm329-ui/Octavius_Studio_Native.git
cd Octavius_Studio_Native

# 1) Web editor — http://localhost:3000
cd apps/editor-ui
pnpm install
pnpm dev              # webpack (scripts/dev-stable.js) — crash-restarting supervisor
pnpm dev:turbo        # or turbopack
pnpm build            # tsc -p ../../connector/tsconfig.json && next build
pnpm typecheck
bash -c 'pnpm test'   # 278 top-level suites; needs a bash-like shell for the glob

# 2) Desktop shell — Tauri 2
cd ../desktop
pnpm dev:web          # terminal 1 — editor dev server
pnpm dev              # terminal 2 — tauri dev
cd src-tauri
cargo check
cargo test            # incl. tests/smoke_startup.rs

# 3) Native engine
cd ../../rust/engine
cargo check
cargo test --workspace --no-fail-fast

# 4) Frozen export runtime
cd ../export
cargo test            # needs ffmpeg/ffprobe for the bake suite

# 5) Connector
cd ../../connector
npm install && npm run build && npm test    # 6 suites / 38 cases

# 6) AI captions — Python 3.10+, FFmpeg, GROQ_API_KEY
cd ../power-word-detection
pip install -r requirements.txt
cp .env.template .env
python -m uvicorn backend.main:app --reload --port 8000
cd frontend && pnpm install && pnpm dev
```

**Ports:** web `3000` · caption backend `8000` · legacy export WS `9876` / HTTP `9877` · connector zip
from the same origin.

**Browser runtime:** Chromium 157 lives at `apps/desktop/src-tauri/browser-runtime/`. ⚠️ **Only
`manifest.json` and `README.txt` are committed** (`.gitignore:201-206`); a fresh clone has no browser
binary until you populate it. `build.rs:3-18` fails the build if the staged manifest or FFmpeg is
incomplete. There is no `fetch-chromium.mjs` any more.

---

## 🛡️ Verification & Guards

### The tripwire — **currently FAILING** ⚠️

```bash
node verify/bridge-wiring-gate.mjs --recount
```

```
bridge-wiring gate — ledger §10.5 / App. F.6 / GATE 1.1
-----------------------------------------------------
EditorCommand variants      : 112
Tauri commands defined      : 249
Tauri commands registered   : 249
UI bridge callers           : 193
Allow-listed wired surfaces : 157
-----------------------------------------------------

FAIL — 56 problem(s):
  34 UI invokes not in the wired-surface allowlist (audio session 20, audio analyze 1,
     mask tracking 1, media 2, scopes 1, preview stream 3, matte staging 5, export save 1)
  3 events without an allow-list entry (mask-track-progress, vcs-changed, mask-track-progress)
  8 stale allow-list entries (legacy audio_* commands no longer referenced)
  8 provability failures (contractTest file exists but never quotes the surface)
```

`verify/bridge-wiring-gate.mjs:336` `run()` enforces seven rules:

1. Registered ⇒ defined; the inverse is a **warning** only ("dead endpoint") (`:349-359`).
2. Every UI invocation must be allow-listed: core-plugin form, malformed `plugin:`, unregistered and
   registered-but-unwired all fail (`:363-391`).
3. `@tauri-apps/*` imports and `octavius://` event names count as wiring (`:394-409`).
4. **Stale** allow-list entries FAIL (`:411-420`).
5. **Unused** allow-list entries FAIL (`:422-437`).
6. **Provability** — each entry needs a non-blank `reason`, a non-blank `ledger` anchor and a contract
   test that exists, matches `*.test.*|*.spec.*` and quotes the surface after comment stripping
   (`:439-446`, implemented `:275-319`).
7. `--recount` recomputes all headline counts (`:448-462`).

> A gate that has never failed is not a gate — `bridge-wiring-gate.test.mjs` runs **30 negative tests
> first** in CI (`:138-712`), proving the tripwire fires. The current failure is a real, actionable
> allow-list drift, not a broken gate.

### Other guards ✅

```bash
node verify/upload-store-facade-gate.mjs
# PASS — the timeline path routes lane/clip through the facade.
```

| Check | Command | Guards |
|---|---|---|
| Bridge wiring | `node verify/bridge-wiring-gate.mjs` | Every UI `invoke` / `plugin:` / `octavius://` reaches a registered command + allow-list entry |
| Bridge negative | `node verify/bridge-wiring-gate.test.mjs` | 30 tests proving the tripwire actually fires |
| Upload facade | `node verify/upload-store-facade-gate.mjs` | Lock 1 — one dispatch path |
| Lock 8 boundary | `cargo test -p octavius-app --test lock8_effects_boundary` | No effect/transition DSP leaks into Rust |
| Lock 3 slices | `cargo test -p octavius-app changed_slices` | Slice names are real `Project` fields |
| Lock 6 policy | `cargo test -p octavius-app preview_default` | Native preview policy guard |
| Lock 2 authority | `node --import tsx --test apps/editor-ui/tests/native-authority-contract.test.ts` | Rust is sole writer in native mode |
| Browser perception | `node --import tsx --test apps/editor-ui/tests/browser-perception-contract.test.ts` | The retired Node worker stays retired |
| Startup smoke | `cargo test -p octavius-tauri-shell --test smoke_startup` | Shell boots and probes |
| Canonical parity | `.github/workflows/canonical-parity.yml` | 3 jobs: `rust-parity`, `transition-parity`, `perf-budget` (≤500 ms) |

### CI workflows (2)

| Workflow | Trigger | Jobs |
|---|---|---|
| `bridge-wiring-gate.yml` | bare `on: push, pull_request`, **no path filter** (deliberate — a nested `invoke(...)` must not slip past review) | 1 job, 4 steps: checkout, setup-node 20, negative tests, gate + recount |
| `canonical-parity.yml` | path-scoped to schema, render/evaluation sources, GPU executor + shaders, render-graph builder | `rust-parity`, `transition-parity`, `perf-budget` (Rust ≤500 ms) |

> The push and pull-request path filters in `canonical-parity.yml` are **not identical**; the PR list
> adds `transition_parity_18.rs`, `gpu/src/{executor,shaders}.rs`, `evaluation/src/{types,transition_catalog}.rs`,
> and `render-graph/src/builder.rs`. Those paths are now **directories**, so the filters need updating.

### Verification results — historical baseline (NOT re-run in this revision)

> These numbers were recorded at the older commit `e8d9e8e5`. They are reproduced for context and
> **must not be read as the current tree's status** — the substantive changes since then include new
> crates, a reorganized shell, and the gate drift above.

| Suite | Command (historical) | Recorded result |
|---|---|---|
| `rust/export` | `cargo test --workspace --no-fail-fast -j 1` | 76 binaries · 1,251 tests · 0 failed |
| `rust/engine` | `cargo test --workspace --no-fail-fast` | 18 binaries · 578 tests · 0 failed |
| `apps/desktop/src-tauri` | `cargo test --lib -j 1` | 984 passed · 0 failed |
| `apps/editor-ui` | `npm test` | 3,300 tests · 3,287 pass · 0 fail · 13 skipped |

The non-regression gates recorded then (`typecheck` 14 erroring files, `lint` 13 errors, `git diff --check`
clean) are also historical. `cargo fmt --check` is not a usable repo-wide gate — the baseline is not
rustfmt-clean; the historical gate compared only touched files against their baseline versions.

### Non-regression tripwires (design intent)

```mermaid
flowchart LR
    T1["dispatch-facade ratchet / per-file EXACT direct-dispatch counts"] --> OK["no NEW direct dispatch"]
    T2["transition parity / cross-language golden vectors"] --> OK2["one easing contract"]
    T3["transition matrix / kinds x placements"] --> OK3["every kind renders for real"]
    T4["native preview correctness / live miss = underrun, never DecodeFailed"] --> OK4["no false failures"]
    T5["cursor isolation / map-level tests"] --> OK5["conflicting clips get independent decoders"]

    style OK fill:#d1ecf1,stroke:#0c5460,color:#000
```

---

## 🔢 Repo Facts

| Fact | Value | How verified |
|---|---|---|
| Commits | **9,417** | `git rev-list --count HEAD` |
| Tracked files | **6,559** | `git ls-files` |
| HEAD | `8e384f78f828908450b3d1e4ba1522684ad63483` (2026-11-25) | `git log -1` |
| Tauri commands | **249 defined / 249 registered** | `app.rs:136-386`, gate recount |
| EditorCommand variants | **112 Rust / 89 TS / 112 gate-counted** | `commands.rs:86-674`, `engine-core/commands.ts:10-221` |
| `AppState` fields | **54** | `state/core.rs:43-304` |
| UI bridge callers | **193** | gate recount |
| Allow-listed surfaces | **157** (gate currently FAILS) | gate recount |
| Agent X | 187 capabilities · 184 tools · 31 families · 17 profiles · 10 run states | module imports |
| Browser commands | **38** `octavius_browser_*` | `app.rs:312-354` |
| Browser protocol | `PROTOCOL_VERSION = "1.2"`, in-process command enum | `browser/protocol.rs:11` |
| Tauri events | **16 emitted names** | `Select-String` over `src/` |
| Editor UI | 280 test files · 3 pages · 15 API routes | filesystem |
| Effects / transitions / audio FX | **122 / 67 / 46** | module imports |
| Fonts | 124 definitions · 997 records | module imports |
| Rust workspaces | 3, plus empty tracked root `Cargo.toml` | manifests |
| Rust crates | 12 engine + 18 export + 1 tests member (+ excluded bootstrap) | manifests |
| Rust lines | engine 155,204 · export 190,474 (all `.rs`, physical) | measured |
| Engine VCS tests | 73 top-level integration binaries · 546 `#[test]` in tests | measured |
| Canonical fixtures / goldens | **21 / 21** | filesystem |
| CI workflows | 2 (1 job + 3 jobs) | `.github/workflows/` |
| Chromium | 157.0.8090.0 (pinned + SHA-256) | `browser-runtime/manifest.json`, `build.rs` |
| VCS shell switch | `VCS_ENABLED = false` | `state/core.rs:34` |

---

## ⚠️ Known Drift (Do Not Trust)

Verified defects and stale claims. A README that hides them is worse than no README.

### Live defects

| # | Issue | Evidence |
|---|---|---|
| 1 | **Bridge-wiring gate FAILS with 56 problems** — 34 unwired UI invokes, 3 events, 8 stale and 8 non-provable allow-list entries. The allow-list must be reconciled; adding entries without contracts is not a fix. | `node verify/bridge-wiring-gate.mjs --recount` |
| 2 | **The shell's built-in VCS is compiled in but disabled** (`VCS_ENABLED = false`); 34 VCS commands are registered but return a hard error. Recovery commands are exempt. | `state/core.rs:34,437-441` |
| 3 | **The candidate-project pipeline is library-only** — no shell caller of `save_candidate_version` / `write_candidate`; shell uses plain `save_version` on a live clone. | `octavius-vcs/src/lib.rs:179-193`; grep over `src-tauri/src` |
| 4 | **`packaging/scripts/build-release.ps1` cannot build** — it runs `cargo build --release --bin OctaviusStudio` from `apps/desktop`, which has no `Cargo.toml`; the only bin is `octavius-tauri-shell`. | `build-release.ps1:15-26` |
| 5 | **The MSI omits the browser runtime** — the script stages Chromium into the ZIP, then `Product.wxs` installs only 3 files: exe, ffmpeg, ffprobe. | `Product.wxs:13-26` |
| 6 | **`pnpm test` is shell-dependent** — `tests/*.test.ts` is shell-expanded; CI invokes files directly and never exercises the script. Also excludes the 2 nested golden tests. | `package.json:18` |
| 7 | **Transition policy contradiction** — `runtime/src/pipeline.rs:11-14` claims loud degradation; `render-graph`/GPU fail closed. Stale comment, live fail-closed path. | `pipeline.rs:11-14,252-267`; `builder.rs:206-224` |
| 8 | **Duplicate `validate_snapshot`** with near-identical results in `snapshot/` and `preflight/`; two authorities can drift. | `snapshot/src/validate.rs:108`, `preflight/src/validator.rs:42` |
| 9 | **Export runtime idle timeout mismatch** — 300 s in config, 86,400 s from the CLI default actually used by the server. | `config.rs:3`, `main.rs:40-42,190` |
| 10 | **Bake connector can emit a synthetic transparent ProRes frame** when the real render fails — structural-only, not a rendered picture. | `runtime/src/bake_job.rs:85-144` |
| 11 | **No genuine native compare half** — `comparisonView` is declared in TS and the Rust effect registry and read by neither; the UI now labels the limitation honestly. | `panels/color-workspace/native-compare-capability.ts` |
| 12 | **Caption step 11 is a deliberate no-op** (imported but never called); steps 8 and 9 execute out of numeric order. | `caption_engine/main.py:122-156,173-175` |
| 13 | **A fresh clone has no Chromium binary** — only `manifest.json` + `README.txt` are committed. | `.gitignore:201-206` |
| 14 | **No root `LICENSE` is tracked**, though both Cargo workspaces declare MIT. Twelve vendored LICENSE files exist across ffmpeg/transit/vendor trees. | `git ls-files` |
| 15 | **Frame-identity consolidation not done** — four identity types (render request, cache key, ring item, sink record) still exist separately. | historical checklist C2 |
| 16 | **Three GPU performance items not done** — render-target reuse, cached topological order, decoder memo-cache policy. Performance, not correctness. | historical checklist C9 |
| 17 | **Manual acceptance pass not performed** — 12 click-through scenarios are written but were never executed against a built app. | TODO doc C14 |
| 18 | **Shell unit-test binary intermittently exits with heap corruption in the vendor GL driver** (`nvoglv64.dll`) *after all tests pass*; 1/12 runs with `OCTAVIUS_PREVIEW_BACKEND=cpu`. Test results are green; process exit code is unreliable. | historical checklist N9 |

### Stale documentation claims corrected in this rewrite

| Old claim | Reality |
|---|---|
| 145 / 129 Tauri commands | **249 defined = 249 registered** |
| 84 / 89 / 97 EditorCommand variants | **112 Rust, 89 TS** |
| 24 `AppState` fields in `lib.rs` | **54 fields in `state/core.rs`** |
| 12 events, `preview-frame` event | **16 names**; frames travel over a Tauri channel |
| 7 / 6 engine crates, 16 export crates | **12 engine, 18 export + tests** |
| 188 capabilities / 185 tools / 18 profiles / 32 families | **187 / 184 / 17 / 31** |
| 125 font definitions / 992 fonts | **124 / 997**; audio effects **46**, not 29 |
| 4 CI jobs incl. `ts-parity`, TS ≤1000 ms | **3 jobs**, Rust ≤500 ms |
| `no root package.json/Cargo.toml`, one toolchain pin | Both root files exist (Cargo.toml empty); **two** toolchain pins |
| `file:../../connector` | **`link:../../connector`** |
| Caption frontend Next 14.2.29 / React 18 / Tailwind 3 | **Next ^16.0.7 / React ^19 / Tailwind ^4** |
| `uniform-names.ts` is canonical | Does not exist — canonical map is `params.ts` + `uniform-defaults.ts` |
| Browser render orchestrator/GLSL library are "parity references" | Removed from source; only snapshot-default data survives |
| `ffmpeg-next` is a dead workspace dependency | Not declared at all; only two stale comments |
| 20 fixtures / 20 goldens | **21 / 21** |
| Combine uses `unwrap_or(ours)` merge base | Production uses `find_unique_merge_base`; legacy LCA is bench/graph-only |
| Historical-preview hydrates the live store | It never does (`historical_preview.rs:6`) |

---

## 📚 Document Index

| Document | What it is |
|---|---|
| `docs/40_ARCHITECTURE_SURVEYS/system_INFO/native-engine/NATIVE_MIGRATION_PLAN_V2.md` | The approved migration plan: 8 architectural locks, Phases 0–14 |
| `docs/40_ARCHITECTURE_SURVEYS/system_INFO/general/RUST_CONVERSION_LEDGER.md` | Per-command TS ↔ Rust ledger with `file:line` anchors |
| `docs/20_SUBSYSTEM_SPECS/native-core/NATIVE_PARITY_MEMORY.md` | Live per-surface ownership, gate results, open/parked scopes |
| `docs/20_SUBSYSTEM_SPECS/native-core/NATIVE_IMPLEMENTATION_MEMORY.md` | Reread anchor for implementation turns |
| `docs/40_ARCHITECTURE_SURVEYS/system_INFO/agent-x/AGENT_X_IMPLEMENTATION_PLAN.md` | Final plan v4.1, LOCKED — one active provider/credential/model per session |
| `docs/40_ARCHITECTURE_SURVEYS/system_INFO/agent-x/AGENT_X_BROWSER_IMPLEMENTATION_PLAN.md` | Agent X interactive browser specification |
| `docs/20_SUBSYSTEM_SPECS/browser-agent/browser-architecture-contract.md` | Frozen 12-invariant contract — **premise stale** (native WebView2 vs packaged Chromium) |
| `docs/60_RELEASE/release/CHROMIUM_CUTOVER_NOTES.md` | What shipped in the Chromium cutover; some blocked-edit notes are stale |
| `docs/40_ARCHITECTURE_SURVEYS/system_INFO/browser/CHROMIUM_CUTOVER_PLAN.md` | The cutover plan itself |
| `docs/40_ARCHITECTURE_SURVEYS/story/history.md` | Why this exists: pure-web export was losing customers |
| `docs/40_ARCHITECTURE_SURVEYS/system_INFO/surveys-docx/` | 11 architecture `.docx` files |
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_FINAL_IMPLEMENTATION_SPEC.md` | Source spec for the preview correctness work (clusters C0–C14) |
| `docs/30_PREVIEW_PERFORMANCE/preview-performance/OCTAVIUS_NATIVE_PREVIEW_IMPLEMENTATION_TODO.md` | Live tracker: per-item status, reconciliation log, manual acceptance script |
| `specs/canonical-text-schema/` | 21 fixtures + 21 goldens, feature registry, field inventory, perf budgets |
| `rust/engine/docs/native/` | 22 generated inventories + 23 `CHECKPOINTS/cycle-NN.md` |
| `docs/Version_control_subsystem/maintenance_documentation/` | VCS implementation + independent audit records and master checklist |
| `docs/80_GOAL_ALIGNMENT/` | Goal-alignment audit: safe-to-remove, must-fix, keep and audit-first findings for the native-only product |

All 15 previously cited document paths were verified to exist at this revision. `docs/release/README.txt`
referenced by the release script does **not** exist (the copy step is conditional and silently skipped).

---

## 📋 Audit Report — Evidence and Limits

Per the engineering standard, the eight required reporting items:

1. **What changed:** `Readme.md` — full rewrite from source; stale counts, dead paths, wrong ownership and
   gate status corrected; new VCS, IPC, verification and drift sections added; all diagrams replaced with
   current-state Mermaid.
2. **Why:** the previous document mixed historical baselines with current claims, described removed files
   as live, and reported a gate as passing when it now fails with 56 problems.
3. **Which files:** `Readme.md` only. The three unrelated working-tree items (`docs/00_INDEX.md`,
   `docs/STRUCTURE.md`, untracked `docs/70_ULTIMATE_STRESS_TEST/`) were left untouched.
4. **Architecture rules affected:** documentation only — no code, no schema, no persistence change.
   Fail-closed reporting (§5/§16 of the engineering standard) was preserved: claims were downgraded where
   evidence was absent.
5. **Tests executed:** read-only source inspection; `git rev-list --count HEAD`; `git ls-files`;
   `node verify/bridge-wiring-gate.mjs --recount`; `node verify/upload-store-facade-gate.mjs`;
   module imports under `node --import tsx` for registry counts. No build or Rust suite was run.
6. **Exact results:** 9,417 commits / 6,559 files; gate **FAIL, 56 problems** (112 / 249 / 249 / 193 / 157);
   upload facade **PASS**; capability/tool/profile/family counts 187 / 184 / 17 / 31.
7. **Known limitations:** no literal line-by-line read of all 6,559 tracked files; full Rust and TS suites
   were not re-run; historical test numbers are labelled as such; several code-level defects above are
   recorded, not fixed (out of scope for a README task).
8. **Remaining work:** reconcile the bridge allow-list (56 problems); decide whether to enable the shell
   VCS switch and wire `save_candidate_version`; fix the release script/MSI; update CI path filters from
   files to directories; perform the 12 manual acceptance scenarios; independently re-audit any future
   claim of "integrated" or "crash-safe".

**Status matrix for the features described here:** engine core, preview pipeline, cursor isolation,
transition math, connector and caption pipeline are *Implemented* with *Unit/Contract/Integration* tests;
VCS library adds *Independently audited* crash and E2E suites; VCS shell integration, gate allow-list,
release packaging and manual acceptance are *Deferred*; OMF/AAF/EDL interchange and native ungraded
compare are *Not implemented*.

---

# 🧱 Part II — Code-First Deep Dive

> This part keeps the detailed, source-derived contracts of the original document, updated to the
> current tree. Where a file no longer exists, it is named as removed rather than described as live.

## II.1 High-level architecture

Read the [system architecture diagram](#-system-architecture): the React UI in the Tauri webview owns
presentation and input; `rust/engine` owns project state, undo, persistence and VCS; `rust/export` owns
pixel truth; the shell owns secrets, native presentation, file ingest and the export client. The export
snapshot (`SNAPSHOT_VERSION = 2`) is the narrow waist between them.

## II.2 File and folder dependency graph

```mermaid
flowchart LR
    VE["data/video-effects/ 12 category modules"] --> ECP["panels/effect-controls-panel.tsx"]
    AE["data/audio-effects/ 7 category modules"] --> ECP
    VT["data/video-transitions/transitions-extended.ts 67 defs"] --> TRP["panels/transition-panel.tsx"]
    VT --> ET["panels/effects-tab/"]
    TP["transitions/params.ts typed bag -> uniforms"] --> SNAP["render/export/snapshot boundary"]
    TP --> UDEF["transitions/uniform-defaults.ts / 69 kinds"]
    ET --> TL["timeline/timeline.tsx / frozen"]
    TL --> CMD["engine-core/commands.ts"]
    CMD --> EC["engine-core/reducer.ts"]
    EC --> KF["keyframe-engine.ts"]
    EC --> SNAP
    SNAP --> ADAPT["native export client / snapshot + ws or in-process service"]
    EC --> BR["bridge/dispatch-facade.ts"]
    BR --> SHELL["Tauri octavius_dispatch"]

    style EC fill:#fff3cd,stroke:#d39e00,color:#000
    style SNAP fill:#f8d7da,stroke:#c82333,color:#000
```

| Module | Depends on | Consumed by |
|---|---|---|
| `data/video-effects/` (`index.ts`) | 12 category schema modules + `buildFilter` | effects-tab, effect-controls, property-registry |
| `data/audio-effects/` (`index.ts`) | audio graph types + validator | effect-controls, graph compiler, preview mixer |
| `data/fonts/` (`index.ts`) | font definition types | font selector, subtitle typography, text inspector |
| `data/video-transitions/` | `transitions/params.ts` | effects-tab, transition-panel, snapshot |
| `engine/engine-core/` (`index.ts`) | keyframe engine, transition overlap, trim logic | every panel, AI tools, snapshot writer |
| `transitions/uniform-defaults.ts` | 8 removed GLSL family constants | snapshot `resolvedControls` defaults |
| native export client | canonical snapshot | `ner-runtime` in-process service, legacy WS |

## II.3 Panels, drawers, tabs — every option

| Panel (file) | Tabs / sections | Options & controls |
|---|---|---|
| Project (`panels/project-panel.tsx`) | Media \| Effects; search, grid/list, folders | `+ Create` = folder / adjustment layer / color matte only; video/image/audio arrive via Import |
| Effects tab (`panels/effects-tab/`) | Effects \| Transitions \| Audio; collapsible categories | `EffectCard` drag or double-click; audio gated to `production` status |
| Effect Controls (`panels/effect-controls-panel.tsx`) | Per-effect card: bypass, reset, delete, reorder → rows → stopwatch → masks → audio graph | `range \| color \| select \| toggle \| text`, min/max/step/unit; color = OK/Cancel portal |
| Transition (`panels/transition-panel.tsx`) | Transition \| Keyframes; outgoing→incoming header, duration, easing, controls, handle warnings | duration 0.1–5 s; placement IN/OUT/BETWEEN, alignment center/start/end |
| Keyframe (`panels/keyframe-panel.tsx`) | Motion → Adjustments → Crop/Audio → Effects → per-param lanes | Position ±4000 px, Scale 1–500 %, Rotation ±360°, Anchor/Opacity 0–100 %, `LANE_GUTTER_PX = 80` |
| Timeline (`timeline/timeline.tsx`) | header → track headers → ruler → clips → playhead; modals | tools select/trackSelect/rippleEdit/razor/pen/rectangle/hand/text; context menu split/link/merge/speed |
| Scene (`scene/scene.tsx`, `native-preview-surface.tsx`) | surface → transport (0.5/1/2/4) → scale → guides | guides composition/aspect/safe-zone/PNG; SVG mask overlay on top |
| Control items (`control-item/basic-*.tsx`) | basic-video / image / text / audio / caption / animations | transform x/y/scale/rotate/anchor/opacity; `clip-compat.ts` gates per clip type |
| Menu drawers (`menu-item/*.tsx`) | videos, images, audios, sfx, texts, elements, captions, transitions, ai-voice, voice-over | stock/preset browsers; drop onto timeline or preview |
| Colour + scopes (`color-workspace.tsx`, `video-scopes-panel/`) | five zones + 4 scopes | Lumetri + grading snippets; `workspace: "edit" \| "color"` |
| Queues | `render-queue-panel.tsx`, subtitle review, timeline markers, source control | stages preparing → loading-fonts → rendering-frames → rendering-audio → muxing-mp4 → done/error |

## II.4 Effects system — shape, categories, execution

```ts
interface VideoEffectDef {
  id: string; kind: string; name: string;
  category: EffectCategory; description: string;
  controls: EffectControl[];
  buildFilter: (params) => { filter?: string; style?: Record<string, string|number> };
  executionProfile?: EffectExecutionProfile; // css | webgl | webglAdvanced | gpu
}
```

Apply path (example — Gaussian Blur):

```mermaid
sequenceDiagram
    participant U as Effects tab
    participant C as commands.ts
    participant R as reducer
    participant P as Preview
    participant X as Export snapshot
    U->>C: applyEffect kind, params
    C->>R: EDIT_OBJECT appliedEffects
    R-->>P: new state -> buildFilter + sampleKeyframeTrack
    R-->>X: canonical params -> ner-evaluation -> vendor kernel
```

21 `EFFECT_CATEGORY_ORDER` values; 12 category modules; 105 `[Rust]`-adopted kinds; 23 GPU-capable
kinds. Discrete controls (toggle/select/color-enum) use hold semantics only. `enabled !== false`
bypasses an effect without deleting it; `removeEffect` deletes.

## II.5 Transitions — params contract and placement

`params.ts` turns a project bag (`number | string | boolean`) into `TransitionUniformBag` (`number`):
range values verbatim except softness, select → option **index**, toggle → 1/0, color → `<key>R/G/B`
in 0..1, unknown numeric keys pass through, strings dropped. Five structural keys never cross.
`family-map.ts` maps 69 kinds into 6 families; `parity-verified.ts` gates 68 kinds as selectable.

## II.6 Keyframing, easing curves, presets

See the [keyframe-engine diagram](#the-keyframe-engine). Built-in property ids are frozen;
`effect.{effectInstanceId}.{paramPath}` supports nested dotted Lumetri paths. `use-keyframe-store.ts`
is the hot read path with one-way rehydrate on external change. Physics families are parameter contracts
plus a linear fallback until golden curves land; only easing math lives in `curves/curve-evaluator.ts`.

## II.7 Masking system

`MaskType = oval | rectangle | custom`; `MaskShape = circle | ellipse | rect | polygon`;
`MaskPoint {x,y,handleIn?,handleOut?}`; `ClipMasks {masks[], activeMaskId}`. Drawing contexts →
SVG overlay drag states (anchor/handle/center/feather/expansion/rect corner/polygon/bezier) →
`mask-editor.tsx` → `engine-core ClipMasks` → export canonicalizer → Rust mask kernel + `ner-mask-intel`.

## II.8 Export snapshot v2

`createExportSnapshot()` reads live state once; later edits never affect the export. Canonical keys:
`opacity/x/y/scaleX/scaleY/rotate/anchorX/Y/volume/crop*/blur/brightness/contrast/saturation/timeRemap`;
audio `{volume 0..1, fadeInMs, fadeOutMs, playbackRate, muted}`; crop fractions; masks `{type, feather px,
path fractions}`; effect params `effect.{id}.{param}`. `SNAPSHOT_VERSION = 2`, `EVALUATOR_VERSION = 1`.
Fonts are normalized (weight suffixes stripped); hidden tracks filtered; frame range from mark-in/out
else natural end. Formats mirror `ner_muxer::profiles` with the rule "a menu never offers an illegal
pair", asserted by `tests/export-formats.test.ts` (historical path).

## II.9 Engine orchestration

Edit loop and native path: see [Data & Control Flow](#-data--control-flow) and
[The One Write Path](#-the-one-write-path--bridgedispatch-facadets). The browser render stack was
removed; the GLSL parity data is retained only to produce fully resolved snapshot defaults.

## II.10 Rust ⇄ TypeScript ownership

| Concern | TypeScript owns | Rust owns | Boundary |
|---|---|---|---|
| Project state / undo | Optimistic preview only (no history in the shell) | `Project`, `MAX_DEPTH = 120`, VCS, undo | `EditorCommand` shape |
| Interactive preview | panels, surface mount | all pixels, scheduler, cache, sink | channel + `project-changed` |
| Pixel truth | none in the shipped path | evaluation + CPU/WGSL kernels | snapshot canonical names |
| Transition math | params/easing/uniform defaults | `apply_easing`, graph build errors, kernel parity | `resolveUniformBag()` |
| Audio | graph descriptors, worklets | native session, mixing, decode | compiled graph vs device |
| Export mux | format menu mirror | authoritative profiles + ffmpeg | parity test |
| Secrets / AI | planner, registry, gateway client | vault, SSE, trace | `octavius_ai_stream` |
| Media bytes | drop payloads | ingest, content-addressed storage, probe | asset-protocol URL |
| Browser | perception consumers, tool profiles | CDP, Chromium, PageModel | typed perceive vs passthrough |
| Version history | read-only UI prototype | snapshots, DAG, merge, gate | `octavius_vcs_*` commands |

## II.11 End-to-end workflows

```mermaid
flowchart TB
    subgraph FX["Apply effect"]
        D1["Drag card or double-click"] --> T1["pickApplyTargetClip"]
        T1 --> C1["applyEffect -> EDIT_OBJECT"]
        C1 --> R1["reducer appliedEffects[]"]
        R1 --> P1["preview buildFilter + sample"]
        R1 --> S1["export canonical -> Rust kernel"]
    end
    subgraph TRW["Apply transition"]
        D2["Drag onto cut"] --> V2["resolveVisualTransitionTarget"]
        V2 --> C2["ADD_TRANSITION + placement"]
        C2 --> H2["overlap clamp + handle warnings"]
        H2 --> P2["Rust transition evaluation + WGSL/CPU"]
    end
    subgraph KFW["Keyframe"]
        SW["Stopwatch -> effect.id.param track"] --> LANE["panel lane"]
        LANE --> DBL["double-click = key at exact time"]
        DBL --> SAMP["sample -> preview + export"]
    end
    subgraph EXPW["Export"]
        FR["mark in/out or natural end"] --> SN["createExportSnapshot v2"]
        SN --> CH["canonicalize all"]
        CH --> RT["in-process pipeline or legacy ws 9876"]
        RT --> PR["stages -> progress modal"]
    end
    style R1 fill:#fff3cd,stroke:#d39e00,color:#000
    style SN fill:#f8d7da,stroke:#c82333,color:#000
```

## II.12 Monolith modularization & governance

Large monoliths were decomposed behind 100% compatibility facades. The pattern: one small entry file
re-exports domain modules; contract tests freeze public behavior.

```mermaid
flowchart LR
    MONO["legacy monolith e.g. fonts.ts 12899 lines"] --> FACADE["small facade fonts.ts / 17 lines"]
    FACADE --> D1["domain module display.ts"]
    FACADE --> D2["domain module serif/part-1.ts"]
    FACADE --> D3["domain module sans-serif/part-5.ts"]
    FACADE --> CT["contract tests + AST sentinels / zero semantic drift"]
    MONO2["engine-core.ts 3026 lines"] --> F2["engine-core/ types, factories, commands, reducer, store, index"]
    style FACADE fill:#e8f0fe,stroke:#1a73e8,color:#000
```

| Monolith | Original lines | Current structure |
|---|---:|---|
| `data/fonts.ts` | 12,899 | `data/fonts/` — bundled, display, handwriting, monospace, serif part 1–2, sans-serif part 1–5, types |
| `render/gpu-video-wrapper.tsx` | 4,408 | `gpu-video-wrapper/` + `mega-shader/` submodules |
| `data/video-effects.ts` | 3,417 | `video-effects/` — 12 categories + registry + constants |
| `ai/capability-map.ts` | 3,079 | `capability-map/` — 5 domains + registry + types |
| `engine/engine-core.ts` | 3,026 | `engine-core/` — 5 files + index (89-variant TS union) |
| `timeline/timeline.tsx` | 3,007 | **Frozen by contract** — 6 strict contract suites |
| `render/transition-shaders.ts` | 2,362 | **Removed** — data survives in `transitions/uniform-defaults.ts` |
| `data/audio-effects.ts` | 2,174 | `audio-effects/` — 7 categories + presets + registry |
| Rust monoliths (20 of 20) | 2,000–4,063 | split into `shaders/`, `typography_eval/`, `timeline_ops/`, `streaming/`, `rack/`, `scene/`, … with test submodules |

Governance: line-limit checker is VCS-scoped (max 400 / warn 320); a repo-wide splitter
(`tools/split_oversized_files.py`, default 500) and AST oracle exist; documented large-file exceptions
remain outside VCS.

---

<div align="center">

**Built for creators who want NLE-grade timeline, GPU effects, AI captions, and a grounded browser agent — without leaving the canvas. Tauri-native today, one authoritative project model underneath.**

<sub>Next.js · React · Rust · Tauri · wgpu · ffmpeg · Chromium · WhisperX</sub>

</div>
