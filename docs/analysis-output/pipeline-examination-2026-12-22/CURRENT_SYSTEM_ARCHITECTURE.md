# Current System Architecture

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **Evidence:** source read in this session unless marked `[package]` (from `analysis-output/forensic-2026-12-21/`, captured at `e0e39ab8d` and reconciled at `4f826cbe9`).

All diagrams describe the **current implementation**, not a target.

## 1. Layers as actually implemented

| Layer | Location | Actual responsibility | Evidence |
|---|---|---|---|
| Product / content | `apps/editor-ui` (Next.js/React) | Timeline, media panel, preview UI, panels, captions, dialogs | `[package]` UI inventory + source |
| Frontend orchestration | `apps/editor-ui/src/features/editor/bridge`, `engine`, `store` | Command construction, optimistic mirror, native sync, media store | `dispatch-facade.ts:232-391`, `native-content-driver.ts:320-673`, `engine-core/reducer.ts:426`, `upload-store.ts:85` |
| Integration boundary | `apps/desktop/src-tauri/src/app.rs` | 275 registered commands via one macro, setup, window/exit events | `app.rs:13-15,458,655,658-724` |
| Backend orchestration | `apps/desktop/src-tauri/src` + `octavius-app` | Dispatch, state ownership, media, persistence, preview, export, VCS, lifecycle | `octavius-app/lib.rs:12-36`; `dispatch.rs`; `dispatch_fenced.rs:193` |
| Domain / execution | `octavius-core`, `octavius-media`, `octavius-playback`, `octavius-vcs`, `octavius-format`, `rust/export/*` | Project model, timeline ops, history, media registry, audio, VCS, format, evaluation, render graph, GPU/CPU, mux, runtime | `temporal.rs`, `audio_session.rs:1500-3300`, `pipeline.rs:173`, `validate.rs:70` |
| Storage / platform | Project file, preview cache, GStreamer/FFmpeg, wgpu, WebView2 | Durable data, decode/encode, GPU, webview | `store.rs:145-160`, `native_config.rs:40-42`, `delivery.rs` |

## 2. Diagram A - complete application architecture

```mermaid
flowchart TB
  subgraph FE["Frontend - apps/editor-ui"]
    UI["React components / panels"]
    ES["engineStore mirror<br/>engine-core/reducer.ts:426"]
    DF["dispatch-facade.ts<br/>createEditorDispatcher:232"]
    NCD["native-content-driver.ts<br/>createNativeContentRouter:320"]
    NPC["native-persistence-client.ts<br/>nativePersistenceClient:233"]
    NVC["native-vcs-client.ts<br/>VCS_ENABLED=false:29"]
    US["upload-store.ts:85"]
  end

  subgraph IPC["Integration boundary - Tauri 2"]
    TH["app.rs octavius_registered_commands!<br/>275 commands :13-15"]
    EV["event bridge<br/>native-event-bridge.ts:79-87"]
  end

  subgraph SHELL["Rust shell - apps/desktop/src-tauri"]
    AS["AppState<br/>72 fields"]
    PREV["preview_loop / preview_render<br/>PreviewRenderService:143"]
    EXP["commands/export.rs<br/>ExportQueue:584"]
    VCS["commands/vcs.rs"]
    MED["commands/media.rs"]
    PROJ["commands/project.rs"]
  end

  subgraph APP["octavius-app"]
    ST["Store - dispatch.rs"]
    FS["dispatch_fenced.rs<br/>dispatch_fenced:193"]
    MO["media_ops.rs"]
    PO["persistence_ops.rs"]
  end

  subgraph CORE["octavius-core"]
    RED["reducer"]
    HIS["history.rs"]
    TEM["temporal.rs / time.rs / wire_time.rs"]
  end

  subgraph EXEC["rust/export"]
    SNP["snapshot"]
    EVL["evaluation"]
    RG["render-graph/builder.rs"]
    GPU["gpu executor"]
    CPU["renderer/timeline"]
    RT["runtime pipeline.rs:173"]
    MUX["muxer / encoder / audio"]
  end

  subgraph PLAT["Platform / storage"]
    PF["Project file + recovery journal<br/>octavius-format"]
    VC["octavius-vcs"]
    PC["preview cache"]
    GS["GStreamer preview / FFmpeg export"]
    GPUH["wgpu / GPU"]
  end

  UI --> DF --> NCD --> TH
  UI --> ES
  ES --> DF
  NCD --> EV
  NPC --> TH
  NVC --> TH
  US --> TH
  TH --> AS
  TH --> PREV
  TH --> EXP
  TH --> VCS
  TH --> MED
  TH --> PROJ
  AS --> ST
  ST --> FS
  TH --> FS
  MED --> MO
  PROJ --> PO
  ST --> RED
  RED --> HIS
  RED --> TEM
  EXP --> RT
  PREV --> SNP
  RT --> SNP
  SNP --> EVL --> RG
  RG --> GPU
  RG --> CPU
  RT --> MUX
  PO --> PF
  VCS --> VC
  PREV --> PC
  PREV --> GS
  GPU --> GPUH
```

