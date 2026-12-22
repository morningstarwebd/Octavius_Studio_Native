# Unified Architecture

**Date:** 2026-12-22 · **Branch:** `production-readiness` · **HEAD:** `0402ce46d`
**Method:** reconstructed from source read directly in this session. Documentation (`analysis-output/`, `docs/unification/`, the Dec 22 implementation reports) is supporting evidence, not proof.
**Evidence classes:** VERIFIED (source read here) · REPORTED (Dec 22 implementation report, not independently re-run) · RUNTIME-VERIFIED (an executed test observed) · UNVERIFIED.

## 1. Layers as actually implemented

| # | Layer | Location | Responsibility | Status |
|---|---|---|---|---|
| 1 | Desktop runtime | `apps/desktop/src-tauri` | Tauri 2 shell, WebView2 host, lifecycle, IPC boundary | Implemented: `ExitRequested` handler `app.rs:709-711`, `preview_render.shutdown()` `:720,749`, recovery shutdown `:729`, `WorkerSupervisor` `process_lifecycle.rs:175+`. Live WebView2 launch **UNVERIFIED** (stalled at `HWND=0` in qualification). |
| 2 | Editor application | `apps/editor-ui` (Next.js/React/TS) | UI, commands, optimistic mirror, workflows | Implemented. TS suite reported 4,153/4,153 green; independent re-run pending. |
| 3 | Rust editing engine | `octavius-core`, `octavius-app` | Authoritative project state, reducers, dispatch, history | Implemented. `Store` + `dispatch_fenced.rs`; `id_mappings` reported added. |
| 4 | Time system | `octavius-core/src/{temporal,time,timebase,time_convert,wire_time}.rs` | Rational time, ticks, CFR/VFR mapping, uncertainty | Implemented: tick domains `temporal.rs:1-158`, `time_convert.rs` exists, `wire_time.rs` (this programme, 6 tests). |
| 5 | Media | `octavius-media`, `octavius-app/media_ops.rs` | Ingest, probe, blobs, leases, GC | `blob_registry.rs` exists (VERIFIED). `MediaAsset.duration` is seconds by producer convention (`media_ops.rs:408`, consumers `:550`). Leases/reclaim markers **REPORTED**, not independently exercised. |
| 6 | Playback / preview | `octavius-playback`, `preview_loop`, `preview_render` | Transport, clock, decode, frame delivery, compositor | Partial. Admission gate `delivery.rs:10-38,357` VERIFIED. 5 audio failures reported fixed; independent run pending. |
| 7 | Rendering / export | `rust/export/*` | Evaluation, render graph, GPU/CPU, encode, mux, validate | Implemented. Oracle test exists (`semantic_oracle_test.rs`). Capability/FP16 work: FP16 telemetry deferred (REPORTED). |
| 8 | Audio | `ner-audio`, `audio_session.rs` | Session prep, rack, automation, mixing, output | Partial: `ner-audio` 125/125 reported; live session semantics still being validated. |
| 9 | Persistence | `octavius-format`, `persistence_ops.rs`, `recovery.rs` | Serialization, envelope, journal, save/reopen | Implemented: `encode_project_file` → `encode_enveloped` (`lib.rs:133-135`); recovery API `recovery.rs:161-286`; session now created in `commands/project.rs` path (REPORTED). |
| 10 | Version control | `octavius-vcs` | Explicit snapshots/branches/restore | Implemented library; **disabled** in product (`VCS_ENABLED = false`, `state/core.rs:43-46`, `native-vcs-client.ts:29`). |

## 2. Component diagram (actual connections)

