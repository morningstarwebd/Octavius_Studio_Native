# 08 - Execution Graph and Ownership

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Model:** waves are internal checkpoints of one programme, not separate approval rounds. Parallel work is permitted only where file ownership is exclusive.

## 1. Ownership lanes

| Owner | Lane | Files it may edit | Files it must not edit |
|---|---|---|---|
| A | Command contract, bridge, id reconciliation | `octavius-core` command catalogue; `octavius-app/src/{dispatch,dispatch_fenced}.rs`; `bridge/{dispatch-facade,native-content-driver}.ts`; parity script | `engine-core/reducer.ts` (B owns it); render crates; audio |
| B | Timeline, time, mirror | `octavius-core/src/{temporal,time,timebase,time_convert,wire_time,timeline_ops,reducer/*,history}.rs`; `engine-core/reducer.ts` | shell; media registry; render |
| C | Rendering, capability | `rust/export/crates/{render-graph,evaluation,gpu,preflight,protocol}`; capability source + generated outputs | shell lifecycle; time module |
| D | Shell lifecycle, preview/export | `apps/desktop/src-tauri/src/{app.rs,process_lifecycle.rs,preview_loop,preview_render}`; `commands/export.rs` | core reducers; render semantics |
| E | Media, persistence, VCS | `octavius-{media,format,vcs}`; `octavius-app/src/{media_ops,persistence_ops}.rs`; `commands/{media,project,vcs}.rs`; `upload-store.ts`; `native-vcs-client.ts` | bridge dispatch; time module |
| F | Audio | `octavius-playback/src/audio_session.rs`; `rust/export/crates/audio` | everything else |
| G | Qualification and reporting | test files it owns for qualification; no production source | all production source |
| Orchestrator | Contracts, ledger, integration | none (review only) | all source |

One active owner per file. Shared boundary files (`snapshot`, `protocol`, receipt types) change only with the affected owner's review.

## 2. Waves

| Wave | Work items | Owner(s) | Upstream | Exit condition |
|---|---|---|---|---|
| **0 Baseline** | Pin HEAD and tree hashes; ownership declarations; interface freeze; record unresolved decisions | Orchestrator | - | Snapshot file with hashes and owners |
| **1 Editing + time** | CMD-01, CMD-02, TIME-01, TIME-02, HIST-01 | A (CMD), B (TIME/HIST) | Wave 0 | Split→mapping→delete→undo→redo→hydrate passes; 8-rate time matrix passes |
| **2 Lifecycle + media** | MEDIA-01, MEDIA-02, LIFE-01, LIFE-02, LIFE-03 | E (MEDIA/LIFE), D (runtime shutdown) | Wave 1 (ids), Wave 0 | Reopen round-trip; lease/GC tests; crash recovery scenario |
| **3 Rendering + export** | RENDER-01..04, COLOR-01, EXPORT-01 | C | Wave 1 (snapshot contract) | Golden corpus passes or explicit CPU-only; representative export matches oracle |
| **4 Playback + audio** | AUDIO-01, AUDIO-02 | F | Wave 1 | Block continuity; preview/export equivalence; drain/limiter justified |
| **5 Frontend + agent** | UI-01, AGENT-01 | A (bridge), B (mirror review) | Waves 1-2 | Parity gate expanded; agent/UI state equality |
| **6 Qualification** | PERF-01, QUAL-01, QUAL-02 | G (PERF measurements), D | Waves 1-5 | Release gates G-LIVE and G-RELEASE pass or are explicitly BLOCKED |

Parallelism: Wave 1 A and B can run together (disjoint files). C depends on Wave 1's frozen snapshot/receipt interfaces. D can start the shutdown-runtime tests during Wave 1. E depends on A's id contract. F depends on B's time contract.

## 3. Project lifecycle transition table

States: `Closed · Opening · Hydrating · ReadyClean · ReadyDirty · Saving · Recovering · Closing · Failed`.

| From | Command | To | Precondition |
|---|---|---|---|
| Closed | NewProject | Opening | No unsaved project |
| Closed | OpenProject | Opening | File exists and is readable |
| Closed | Recover | Recovering | Valid candidate |
| Opening | (load success) | Hydrating | Envelope/schema valid |
| Opening | (load failure) | Failed | Error recorded, current project untouched |
| Hydrating | (project + media reconciled) | ReadyClean or ReadyDirty | Hydration itself never sets dirty; dirty only if state differs from saved revision |
| ReadyClean | edit committed | ReadyDirty | Revision advanced |
| ReadyDirty | edit committed | ReadyDirty | - |
| ReadyClean / ReadyDirty | Save / SaveAs / SaveCopy | Saving | Path valid |
| Saving | durable write success, revision unchanged | ReadyClean | Saved revision = written revision |
| Saving | durable write success, revision advanced during save | ReadyDirty | Saved revision = written revision, not current |
| Saving | failure | ReadyDirty + error | No clean marking |
| ReadyClean / ReadyDirty | Close | Closing | Save or explicit discard |
| Closing | shutdown complete | Closed | Workers joined, recovery flushed |
| Closing | timeout | Failed | Visible diagnostic |
| Recovering | accept | ReadyDirty | Recovered state restored, project identity verified |
| Recovering | reject | ReadyClean or Closed | Candidate discarded |
| Failed | OpenProject / NewProject / Recover | Opening / Recovering | Previous project state preserved |

## 4. Integration ledger

Each wave records: contract version, interface assumptions, files owned, hash of the baseline it built against. An unexpected hash change invalidates that wave's baseline and stops it until reconciled (no silent overwrite of another owner's changes).
