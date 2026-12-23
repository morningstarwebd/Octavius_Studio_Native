<div align="center">

# 🎬 Octavius Studio Native

**Hybrid NLE — Next.js editor · Rust engine · Tauri desktop shell · Frozen Rust export runtime · FCP7 connector · Agent X (AI + owned Chromium)**

A timeline-based non-linear editor with a browser-derived UI and Rust-authoritative project state, rendered natively through Tauri, exporting through a frozen `rust/export` engine, and carrying an in-process AI agent plus a real, visible, owned Chromium the user can watch and take over.

[![commits](https://img.shields.io/badge/commits-14905-e8d9e8e?logo=git)](https://github.com/samm329-ui/Octavius_Studio_Native/commits)
[![tracked files](https://img.shields.io/badge/tracked-8177%20files-e8d9e8e)](https://github.com/samm329-ui/Octavius_Studio_Native)
[![tauri commands](https://img.shields.io/badge/IPC-274%20commands%20defined%20%3D%20274%20registered-e8d9e8e)](apps/desktop/src-tauri/src/app.rs)
[![rust crates](https://img.shields.io/badge/rust-15%20engine%20%2B%2019%20export%20members-e8d9e8e)](rust)
[![commands](https://img.shields.io/badge/EditorCommand-121%20Rust%20%2F%2095%20TS-e8d9e8e)](rust/engine/crates/octavius-core/src/commands.rs)
[![agent tools](https://img.shields.io/badge/agent-187%20capabilities%20%2F%20184%20tools-e8d9e8e)](apps/editor-ui/src/features/editor/ai)
[![browser](https://img.shields.io/badge/browser-Chromium%20157.0.8090.0-2ea44f)](apps/desktop/src-tauri/browser-runtime)
[![gate](https://img.shields.io/badge/bridge--wiring-gate%3A%20PASS-brightgreen)](verify/bridge-wiring-gate.mjs)

</div>

---

> **Ground truth for this revision.** Every number below was re-derived from the working tree at commit
> `b4e0e5af28bc92612cbca2608c2f592146689042` (`2026-12-22`):
> **14,905 commits · 8,177 tracked files · 3,395,819 tracked text lines** (physical lines, blank lines
> included). Rust alone is **665,348 physical lines across 1,764 tracked `.rs` files**. The previous
> README was pinned at `8e384f78f` (2026-11-25); **5,488 commits** and a large architectural wave have
> landed since, so every stale count in it was re-measured rather than carried forward.
> **The source is truth — docs summarize, including this one.**

### Re-derive the headline numbers (PowerShell from repo root)

```powershell
git rev-list --count HEAD                       # 14905 commits
git ls-files | Measure-Object -Line             # 8177 tracked files
git log -1 --format='%H %ad'                    # b4e0e5af... 2026-12-22
node verify/bridge-wiring-gate.mjs --recount    # 121 / 274 / 274 / 237 / 211 - OK
node verify/upload-store-facade-gate.mjs        # PASS
node verify/production-csp-gate.mjs             # production CSP contract
node verify/historical-instruction-guard.mjs    # active instruction files
```

Per-extension line totals use `@(Get-Content $f).Count` per tracked file and are summed per subtree;
`Measure-Object -Line` on `git ls-files` counts files, not lines. Beware: `Measure-Object -Line` over
file contents **silently drops blank lines** and undercounts every total by ~8–12% — that is why the
numbers here are stated as *physical lines* and match the per-crate audit tables.

---

## 📑 Contents

| Orientation | Architecture | Subsystems |
|---|---|---|
| [🎯 Verification Methodology](#-verification-methodology) | [🧭 What It Is](#-what-it-is) | [🏛️ System Architecture](#-system-architecture) |
| [🗺️ Repository Topology](#-repository-topology) | [🧱 The Layer Model](#-the-layer-model) | [🧭 The One Write Path](#-the-one-write-path--bridgedispatch-facadets) |
| [🎛️ Native Preview Pipeline](#-the-native-preview-pipeline) | [🔗 Decoder & Provider Isolation](#-decoder--provider-isolation) | [🎨 Rendering & Composition](#-rendering--composition) |
| [🔊 Audio Chain](#-audio-chain) | [🎞️ The Transition Contract](#-the-transition-contract) | [✍️ Text & Captions](#-text--captions) |
| [🌳 Version Control Subsystem](#-version-control-subsystem) | [🌐 Browser Agent](#-browser-agent-owned-chromium) | [🤖 Agent X](#-agent-x-ai-subsystem) |
| [📼 Media Ingestion & Identity](#-media-ingestion--identity) | [📤 Export Runtime](#-export-runtime) | [🧩 Editor Panel Map](#-editor-panel-map) |
| [🅰️ Layer A — editor-ui](#-layer-a--appseditor-ui-nextjs-browser-editor) | [🅱️ Layer B — desktop](#-layer-b--appsdesktop-tauri-shell) | [🅲️ Layer C — rust/engine](#-layer-c--rustengine-native-editing-engine) |
| [🅳️ Layer D — rust/export](#-layer-d--rustexport-frozen-export-runtime) | [🔌 Connector](#-connector-nle-interchange) | [🎙️ Caption Pipeline](#-power-word-detection-ai-caption-pipeline) |
| [🔁 Data & Control Flow](#-data--control-flow) | [📡 IPC Surface](#-ipc-surface-reference-274-commands) | [🧾 Feature Inventory](#-feature-inventory) |
| [🧰 Tech Stack](#-tech-stack-pinned) | [🚀 Installation & Running](#-installation--running) | [🛡️ Verification & Guards](#-verification--guards) |
| [⚠️ Known Drift](#-known-drift-do-not-trust) | [🔢 Repo Facts](#-repo-facts) | [📚 Document Index](#-document-index) |
| [📋 Audit Report](#-audit-report-evidence-and-limits) | [🧱 Part II — Code-First Deep Dive](#-part-ii--code-first-deep-dive) | |

---

## 🎯 Verification Methodology

This README was rewritten by reading source first and treating every earlier document as **a claim to
check**. Five independent subtree audits covered `apps/editor-ui`, `apps/desktop/src-tauri`, `rust/engine`,
`rust/export`, and all sidecars (`connector/`, `power-word-detection/`, `verify/`, `packaging/`, `.github/`,
`specs/`, `native/`, root manifests). Every number is anchored to a file path and, where useful, a line
number. The headline counts (commands, tests, crates, gates) were then re-measured independently by the
author of this document with the commands shown.

**Honest scope statement:** the repository has 8,177 tracked files and ~3.4M tracked text lines. The audit
was exhaustive at the level of *subtrees, modules, commands, registries, constants, call paths and gates*;
it did not literally re-read every line of every file. Where a claim was not re-measured in this revision
it is labelled **historical baseline** or omitted. Per-crate "status" columns say which crates were read
end-to-end vs sampled.

Per the project's engineering standard, a report distinguishes eight states:

`Implemented · Unit-tested · Contract-tested · Integration-tested · E2E-tested · Independently audited · Deferred · Not implemented`

A green suite is not evidence of production integration; a function's existence is not evidence that a
production call path reaches it. This document keeps that distinction everywhere — see especially
[VCS](#-version-control-subsystem), [Export Runtime](#-export-runtime) and [Known Drift](#-known-drift-do-not-trust).

---

## 🧭 What It Is

Octavius Studio Native is **seven coordinated planes** over one shared project model:

| # | Plane | Owns |
|---|---|---|
| 1 | **Web** — `apps/editor-ui` | React UI, the `EngineStore` reducer, panels, the Agent X control plane, and the client bridge to native services |
| 2 | **Native engine** — `rust/engine` | `Project` state, reducer, undo/redo, transport clock, media probe, timeline ops, persistence, VCS, captions, clipping, audio DSP — **15 workspace members** |
| 3 | **Shell** — `apps/desktop/src-tauri` | Additive Tauri 2 wrapper that loads the exact editor dev server; one `AppState` (**74 fields**) and **274 `octavius_*` commands** |
| 4 | **Export** — `rust/export` | Frozen headless `ner-*` engine: snapshot → preflight → decode → evaluate → render-graph → GPU/CPU → encode → mux. **19 workspace members** (18 crates + `tests`) |
| 5 | **Interchange** — `connector/` | XMEML / manifest / SRT packager for Premiere & Resolve round-trips |
| 6 | **Captions** — `power-word-detection/` | WhisperX + LLM-judge word-timing pipeline and FastAPI job service |
| 7 | **Browser** — `apps/desktop/.../browser/` | An **owned Chromium 157.0.8090.0**, spawned hidden, reparented into the app window, driven over WebSocket CDP |

### The one architectural idea

> **The UI never changes.** The same React components, command payloads and project JSON — the only thing that moved was the *writer*. Rust is now the sole writer inside the shell; the TypeScript store is the screen's optimistic preview and a read-only subscriber to Rust truth. That is why this was a migration and not a rewrite.

### Current policy

`rust/engine/crates/octavius-app/src/preview_default.rs:86,94`:

```rust
pub const PREVIEW_DEFAULT: PreviewDefault = PreviewDefault::NativeOnly; // :86
pub const PROOF_RECORDED: bool = false;                                 // :94
```

Native rendering is active by default but the **GATE 2 parity proof is not recorded**; flipping
`PROOF_RECORDED` alone is rejected by the guard tests at `preview_default.rs:115-198`.

The same "recorded decision, not a silent default" discipline governs VCS: the shell's VCS switch is
`VCS_ENABLED = false` (`apps/desktop/src-tauri/src/state/core.rs:44`) even though the library is mature
and 34 VCS commands are registered.

---

## 🏛️ System Architecture

```mermaid
flowchart TB
    subgraph WEB["apps/editor-ui - Next.js 16 / React 19"]
        direction TB
        ES["EngineStore / engine-core/store.ts / MAX_HISTORY = 10"]
        RD["reducer / engine-core/reducer.ts / 95 TS command variants"]
        UI["React UI / features/editor / panels + timeline + scene"]
        BR["bridge/dispatch-facade.ts / ONE write path"]
        AX["Agent X control plane / 187 capabilities / 184 tools"]
        ES --> RD --> UI
        UI --> BR --> ES
    end

    subgraph SHELL["apps/desktop/src-tauri - Tauri 2"]
        direction TB
        AS["AppState - 74 fields / state/core.rs:53"]
        IPC["274 octavius_* commands / app.rs generate_handler!"]
        PV["Preview pipeline / scheduler + ring + delivery"]
        FS["FrameStream Tauri channel / ORPV v2"]
        EX["Export queue - single flight"]
        AI["AI gateway / vault + SSE + retry + trace"]
        BRS["BrowserRuntimeManager / 37 top-level modules"]
        AS --- IPC
    end

    subgraph NATIVE["rust/engine - 15 workspace members / 299447 lines"]
        direction TB
        CORE["octavius-core / 64320 lines / model + 121 commands + reducer"]
        APP["octavius-app / Store + fenced dispatch + persistence"]
        VCS["octavius-vcs / 49213 lines / DAG + merge + 17 adapters"]
        PB["octavius-playback / clock + FrameCache + fast path"]
        FMT["octavius-format / atomic write + recovery"]
        MED["octavius-media / content-addressed identity + probe"]
        CRAFT["craft-media + craft-audio + craft-xml / container + codec stack"]
        DSP["soundcraft-dsp / 31 plugins + rnnoise + audio-lab-core"]
        CAP["octavius-captions + octavius-clipping"]
        APP --> CORE
        PB --> CORE
        MED --> CORE
        CAP --> CORE
        DSP --> CRAFT
    end

    subgraph EXPORT["rust/export - 19 workspace members (frozen)"]
        direction LR
        SNAP["snapshot + preflight + protocol"] --> EV["evaluation"] --> RG["render-graph"] --> GPU["gpu + inline WGSL"]
        RG --> CPU["renderer CPU mirror"]
        GPU --> ENC["encoder"]
        CPU --> ENC
        DEC["decoder + cursor windows + GStreamer/FFmpeg"] --> GPU
        DEC --> CPU
        ENC --> AUD["audio mixer"] --> MUX["muxer"]
        AUD --> MUX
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
> `changed_slices::is_transport_mirror` (`octavius-app/src/changed_slices.rs`) plus an explicit
> `SetPlayhead|SetPlaying|SetPlaybackRate` match. A playhead tick does not clear the frame cache and does
> not emit `project-changed`. The same set of commands is "harmless to decline" in the TS facade
> (`bridge/dispatch-facade.ts:80-89`, 8 entries), and nothing is published for them.

The four categories of data moving through the system are kept deliberately separate: **project data**
(editing instructions), **media data** (encoded packets, decoded frames, PCM), **processing data**
(evaluated frames, render graphs, intermediate buffers) and **delivery data** (encoded output, containers,
validation results). A keyframe stored on a clip is project data; the evaluated value at a timestamp is
processing data; the pixels are the rendered frame.

---

## 🗺️ Repository Topology

✅ `git ls-files` at `b4e0e5af2`: **8,177 tracked files, 14,905 commits, 3,395,819 tracked text lines**.

| Subtree | Tracked text lines | What it is |
|---|---:|---|
| `rust/` | 1,422,391 | Engine, export runtime, vendored crates |
| `docs/` | 1,063,227 | Architecture, specs, maintenance records |
| `apps/` | 424,039 | The real front-end + Tauri shell |
| `verify/` | 394,652 | Gates, parity harnesses, live CDP scripts |
| `specs/` | 60,304 | Canonical text schema fixtures/goldens |
| `tools/` | 11,973 | Repo analysis, splitting, text QC, typography bench |
| `power-word-detection/` | 8,183 | Caption pipeline backend + frontend |
| `connector/` | 5,380 | NLE interchange library |
| `scripts/` | 2,733 | Capability generation, CI gates, codemods |
| `packaging/` | 464 | Release ZIP + MSI |

```mermaid
flowchart LR
    ROOT["Octavius_Studio_Native / 8177 tracked files / 14905 commits"]
    ROOT --> R["rust/ 1422391"]
    ROOT --> A["apps/ 424039"]
    ROOT --> D["docs/ 1063227"]
    ROOT --> V["verify/ 394652"]
    ROOT --> PWD["power-word-detection/ 8183"]
    ROOT --> C["connector/ 5380"]
    ROOT --> S["specs/ 60304"]
    ROOT --> N["native/ - empty cef-host skeleton"]
    ROOT --> PKG["packaging/ 464 · .github/ 294 · tools/ 11973 · scripts/ 2733"]

    A --> A1["editor-ui/ - the real front-end"]
    A --> A2["desktop/ - Tauri shell + pinned Chromium + FFmpeg + GStreamer"]
    R --> R1["engine/ - 15 members"]
    R --> R2["export/ - 19 members"]
    R --> R3["vendor/cpal - patched WASAPI fork"]

    style ROOT fill:#1a1a2e,stroke:#e94560,color:#fff
    style A fill:#0d1b2a,stroke:#1b98e0,color:#e6f7ff
    style R fill:#14211a,stroke:#2d6a4f,color:#e9fff4
    style N fill:#2a1a1a,stroke:#e94560,color:#ffe6e6
```

```
Octavius_Studio_Native/
├── apps/
│   ├── editor-ui/                    # Layer A - the real front-end (Next 16 / React 19)
│   │   ├── package.json              #   dev: node scripts/dev-stable.js webpack
│   │   ├── scripts/                  #   dev-stable.js · build-tauri.mjs · migration scripts
│   │   ├── src/app/                  #   4 pages, 0 API route handlers
│   │   ├── src/features/editor/      #   engine/ data/ panels/ timeline/ render/ bridge/ ai/ ...
│   │   └── tests/                    #   383 test files, all node:test
│   └── desktop/                      # Layer B - Tauri 2 shell
│       └── src-tauri/
│           ├── Cargo.toml            #   octavius-tauri-shell + engine/export path deps
│           ├── app.rs                #   generate_handler![274 commands] :15-407
│           ├── state/core.rs         #   AppState 74 fields :53-410 · VCS_ENABLED :44
│           ├── browser/              #   82 .rs files / 37 top-level modules
│           ├── ai/                   #   gateway, credentials, security, streaming, trace
│           ├── preview_pipeline/ · preview_loop/ · frame_stream.rs · preview_render/
│           ├── media_providers/ · commands/ · playback_clock.rs · research.rs · html_dom.rs
│           ├── browser-runtime/      #   pinned Chromium 157 (payload gitignored)
│           ├── gstreamer-runtime/    #   GStreamer SDK copy (gitignored)
│           └── ffmpeg-9.0.2-essentials_build/
├── rust/
│   ├── engine/                       # Layer C - 15 members, 299447 lines (audited)
│   │   ├── crates/                   #   core, app, vcs, playback, media, format, captions,
│   │   │                             #   clipping, preview-cache, audio-lab-core,
│   │   │                             #   soundcraft-dsp, craft-media, craft-audio, craft-xml, rnnoise
│   │   ├── docs/native/              #   generated inventories + CHECKPOINTS
│   │   └── tools/                    #   extraction .cjs + audit scripts
│   ├── export/                       # Layer D - frozen, 19 members, 235904 lines
│   │   ├── crates/                   #   protocol, evaluation, renderer, gpu, decoder, audio, color, ...
│   │   ├── tests/                    #   32 top-level entries + fixtures/goldens
│   │   └── rust-toolchain.toml       #   stable (second toolchain pin in the repo)
│   └── vendor/cpal/                  # Patched CPAL WASAPI fork used by both workspaces
├── connector/                        # Sidecar - XMEML / manifest / SRT
├── power-word-detection/             # Sidecar - caption pipeline + FastAPI + Next UI
├── native/cef-host/                  # EMPTY skeleton (include/ poc/ src/ win/) - 0 files
├── specs/canonical-text-schema/      # 21 fixtures + 21 goldens
├── docs/                             # architecture, specs, maintenance records
├── verify/                           # gates + parity harnesses + live CDP scripts
├── .github/workflows/                # 4 workflows
├── Cargo.toml                        # tracked but EMPTY (0 bytes)
├── package.json                      # root pnpm pass-through scripts
├── rust-toolchain.toml               # stable + rustfmt/clippy + win64-msvc target
└── Readme.md
```

> **Two corrections to older descriptions:** `native/cef-host/` is now an **empty directory skeleton with
> zero tracked files** (`git ls-files native` → 0) — the gated C++ CEF host is no longer present, and the
> shipped browser is the reparented Chromium driven over CDP. And `apps/editor-ui` has **no API route
> handlers** in `src/app/` anymore; only four pages (`/`, `/edit`, `/edit/[...id]`, `/export`) remain.

---

## 🧱 The Layer Model

The system is best understood as fourteen engineering responsibilities. The table maps each to the code
that actually implements it today (source-derived, not aspirational):

| Layer | Main responsibility | Actual implementation |
|---|---|---|
| Presentation | Editing interface and panels | `apps/editor-ui` — Next.js 16, React 19, TypeScript (95 command variants) |
| Desktop runtime | Application hosting and native integration | `apps/desktop/src-tauri` — Tauri 2, WebView2 webview + owned Chromium browser |
| Application state | Commands, project state, history | `octavius-app` (`Store`, fenced dispatch, receipts) + `octavius-core` reducer |
| Project format | Project serialization/deserialization | `octavius-format` (schema v1, atomic write, recovery) |
| Media ingestion | Import, metadata, format identification | `octavius-media` (identity, 3-level registry) + shell ingest commands + `craft-media` containers |
| Media decoding | Source video/audio decoding | `ner-decoder` (FFmpeg streaming/one-shot, GStreamer, image, audio) + `craft-audio` codecs |
| Timeline | Clip positioning, timing, editing | `octavius-core` timeline algebra + `octavius-app` timeline ops + TS timeline UI |
| Playback | Clock, evaluation, frame scheduling | `octavius-playback` + shell `playback_clock.rs` + `preview_loop/` |
| Rendering | Preview composition and visual processing | Shell preview pipeline + `ner-renderer` / `ner-gpu` for evaluation and pixels |
| Audio | Decoding, DSP, mixing, synchronization | `ner-audio` + `octavius-playback` audio session + `soundcraft-dsp` + `craft-audio` |
| Text | Typography, captions and subtitles | `evaluation` typography + `octavius-captions` + canonical text schema |
| Export | Rendering, encoding and muxing | `ner-runtime` + `ner-muxer` + FFmpeg |
| Persistence | Save, load and recovery | `octavius-format` + shell persistence commands + session locks |
| Agentic editing | Natural-language editing and orchestration | Agent X (`ai/` in editor-ui) + shell AI gateway + browser runtime |

**Version control** is a fifteenth responsibility the table above does not name: it lives in
`octavius-vcs` with a 17-adapter publication gate, and the shell integration is a separate, switchable
layer.

---

## 🧭 The One Write Path — `bridge/dispatch-facade.ts`

> Every mutation of editor state crosses **one** boundary. This is the most load-bearing
> architectural fact in the editor, enforced by a ratchet test rather than by convention.

```mermaid
flowchart TB
    UI["Any panel / toolbar / AI tool / drag"] --> FCT["engine/commands.ts / typed payload builders"]
    FCT --> HOOK["useEngineDispatch() / engine-provider.tsx"]
    HOOK --> FACADE["createEditorDispatcher / bridge/dispatch-facade.ts"]
    FACADE --> GUARD["historical-preview guard + project-switch barrier"]
    GUARD --> FREEZE["snapshotCommand / structuredClone ONCE"]
    FREEZE --> L1["1 local dispatch - SYNCHRONOUS, FIRST"]
    L1 --> SCOPE{"isNativelyRoutable?"}
    SCOPE -->|no| DONE["return null / UI-only command / web product"]
    SCOPE -->|yes| SHELL{"isNativeShell?"}
    SHELL -->|no| DONE
    SHELL -->|yes| FENCED{"router.dispatchFenced?"}
    FENCED -->|yes| INVF["fenced dispatch / RevisionFence + receipts"]
    FENCED -->|no| ROUTE["router.dispatch(command)"]
    INVF --> RUST["Rust Store::dispatch / revision++"]
    ROUTE --> RUST
    RUST --> DECL{"outcome"}
    DECL -->|applied| OK["true / project-changed / hydrate"]
    DECL -->|noop, render-affecting| ERR["Error + reconcileDecline"]
    DECL -->|rejected / unknown| ERR2["Error + resync envelope"]
    ERR --> HY["webview re-hydrates READ-ONLY"]
    ERR2 --> HY

    style L1 fill:#d1ecf1,stroke:#0c5460,color:#000
    style ERR fill:#fff3cd,stroke:#d39e00,color:#000
    style ERR2 fill:#f8d7da,stroke:#c82333,color:#000
```

### The behaviours the facade owns

| # | Behaviour | Where | Why it matters |
|---|---|---|---|
| 1 | **Historical-preview guard** | `dispatch-facade.ts:244-251`; native mirror in `commands/dispatch.rs` | Editing during a replay of an old version returns `false` without touching the store |
| 2 | **Project-switch barrier** | `:258`; contract in `bridge/project-switch.ts` | A command built from the outgoing project must not mutate the incoming one; refused, not queued |
| 3 | **Local leg first, always, synchronously** | `:266-268` | A broken shell can never break the web editor |
| 4 | **Authority mode → non-undoable optimistic local leg** | `:266`; `isNativeAuthority` in `native-authority.ts` | Rust owns undo in the shell, so TS history must not grow in parallel; the force is total, not `??` |
| 5 | **Frozen command snapshot** | `snapshotCommand` `:224-230` | One deep clone at the boundary; a caller mutating its object afterwards corrupts neither leg. Uncloneable (live JS ref) payloads keep the original reference and are documented as not frozen |
| 6 | **UI-only commands stop after the local leg** | `:280`; scope in `native-command-scope.ts:68-76` (one UI-only command: `SET_SCENE_MOVEABLE_REF`) | No pointless IPC for view-only state |
| 7 | **Decline ≠ success** | HARMLESS set `:80-89` (8 types); fenced path `:284-341`; unfenced `:343-380` | A `false` from Rust on a render-affecting command becomes an `Error`, is reported and reconciled — a decline publishes no `project-changed`, so the mirror would diverge forever |
| 8 | **Fenced dispatch with receipts** | `dispatchFenced`; `octavius-app/src/dispatch_fenced.rs:212` (`MAX_RECEIPTS = 256` `:20`) | Applied / no-op / rejected / uncertain outcomes carry a revision fence; a resync envelope re-hydrates directly |
| 9 | **Pending native legs are drainable** | `pendingNativeDispatches` `:149-171` | AI tools hardcoded `verified: true`; now the agent envelope drains after each tool and overrides the result when any leg declined |
| 10 | **Task-level native batch** | `beginNativeTaskBatch` / `endNativeTaskBatch` `:179-201` | Every dispatch of one agent task becomes ONE Rust history entry, so one Undo reverts the whole task |
| 11 | **Ordered batch with native rollback** | `createEditorBatchDispatcher` `:419-446`, `mirrorOrderedBatch` `:449-531` | Local legs in order, then one native batch; a decline ⇒ `batchCancel(true)` + loud report + reconcile |

### The ratchet — current state

✅ `apps/editor-ui/tests/editor-dispatch-authority.test.ts:44-91`:

| Metric | Current | Note |
|---|---:|---|
| Allow-listed files with direct `engineStore.dispatch(` | **17** | Per-file exact counts |
| Total audited direct dispatch sites | **30** | A file may reduce its count but never add one |
| Historical baseline | 264 repo-wide | Recorded in the previous README revision; not re-measured here |
| Not scanned | `src/store/upload-store.ts` | Outside `src/features/editor`; guarded instead by `verify/upload-store-facade-gate.mjs` (PASS) |

> **Nuance:** `native-content-driver.ts` openly documents that several call sites import the native
> router directly rather than going through the facade. The facade is the *intended* single write path,
> enforced where the ratchet and the gates reach, not a physical singleton.

---

## 🎛️ The Native Preview Pipeline

> The desktop Program Monitor is **not** rendered by React. `scene/scene.tsx` mounts
> `NativePreviewSurface`, and every pixel comes from Rust (wgpu or CPU) reaching the compositor over a
> **WebView2 shared buffer** or a **Tauri channel**. `native-preview-surface.tsx:4-19` states there is no
> native child window and no swapchain; the React side mounts a WebGPU `<canvas>`
> (`player/webgpu-preview-canvas.tsx:27-28`, WebGPU at mount with a WebGL2 fallback `:267-293`) fed by a
> bounded latest-frame mailbox (`player/preview-frame-mailbox.ts`).

### The execution contexts

Four long-lived workers fan out from `preview_loop.rs:36-41`, fed by the 8 ms playback-clock thread
(`playback_clock.rs:170,360`):

```mermaid
flowchart TB
    subgraph CLOCK["playback_clock.rs - 8 ms tick"]
        C1["sample transport anchor"] --> C2["pause-at-end"]
        C2 --> C3["publish desired frame"]
        C3 --> C4["store mirror / STORE_WRITE_INTERVAL_MS = 100"]
        C4 --> C5["emit playback-anchor"]
        C5 --> C6["audio drift correction / av_drift_us + audio_clock_master"]
        C6 --> C7["emit playback-tick"]
    end

    C3 --> W1

    subgraph WORKER["preview_loop/render.rs - render worker"]
        W1["desired -> target plus LEAD / FrameScheduler newest-wins"] --> W2["raster scale + GOVERNOR"]
        W2 --> W3["frame-cache probe"]
        W3 --> W4["snapshot - stale-while-revalidate / SNAPSHOT_BUDGET 8 s"]
        W4 --> W5["fast path or generic render"]
        W5 --> W6["failure gates"]
        W6 --> W7["cache insert - ONE hold / era check"]
        W7 --> W8["governor update + bounded priority prime"]
    end

    subgraph REBUILDER["preview_loop/warmer_and_rebuilder.rs"]
        S1["snapshot-rebuilder / coalesces edit bursts"]
        S2["decode-warmer / WarmRequestQueue -> prime_for"]
    end

    W8 --> RING["PreviewRing.publish / 4 slots default, 8 max, newest-wins"]

    subgraph DELIVERY["preview_loop/delivery.rs - blocking"]
        D1["publish identity gate under publish_gate"] --> D2["deadline presentation gate / Drop or HoldPrevious"]
        D2 --> D3["oversized admission gate / 4 MiB in-flight, 64 MiB single frame"]
        D3 --> D4["preview tap for scopes and AI vision"]
        D4 --> D5["sink.present"]
    end

    RING --> D1
    S1 -.-> W4
    S2 -.-> W5
    D5 --> CANVAS["WebGPU canvas / native-preview-surface.tsx"]
    D5 -.-> IMG["PNG + base64 fallback / sticky, rate-limited"]

    style CLOCK fill:#14211a,stroke:#2d6a4f,color:#e9fff4
    style WORKER fill:#1a1423,stroke:#9d4edd,color:#f3e8ff
    style DELIVERY fill:#241a10,stroke:#f77f00,color:#fff4e6
    style REBUILDER fill:#0d1b2a,stroke:#1b98e0,color:#e6f7ff
```

Additional threads: the bake worker (`preview-render-bake`), reader worker (`preview-render-reader`),
status flusher (`preview-render-status`) and the still-acquisition executor (see
`preview_render/service.rs:291,298`, `preview_render/status.rs:95`, `state/still_acquisition.rs:111,144`).

> **Frame delivery is a Tauri channel, not an event.** `frame_stream.rs` declares the one and only path:
> **ORPV v2**, a 72-byte little-endian header (magic `"ORPV"`, version 2, width, height, flags, context
> kind/id, generation, revision, sequence, timestamp_us, frame index) followed by RGBA8
> (`preview_identity.rs:9-46`). Attach via `octavius_preview_attach_stream`. `octavius://preview-frame`
> appears only in stale comments and one explicit denial (`preview_identity.rs:100-103`) — no emit exists.
> There are now **five** context kinds on the wire: Live, PausedStill, CachedPreview, HistoricalVcs and
> SourceLive (`preview_identity.rs:60-69`).

### The latency lead

Pixels paint *after* render, post and marshal, so a frame rendered "now" lands slightly after its media
time. Leading the render target by the pipeline delay `D` puts the presented frame back on the playhead.

```text
D = render_ema_us + sink_us_ema + PRESENT_SLACK_US      (16_000 µs, preview_loop/types.rs:108)

render_ema_us = 1/8 EMA of the render stage
sink_us_ema   = 1/8 EMA of SUCCESSFUL presentations only
lead_frames   = floor(lead_us / frame_ms)              (quantized DOWN to whole frames)
                capped at MAX_LEAD_FRAMES = 4          (preview_loop/types.rs:112)
```

Two rules make the lead safe: whole frames only (a fractional lead names no cache key), and **collapsed
to 0 while starved or while preroll is armed** (`preview_pipeline/settings.rs:236-255`), because asking
for undecoded lead positions would freeze the picture permanently. Near the tail
`leaded_target_index` drops the lead so the monitor never renders past the duration (`:261-277`).

### The resolution governor

| Bound | Value | Source |
|---|---:|---|
| `MIN_RASTER_SCALE` | 0.4 | `preview_loop/types.rs:95-99` — **dead**, `#[allow(dead_code)]`, documentation only |
| `DRAG_MIN_RASTER_SCALE` | 0.25 | `:105`, used live by the render worker |
| `GOVERNOR_DOWN_STEPS` | 3 | `preview_loop/governor.rs:4` |
| `GOVERNOR_UP_STEPS` | 45 | `:7` (~1.5 s of clean renders) |
| `GOVERNOR_LADDER` | `1.0 → 0.75 → 0.55 → 0.4` | `:9` |
| Decision thresholds | down at >80 % of budget, up at <50 % | `:65-77` |

The **asymmetry is the anti-oscillation design**: a scene that cannot hold the frame budget degrades to a
lower internal resolution (softer, same rate) instead of dropping frames.

### Caching, honesty and diagnostics

- `FrameCache` defaults: capacity **60** frames / byte budget **128 MiB**
  (`octavius-playback/src/frame_cache.rs:260,277`). The shell adapts at process start from physical RAM.
- `SnapshotCache` is single-flight with stale-while-revalidate, `SNAPSHOT_BUDGET = 8 s`, retry every 8 s,
  font reuse floor 500 ms; typed failures `DeadlineExceeded | MediaTimeout | FontTimeout`
  (`preview_pipeline/snapshot.rs:11-57,169`).
- Delivery backpressure: stream soft 64 MiB / hard 256 MiB / 500 ms forgive / 64 MiB cumulative forgive
  (`frame_stream.rs:75-89`).
- `skipped_sources` rides on the wire frame and the UI shows an *"N clips not shown"* badge. Combined with
  the black-frame detector (`visible > 0 && rendered_clips == 0`), it distinguishes *"the project is
  black"* from *"the pipeline failed"*.
- `preview_diag.rs` stamps a correlated quadruple `(frame_index, transport.sequence, tick_generation,
  tick_revision, time_ms)` at every stage. `active_stage` names the stage the worker is **in** — a wedged
  worker gets *named, not inferred*. Page-side counters stop at the WebView2 boundary:
  `diag.render_requests` climbing with `diag.ring_published` flat means "alive and dropping"; both flat
  means "never ran".

### The degradation ladder

The monitor's contract is *keep the last frame*: the clock never stops, and the picture degrades to a
freeze rather than to black, while the lead-collapse stops that freeze from becoming permanent.

```mermaid
flowchart TD
    L0{"shared buffer present?"} -->|yes| S0["raw RGBA, zero encode"]
    L0 -->|repeated failures| S0B["LATCH to PNG + base64 / re-probe later"]
    S0 --> L1
    S0B --> L1
    L1{"GPU available?"} -->|yes| S1["wgpu executor"]
    L1 -->|device lost / no adapter| S2["CPU TimelineRenderer"]
    S1 --> L2
    S2 --> L2
    L2{"frame in FrameCache?"} -->|yes| S3["publish RGBA"]
    L2 -->|no| L3
    L3{"decoder has the frame?"} -->|yes| S4["try_get_frame -> present"]
    L3 -->|no| L4
    L4{"live underrun?"} -->|yes| S5["HOLD last frame / lead collapses to 0"]
    L4 -->|no| L5
    L5{"hard fetch failure?"} -->|yes| S6["HOLD last frame / issue streak warning"]
    L5 -->|no| L6
    L6{"superseded?"} -->|yes| S7["DROP - never publish stale pixels"]
    L6 -->|no| L7
    L7{"over budget?"} -->|yes| S8["GOVERNOR steps raster down"]
    L7 -->|no| L8
    L8{"snapshot build timed out?"} -->|yes| S9["SERVE previous snapshot"]
    L8 -->|no| L9
    L9{"snapshot never built?"} -->|yes| S10["HOLD last frame / warn"]

    style S5 fill:#fff3cd,stroke:#d39e00,color:#000
    style S6 fill:#fff3cd,stroke:#d39e00,color:#000
    style S7 fill:#f8d7da,stroke:#c82333,color:#000
```

---

## 🔗 Decoder & Provider Isolation

> A decoder that keeps a **cursor** (a persistent ffmpeg child or seekable handle) can serve one source
> position at a time. Two clips of the same file, live at the same instant and needing different source
> positions, must not share a cursor — otherwise one clip reads the other's timestamp. That is the wrong
> picture, which the preview contract forbids.

### Every decoder/provider backend in `ner-decoder`

| Backend | Role | File |
|---|---|---|
| `StreamingVideoProvider` | Persistent FFmpeg child, seek-by-restart, cursor **window pool** | `streaming/types.rs:330`, `streaming/provider.rs:24`, `streaming/windows.rs:137` |
| `VideoProvider` | One-shot FFmpeg spawn per fetch (oracle/legacy) | `video_provider.rs:140` |
| `GStreamerVideoProvider` | GStreamer preview decoder (3,421 lines) | `gstreamer_provider.rs:1617` |
| `ImageProvider` | `image` crate first, FFmpeg fallback | `image_provider.rs:10` |
| `AudioProvider` | Symphonia first, FFmpeg fallback | `audio_provider.rs:16` |
| `PrefetchProvider` | Read-ahead wrapper around any provider | `prefetch.rs:157` |
| `FrameProvider` trait | 9 defaulted hooks + `get_frame` / `try_get_frame` | `types.rs:823,851,983` |

`rust/export` never selects the GStreamer provider (`asset_store.rs:276-292` routes non-images to the
streaming provider); the desktop shell's media providers reference it (`media_providers/slots.rs:134`).
Hardware decode is an expert opt-in: `optimal_hwaccel` (`types.rs:291`) with a codec whitelist
(`:486`) and AV1 deliberately software-only (`:475-485`).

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

The rule lives in **one** place — `rust/export/crates/evaluation/src/cursor_slots.rs` (neutral
`CursorCandidate` inputs, `clips_conflict` `:128`, deterministic greedy `allocate_cursor_slots` `:145`)
because the shell and the export runtime carry different project models. The desktop shell delegates to
it (`apps/desktop/src-tauri/src/media_providers/slots.rs:89-99`). A rule written twice is a rule that will
drift, and a drift here is a wrong picture in preview but a correct export.

`provider_key_for` trims `src` *inside* the function (`evaluation/src/types/frame.rs:141-154`; key is
`"{trimmed src}\u{1}{clip_id}"`), so every consumer derives the same key: CPU renderer, GPU executor
(`last_good_media` keyed by provider key), fast path, decode warmer, and `invalidate_held_media()` on
device/session change.

### Capacity exhaustion is explicit

`MAX_LIVE_STREAMS = 2` (`decoder/src/streaming/types.rs:491`). When the live pool is full the request is
**DEFERRED** with the stable typed prefix `decoder-cursor-capacity-exhausted` (`:499`, enforced in
`windows.rs:649-684`), counted in `capacity_deferrals` (`:436`) — never served by evicting a cursor
another consumer may still be reading. Windows are recycled only when quiet (`window_recycles` `:446`).

---

## 🎨 Rendering & Composition

Two renderers consume the same evaluated frame: the GPU executor and the CPU mirror.

- `ner-evaluation` turns one timeline frame into an `EvaluatedFrame`: clips, transforms, time mapping,
  transitions, effects, typography and masks (98 files, 46,833 lines, 549 tests).
- `ner-render-graph` builds a renderer-agnostic DAG of exactly one output frame from concrete evaluated
  values: **14 node variants** (`Media, Copy, SolidColor, Shape, Transform, Crop, EffectStack, Transition,
  Composite, Adjustment, Text, MaskNode, GlobalGrading, Output` at `types.rs:140`), with typed
  `RenderGraphBuildError` (`:368`) and no GPU handles.
- `ner-gpu` executes that graph on wgpu **0.19.4**: `RenderGraphExecutor::execute`
  (`executor/core.rs:721`), readback ring capacity 4, media texture budget 256 MiB, 8 last-good media
  entries. There are **zero `.wgsl` files**; all WGSL lives as inline Rust string constants — 46
  production sources with 89 fragment + 1 vertex production entry points.
- `ner-renderer` is the CPU timeline compositor plus the GPU-first orchestration
  (`TimelineRenderer` `types.rs:346`, `render_frame` `pipeline.rs:1099`), holding the font store, Lumetri
  grading, transition mirror and the effect kernels.

The distinction between metadata and execution is maintained throughout: **an effect record** means an
effect is configured; **an effect invocation** means the implementation executed; **a verified rendered
frame** is evidence of the resulting image. They are three different levels of proof, and
[Known Drift](#-known-drift-do-not-trust) records where the project only has the first.

---

## 🔊 Audio Chain

The audio path is spread across four real implementations that meet at sample buffers:

```mermaid
flowchart LR
    CLIP["Audio clip / source"] --> DEC["craft-audio decode / AAC, AC-3, ALAC, FLAC, MP3, Opus, Vorbis, PCM, DSD, ..."]
    DEC --> PCM["decoded PCM / SampleFormat 7, BitDepth 4"]
    PCM --> SESS["octavius-playback AudioSession / 48 kHz stereo, 128-frame blocks, crossfades, preroll"]
    PCM --> MIX["ner-audio AudioMixer / render_audio + render_audio_streaming"]
    SESS --> DSP["soundcraft-dsp / 31 plugins + rack"]
    MIX --> RACK["ner-audio rack / 43 kinds, 35 live-safe"]
    RACK --> MASTER["master bus / limiter"]
    DSP --> OUT["audio output / cpal WASAPI"]
    MASTER --> ENC["export audio / 44.1 or 48 kHz"]
    OUT --> CLK["playback clock / av_drift_us, audio_clock_master"]
```

- **`craft-audio`** (60,183 lines) is the codec stack: native WAV/AIFF, FLAC, AAC, ALAC, AC-3/E-AC-3,
  MP1/2/3, Opus, Vorbis, QOA, ADPCM, DSD, GSM, G.722/G.726, SBC, SMPTE 302M, DVD/Blu-ray LPCM, plus packet
  encoders and a track decoder. Byte-slice/`ByteSource` only, wasm32-capable.
- **`ner-audio`** (20,611 lines, 242 tests) mixes the project: whole-timeline `render_audio`
  (`lib.rs:1314`) and windowed `render_audio_streaming` (`:1800`, documented as mathematically identical
  with bounded memory), rubato sinc resampling (sinc_len 256, f_cutoff 0.95, BlackmanHarris2), a DSP rack
  with **43 supported effect kinds** and **35 block-live-safe** (`rack/builder.rs:155-203,216`), a master
  limiter and analysis. The application boundary accepts **only 44,100 or 48,000 Hz** when audio is
  enabled (`protocol/src/export_config.rs:223`); the mixer itself is rate-agnostic.
- **`octavius-playback`'s `AudioSession`** (`audio_session.rs`, **11,329 lines** — 40 % of the crate) is
  the live preview session: 48 kHz stereo, 128-frame blocks, 512-frame swap crossfade, 96,000-frame seek
  preroll, 240,000-frame window (`:81-96`). `PcmRing` and `param_mailbox` (capacity 1024) connect it to
  the device and the UI.
- **`soundcraft-dsp`** (11,465 lines) is the realtime plugin suite: 31 registered plugins across 10
  categories, with `#![deny(clippy::unwrap_used, expect_used, panic, ...)]` (`lib.rs:1`).
- **`rnnoise`** wraps Xiph RNNoise for noise suppression: 480-sample frames at 48 kHz, with the
  int16-scale amplitude contract documented in `lib.rs:12-20`.

A/V sync is not assumed: the shell tracks `av_drift_us`, `av_drift_valid` and `audio_clock_master` in
`AppState` (`state/core.rs:243-252`), and the clock applies drift correction.

---

## 🎞️ The Transition Contract

> A transition is the most expensive frame in the timeline: two decodes, two clip chains, an extra
> render target, a blend pass. It is where preview and export most easily disagree.

The difficulty today is not the math, it is that **several different authorities count transitions
differently**. All of these numbers are real, from source:

| Authority | Count | Where |
|---|---:|---|
| TS `VIDEO_TRANSITIONS` registry | **67** | `data/video-transitions/transitions-extended.ts:131-149` |
| TS `ADOPTED_TRANSITIONS` catalogue | **112** (28 base + 15 legacy + 69 extended) | `data/adopted-transitions/catalog.ts:9-13` |
| Combined TS catalogue (67 + 112) | 179 | union of the two registries |
| TS transition default-uniform kinds | **57** | `transitions/uniform-defaults.ts:14-218` |
| TS family-map kind entries | **64** | `transitions/family-map.ts` |
| Rust `KNOWN_TRANSITIONS` | **133** | `evaluation/src/transition_catalog.rs:17` (header comment still says "69") |
| Rust `VERIFIED_TRANSITION_KINDS` | **155 raw entries / 133 unique** (22 duplicates) | `evaluation/src/types/animation.rs:122` |
| Rust `SUPPORTED_TRANSITION_KINDS` (GPU) | **48** | `evaluation/src/types/animation.rs:48` |
| Rust `CPU_IMPLEMENTED_TRANSITION_KINDS` | **121** | `evaluation/src/types/transitions.rs:496` |
| Rust `CPU_ONLY_TRANSITION_KINDS` | **97** | `evaluation/src/types/transitions.rs:636` |

### The export gate is fail-closed

`is_exportable_transition_kind` (`evaluation/src/types/transitions.rs:435`),
`validate_transition_supported` (`:443`) and `export_transition_blockers` (`:466`) decide what an
export may contain, and `runtime/src/pipeline.rs:287-313` **aborts preflight** on a blocked transition.
This contradicts the stale comments in the same crate that still promise "degrade loudly and continue"
(`types/transitions.rs:493-495`, `types/animation.rs:37-47`) and the old policy in
`runtime/src/pipeline.rs:11-14`. The code that executes is the fail-closed one.

### Parameters, easings and placement

- `transitions/params.ts` turns a project bag (`number | string | boolean`) into a numeric uniform bag;
  `STRUCTURAL_KEYS` (`params.ts:51`) are filtered so structural controls never become uniforms, and the
  softness band scale is documented as mirrored with `octavius_core::transitions::SOFTNESS_BAND_SCALE`
  (`params.ts:60-74`).
- `ner-curves` is the authoritative easing evaluator; `curves-wasm` exposes **39 preset ids** to the
  editor in TS catalogue order (`curves-wasm/src/lib.rs:23`) so the curve panel runs the same Rust math
  rather than a mirror. `transitions/easing.ts` remains the TS module of the same contract.
- `ner-evaluation`'s `apply_easing` mirrors the six easing formulas (linear, ease-in, ease-out,
  ease-in-out = smoothstep, ease-in-out-cubic, spring), pinned by cross-language golden vectors.

---

## ✍️ Text & Captions

Three text authorities coexist, each with a job:

| Layer | Implementation | What it does |
|---|---|---|
| Canonical schema | `specs/canonical-text-schema/` | **21 fixtures + 21 goldens** (animation 4, color-opacity 3, composite 1, effects 1, layout 3, state 2, typography 6, word-level 1), plus schema files, feature registry, field inventory and perf budgets |
| Rust evaluation | `ner-evaluation/src/text_renderer`, `text_render_ir` | CPU rasterizer with the ab_glyph font store and Skia paint under the default `skia-paint` feature (`skia_paint.rs:1`); resolved typography IR with builder/consumption/parity/validation |
| Native caption engine | `octavius-captions` (47 files, 5,484 lines, 189 tests) | Offline in-process pipeline: 16 kHz mono WAV in, typed per-word timed segments out. No SRT/VTT writer, no network at inference. Feature flags document real gaps: `backend-llama` is "reserved, no code linked", `content-cache` is "optional, unused in source" |

The Python caption sidecar ([`power-word-detection/`](#-power-word-detection-ai-caption-pipeline)) is a
separate, network-capable implementation used for the AI captioning workflow; it is not the same code as
`octavius-captions`.

---

## 🌳 Version Control Subsystem

> The newest and largest subsystem in `rust/engine`: **226 files (123 src + 103 tests), 49,213 physical
> lines, 627 tests** (47 in src + 580 under `tests/`), **77 top-level integration-test binaries** (6 of
> them harnesses pulling subdirectory modules) and 17 registered adapters.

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

### Candidate-project pipeline

```mermaid
flowchart TD
    A["active project"] --> B["clone into candidate"]
    B --> C["SubsystemRegistry.write_candidate / adapters in write_order"]
    C --> D["validate_publication_gate / operations/mod.rs:374"]
    D --> E{"severity?"}
    E -->|Error or Fatal| F["REJECT / discard candidate / active project bit-for-bit unchanged"]
    E -->|Warning or Info| G["publish / save_version / save_merge_commit"]
    G --> H["atomic write: write -> fsync -> rename -> dir-sync"]
    style F fill:#f8d7da,stroke:#c82333,color:#000
    style G fill:#d4edda,stroke:#155724,color:#000
```

- `write_candidate` applies mutations in ascending **`write_order`, not caller order**
  (`adapter/registry.rs`); a duplicate subsystem id or duplicate schema path is a programming error that
  panics (`adapter/mod.rs:78-105`).
- `validate_publication_gate` (`operations/mod.rs:374-390`) runs the finite-value gate, relationship
  closure and all **17 adapter validators** (`adapter/mod.rs:82-107`); Error/Fatal block before any
  transaction opens. It is invoked by `save_version` (`save.rs:66`), `combine_branches`
  (`combine.rs:176`), delta apply (`delta_apply.rs:233`), history restore/rollback (`history.rs:51,132`),
  branch creation (`branch.rs:102`) and conflict resolution (`transaction/conflict.rs:221`).
- Schema is modular: 19 schema modules under `schema/` (`schema/mod.rs:3-21`).

### Merge and conflict handling

```mermaid
flowchart TB
    OUR["our head"] --> MCA["find_unique_merge_base / merge/merge_base.rs:21"]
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

`find_unique_merge_base` returns `Unique | AmbiguousMergeBase | UnrelatedHistories`, and
`combine.rs:77-80` fails closed on the latter two. The simpler LCA helper `dag::find_merge_base`
(`dag.rs:306` → `CommitDag::find_lca` `:165`) still exists for graph/bench APIs. **Production combine uses
the unique MCA.**

### Crash safety and recovery

- Transaction journal with fault-injection suites inside `src/operations/` (one is 1,508 lines), plus
  OS-level advisory locking (Windows `share_mode(0)` vs unix `flock`, `transaction/lock.rs:34`,
  `repository/secure_path.rs:83-113`).
- A `REFS_PUBLISHED_COMMIT_LOST` marker (`transaction/mod.rs:39-44`) names the hardest failure class:
  refs published but the commit journal lost.
- Path hardening and bounded reads are exercised by dedicated tests; a `vcs_cli` developer binary
  hardcodes a local project path (`bin/vcs_cli.rs:17-18`) and is a dev tool only.

### Shell integration — status, honestly

| Layer | State | Evidence |
|---|---|---|
| `octavius-vcs` library | **Implemented · Unit-tested · Contract-tested · Integration-tested** | 77 integration binaries, 627 tests, crash and fault-injection suites |
| Publication gate in library | **Implemented · Integration-tested** | `operations/mod.rs:374`; 6 production call families |
| `save_candidate_version` + `write_candidate` | **Implemented · Unit-tested · Contract-tested** — **library-only** | `octavius-vcs/src/lib.rs`; audit found no shell caller of the candidate pipeline |
| Tauri shell VCS | **Compiled but disabled by default**: `VCS_ENABLED: bool = false` (`state/core.rs:44`); `ensure_vcs_engine` returns `"Octavius built-in VCS is disabled in this build."` (`:628-666`) | **34 VCS commands are registered** but error out when called |
| VCS command tests | The audit found no `vcs-test` feature gate in `core.rs` even though `tests/vcs_command_path_tests.rs` claims one | A documented intention without an implementation |

> Report rule: the library is mature and heavily tested; the **production UI path is gated off and the
> candidate pipeline is not wired into the shell**. Do not call the feature "integrated" on the strength
> of the library tests.

---

## 🌐 Browser Agent (Owned Chromium)

> The Node worker and the entire `services/` directory are gone. The browser is an owned Chromium,
> reparented into the app window and driven over CDP.

```mermaid
flowchart TB
    subgraph WEBVIEW["Webview - React"]
        ESURF["embedded-surface.ts / React owns layout / reports rect in CSS px"]
        HSTATE["host-state.ts / liveness arrives as EVENTS, never polling"]
        PANEL["browser-agent-window.tsx + perception projection"]
    end
    subgraph RUST["Rust - browser/ 82 files, 37 top-level modules"]
        BRM["BrowserRuntimeManager / runtime/types.rs:76 / request_embedded / perceive / act / authorize"]
        ET["EmbeddedTransport / embedded.rs"]
        PROTO["command enum / protocol.rs / PROTOCOL_VERSION 1.2 :11"]
        BH["BrowserHost / host/facade.rs / one-field newtype over chromium_host::Shared"]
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
   `OCTAVIUS_BROWSER_EXE` → `<exe dir>/browser/chrome.exe` → `chromium.exe` → the pinned dev path
   (`process.rs:49-130`). Every candidate must be a complete runtime (`chrome.dll`, `resources.pak`,
   `icudtl.dat`, `locales/en-US.pak`) — `chrome.exe` alone is not enough.
2. **Locate** — `win32_window.rs:44` `find_browser_hwnd_by_pid` picks the largest-area window.
3. **Reparent** — `win32_window.rs:137-177` `attach_browser_window` strips `WS_CAPTION`, sets
   `WS_CHILD|WS_CLIPCHILDREN|WS_CLIPSIBLINGS|WS_VISIBLE`, calls `SetParent` at `:159`. Tabs, omnibox and
   downloads come for free. A post-attach ownership audit hides extra taskbar windows (`:187`).
4. **Drive** — `cdp_client.rs` speaks WebSocket CDP via `tungstenite`; `PROTOCOL_VERSION = "1.2"`
   (`browser/protocol.rs:11`) now describes an **in-process command enum**, not a wire protocol.
5. **Perceive** — `perception/cdp/observe.rs` builds a 14-field `PageModel`
   (`perception/model.rs:434-451`) tagged `untrusted-web-content`, with per-tab budgets
   (`MAX_PERCEPTION_LEVEL = 3`, `MAX_ELEMENTS_EMITTED = 200`, `MAX_ENTITIES_EMITTED = 40`,
   `perception/policy.rs:29-37`).

**38 `octavius_browser_*` commands** are registered (the largest family in `app.rs`). Ownership is
`None → Agent → User → Paused`, enforced by **17** `OWNERSHIP_LOCKOUT_ACTIONS`
(`browser/runtime/types.rs:136-154`, a superset of 12 ref-taking and 4 cursor actions).
`octavius_browser_perceive` returns a Rust-validated `PageModel`; `octavius_browser_command` is an
untyped passthrough — deliberately separate so an unvalidated model is never described as checked.

---

## 🤖 Agent X (AI Subsystem)

A **two-half** system. **The API key never leaves Rust.**

```mermaid
flowchart TB
    MSG["User message"] --> PLAN["capability-planner / planCapabilities"]
    PLAN --> PROF["tool-profiles / 17 profiles x 31 families"]
    PROF --> TS["ToolSet subset / 184 registry tools"]
    TS --> GS["gatewayStream / ACTION_CANCELLED + channel disposed"]
    GS --> INV["invoke octavius_ai_stream / streamId registered BEFORE first byte"]
    INV --> VAULT["Rust vault attaches bearer auth"]
    VAULT --> SSE["provider /chat/completions SSE"]
    SSE --> CH["GatewayEvent / 7 variants: text_delta, reasoning, tool_call_delta, usage, error, done, unknown"]
    CH --> RUN["agent-run state machine / 11 states"]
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
| Capabilities | **187** | `ai/capability-map/registry.ts:8-14` (184 implemented, 3 UI-only, 20 categories) |
| Registry tools | **184** | `ai/tools/registry.ts:224-260` |
| Tool catalogue entries | **184** | `tool-catalog.ts:382-407` (UI-only capabilities excluded) |
| Capability families | **31** | `tool-catalog.ts:31-102` |
| Tool profiles | **17** | `tool-profiles.ts:24-49` |
| Agent run states | **11** | `runtime/agent-run.ts:22-39` (planning, streaming, tool-executing, awaiting-approval, awaiting-clarification, awaiting-selection, awaiting-user-auth, verifying, done, cancelled) |
| `GatewayEvent` variants | **7** | `gateway/gateway-client/part_01.ts:24-53` |

The planner makes it structurally impossible for a plain edit request to receive a browser tool:
browser-flagged tools are dropped from every profile except `deep_browser` and `extract`
(`tool-profiles.ts:98-115`; explicit browser requests grant `deep_browser`, and `extract` implies it).

**Vault** (`ai/credentials.rs`): `SERVICE_NAME = "studio.octavius.editor"`, non-secret `llm/active`
marker; session credential is `Zeroizing<String>`, persisted credential uses
`keyring 3 windows-native` → Windows Credential Manager/DPAPI. `configure()` is write-only by default.
With `windows-native` off, the store silently falls back to an in-memory mock.

**Security** (`ai/security.rs`): `redact_secrets` scans `sk-`, `pk-`, `rk-`, `org-`, `AI-`, `api-`,
bearer tokens and query keys; UTF-8 safe; 8 MiB body cap; every gateway error passes through it.

**Trace** (`ai/trace.rs`): an always-on one-line record plus a debug log gated by `OCTAVIUS_AI_DEBUG=1`;
an async writer thread drains a bounded 4,096-slot queue in batches ≤256, accounts for sheds, and never
blocks the caller. Redaction happens before anything is written.

---

## 📼 Media Ingestion & Identity

Three different things share the word "media", and the code keeps them apart: the **file**, its
**metadata**, and the **timeline reference** (a clip points at source media; it never contains it).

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
        N-->>F: ImportResult id, source_name, kind, duration_ms, width, height, fps, path, size_bytes, mime, content_hash
    else failure
        F->>N: octavius_ingest_blob_abort uploadId
        Note over N: staged bytes deleted / half-written upload never finishable
    end
```

- **Identity is content-addressed.** `octavius-media` (10 files, 3,235 lines, 47 tests) owns asset ids, a
  three-level blob registry, SHA-256 hashing, ffprobe probing (10 s timeout), ffmpeg thumbnails
  (10 s timeout), proxy identity (`PROXY_SCHEMA_VERSION = 1`) and source resolution. Imported project
  storage names files `<sha256>.<ext>`; the resolver form is `runtime://sha256:<hash>`.
- **`ImportResult` has 15 fields** (`models.rs:78-116`), including `storage_mode`, `content_hash`,
  `vfr` and `rotation_deg`. `MAX_BLOB_UPLOAD_BYTES = 2 GiB` and `LINKED_VIDEO_MIN_BYTES = 2 GiB` are
  deliberately independent knobs (`models.rs:132-150`).
- **Canonical format authority is `ner-decoder`**, not `octavius-media`: the media crate re-exports the
  format/MIME/magic table from it (`lib.rs:32-44`).
- **Fetch bounds** (`media_fetch.rs`): 200 MiB cap, 5 redirects, https-only public hosts,
  content-type allowlist, running cap while streaming. **Research bounds** (`research.rs:29-37`):
  500,000 HTML bytes, 100,000 text bytes, 50,000 result bytes, 32 schema fields, depth 6. The HTML
  extraction parser (`html_dom.rs`, 58 KB) is hand-written with no external parser.

---

## 📤 Export Runtime

`rust/export` is the frozen headless engine: 19 workspace members (18 crates + `tests`), with
`crates/bootstrap` excluded as its own package. **235,904 lines, 2,209 `#[test]` + 167 `#[tokio::test]`.**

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
    SEL -->|GPU| GPU["gpu executor / inline WGSL"]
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

`run_export_job` is at `runtime/src/pipeline.rs:173`; `ExportService::submit`
(`runtime/src/service.rs:98`) enforces single-flight and exactly one terminal `Outcome`. Progress:
Preflighting 1 %, Preparing 3 %, Decoding (audio) 5 %, Rendering 10→80 %, Readback 80 %, Encoding 82 %,
Muxing 85 %, Finalizing 100 % (`pipeline.rs:237-1048`). The `Stage` enum has 9 variants; `Stage::Queued`
is declared but never emitted (`events.rs:12`).

**Legacy WebSocket/HTTP shim** (the library is the intended host boundary, the binary is slated for
retirement): the WS/HTTP server stack still compiles from `runtime/src/main.rs:7-18` with
`#![allow(dead_code)]`, while the canonical pipeline is the library path.

### Formats and the mux rulebook

`ner-muxer` resolves ffmpeg/ffprobe through `ner-decoder` and writes every profile through FFmpeg:
**26 `VideoCodec` values × 15 `Container` values** with a legality table (`profiles.rs:313-392`), image
sequences on the buffered path and streamed containers via FFmpeg stdin. The protocol's `VideoCodec`
enum has 26 known codecs + `Unknown`, 10 real containers + 5 image-sequence pseudo-containers + `Unknown`,
and 9 audio codecs + `Unknown` (`messages.rs:254-403`). The rule is *a menu never offers an illegal
pair*.

### Status of notable crates

| Crate | Status note |
|---|---|
| `encoder` | Capability/planning seam plus an in-memory RGBA frame store; **`VideoEncoderBackend` has zero implementations** in the workspace (`backend.rs:208`). Real encoding is FFmpeg in `ner-muxer` |
| `curves-wasm` | cdylib-only; **no workspace crate depends on it** — it is consumed by the editor build |
| `color` | Colour science adopted from FilmCraft (dual MIT/Apache-2.0), linear-light premultiplied RGBA f32, denies `unwrap/expect/panic` outside tests |
| `effects` | A survivor of dead-code removal: only `blur` and `color_matrix` kernels remain because the `EffectDefinition` layer had zero consumers; renderer and evaluation use the kernels |
| `mask-intel` | Logical mask/matte contract shared by evaluator, GPU, shell and segmentation; ONNX Runtime loaded dynamically; the SAM2 bundle loads five ONNX sessions (vision encoder, mask decoder, memory encoder, memory attention, pointer) |

---

## 🧩 Editor Panel Map

> Every panel in `apps/editor-ui/src/features/editor/`, with the numeric contracts it owns.

```mermaid
flowchart TB
    subgraph STATE["state model - engine-core/types/part_01.ts:8-50"]
        P["Project / 27 fields (25 required + 2 optional)"]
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
    BUS --> HIST["undo/redo / TS MAX_HISTORY = 10 / native MAX_DEPTH = 120 / one entry per batch"]

    style BUS fill:#e8f0fe,stroke:#1a73e8,color:#000
    style TIME fill:#fff3cd,stroke:#d39e00,color:#000
```

```mermaid
flowchart TB
    subgraph SHELLUI["editor shell - layout/sidebar-panels.tsx"]
        TL["TIMELINE / timeline/timeline.tsx"]
        SC["PROGRAM MONITOR / scene/native-preview-surface.tsx"]
        INSP["INSPECTOR / control-item + effect-controls-panel"]
    end
    subgraph PANELS["the panels"]
        direction LR
        PFX["Effect controls"]
        PTX["Text properties"]
        PTR["Transitions"]
        PCOL["Colour workspace"]
        PIMP["Media / project panel + effects tab"]
        PAU["Audio workspace"]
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

Panel inventory (top-level components): `adopted-transition-panel`, `audio-graph-mount`,
`audio-graph-panel`, `audio-scope`, `caption-preview`, `effect-controls-panel`,
`hsl-eyedropper-context`, `keyframe-editor-strip`, `keyframe-panel`, `keyframe-strip-ruler`,
`mask-drawing-context`, `panel-animation-layer`, `preset-gallery-panel`, `project-panel`,
`ripple-delete-preview-panel`, `session-health-notice`, `subtitle-edit-panel`, `subtitle-panel`,
`text-properties-panel`, `timeline-markers`, `transition-panel`; grouped directories:
`animation-gallery-panel/`, `audio-lab/`, `source-monitor/`, `rotoscope/`, `video-scopes-panel/`,
`effects-tab/`, `effect-controls/`, `components/`; helper engines: `audio-analysis-engine.ts`,
`genie-animation.ts`, `marker-shortcut-action.ts`, `panel-expand-animation.ts`, `project-panel-menu-model.ts`.

### The timeline — numbers it owns

| Contract | Value | Where |
|---|---|---|
| `px_per_ms` | `zoom / 10` ⇒ zoom is pixels per 100 ms | `engine/time-scale.ts:144-156` |
| Zoom clamps | `ZOOM_MIN = 0.01`, `ZOOM_MAX = 100`; fit target 2000 px | `engine/time-scale.ts:158-168` |
| Track lane heights | video 36 px, audio 64 px default, minimum 24 px; label column 140 px; group separator 4 px | `timeline-drop-helpers.ts:22-24`, `timeline.tsx:149`, `timeline-track-headers-column.tsx:31-54` |
| Ruler height | 28 px | `timeline-constants.ts:13` |
| `MIN_CLIP_MS` | 100 ms | `engine/trim-logic.ts:25` |
| Magnetic snap | 8 px threshold; audio-range gesture 6 px / min drag 40 ms | `engine/subsystems/snap-engine.ts:27`, `audio-range-gesture.ts:23-24` |
| Ripple-delete confirmation | ≥10 s OR ≥20 clips OR ≥4 tracks OR protected conflict | `engine/ripple-delete/index.ts:27-44` |
| Clip virtualization | threshold 40 clips, 400 px overscan | `timeline-tracks-layer.tsx:92-93` |

### Registries ✅ — re-derived from the actual arrays/objects

| Registry | Exact count | Where |
|---|---:|---|
| `VIDEO_EFFECTS` | **122** | `data/video-effects/base-catalog.ts:39-64`, `registry.ts:5-9` |
| `VIDEO_TRANSITIONS` | **67** | `data/video-transitions/transitions-extended.ts:131-149` |
| `ADOPTED_TRANSITIONS` | **112** (28 + 15 + 69) | `data/adopted-transitions/catalog.ts:9-13` |
| `AUDIO_EFFECTS` | **46** | `data/audio-effects/registry.ts:91-103` |
| `RUST_ADOPTED_AUDIO_KINDS` | **25** | `data/audio-effects/registry.ts:57-83` |
| `FONT_DEFINITIONS` | **140** | `data/font-definitions.ts:42` |
| `FONTS` | **997** (6+70+37+27+198+659) | `data/fonts/index.ts:19-26` |
| `RUST_ADOPTED_EFFECT_KINDS` | **105** | `data/video-effects/constants.ts:75-104` |
| `GPU_CAPABLE_EFFECTS` | **23** | `data/video-effects/constants.ts:36-60` |
| `EFFECT_CAPABILITY_MANIFEST` | **175** entries (NATIVE_CPU 128, NATIVE_GPU 52, AUDIO_ONLY 28, LEGACY 6, RUST_ENGINE_REGISTRY_PENDING 2) | `data/effect-capability-manifest.ts:359-388` |
| Transition default uniform kinds | **57** | `transitions/uniform-defaults.ts:14-218` |

`executionProfile` keys are `css | webgl | webglAdvanced | gpu` (`data/video-effects/profiles.ts:24-53`);
animatable controls are **opt-out** (`animatable !== false`).

### The colour workspace

The colour workspace is a five-zone panel (tool rail, viewer/compare, scopes, inspector, mini timeline)
backed by `panels/color-workspace/`. Its scopes live in `panels/video-scopes-panel/` and its grading
translation boundary is `panels/color-workspace/grading-bridge.ts` — the only place flat workspace paths
are translated to per-clip nested effect paths. The native compare view carries an honest badge: there is
no second ungraded raster behind `NativePreviewSurface`, so an "Original" half would actually show graded
pixels ([drift item](#-known-drift-do-not-trust)).

---

## 🅰️ Layer A — `apps/editor-ui` (Next.js Browser Editor)

> `package.json` — `dev: node scripts/dev-stable.js webpack` (Next's default port 3000),
> `build: tsc -p ../../connector/tsconfig.json && next build`,
> `build:tauri: node scripts/build-tauri.mjs`.
> Test runner is **Node's built-in `node:test`**
> (`node --import tsx --test tests/*.test.ts`), not Vitest (which is a devDependency but unused).

### Engine — every verb is a command, every read is a selector

`src/features/editor/engine/engine-core/` is a modularized domain package behind a compatibility facade
(9 modules):

| File | Responsibility |
|---|---|
| `types/part_01.ts` | `Project` (27 fields at `:8-50`), Sequence/Track/Clip/Transform, Transition helpers |
| `types/part_02.ts` | Masks, ID minting, **`MAX_HISTORY = 10` at `:131`** |
| `commands.ts` | **`EditorCommand` union — 95 variants** at `:10-240` |
| `reducer.ts` | Pure switch with 95 cases + exhaustive `never` default (`:2339-2342`) |
| `factories.ts` | `createEmptyProject()`, `PROJECT_SCHEMA_VERSION = 2` (`:13`) |
| `locked-content.ts` | Central locked-track guard, mirrors Rust `reducer/locks.rs` |
| `store.ts` | `EngineStore` pub/sub, `skipPlayhead`, batches, `_storePerf` telemetry |
| `index.ts` | Barrel export |

> **Divergence to know:** the TS union has **95** variants while the Rust port declares **121**
> (`octavius-core/src/commands.rs:94-732`). The extra 26 are native-only commands (VCS, masks, mattes,
> recording, captions, clipping, …). The bridge-wiring gate counts the Rust side.

`EngineStore` internals worth knowing: `dispatch` is a bound arrow property (`store.ts:327-339`) so
callbacks cannot lose `this`; listeners are reference-counted by function identity (`:295-319`); history
skips UI-only diffs and view commands (`:341-410`); `UPDATE_EFFECT` collapses to a `param_diff` entry;
batches collapse to a `param_diff` only when exactly one clip/effect changed and no keyframes were
touched, otherwise a full snapshot (`:439-537`); `cancelBatch(restore?)` never zeroes an outer batch;
`_storePerf` tracks per-listener cost with a lazy 1 s flush and bridges `window.__storePerf`;
`skipPlayhead` listeners are skipped only for `SET_PLAYHEAD` (`:420-432`).

`Project` is now **27 fields** (25 required + 2 optional): the 25-field model plus `sourceMarkers?` and
`masterVolume?`; `playerRef` is gone and `sceneMoveableRef` joined the model.

### Bridge — 36 files

`dispatch-facade`, `native-command-scope`, `native-authority`, `native-authority-hydrate`,
`native-event-bridge`, `native-invoke`, `native-content-driver`, `native-ingest`, `native-migration`,
`native-gesture-batch`, `native-history-actions`, `native-history-client`, `native-history-state`,
`native-revision-mirror`, `native-readback-client`, `native-preview-render-client`,
`native-persistence-client`, `native-media-client`, `native-asset-url`, `native-drop-client`,
`native-cache-client`, `native-recording-client`, `native-vcs-client`, `native-waveform-client`,
`native-mask-tracking-client`, `native-audio-analysis-client`, `native-audio-transport`,
`native-audio-errors`, `native-audio-lab-client`, `native-captions-client`, `native-clipping-client`,
`media-reconciliation`, `audio-param-sync`, `command-mailbox`, `project-switch`, `stage5-telemetry`,
`preview-diag`, `preview-perf-summary`, `preview-perf-transport`.

`native-event-bridge.ts` is a zero-dependency Tauri 2 adapter over `window.__TAURI_INTERNALS__` —
`package.json` has **no `@tauri-apps/api` dependency**. `native-authority.ts` has a single function:
`isNativeAuthority()` is true whenever the Tauri host is present; there is no selectable `mirror` mode and
no URL/console override. `native-invoke.ts` adds a hang-proof timeout around `invoke`.

### Routes and tests

- **4 pages, 0 API handlers:** `app/page.tsx`, `app/edit/page.tsx`, `app/edit/[...id]/page.tsx`,
  `app/export/page.tsx`.
- **383 test files**, all under `tests/`, all `*.test.ts`, all `node:test`; **2,811** top-level `test(`
  calls and 50 `describe(` blocks; **zero** `.skip`/`.todo`. The `package.json` glob
  `tests/*.test.ts` is shell-expanded.

---

## 🅱️ Layer B — `apps/desktop` (Tauri Shell)

> `Cargo.toml` — `octavius-tauri-shell` 0.1.0, `[[bin]] octavius-tauri-shell` from `src/main.rs`,
> `[lib] octavius_tauri_shell` from `src/lib.rs`, `default-run` set because a second bin
> (`src/bin/chrome_launch_probe.rs`) exists. Path deps on the engine and export crates.

**259 `.rs` files, 103,683 lines under `src/`. 1,403 `#[test]` functions across 133 files, 116
`#[cfg(test)]` modules in 100 files, 5 integration-test binaries** (`asset_protocol_scope`,
`gstreamer_preview_integration`, `loader_probe`, `smoke_browser`, `smoke_startup`), and **206 `unsafe`
blocks** concentrated in Win32 FFI (browser window handling, diagnostics, preview perf, window state).

### `AppState` — 74 fields

`src/state/core.rs:53-410` (not `lib.rs`) — grouped by responsibility:

| Group | n | Responsibility |
|---|---:|---|
| Project store + transport | 6 | `store`, `playback`, `transport_gate`, `playback_preroll`, `current_project_path`, `project_io_caps` |
| Audio | 10 | sink, two sessions, clock/drift, waveform cache, extract lane, cancel |
| Preview / presentation / render | 33 | scheduler, ring delivery, tap, snapshot, generation, executor, monitor state, A/V drift, governor scale, cancel flags, publish gate, surface, frame streams, historical preview, render service |
| Media / import / background jobs | 16 | export, asset registry, clipping, caption jobs, matte staging, perf, media, assets dir, blob uploads, import slot/cancel, mask cancels, decoder policy, hw-decode, warm requests |
| Browser + AI | 2 | `browser_host` (internally synchronised), `ai` |
| Persistence / VCS / recovery / lifecycle | 7 | VCS engine, saved revision, recovery state, shutdown coordinator, supervisor |

**Lock discipline:** `playback` and `store` are never held together (`core.rs:55-59`); `import_slot` is
the outermost lock (`:158-163`); `snapshot → frame_cache` is the documented order (`:669-670`);
`publish_gate` is held around publish (`:687`); the preview lock is non-reentrant, one `lock()` per
statement (`playback_clock.rs:16-32`); the render service never holds two of
{store lock, queue lock, UI lock} (`preview_render/service.rs:15-16`).

### The command registry

`app.rs:15-407` — **274 commands registered, 274 `#[tauri::command]`/`#[command]` definitions in the
tree, all unique: defined == registered in a non-test build.** 116 entries carry `#[cfg(not(test))]`, so
a test build registers 158.

| Family | n | Family | n |
|---|---:|---|---:|
| `browser_*` | 38 | `vcs_*` | 34 |
| `audio_*` | 36 | `preview_*` | 26 |
| `source_*` | 11 | `ai_*` | 12 |
| `playback_*` | 10 | `mask_*` | 7 |
| `captions_*` | 7 | `project_*` | 7 |
| `export_*` | 6 | `clipping_*` | 6 |
| `matte_*` | 5 | `cache_*` | 5 |
| `resource_*` | 4 | `keyframe_*` | 4 |
| `ingest_*` | 4 | `media_*` | 4 |
| `snap_*` | 3 | `track_*` | 3 |
| `clipboard_*` | 3 | `effect_*` | 3 |
| `batch_*` | 3 | singles | `dispatch`, `ping`, `versions`, `undo`, `redo`, `render`, `probe`, `pick`, `shape`, `store`, `perf`, `system`, `web`, `research`, `assets`, `transaction`, `drop`, `import`, `extract`, `timeline`, `record`, `cancel`, `compute`, `runtime`, `new`, `evaluate`, `clock_*` (2), `evaluate_*` (2), `get_*` (2) |

### `octavius_dispatch` — exact behaviour

`src/commands/dispatch.rs`:

1. Fail-closed read-only gate during historical preview; only view/transport commands admitted.
2. Parse `EditorCommand`; typed error on bad payload.
3. Classify transport mirrors.
4. **One store lock hold**: read revision, dispatch, capture `(after, changed)`.
5. Transport mirror re-sync: no cache flush, no event.
6. Render-relevant edits call `note_preview_content_edit()`.
7. Log applied/DECLINED; emit `project-changed` **only when revision advanced** (`models.rs:224-226`).

The fenced variant adds revision fences, idempotency receipts (`MAX_RECEIPTS = 256`) and envelope resync
(`octavius-app/src/dispatch_fenced.rs:20-64,212`).

### Safety bounds ✅

| Bound | Value | Location |
|---|---:|---|
| `MAX_FETCH_BYTES` | 200 MiB | `media_fetch.rs:12` |
| `MAX_REDIRECTS` | 5 | `media_fetch.rs:125` |
| `MAX_BLOB_UPLOAD_BYTES` | 2 GiB | `models.rs:140` |
| `LINKED_VIDEO_MIN_BYTES` | 2 GiB | `models.rs:150` |
| `MAX_PAGE_SOURCE_BYTES` | 500,000 | `research.rs:29` |
| `MAX_PAGE_TEXT_BYTES` | 100,000 | `research.rs:31` |
| `MAX_RESULT_BYTES` | 50,000 | `research.rs:33` |
| `MAX_SCHEMA_FIELDS` / `MAX_SCHEMA_DEPTH` | 32 / 6 | `research.rs:35,37` |
| `MAX_BODY_BYTES` (AI) | 8 MiB | `ai/security.rs` |
| Browser perception caps | level 3 / 200 elements / 40 entities | `browser/perception/policy.rs:29-37` |

### `tauri.conf.json`

`devUrl: http://localhost:3001` · `frontendDist: ../../editor-ui/out` · window 1600×900 ·
`beforeDevCommand: pnpm --dir ../editor-ui dev` · `beforeBuildCommand: pnpm --dir ../editor-ui build:tauri` ·
`assetProtocol.enable: true` with **7 scope entries** (`$APPDATA/Octavius/**`, `$APPDATA/projects/**`,
`$APPDATA/studio.octavius.editor/**`, `$TEMP/native-export/**`, `$HOME/Videos/**`, `$HOME/Pictures/**`,
`$HOME/Music/**`, `$HOME/Downloads/**`) · `bundle.resources` maps **3** directories
(`browser-runtime → browser/`, FFmpeg, GStreamer) · `webviewInstallMode.type: "offlineInstaller"`.
`tauri.prod.conf.json` is a small overlay with a stricter CSP and no dev-server origins.

`build.rs` fails the build if the pinned Chromium tree or FFmpeg is incomplete.

> ⚠️ **Port mismatch:** nothing in the committed dev scripts sets a port, so the editor dev server
> starts on Next's default **3000**, while `devUrl` expects **3001**. Unless `PORT=3001` is set in the
> environment, `tauri dev` waits on a URL nothing is serving.

### Events

**20 distinct `octavius://` event names across 27 files (69 textual occurrences); 19 are emitted, 1 is
dead**:

`project-changed` · `playback-anchor` · `playback-ended` · `playback-tick` · `export-progress` ·
`export-done` · `browser-host-state` · `browser-tab-event` · `browser-event` · `browser-model` ·
`browser-download` · `captions-model-event` · `captions-progress` · `clipping-progress` · `clipping-done` ·
`mask-track-progress` · `vcs-changed` · `preview-render-status` · `preview-surface-state` ·
**`preview-frame` (no emit site — dead vocabulary)**

Frames are **not** an event: they travel over the ORPV v2 Tauri channel.

---

## 🅲️ Layer C — `rust/engine` (Native Editing Engine)

> `Cargo.toml` — resolver 3, **15 workspace members**. `rust/export` is **not** a member; it is reused
> through path dependencies (`ner-protocol`, `ner-snapshot`, `ner-decoder`, `ner-renderer`, `ner-gpu`,
> `ner-audio`, `ner-muxer`, `ner-evaluation`, `ner-effects`, `ner-preflight`, `ner-render-graph`,
> `ner-forensic`, `ner-curves`, `ner-mask-intel`, `ner-encoder`). `cpal` is patched to
> `../vendor/cpal`. The Slint window shell was retired 2026-09-17; the Tauri shell is the one native
> window.

### The 15 members ✅ (physical lines of all `.rs` files)

| Crate | Files | Lines | Tests | Responsibility |
|---|---:|---:|---:|---|
| `craft-audio` | 167 | 60,183 | 301 | Audio codecs: AAC, AC-3/E-AC-3, ALAC, FLAC, MP1/2/3, Opus, Vorbis, PCM, DSD, ADPCM, … |
| `craft-media` | 90 | 35,444 | 395 | Container demux/mux: ISOBMFF, Matroska, OGG, AVI, Bink, MXF, MPEG-TS, VMD |
| `craft-xml` | 6 | 3,116 | 26 | Bounded XML for hostile input (no DTD) |
| `octavius-app` | 44 | 22,495 | 334 | `Store`, fenced dispatch, persistence, timeline ops, preview policy |
| `octavius-audio-lab-core` | 9 | 1,734 | 15 | Audio Lab chain over soundcraft-dsp + craft-audio |
| `octavius-captions` | 47 | 5,484 | 189 | Offline word-timed caption engine |
| `octavius-clipping` | 34 | 6,268 | 82 | Offline short-clip ranking pipeline |
| `octavius-core` | 159 | 64,320 | 348 | TS-exact model, 121 commands, reducer, history, registries |
| `octavius-format` | 6 | 2,031 | 29 | Project JSON, schema v1, atomic write, recovery |
| `octavius-media` | 10 | 3,235 | 47 | Content-addressed identity, probe, thumbnails, proxies |
| `octavius-playback` | 32 | 28,254 | 296 | Transport, scene bridge, FrameCache, fast path, audio session |
| `octavius-preview-cache` | 16 | 5,923 | 75 | Persistent content-addressed preview artifacts (not a renderer) |
| `octavius-vcs` | 226 | 49,213 | 627 | Snapshots, DAG, branches, 3-way combine, gate, crash safety |
| `rnnoise` | 2 | 282 | 7 | Xiph RNNoise wrapper (480-sample frames) |
| `soundcraft-dsp` | 33 | 11,465 | 146 | 31 realtime plugins, meters, spectrum, offline processing |
| **Total** | **881** | **299,447** | **2,917** | |

```mermaid
flowchart TB
    subgraph OWNED["Octavius-owned (10)"]
        CORE["octavius-core"]
        APP["octavius-app"]
        VCS["octavius-vcs"]
        PB["octavius-playback"]
        MED["octavius-media"]
        FMT["octavius-format"]
        PVC["octavius-preview-cache"]
        ALC["octavius-audio-lab-core"]
        CAP["octavius-captions"]
        CLIP["octavius-clipping"]
    end
    subgraph ADOPTED["Adopted third-party (5)"]
        CM["craft-media / MIT OR Apache-2.0"]
        CA["craft-audio / MIT OR Apache-2.0"]
        CX["craft-xml / MIT OR Apache-2.0"]
        SC["soundcraft-dsp / MIT OR Apache-2.0"]
        RN["rnnoise / BSD-3-Clause"]
    end
    APP --> CORE
    PB --> CORE
    ALC --> SC
    ALC --> CA
    CAP --> CORE
    CLIP --> CORE
    style OWNED fill:#14211a,stroke:#2d6a4f,color:#e9fff4
    style ADOPTED fill:#241a10,stroke:#f77f00,color:#fff4e6
```

> **Provenance caveat:** `rust/engine/Cargo.toml:11-15` describes all of these as "Octavius-owned
> integration crates (MIT, not part of the vendored set)", but the crate-level evidence says otherwise:
> `craft-*` and `soundcraft-dsp` carry their own `NOTICE` files (ArtCraft Team and contributors,
> MIT OR Apache-2.0), `rnnoise` is BSD-3-Clause, and `octavius-audio-lab-core/src/lib.rs:3-5` says the
> sources were "adopted … copied into this repository". The workspace comment is a claim, the crate
> notices are the record.

### Key symbols

| Symbol | Location |
|---|---|
| `Project` struct | `octavius-core/src/model.rs:1226` |
| `create_empty_project` | `octavius-core/src/model.rs:1292` |
| `enum EditorCommand` (121 variants) | `octavius-core/src/commands.rs:94-732` |
| `reduce` | `octavius-core/src/reducer/reduce.rs:25` |
| `MAX_DEPTH = 120` / `MAX_HISTORY_BYTES = 64 MiB` | `octavius-core/src/history.rs:45` / `:52` |
| `Store::dispatch` | `octavius-app/src/dispatch.rs:116` |
| `dispatch_fenced` / `RevisionFence` / `TransactionReceipt` | `octavius-app/src/dispatch_fenced.rs:212` / `:24` / `:64` |
| `PREVIEW_DEFAULT` / `PROOF_RECORDED` | `octavius-app/src/preview_default.rs:86` / `:94` |
| `evaluate_scene` / `project_to_state` | `octavius-playback/src/scene/projection.rs:694` / `:322` |
| `FrameCache` | `octavius-playback/src/frame_cache.rs:281` |
| `FastPathPlan` / `compile_fast_plan` | `octavius-playback/src/fast_path.rs:111` / `:262` |
| `validate_publication_gate` | `octavius-vcs/src/operations/mod.rs:374` |
| `find_unique_merge_base` | `octavius-vcs/src/merge/merge_base.rs:21` |

### Tests and tooling ✅

- `octavius-vcs/tests/`: **77 top-level integration binaries**, **580 tests** in `tests/` (627 in the
  crate), plus fault-injection suites inside `src/operations/`.
- `octavius-core`: 348 tests, only 1 integration test (`source_time_golden.rs`); parity is enforced
  through `octavius-app`.
- `octavius-app/tests/`: 5 integration binaries; `dispatch.rs` (2,970 lines) is the crate's centre.
- `octavius-playback/tests/`: 7 files; `audio_session.rs` is 11,329 lines.
- Line-limit checker `crates/octavius-vcs/scripts/check_line_limits.py` (max 400, warn 320) scans **VCS
  only**; other crates contain deliberate large files.

---

## 🅳️ Layer D — `rust/export` (Frozen Export Runtime)

> `Cargo.toml` — resolver 2, **19 workspace members** (18 crates + `tests`),
> `exclude = ["crates/bootstrap"]` (Trimora launcher, its own dependency set). No `ffmpeg-next`
> dependency exists; ffmpeg is an external binary resolved by `ner_decoder::resolve_tool`.

### The members ✅ (physical lines)

| Crate | Files | Lines | Tests | Responsibility |
|---|---:|---:|---:|---|
| `evaluation` | 98 | 46,833 | 549+2 | Frame evaluation, typography, transitions, cursor allocation |
| `renderer` | 81 | 41,657 | 479 | CPU compositing, font store, Lumetri, GPU-first orchestration |
| `gpu` | 50 | 26,028 | 26+93 | wgpu 0.19.4 executor + inline WGSL |
| `audio` | 52 | 20,611 | 242 | Mixing, resampling, rack DSP |
| `decoder` | 48 | 22,861 | 261+1 | Video/audio/image providers, streaming cursor windows, GStreamer |
| `runtime` | 32 | 12,958 | 45+33 | Canonical in-process export library + legacy standalone shim |
| `mask-intel` | 37 | 8,173 | 77 | Logical mask contract + SAM2/ONNX engine |
| `render-graph` | 17 | 6,498 | 48 | DAG builder, validator, typed build errors |
| `preflight` | 15 | 5,148 | 72 | Capability registry (206/142/194 registrations), snapshot validation |
| `muxer` | 8 | 4,635 | 37 | Container writing + ffmpeg/profile rulebook |
| `protocol` | 15 | 5,990 | 63 | Wire types; `ExportSnapshot` (v2), `PROTOCOL_VERSION = "1.0"` |
| `color` | 18 | 4,720 | 65 | Colour science (spaces, LUT, tone map) adopted from FilmCraft |
| `forensic` | 8 | 3,007 | 21 | Per-stage JSON/RGBA/hash dumps, first-divergence report |
| `effects` | 3 | 1,820 | 21 | Blur + 25 colour-matrix kernels (zero deps) |
| `snapshot` | 4 | 1,648 | 28 | Project → `ProjectState`, normalization, validation |
| `curves` | 7 | 1,408 | 19 | Authoritative keyframe/Bézier/easing/time conversion |
| `curves-wasm` | 1 | 131 | 0 | Numeric-ABI WebAssembly facade of `ner-curves` |
| `encoder` | 4 | 1,050 | 16 | In-memory RGBA frame buffer + backend seam (ffmpeg does the encoding) |
| `tests` member | 49 | 20,728 | 140+38 | 32 top-level golden/canonical/transition/E2E parity entries |
| **Total** | | **235,904** | **2,209+167** | |

### Key symbols

| Symbol | Location |
|---|---|
| `ExportSnapshot` / `SNAPSHOT_VERSION = 2` | `protocol/src/snapshot.rs:114` / `:13` |
| `ProjectState::from_snapshot` | `snapshot/src/project_state.rs:211` |
| `validate_snapshot` | `snapshot/src/validate.rs:111` **and** duplicate `preflight/src/validator.rs:45` |
| `EvaluationEngine::evaluate` | `evaluation/src/lib.rs:75` |
| `TimelineRenderer` | `renderer/src/types.rs:346` |
| `RenderGraphExecutor::execute` | `gpu/src/executor/core.rs:721` |
| `PipelineInput` / `run_export_job` | `runtime/src/pipeline.rs:45` / `:173` |
| `Mp4Muxer::mux` | `muxer/src/lib.rs:406` |
| `clips_conflict` / `provider_key_for` | `evaluation/src/cursor_slots.rs:128` / `types/frame.rs:141` |

### Tests and parity ✅

- 32 top-level integration entries in the `tests` member; 85 integration entries across the workspace;
  143 inline `#[cfg(test)]` modules.
- Canonical text goldens: **21 fixtures + 21 goldens** in `specs/canonical-text-schema/`; deep comparison
  with 1e-6 numeric tolerance.
- CI `canonical-parity.yml` has **3 jobs**: `rust-parity`, `transition-parity`, `perf-budget`
  (Rust gate ≤500 ms).
- `transition_parity_native.rs` sits at the `tests` package root with no `[[test]]` entry, so Cargo never
  compiles it and its 3 tests are dead.

---

## 🔌 `connector/` (NLE Interchange)

> Standalone ESM library consumed by `apps/editor-ui` as
> `"@octavius/connector": "link:../../connector"` (a `link:`, not `file:`).

**17 source files, 1,765 lines; 27 exported functions + 7 exported constants (23 re-exported by
`index.ts`); 6 test suites / 41 cases.**

```mermaid
flowchart LR
    SNAP["ExportSnapshot"] --> CLS["classify / classifier.ts:36"]
    CLS --> PLAN["TransferPlan / native, translate, baked, manual + confidence + warnings"]
    PLAN --> BG["buildBakeGroups / two-pass stable overlap merge"]
    BG --> PRUNE["buildPrunedSnapshot / validateBakeIsolation"]
    PRUNE --> SUB["ConnectorBakeSubmit / ProRes 4444 yuva444p10le + alpha"]
    SUB --> BAKE["runtime bake_inner / verify_bake_output"]
    BAKE --> PKG["buildPackage / in-memory files map"]
    PKG --> ZIP["JSZip in editor-ui/interchange/adapter.ts -> project.xml + captions.srt + manifest.json + media/ + baked/ -> .zip"]

    style PLAN fill:#fff3cd,stroke:#d39e00,color:#000
    style ZIP fill:#d4edda,stroke:#155724,color:#000
```

Per-object classification emits exactly one `TransferDecision` (`NATIVE | TRANSLATE | BAKE | MANUAL`)
for each clip/transition and calls `assertPlanCoverage`, which throws on duplicate, missing or extra
decisions (`utils/validation.ts`). The destination is a union `"premiere" | "resolve"` stamped on each
decision; the rule sets in `rules.ts` are shared, not duplicated per destination. Decision order for
clips: captions → text/motion graphics → always-baked types → unsupported masks → time remap (MANUAL) →
unsupported effects → bezier keyframe warning → transform/translatable effects (TRANSLATE) → NATIVE.
Writers: `xmeml-writer.ts` (FCP7 XML v5, A/V link groups, Cross Dissolve transitionitems),
`srt-writer.ts` (captions only), `manifest-writer.ts`. **`buildPackage` does not itself produce a zip**
— it returns an in-memory map; zipping happens in the UI adapter.

---

## 🎙️ `power-word-detection/` (AI Caption Pipeline)

> `caption_engine/main.py:31` `run_pipeline` — Python is authoritative for transcription and alignment.

```mermaid
flowchart LR
    AUD["extract_audio + apply_fade"] --> Q["measure_audio_quality / adaptive thresholds"]
    Q --> CH["overlap_chunk / strict profile when SNR < 10"]
    CH --> TR["transcribe_chunk_with_retry / Groq whisper-large-v3"]
    TR --> LANG["detect_language / overridden by user_target_lang"]
    LANG --> REF["remove_fillers -> refine_transcript -> check_hallucination"]
    REF --> DUAL["LM pre-check then dual score / semantic + keyword"]
    DUAL --> MERGE["merge_chunks / order-safe dedup"]
    MERGE --> SKIP["global consistency pass: DELIBERATELY SKIPPED"]
    SKIP --> SPLIT["split_sentences_v2 / max 10 words"]
    SPLIT --> ALIGN["align_text / WhisperX wav2vec2"]
    ALIGN --> CLAMP["clamp_alignment_drift"]
    CLAMP --> VAL["validate_alignment / warn only"]
    VAL --> PWR["detect_power_words -> SRT + VTT"]

    style SKIP fill:#fff3cd,stroke:#d39e00,color:#000
```

**16 numbered steps** in `run_pipeline` (`main.py:31-265`). Step 11 (global consistency) is imported but
never called (`:173-175`: passing the entire text through the LLM destroys chunk-level temporal
boundaries). Steps 8 and 9 execute out of numeric order (LM pre-check `:131`, dual score `:141`). For
`hinglish`, the hallucination guard and both scoring steps are skipped and the score is forced to 1.0
(`:114-129`).

**Backend:** FastAPI 2.0.0, CORS `["*"]`, routers under `/api` with **9 route decorators**: two health
GETs (`/api/health`, `/api/health/`), and for jobs (`/api/jobs` POST, `/api/jobs/` GET,
`/api/jobs/{id}` GET, `.../segments`, `.../video`, `.../export`) plus `WS /api/jobs/{id}/ws`.
FFmpeg PATH bootstrap runs before FastAPI/dotenv imports (`backend/main.py:4-31`). Progress fans out over
WebSocket.

**Frontend:** Next **^16.0.7**, React **^19.0.0**, Tailwind **^4**, Zustand **^5**, framer-motion ^12,
axios, lucide-react.

**Requirements:** 19 packages (12 AI pipeline + 7 backend), only lower-bound constraints (numpy
additionally `<2.2.0`), no `==` pins.

**Tests:** 19 test functions in `tests/test_power_detector.py`; caption engine 1,609 Python lines,
backend 511.

---

## 🔁 Data & Control Flow

| Mode | Path | Mechanism |
|---|---|---|
| **Local optimistic leg (inside the native app)** | `Component → useEngineDispatch → dispatch-facade → engineStore.dispatch → reducer → new State → useEngineSelector → re-render` | Immediate paint only; `skipHistory = true` in the shell (Rust owns undo), `skipPlayhead`, local leg synchronous and first |
| **Desktop** | `React → facade → engineStore.dispatch (local, first) → invoke octavius_dispatch → Store::dispatch → frame_cache.clear + preview_snapshot.invalidate + emit octavius://project-changed {revision, changed[]} → UI hydrates read-only` | Tauri IPC; a decline on a render-affecting command becomes an Error and is reconciled from authoritative truth |
| **Agent** | `plan → tool handler → dispatchEditorCommand → drainPendingNativeDispatches → tool_result` | One native batch per task, so one Undo reverts the whole task |

Media import is native-only (see [Media Ingestion](#-media-ingestion--identity)): the webview streams
chunks to Rust, Rust stages, hashes, probes and moves the bytes into content-addressed project storage,
and `ImportResult.path` is the canonical identity while `source_name` preserves the user's filename.
`AddMediaAsset` is idempotent by id on both reducers. Off-shell, import reports a failure naming the
missing desktop app instead of producing a `blob:` row that would die on reload.

### Events — 20 distinct names, 19 emitted ✅

| Event | Emitted from |
|---|---|
| `octavius://project-changed` | `models.rs:224-226` (helper; callers throughout `commands/`) |
| `octavius://playback-anchor` · `-ended` · `-tick` | `playback_clock.rs:651` · `:676` · `:313,717` |
| `octavius://export-progress` · `-done` | `commands/export.rs`, `commands/export_watchdog.rs` |
| `octavius://browser-host-state` | 7 sites in `browser/chromium_host/lifecycle.rs`, `browser/runtime/policy.rs`, `commands/browser_cmd/host.rs` |
| `octavius://browser-tab-event` · `-event` · `-model` · `-download` | browser host lifecycle, `commands/browser_cmd/control.rs`, `browser/runtime/types.rs` |
| `octavius://vcs-changed` | `commands/vcs.rs` — 16 sites |
| `octavius://mask-track-progress` | `commands/dispatch.rs:316`, `commands/mask_intel.rs:347` |
| `octavius://captions-model-event` · `-progress` | `commands/captions.rs` |
| `octavius://clipping-progress` · `-done` | `commands/clipping.rs`, `commands/clipping_worker.rs` |
| `octavius://preview-render-status` | `preview_render/status.rs:149` |
| `octavius://preview-surface-state` | `preview_surface/mod.rs:142` |
| `octavius://preview-frame` | **no emit site** — dead vocabulary; frames travel over the ORPV v2 channel |

---

## 📡 IPC Surface Reference (274 commands)

✅ **274 defined = 274 registered, 1:1** in a non-test build. Definitions live across `src/commands/**`
and `src/ai/gateway/**`; the single registration is `tauri::generate_handler![…]` at `app.rs:15-407`. All
274 names are unique; there are no duplicate registrations. In test builds, 116 entries are gated out by
`#[cfg(not(test))]`, leaving 158 registered.

| Family | Count | Representative commands |
|---|---:|---|
| Browser | **38** | `browser_{status,open,close,command,perceive,act,stop,authorize,…}`, `browser_host_*`, `browser_research_*` |
| Audio (legacy sink + native session + Audio Lab) | **36** | `audio_{load,play,pause,seek,set_volume,…}`, `audio_session_{create,play,seek,set_effect_param,tap,dispose,…}`, `audio_analyze`, `audio_lab_*` |
| VCS | **34** | `vcs_current_state`, `vcs_save_version`, `vcs_get_graph`, `vcs_create_branch`, `vcs_combine_branches`, `vcs_conflict_resolve`, recovery commands |
| Preview / playback / render | **26 + 10** | `preview_attach_stream`, `preview_detach_stream`, `preview_ack`, `preview_render_*`, `preview_readback`, `compute_scopes`, `evaluate_scene`, `render_frame`; `playback_*` (10) |
| AI gateway | **12** | `ai_{status,configure,clear,generate,stream,cancel,discover,test,stream_probe,trace,trace_path,activate_provider}` |
| Source monitor | **11** | `source_*` |
| Masks / matte staging | **7 + 5** | `mask_{segment_frame,refine_matte,track_sequence,invalidate_range,…}`, `matte_stage_{begin,append,finish,abort}`, `matte_preview_sync` |
| Captions / clipping | **7 + 6** | `captions_*`, `clipping_*` |
| Project I/O / persistence | **7** | `project_{save,load,hydrate,…}`, `new_project` |
| Export | **6** | `export_{start,status,cancel,clear,save,…}` |
| Cache / resource / perf | **5 + 4** | `cache_{stats,clear,set_capacity,invalidate,tier}`, `resource_telemetry_*`, `perf_*` |
| Keyframes / effects / clipboard | **4 + 3 + 3** | `keyframe_{add,update,remove,move}`, `effect_{copy,copy_all,paste}`, `clipboard_{copy,paste,cut}` |
| Ingest / media | **4 + 4** | `ingest_blob_{start,chunk,abort,finish}`, `media_*` |
| Snap / track / batch | **3 + 3 + 3** | `snap_{begin,evaluate,end}`, `track_*`, `batch_{begin,end,cancel}` |
| Core / dispatch / undo | singles | `ping`, `versions`, `dispatch`, `undo`, `redo`, `store`, `transaction`, `drop`, `import`, `pick`, `shape`, `timeline`, `extract`, `evaluate`, `clock_*` (2) |

**Off-shell contract:** every command resolves `null` / `false` — never an error — when `invoke` is
unavailable (web build, unit tests), so the browser path stays in charge.

> Re-derivation: use the gate recount (`node verify/bridge-wiring-gate.mjs --recount`) or read
> `app.rs:15-407`. `lib.rs` no longer defines commands.

---

## 🧾 Feature Inventory

| Domain | Implemented (in code) | Partial / Guarded |
|---|---|---|
| **Timeline** | Paired video/audio/text/caption tracks, clips with `display`+`trim`+`transform`, link groups, ripple delete with plan scoping, magnetic snap, markers, 8 editing tools | Slip/Slide/Rolling/Razor/RateStretch behind guards; `timeline.tsx` frozen by contract |
| **Effects** | 122 video effects with `executionProfile`, 46 audio effects, per-clip `appliedEffects`, mask-aware application, keyframable params | GPU fallback chains; some Film Impact FX are parameter shells |
| **Transitions** | 67 registered video transitions, 112 adopted catalogue entries, placement `IN\|OUT\|BETWEEN`, handle clamping, 121 CPU-implemented kinds | GLSL library removed; the export gate blocks unverified kinds |
| **Text / Captions** | text + caption clips, 140 font definitions / 997 font records, word-level SRT/VTT, canonical schema 21/21 | Bulk animations partially wired |
| **Colour** | Lumetri modules, global grading + preflight, 4 scopes | No genuine ungraded compare half on the native path |
| **Keyframes / Masks** | `keyframesByClip`, 39 easing preset ids exposed from Rust, frozen property ids, oval/rect/custom masks, SAM2 matte intelligence | Bulk track commands; revert via `cancelBatch(restore)` |
| **Media / Audio** | Native probe, transactional import, SHA-256 identity, thumbnails, 43-kind rack (35 live-safe), native audio session | `pick_media` gated by native opt-in |
| **Rotoscope** | MediaPipe Selfie Segmentation worker + IndexedDB matte store, fully client-side | Real-time tracking partially native (`octavius_mask_track*`) |
| **Preview** | 8 ms clock, FrameCache, SnapshotCache gated by render relevance, newest-wins ring, channel delivery, governor | Native preview default is on; GATE 2 parity proof unrecorded |
| **Agent X** | 187 capabilities / 184 tools / 17 profiles / 31 families / 11 run states, approval cards, vault-authoritative activation | Browser tools only in 2 profiles |
| **Browser agent** | Owned Chromium, typed perceive/act, trust-tagged PageModel, ownership lockout, research sessions | Stale WebView2 vocabulary in `browser/` |
| **Version control** | Content-addressed snapshots, unique-MCA merge, 17 adapters, gate, crash tests, recovery | Shell switch off; candidate pipeline not wired into shell |
| **Interchange** | classify → bake groups → pruned snapshot → bake → package, 41 tests | OMF/AAF/EDL placeholders; bake has a synthetic transparent fallback |
| **Captions** | 16-step pipeline, job API + WebSocket progress, native `octavius-captions` crate | Step 11 deliberately no-op; steps 8/9 interleaved; hinglish skips guards |
| **Project I/O** | Bare JSON + legacy envelope, loud shape mismatch, atomic write, autosave/recovery | Save As / Save a Copy / Save as Template placeholders |

---

## 🧰 Tech Stack (pinned)

| Layer | Dependency | Version |
|---|---|---|
| **Web** | `next` / `react` | `^16.0.7` / `^19.0.0` |
| | `remotion` + 8 `@remotion/*` | `4.0.448` exact |
| | `ai` / `@ai-sdk/react` / `@ai-sdk/openai-compatible` | `^7.0.83` / `^4.0.86` / `^3.0.39` |
| | `tailwindcss` / `@tailwindcss/postcss` | `^4` |
| | `zustand` / `zod` / `framer-motion` | `^5.0.14` / `^3.25.3` / `^12.4.0` |
| | `@octavius/connector` | **`link:../../connector`** |
| | `typescript` / `tsx` / `@biomejs/biome` | `^5` / `^4.20.3` / `1.9.4` |
| | `@mediapipe/tasks-vision` / `jszip` | `0.10.18` / `^3.10.1` |
| **Engine (Rust)** | `serde` / `serde_json` / `uuid` / `thiserror` / `anyhow` / `parking_lot` | `1` / `1` / `1` / `1` / `1` / `0.12` |
| | `cpal` | `=0.16.0`, patched to `rust/vendor/cpal` |
| **Export (Rust)** | `wgpu` (resolved) / `symphonia` / `rubato` / `tokio` / `axum` | `0.19.4` / `0.5` / `0.14` / `1` / `0.7` |
| | `gstreamer` + `gstreamer-app` + `gstreamer-video` | `0.25` |
| | `ab_glyph` / `rustybuzz` / `ttf-parser` / `mp4` | `0.2` / `0.20` / `0.25` / `0.14` |
| **Shell (Rust)** | `tauri` / `tauri-plugin-{dialog,fs}` | `2` (`protocol-asset`) / `2` / `2` |
| | `keyring` / `zeroize` / `reqwest` | `3 windows-native` / `1` / `0.12` |
| **Browser** | Chromium for Testing | `157.0.8090.0` (pinned + SHA-256, build-failing gate) |
| **Connector** | `typescript` / `tsx` | `^5.9.3` / `^4.23.13` |
| **Caption backend** | 19 packages (whisperx, faster-whisper, groq, sentence-transformers, fastapi, …) | lower bounds only, no `==` pins |
| **Caption frontend** | `next` / `react` / `tailwindcss` / `zustand` | `^16.0.7` / `^19.0.0` / `^4` / `^5.0.14` |

> **Root files:** a tracked but **empty** `Cargo.toml` (0 bytes) and a tracked `package.json` with pnpm
> pass-through scripts both exist. Workspaces are per-subtree (`rust/engine`, `rust/export`,
> `apps/desktop/src-tauri`) with independent `Cargo.lock` files. **Two** toolchain pins exist: root
> `rust-toolchain.toml` (stable + rustfmt/clippy + win64-msvc target) and `rust/export/rust-toolchain.toml`
> (stable only).

---

## 🚀 Installation & Running

> **Package manager:** `pnpm`. Do **not** run `npm install` inside `apps/editor-ui` — it creates a
> conflicting `package-lock.json` next to `pnpm-lock.yaml`.

```bash
# 0) Clone
git clone https://github.com/samm329-ui/Octavius_Studio_Native.git
cd Octavius_Studio_Native

# 1) Web editor - http://localhost:3000 (Next default; see port note below)
cd apps/editor-ui
pnpm install
pnpm dev              # webpack (scripts/dev-stable.js) - crash-restarting supervisor
pnpm dev:turbo        # or turbopack
pnpm build            # tsc -p ../../connector/tsconfig.json && next build
pnpm typecheck
bash -c 'pnpm test'   # 383 suites; needs a bash-like shell for the glob

# 2) Desktop shell - Tauri 2
cd ../desktop
pnpm dev:web          # terminal 1 - editor dev server
pnpm dev              # terminal 2 - tauri dev (scripts/dev.mjs)
cd src-tauri
cargo check
cargo test            # incl. tests/smoke_startup.rs

# 3) Native engine
cd ../../rust/engine
cargo check
cargo test --workspace --no-fail-fast   # 2917 tests

# 4) Frozen export runtime
cd ../export
cargo test            # needs ffmpeg/ffprobe for the bake suite

# 5) Connector
cd ../../connector
npm install && npm run build && npm test    # 6 suites / 41 cases

# 6) AI captions - Python 3.10+, FFmpeg, GROQ_API_KEY
cd ../power-word-detection
pip install -r requirements.txt
cp .env.template .env
python -m uvicorn backend.main:app --reload --port 8000
cd frontend && pnpm install && pnpm dev
```

**Ports:** web `3000` by default · `devUrl` in `tauri.conf.json` expects `3001` · caption backend `8000` ·
legacy export WS `9876` / HTTP `9877` · connector zip from the same origin.

**Browser runtime:** Chromium 157 lives at `apps/desktop/src-tauri/browser-runtime/`. ⚠️ **Only
`manifest.json` and `README.txt` are committed**; a fresh clone has no browser binary until you populate
it. `build.rs` fails the build if the staged manifest or FFmpeg is incomplete. There is no
`fetch-chromium.mjs` any more.

**GStreamer:** the release script and bundle require a GStreamer runtime (`GSTREAMER_ROOT_X86_64`);
`cargo-gst-runner.ps1` in `tools/` makes it loadable for a dev `cargo run` on Windows.

---

## 🛡️ Verification & Guards

### The tripwire — **currently PASSING** ✅

```bash
node verify/bridge-wiring-gate.mjs --recount
```

```
bridge-wiring gate — ledger §10.5 / App. F.6 / GATE 1.1
-----------------------------------------------------
EditorCommand variants      : 121
Tauri commands defined      : 274
Tauri commands registered   : 274
UI bridge callers           : 237
Allow-listed wired surfaces : 211
-----------------------------------------------------

OK (recount)
```

`verify/bridge-wiring-gate.mjs` (525 lines) enforces six rules in `run()` (`:352-479`):

1. Every `octavius_*` invocation from the web UI must be allow-listed (`:377-408`).
2. Allow-list entries must name registered commands (`:427-436`) and must not be stale (`:427-436`).
3. Tauri core plugin commands `plugin:<plugin>|<command>` are allow-listable but never "registered"
   (`CORE_PLUGIN_RE` `:199`; `:379-389`).
4. An entry no UI file references is stale (`:440-453`).
5. Every entry must be provable: non-blank `reason`, non-blank `ledger` anchor, and a contract test that
   exists, matches `*.test.*|*.spec.*`, stays inside the repo, and quotes the surface as a literal after
   comment stripping (`checkEntryProvability` `:291-335`).
6. `--recount` recomputes all headline counts (`:471-477`).

> A gate that has never failed is not a gate — `bridge-wiring-gate.test.mjs` (726 lines) runs **30
> `check()` cases, 21 of them negative** (assert non-zero exit), proving the tripwire fires, before the
> real gate runs in CI.

### Other guards ✅

| Check | Command | Guards |
|---|---|---|
| Bridge wiring | `node verify/bridge-wiring-gate.mjs` | Every UI `invoke` / `plugin:` / `octavius://` reaches a registered command + allow-list entry |
| Bridge negative | `node verify/bridge-wiring-gate.test.mjs` | 30 cases (21 negative) proving the tripwire fires |
| Upload facade | `node verify/upload-store-facade-gate.mjs` | Lock 1 — one dispatch path for `upload-store.ts` (**PASS**) |
| Production CSP | `node verify/production-csp-gate.mjs` (+5-case test) | `tauri.prod.conf.json` CSP contract vs base config |
| Instruction files | `node verify/historical-instruction-guard.mjs` (+7 assertions) | Bans directive patterns in active agent-instruction files |
| Timeline parity | `node --import tsx verify/timeline-parity.mjs` | Executes an 18-command script through TS and Rust (`octavius-app --example parity_runner`) at 8 frame rates |
| Vendored deps | `node scripts/ci/vendored-deps-gate.mjs` (+`--self-test`) | No retired Transit/craft-docpath members, cpal fork byte-identical, patch tables, attribution records |
| Windows release | `scripts/ci/windows-release-gate.ps1` | Orchestrates the gates above plus cargo tests for core/media/format/vcs/app, export crates, shell suites |
| Lock 6 policy | `cargo test -p octavius-app preview_default` | Native preview policy guards (5 tests) |
| Startup smoke | `cargo test -p octavius-tauri-shell --test smoke_startup` | Shell boots and probes |
| Canonical parity | `.github/workflows/canonical-parity.yml` | 3 jobs: `rust-parity`, `transition-parity`, `perf-budget` (≤500 ms) |

### CI workflows (4)

| Workflow | Trigger | Jobs |
|---|---|---|
| `bridge-wiring-gate.yml` | bare `on: push, pull_request`, **no path filter** (deliberate) | 1 job: negative tests → instruction guard → gate |
| `canonical-parity.yml` | Path-filtered to schema, evaluation/GPU/render-graph sources | `rust-parity`, `transition-parity`, `perf-budget` |
| `engine-workspace-gate.yml` | push/PR | `vendored-deps-gate`, `workspace-metadata` (`cargo metadata --locked` for engine + shell; no retired crates in the tree), `editor-typecheck` |
| `windows-release-gate.yml` | push/PR, windows-latest | `pnpm install --frozen-lockfile` then `scripts/ci/windows-release-gate.ps1` |

### Verification results

The full Rust and TS suites were **not re-run in this revision**. The last recorded suite numbers in the
previous README are a **historical baseline** from an older commit and are stale by 5,488 commits; they
are deliberately omitted rather than presented as current. What *was* executed in this revision is listed
in the [Audit Report](#-audit-report-evidence-and-limits). A green suite is not evidence of production
integration, and no build was run here.

---

## ⚠️ Known Drift (Do Not Trust)

Verified defects, contradictions and stale claims. A README that hides them is worse than no README.

### Live defects and contradictions

| # | Issue | Evidence |
|---|---|---|
| 1 | **The shell's built-in VCS is compiled in but disabled** (`VCS_ENABLED = false`), and its own doc block claims the opposite ("D-27: enabled across release and test builds"). 34 VCS commands are registered but error out through `ensure_vcs_engine`. | `state/core.rs:36-44,628-666` |
| 2 | **The candidate-project pipeline is library-only** — no shell caller of `save_candidate_version` / `write_candidate`; the shell uses plain `save_version` on a live clone. | `octavius-vcs/src/lib.rs`; shell grep |
| 3 | **`devUrl` mismatch** — `tauri.conf.json` expects `http://localhost:3001`, but no committed dev script sets a port, so Next starts on 3000. | `tauri.conf.json:7`; `scripts/dev-stable.js` |
| 4 | **Dead protocol vocabulary** — `octavius://preview-frame` has no emit site; `Stage::Queued` is never emitted; protocol `JobState` does not match the runtime `Stage` set. | `preview_identity.rs:100-103`; `events.rs:12`; `messages.rs:403` |
| 5 | **Duplicate `validate_snapshot`** with two different `ValidationResult` types in `snapshot/` and `preflight/`; two authorities can drift. | `snapshot/src/validate.rs:111`, `preflight/src/validator.rs:45` |
| 6 | **Transition comments contradict the code** — "degrade loudly and continue" vs a fail-closed export gate; catalog header says "69 kinds" while the table has 133. | `runtime/src/pipeline.rs:11-14`; `types/transitions.rs:493-495`; `types/animation.rs:37-47`; `transition_catalog.rs:15-17` |
| 7 | **Transition authorities disagree** — 133 known / 155 raw→133 unique verified / 48 GPU / 121 CPU / 97 CPU-only / 67 TS / 112 adopted / 57 defaults / 64 family entries. `VERIFIED_TRANSITION_KINDS` contains **22 duplicates**. | See the transition table above |
| 8 | **`transition_parity_native.rs` is never compiled** — it sits at the `tests` package root with no `[[test]]` entry; its 3 tests are dead. | `rust/export/tests/transition_parity_native.rs` |
| 9 | **`curves-wasm` is an in-workspace orphan** — no workspace crate depends on it (it is consumed by the editor build). | `rust/export/crates/curves-wasm` |
| 10 | **`VideoEncoderBackend` has zero implementations** in the workspace; the encoder crate is a seam plus an in-memory frame store, and FFmpeg in the muxer does the real encoding. | `encoder/src/backend.rs:208` |
| 11 | **`craft-media` and `craft-audio` declare `#[path = "../tests/main.rs"] mod integration;` but no `tests/` directory exists on disk**, so that module cannot compile as checked out. | `craft-media/src/lib.rs:60-62`, `craft-audio/src/lib.rs:895-897` |
| 12 | **Provenance contradiction** — the engine workspace comment calls craft-*/soundcraft/rnnoise "Octavius-owned (MIT)", while their own NOTICE files say ArtCraft Team / MIT OR Apache-2.0 and rnnoise is BSD-3-Clause. | `rust/engine/Cargo.toml:11-15` vs `NOTICE` files |
| 13 | **Phantom command names** — `SET_PANEL` and `SET_MARKERS` sit in `HARMLESS_DECLINE_TYPES` and the preview-mode allowlist but exist in neither the TS union nor the reducer. | `dispatch-facade.ts:80-89`; `preview-mode.ts:16-17` |
| 14 | **Stale tool-count comments** — "162 registry tools / 45 reachable / 117 stripped" while the registry has 184. | `tool-catalog.ts:5`; `tool-profiles.ts:15` |
| 15 | **Dead TODO** — "GATE 8: web_search missing" is unreachable in practice because `web_search` exists. | `capability-planner.ts:633-652` |
| 16 | **Three text/font authorities** — `FONT_DEFINITIONS` 140, `FONTS` 997 and an engine `FontData` type; also unused `vitest` and retained Remotion packages after the Remotion player removal (4 imports remain). | `font-definitions.ts:42`; `fonts/index.ts:19-26`; `package.json` |
| 17 | **Three `gcd_u32` copies** in the export workspace. | `protocol/src/snapshot.rs:104`, `messages.rs:169`, `encoder/src/lib.rs:189` |
| 18. | **Two decode stacks, one selected per runtime** — the GStreamer provider is fully implemented (3,421 lines) but the export path always routes non-images to the streaming provider; the desktop preview references GStreamer. | `asset_store.rs:276-292`; `media_providers/slots.rs:134` |
| 19 | **116 commands are `#[cfg(not(test))]` inside `generate_handler!`**, so test builds register 158 of 274. | `app.rs` |
| 20 | **206 `unsafe` blocks** in the shell, concentrated in Win32 FFI. | measured |
| 21 | **Stale WebView2/CEF vocabulary** in `browser/` — 156 of 345 mentions live there although the transport is reparented Chromium + CDP. | `browser/*` |
| 22 | **Corrupted doc comments** — widespread mojibake and at least one truncated sentence. | e.g. `state/core.rs:11`, `preview_loop.rs:17-24` |
| 23 | **`native/cef-host/` is an empty skeleton** (0 tracked files) while `.gitignore` still reserves its CMake/MSVC output paths. | `git ls-files native`; `.gitignore` |
| 24 | **`docs/release/README.txt` referenced by the release script does not exist** (the copy is `Test-Path`-guarded and silently skipped). | `packaging/scripts/build-release.ps1` |
| 25 | **No root `LICENSE` is tracked**, though both workspaces declare MIT and vendored trees carry their own licences. | `git ls-files` |
| 26 | **GATE 2 parity proof not recorded** — native preview is the only renderer but `PROOF_RECORDED = false`. | `preview_default.rs:86-94` |
| 27 | **`vcs_cli` hardcodes a developer project path/id** — a dev tool, not shippable behaviour. | `octavius-vcs/src/bin/vcs_cli.rs:17-18` |

### Stale claims corrected in this rewrite

| Old claim | Reality at `b4e0e5af2` |
|---|---|
| 9,417 commits / 6,559 tracked files | **14,905 / 8,177** |
| Bridge-wiring gate FAILS with 56 problems | **PASSES** (121 / 274 / 274 / 237 / 211) |
| 12 engine crates | **15 workspace members** |
| 18 export crates + tests | **19 members** (18 crates + tests) |
| 112 Rust / 89 TS command variants | **121 Rust / 95 TS** |
| 54 `AppState` fields | **74** |
| 249 Tauri commands | **274** |
| 16 emitted event names | **20 distinct names, 19 live** |
| 280 editor test files | **383** |
| 15 API route handlers | **0** |
| Agent run states 10 | **11** |
| 124 font definitions | **140** (997 font records unchanged) |
| 69 transition default uniform kinds | **57** |
| `parity-verified.ts` gates 68 kinds | The file **does not exist** |
| 2 CI workflows | **4** |
| `native/cef-host` = gated C++17 C ABI, 1,617-line implementation | **Empty skeleton, 0 files** |
| dev server `http://localhost:3000` and that is the shell's URL | Editor dev server defaults to 3000, but `devUrl` is **3001** |
| `ZOOM_MAX = 1` | **100** |
| Bridge = 35 files | **36** |
| Ratchet 19 files / 37 sites | **17 files / 30 sites** |
| Connector 38 test cases | **41** |
| Browser-wiring tests "30 negative" | **21 negative of 30 total cases** |
| 3 pages + 15 API handlers | **4 pages, 0 API handlers** |
| `Project` 25 fields | **27** (25 required + 2 optional) |

---

## 🔢 Repo Facts

| Fact | Value | How verified |
|---|---|---|
| Commits | **14,905** | `git rev-list --count HEAD` |
| Tracked files | **8,177** | `git ls-files` |
| Tracked text lines | **3,395,819** physical | per-file `@(Get-Content).Count` |
| HEAD | `b4e0e5af28bc92612cbca2608c2f592146689042` (2026-12-22) | `git log -1` |
| Rust | **665,348 lines / 1,764 files** | measured |
| Tauri commands | **274 defined / 274 registered** | `app.rs:15-407`, gate recount |
| EditorCommand variants | **121 Rust / 95 TS / 121 gate-counted** | `commands.rs:94-732`, `commands.ts:10-240` |
| `AppState` fields | **74** | `state/core.rs:53-410` |
| UI bridge callers | **237** | gate recount |
| Allow-listed surfaces | **211** | gate recount |
| Agent X | 187 capabilities · 184 tools · 31 families · 17 profiles · 11 run states | module imports |
| Browser commands | **38** `octavius_browser_*` | `app.rs` |
| Browser protocol | `PROTOCOL_VERSION = "1.2"`, in-process command enum | `browser/protocol.rs:11` |
| Tauri events | **20 names / 19 live** | grep over `src/` |
| Editor UI | 383 test files · 4 pages · 0 API routes | filesystem |
| Effects / transitions / audio FX | **122 / 67 (+112 adopted) / 46** | module imports |
| Fonts | 140 definitions · 997 records | module imports |
| Rust workspaces | 3, plus empty tracked root `Cargo.toml` | manifests |
| Rust workspace members | 15 engine + 19 export + shell package (+ excluded bootstrap) | manifests |
| Rust lines | engine 299,447 · export 235,904 · shell src 103,683 | measured |
| Engine tests | **2,917 `#[test]`** | measured |
| Export tests | **2,209 `#[test]` + 167 `#[tokio::test]`** | measured |
| Shell tests | **1,403 `#[test]`** | measured |
| Canonical fixtures / goldens | **21 / 21** | filesystem |
| CI workflows | 4 | `.github/workflows/` |
| Chromium | 157.0.8090.0 (pinned + SHA-256) | `browser-runtime/manifest.json`, `build.rs` |
| VCS shell switch | `VCS_ENABLED = false` | `state/core.rs:44` |
| Bridge-wiring gate | **PASS** | executed this revision |

---

## 📚 Document Index

| Document / directory | What it is |
|---|---|
| `docs/engineering-control/` | Coordination state: master context, current state, roadmap, decision register, active work register, blockers |
| `docs/architecture-replacement-audit/` | Architecture replacement audits and execution evidence |
| `docs/quality-audit/` | Quality audit records |
| `docs/build-performance-audit/` | Build-performance audit records |
| `docs/20_SUBSYSTEM_SPECS/` | Subsystem specifications (native core, browser agent, …) |
| `docs/40_ARCHITECTURE_SURVEYS/` | Architecture surveys and implementation plans |
| `docs/30_PREVIEW_PERFORMANCE/` | Preview correctness spec and tracker |
| `docs/60_RELEASE/` | Release notes and cutover records |
| `docs/80_GOAL_ALIGNMENT/` | Goal-alignment audit for the native-only product |
| `specs/canonical-text-schema/` | 21 fixtures + 21 goldens, feature registry, field inventory, perf budgets |
| `rust/engine/docs/native/` | Generated crate inventories + `CHECKPOINTS/cycle-NN.md` |
| `verify/` | Gates, parity harnesses and live CDP scripts |

`docs/release/README.txt` (referenced by the release script) does **not** exist; the copy step is
conditional and silently skipped.

---

## 📋 Audit Report — Evidence and Limits

Per the engineering standard, the eight required reporting items:

1. **What changed:** `Readme.md` — full rewrite from source at `b4e0e5af2`; stale counts, removed code,
   wrong ownership and gate status corrected; new sections for the layer model, decoder/provider
   inventory, audio chain, export runtime status and a re-derived drift list; all diagrams rebuilt in
   Mermaid from current facts.
2. **Why:** the previous document was pinned at `8e384f78f`, 5,488 commits behind, mixed historical
   baselines with current claims, described removed code as live (e.g. the C++ CEF host) and reported a
   gate as failing when it now passes.
3. **Which files:** `Readme.md` only. No source, manifest, lockfile or configuration was modified.
4. **Architecture rules affected:** documentation only. Fail-closed reporting was preserved: claims
   were downgraded or dropped where evidence was absent, and every contradictory count is listed rather
   than averaged.
5. **Tests executed:** read-only source inspection plus five subtree audits; `git rev-list --count HEAD`;
   `git ls-files`; per-file physical line counts; `node verify/bridge-wiring-gate.mjs --recount` (PASS);
   `node verify/upload-store-facade-gate.mjs` (PASS); independent recounts of engine `#[test]`
   occurrences and key registry constants. **No cargo build or test suite was executed in this
   revision.**
6. **Exact results:** 14,905 commits / 8,177 files / 3,395,819 text lines / 665,348 Rust lines; gate PASS
   (121 / 274 / 274 / 237 / 211); facade gate PASS; 2,917 engine tests; 15 engine + 19 export members;
   AppState 74; Agent X 187 / 184 / 31 / 17 / 11.
7. **Known limitations:** no literal line-by-line read of all 3.4M tracked lines; full Rust and TS
   suites were not re-run; historical test numbers are omitted as stale; several code-level defects
   above are recorded, not fixed (out of scope for a README task); some numbers are the audits' physical
   counts including a handful of untracked example files, which is why file counts can differ by 1–3
   from `git ls-files`.
8. **Remaining work:** reconcile the stale transition comments and the duplicated `VERIFIED_TRANSITION_KINDS`;
   compile or delete `transition_parity_native.rs`; resolve the duplicate `validate_snapshot`; fix the
   `devUrl` port mismatch; decide the VCS shell switch and wire `save_candidate_version`; correct the
   workspace provenance comment; provide or remove the missing craft-* test module path; decide the
   `curves-wasm` and encoder-backend status; clean phantom command names and stale tool counts; perform
   the GATE 2 parity proof; independently re-audit any future claim of "integrated" or "crash-safe".

**Status matrix for the features described here:** engine core, preview pipeline, cursor isolation,
transition evaluation, connector and caption pipeline are *Implemented* with *Unit/Contract/Integration*
tests; the VCS library adds *Independently audited* crash and fault-injection suites; VCS shell
integration, GATE 2 parity and the transition-authority reconciliation are *Deferred*; OMF/AAF/EDL
interchange, a native ungraded compare, and a real encoder backend are *Not implemented*.

---

# 🧱 Part II — Code-First Deep Dive

> This part keeps the detailed, source-derived contracts of the original document, updated to the
> current tree. Where a file no longer exists, it is named as removed rather than described as live.

## II.1 High-level architecture

Read the [system architecture diagram](#-system-architecture): the React UI in the Tauri webview owns
presentation and input; `rust/engine` owns project state, undo, persistence and VCS; `rust/export` owns
pixel truth; the shell owns secrets, native presentation, file ingest and the export client. The export
snapshot (`SNAPSHOT_VERSION = 2`) is the narrow waist between them, and the ORPV v2 frame channel is the
narrow waist between Rust rendering and the webview monitor.

## II.2 File and folder dependency graph

```mermaid
flowchart LR
    VE["data/video-effects/ 12 category modules"] --> ECP["panels/effect-controls-panel.tsx"]
    AE["data/audio-effects/ 7 category modules"] --> ECP
    VT["data/video-transitions/transitions-extended.ts 67 defs"] --> TRP["panels/transition-panel.tsx"]
    VT --> ET["panels/effects-tab/"]
    AD["data/adopted-transitions/ 112 entries"] --> TRP
    TP["transitions/params.ts typed bag -> uniforms"] --> SNAP["render/export/snapshot boundary"]
    TP --> UDEF["transitions/uniform-defaults.ts / 57 kinds"]
    ET --> TL["timeline/timeline.tsx"]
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
| `data/fonts/` (`index.ts`) | font definition types (997 records across 6+70+37+27+198+659) | font selector, subtitle typography, text inspector |
| `data/video-transitions/` + `data/adopted-transitions/` | `transitions/params.ts` | effects-tab, transition-panel, snapshot |
| `engine/engine-core/` (`index.ts`) | keyframe engine, transition overlap, trim logic | every panel, AI tools, snapshot writer |
| `transitions/uniform-defaults.ts` | removed GLSL family constants | snapshot `resolvedControls` defaults |
| native export client | canonical snapshot | `ner-runtime` in-process service, legacy WS |

## II.3 Panels, drawers, tabs

| Panel | Tabs / sections | Verified notes |
|---|---|---|
| Project (`panels/project-panel.tsx`) | Media \| Effects | search, grid/list, folders; create folder / adjustment layer / colour matte; media arrives via Import |
| Effects tab (`panels/effects-tab/`) | Effects \| Transitions \| Audio | collapsible categories; effect cards drag or double-click |
| Effect Controls (`panels/effect-controls-panel.tsx`) | per-effect card | bypass, reset, delete, reorder → rows → stopwatch → masks → audio graph |
| Transition (`panels/transition-panel.tsx`) | Transition \| Keyframes | outgoing→incoming header, duration, easing, controls, handle warnings |
| Keyframe (`panels/keyframe-panel.tsx`) | motion/adjustments/crop/audio/effects lanes | per-parameter lanes with a fixed gutter |
| Timeline (`timeline/timeline.tsx`) | header → track headers → ruler → clips → playhead | tools select/trackSelect/rippleEdit/razor/pen/rectangle/hand/text; context menu split/link/merge/speed |
| Scene (`scene/scene.tsx`, `native-preview-surface.tsx`) | surface → transport (0.5/1/2/4) → scale → guides | guides; SVG mask overlay on top |
| Control items (`control-item/basic-*.tsx`) | basic video/image/text/audio/caption/animations | `clip-compat.ts` gates per clip type |
| Menu drawers (`menu-item/*.tsx`) | videos, images, audios, sfx, texts, elements, captions, transitions, ai-voice, voice-over | stock/preset browsers; drop onto timeline or preview |
| Colour + scopes | five zones + 4 scope panels | `workspace: "edit" \| "color"` |
| Queues | render queue, subtitle review, timeline markers, source control | export stages preparing → loading-fonts → rendering-frames → rendering-audio → muxing-mp4 → done/error |

## II.4 Effects system

```ts
interface VideoEffectDef {
  id: string; kind: string; name: string;
  category: EffectCategory; description: string;
  controls: EffectControl[];
  buildFilter: (params) => { filter?: string; style?: Record<string, string|number> };
  executionProfile?: EffectExecutionProfile; // css | webgl | webglAdvanced | gpu
}
```

Apply path (Gaussian Blur as the example):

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

The registry holds 122 video effects across 12 category modules; 105 kinds are Rust-adopted and 23 are
GPU-capable. `enabled !== false` bypasses an effect without deleting it; `removeEffect` deletes.

## II.5 Transitions — params contract and placement

`params.ts` turns a project bag (`number | string | boolean`) into a numeric uniform bag: range values
verbatim except softness, select → option index, toggle → 1/0, colour → `<key>R/G/B` in 0..1, unknown
numeric keys pass through, strings are dropped. `STRUCTURAL_KEYS` (`params.ts:51`) never cross. The
softness band is applied once and mirrored with `octavius_core::transitions::SOFTNESS_BAND_SCALE`
(`params.ts:60-74`). `family-map.ts` maps 64 kind entries into families; `uniform-defaults.ts` has 57
kinds. Export is gated fail-closed by `export_transition_blockers` (see
[The Transition Contract](#-the-transition-contract)).

## II.6 Keyframing, easing curves, presets

- Rust `ner-curves` is authoritative: `solve_cubic_bezier` (`curves.rs:41`), derivative solver (`:98`),
  automatic and continuous handle alignment (`:171,215`), `evaluate_preset` (`easing.rs:22`),
  `sample_track` (`sampler.rs:57`), `segment_progress` (`:25`).
- Time is exact: `TICKS_PER_SECOND = 48_000` (`time.rs:72`), `RationalFrameRate` with 23.976 / 24 / 25 /
  29.97 / 30 / 59.94 / 60 (`time.rs:7-19`).
- `curves-wasm` exposes **39 preset ids** to the editor in TS catalogue order (`lib.rs:23`) through six
  `extern "C"` numeric-ABI exports, so the curve panel uses the same Rust math, not a mirror.
- Property ids are frozen (`effect.{effectInstanceId}.{paramPath}`) and dotted Lumetri paths survive the
  round trip; `use-keyframe-store.ts` is the hot read path.
- The TS side keeps `transitions/easing.ts` and the keyframe engine; physics families are parameter
  contracts plus a linear fallback until golden curves land.

## II.7 Masking system

`ner-mask-intel` is the shared logical mask/matte contract: `MaskAsset`, `CorrectionEvent`,
`MatteSettings`, `CombineMode`, `MatteFrame`/`MatteFormat`, `MaskRegistry`, `refine_frame`, staging and
a matte store (`lib.rs:48-95`, `MATTE_FILE_VERSION = 1`). Inference loads ONNX Runtime dynamically and
the SAM2 bundle loads five ONNX sessions (vision encoder, mask decoder, memory encoder, memory attention,
pointer), with encode/decode/memory functions in `sam2_engine.rs:72-250`. The TS side draws masks in an
SVG overlay (`mask-drawing-context`, `mask-editor`) and sends `ClipMasks` through the engine to the
export canonicalizer and the Rust kernel.

## II.8 Export snapshot v2

`ExportSnapshot` (`protocol/src/snapshot.rs:114`) is frozen at `SNAPSHOT_VERSION = 2` (`:13`): typed
keyframes are additive and do not bump it (`:7-12`). It carries tracks, clips (`ExportClip` `:196`),
time ranges, transforms, effects, transitions, keyframe tracks, fonts and global grading.
`ProjectState::from_snapshot` validates before constructing (`snapshot/src/project_state.rs:211-219`).
Canonical keys (`opacity/x/y/scaleX/scaleY/rotate/anchorX/Y/volume/crop*/blur/brightness/contrast/
saturation/timeRemap`), audio `{volume, fadeInMs, fadeOutMs, playbackRate, muted}`, crop fractions, masks
and effect params `effect.{id}.{param}` are the names both sides agree on. Formats mirror
`ner_muxer::profiles` with the rule "a menu never offers an illegal pair".

## II.9 Engine orchestration

The edit loop and the native path are described in [Data & Control Flow](#-data--control-flow) and
[The One Write Path](#-the-one-write-path--bridgedispatch-facadets). The browser render stack was
removed; the GLSL parity data survives only as fully resolved snapshot defaults. Rust's `Store` is the
single writer inside the shell, and the webview hydrates from `project-changed` envelopes or fence resync,
never the other way round.

## II.10 Rust ⇄ TypeScript ownership

| Concern | TypeScript owns | Rust owns | Boundary |
|---|---|---|---|
| Project state / undo | Optimistic preview only (no history in the shell) | `Project`, `MAX_DEPTH = 120`, VCS, undo | `EditorCommand` shape |
| Interactive preview | panels, surface mount | all pixels, scheduler, cache, sink | ORPV channel + `project-changed` |
| Pixel truth | none in the shipped path | evaluation + CPU/WGSL kernels | snapshot canonical names |
| Transition math | params bag, uniform defaults | catalog, export gate, kernel parity | `resolveUniformBag()` |
| Keyframe math | panel UI, TS engine | `ner-curves` presets/Bézier/time | 39 preset ids over wasm |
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

Large monoliths were decomposed behind 100 % compatibility facades: one small entry file re-exports
domain modules, and contract tests freeze public behaviour.

```mermaid
flowchart LR
    MONO["legacy monolith"] --> FACADE["small facade"]
    FACADE --> D1["domain module"]
    FACADE --> D2["domain module"]
    FACADE --> D3["domain module"]
    FACADE --> CT["contract tests + AST sentinels / zero semantic drift"]
    MONO2["engine-core.ts"] --> F2["engine-core/ types, factories, commands, reducer, store, index"]
    style FACADE fill:#e8f0fe,stroke:#1a73e8,color:#000
```

Examples that exist in the current tree: `data/fonts/` split into bundled, display, handwriting,
monospace, serif 2 parts and sans-serif 5 parts behind `fonts/index.ts`; `video-effects/` into 12
categories + registry + constants; `ai/capability-map/` into 5 domain modules + registry + types;
`engine/engine-core/` into 9 modules behind `index.ts`. Rust monoliths were split with test submodules
(`shaders/`, `typography_eval/`, `timeline_ops/`, `streaming/`, `rack/`, `scene/`, …).

Governance: the line-limit checker is VCS-scoped (max 400 / warn 320); a repo-wide splitter
(`tools/split_oversized_files.py`, default 500) and an AST oracle exist; documented large-file
exceptions remain outside VCS (e.g. `audio_session.rs` 11,329 lines).

---

<div align="center">

**Built for creators who want NLE-grade timeline, GPU effects, AI captions, and a grounded browser agent — without leaving the canvas. Tauri-native today, one authoritative project model underneath.**

<sub>Next.js · React · Rust · Tauri · wgpu · ffmpeg · GStreamer · Chromium · WhisperX</sub>

</div>