```mermaid
flowchart TB
  subgraph FE["Frontend - apps/editor-ui"]
    UI["React editor UI"]
    MIRROR["engineStore mirror<br/>engine-core/reducer.ts"]
    FACADE["dispatch-facade.ts"]
    DRIVER["native-content-driver.ts"]
    PERS["native-persistence-client.ts"]
    VCS["native-vcs-client.ts<br/>VCS_ENABLED=false"]
    UPLOAD["upload-store.ts"]
  end
  subgraph IPC["Tauri 2 IPC"]
    HANDLER["app.rs command registry"]
    EVENTS["native-event-bridge.ts"]
  end
  subgraph SHELL["apps/desktop/src-tauri"]
    STATE["AppState"]
    SUP["WorkerSupervisor<br/>process_lifecycle.rs"]
    PREV["PreviewRenderHolder / Service"]
    QUEUE["ExportQueue"]
    REC["RecoverySession<br/>(AppState.recovery_session)"]
  end
  subgraph ENGINE["octavius-app / octavius-core"]
    STORE["Store"]
    FENCED["dispatch_fenced.rs<br/>fence + receipts + id mappings"]
    CORE["reducers · history · temporal"]
    MEDIA["media_ops · persistence_ops"]
  end
  subgraph EXEC["rust/export"]
    SNAP["snapshot"]
    EVAL["evaluation"]
    GRAPH["render-graph"]
    GPU["gpu executor"]
    CPU["CPU timeline renderer"]
    RUNTIME["runtime pipeline / validate / muxer"]
  end
  subgraph PLAT["Platform"]
    FILES["project file + journal"]
    VCSDAG["octavius-vcs DAG"]
    CACHE["preview cache"]
    GST["GStreamer / FFmpeg / wgpu / WebView2"]
  end
  UI --> FACADE --> DRIVER --> HANDLER
  UI --> MIRROR
  MIRROR --> FACADE
  PERS --> HANDLER
  VCS --> HANDLER
  UPLOAD --> HANDLER
  HANDLER --> STATE
  HANDLER --> FENCED
  STATE --> STORE
  FENCED --> STORE
  STORE --> CORE
  STATE --> SUP
  STATE --> PREV
  STATE --> QUEUE
  STATE --> REC
  HANDLER --> MEDIA
  EVENTS --> DRIVER
  QUEUE --> RUNTIME
  PREV --> SNAP
  RUNTIME --> SNAP --> EVAL --> GRAPH
  GRAPH --> GPU
  GRAPH --> CPU
  RUNTIME --> FILES
  MEDIA --> FILES
  VCSDAG --> FILES
  REC --> FILES
  PREV --> CACHE
  PREV --> GST
  GPU --> GST
  QUEUE --> GST
```

## 3. State ownership

| State | Authoritative owner | Representation |
|---|---|---|
| Project document, timeline, history | Rust `Store` (`dispatch.rs`, `dispatch_fenced.rs`) | Authoritative |
| Editor mirror | TS `engineStore` (`reducer.ts`) | Synchronized projection + optimistic |
| Media panel | `upload-store.ts` | Projection (must not be a second inventory) |
| Runtime services, playback, preview, export job state | `AppState` | Authoritative runtime |
| Playback clock | `AudioSession` | Authoritative runtime |
| Export jobs | `ExportQueue` | Authoritative job state |
| Recovery | `RecoverySession` | Secondary persistence |
| Version history | `octavius-vcs` | Authoritative history (disabled in product) |
| LocalStorage autosave | browser storage | Secondary fallback |
| Panel/workspace layout | React context + storage | Presentation only |

## 4. Dependency direction (observed)

`UI → facade → driver → Tauri registry → Store/dispatch_fenced → octavius-core` and `ExportQueue/Preview → snapshot → evaluation → render-graph → gpu|cpu → runtime/muxer`. No circular Rust crate dependency was established. The shell calls execution services directly; the TS mirror is the only second reducer.

## 5. Classification summary

| Class | Subsystems |
|---|---|
| Implemented and runtime-verified (this host) | `octavius-core`/`octavius-app` suites (per report; independent re-run pending), `check_numerics.py` (54/54), `timeline-parity.mjs` (144/144 per report), `wire_time` (6/6, this programme) |
| Implemented, not runtime-verified | `LeasedBlobStore`, `WorkerSupervisor` integration path, `RecoverySession` lifecycle, capability executor probe, live preview/playback |
| Partially implemented | Audio continuity, FP16 tolerance telemetry, export content validation |
| Planned / missing | Clean-machine install, live WebView2 automation, proxy workflow, HDR |
| Known defective | 8 `octavius-tauri-shell` tests (§ failure report), GPU cold-start timing under parallel load |