## 3. Diagram B - timeline edit sequence

```mermaid
sequenceDiagram
  participant U as User / React
  participant D as dispatch-facade.ts
  participant M as engineStore mirror
  participant N as native-content-driver.ts
  participant T as Tauri command
  participant S as Store / dispatch_fenced
  participant R as octavius-core reducer
  U->>D: dispatchEditorCommand(command) :391
  D->>M: apply local (optimistic)
  D->>N: mirrorCommandToNative :688
  N->>N: mailbox.enqueue :424
  N->>T: invoke octavius_dispatch_fenced
  T->>S: dispatch_fenced :193
  S->>R: reduce
  R-->>S: new Project + revision
  S-->>T: Receipt { outcome, revision }
  T-->>N: FencedDispatchResponse :92
  N-->>D: outcome
  alt committed
    D->>M: reconcile with native envelope/receipt
  else declined
    D->>M: rollback optimistic state
  end
```

Observed divergence risk: the receipt carries no minted clip ids (`[package]` TL-N01), so the mirror cannot reconcile ids that Rust minted differently (`clips.rs:409-412` vs `reducer.ts:866-882`).

## 4. Diagram C - playback sequence

```mermaid
sequenceDiagram
  participant U as UI transport
  participant T as Tauri command
  participant P as AppState.playback (AudioSession)
  participant V as PreviewRenderService
  participant E as evaluation + render graph
  participant G as GPU/CPU backend
  participant D as delivery.rs
  participant W as preview surface
  U->>T: play / seek
  T->>P: play_at / seek_ms (audio_session.rs:2579,2617)
  T->>V: enqueue_render :349
  V->>E: snapshot -> evaluation
  E->>G: render graph execute
  G-->>D: frame (rgba)
  D->>D: admission gate :326
  alt admitted
    D->>W: tap + publish
  else backpressured
    D->>D: release slot, newest-wins
  end
  P->>P: render_into(device_channels, frames) :3300
```

## 5. Diagram D - export sequence

```mermaid
sequenceDiagram
  participant U as Export UI
  participant Q as ExportQueue :584
  participant RT as run_export_job :173
  participant S as snapshot
  participant PF as preflight
  participant E as evaluation / render graph
  participant EN as encoder / muxer / audio
  participant VA as validate_export_output :70
  U->>Q: enqueue job
  Q->>RT: run
  RT->>S: build project snapshot
  S->>PF: capability validation
  PF-->>RT: ok / reject
  RT->>E: render frames
  E->>EN: encode + mux
  EN-->>VA: temp artifact
  VA->>VA: probe + decode one frame + duration/frame count
  VA-->>U: final output or loud error
```

## 6. Diagram E - state ownership

```mermaid
flowchart LR
  RS["Rust Store<br/>authoritative project state"] -->|envelope + receipt| TS["TS engineStore<br/>optimistic mirror"]
  RS -->|save| PF["Project file<br/>document of record"]
  RS -->|snapshot| RJ["Recovery journal"]
  RS -->|versions| VCS["VCS DAG"]
  AS["AppState<br/>72 fields"] --> RS
  AS --> PB["AudioSession<br/>playback state"]
  AS --> PC["Preview cache"]
  AS --> PQ["ExportQueue"]
  LS["LocalStorage autosave"] -.->|cross-launch fallback| TS
  UH["Undo history"] --> RS
```

## 7. Diagram F - resource lifecycle

```mermaid
flowchart TB
  SETUP["Tauri setup :458"] -->|creates| SV["preview services / store"]
  SETUP -->|binds| HOL["PreviewRenderHolder :155"]
  HOL --> SVC["PreviewRenderService :143"]
  SVC --> WK["bake/reader workers"]
  SVC --> CACHE["PreviewArtifactStore"]
  EXP["ExportQueue :584"] --> EJ["export workers"]
  PLAY["AudioSession :1500"] --> DEV["audio device callback"]
  EXIT["RunEvent::Exit :702-724"] -->|stops| PLAY
  EXIT -->|marks shutdown| GPU["ner_gpu::mark_shutdown"]
  EXIT -->|clears marker| DEC["decoder marker"]
  CLOSE["CloseRequested :660-683"] -->|detach| SURF["preview surface"]
  CLOSE -->|detach| FS["frame_stream"]
  SVC -.->|"shutdown() :189 has no shell caller [package]"| X["not joined"]
  EJ -.->|"no active-export cancel/join path established [package]"| X
```

## 8. Structural observations (source-level)

1. **The shell is an application, not just a boundary.** `AppState` holds 72 fields spanning playback, preview, export, persistence, VCS, media and decode policy; `octavius-app` has 25 modules.
2. **The TS mirror is a real second reducer** (`reducer.ts:426`) whose semantics must match Rust's by construction of the parity script.
3. **Preview and export share evaluation and the render graph** but have separate consumers, decoders and output paths (`delivery.rs` vs `pipeline.rs`).
4. **Lifecycle is split** between `CloseRequested` (surface/frame-stream detach) and `RunEvent::Exit` (playback stop, GPU shutdown, marker) with no single coordinator.
