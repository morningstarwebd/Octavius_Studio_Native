# Target Architecture

**Date:** 2026-12-22 · **Status:** PROPOSED (read-only examination; no implementation authorised)
**Constraint (mandatory decision 1):** Rust owns authoritative domain and project state; React/TypeScript own presentation and interaction.

## 1. Principle

The smallest architecture that gives every responsibility one owner, every boundary an explicit contract, and every async operation an identity and a lifecycle. It keeps the existing unification foundations - it does not rewrite them.

## 2. Target layering

```mermaid
flowchart TB
  subgraph L1["Layer 1 - Product / Content (React + TS)"]
    UI["Editor UI: timeline, media panel, preview, effects, captions"]
    PSTATE["Presentation state: panels, selection, drag, layout"]
  end
  subgraph L2["Layer 2 - Frontend orchestration (TS)"]
    CMD["Command construction + optimistic mirror"]
    RECON["Receipt reconciliation / rollback"]
  end
  subgraph L3["Layer 3 - Integration boundary (Tauri IPC)"]
    DTO["Typed DTOs, commands, events, revisions, errors"]
    JOBS["Job lifecycle: id, progress, cancel, completion"]
  end
  subgraph L4["Layer 4 - Backend orchestration (Rust)"]
    AUTH["Authoritative Store: project, timeline, history"]
    MEDIA["Media registry: Blob / Asset / Reference"]
    PERS["Persistence authority per purpose"]
    EXORCH["Execution orchestration: preview, export, VCS"]
  end
  subgraph L5["Layer 5 - Execution engines"]
    EVAL["Evaluation + render graph"]
    CPUGPU["CPU / GPU backends (oracle-qualified)"]
    DEC["Decoding (preview / export providers)"]
    AUD["Audio streaming rack"]
    ENC["Encode / mux / validate"]
  end
  subgraph L6["Layer 6 - Persistence / Platform"]
    FILE["Project file (versioned envelope)"]
    JOURNAL["Recovery journal"]
    VCS["VCS history"]
    CACHE["Preview cache"]
    OS["GStreamer / FFmpeg / wgpu / WebView2 / Windows"]
  end
  UI --> CMD --> DTO --> AUTH
  RECON --> CMD
  DTO --> JOBS --> EXORCH
  AUTH --> MEDIA --> PERS
  EXORCH --> EVAL --> CPUGPU
  EXORCH --> DEC
  EXORCH --> AUD
  EXORCH --> ENC
  PERS --> FILE
  PERS --> JOURNAL
  PERS --> VCS
  EXORCH --> CACHE
  CPUGPU --> OS
  DEC --> OS
```

## 3. One owner per responsibility

| Responsibility | Target owner | Today | Change |
|---|---|---|---|
| Presentation, interaction, layout | React/TS | Same | None |
| Optimistic editing mirror | TS, subordinate to Rust | Same, narrow gate | Expand the gate; reconcile ids |
| IPC contracts, revisions, errors | Integration boundary (typed) | Same | Add id mappings + job contracts |
| Project/timeline/history state | Rust `Store` | Same | Enforce (no TS domain duplicates) |
| Media identity and lifecycle | Rust registry (Blob/Asset/Reference) | Fragmented | Unify + delete/GC |
| Persistence of record | Rust `octavius-format` | Five mechanisms | Declare precedence |
| Version control | `octavius-vcs` behind one switch | Disabled surface | Enable-and-qualify or remove |
| Evaluation / render semantics | One evaluation + graph | Same | Oracle-qualified backends |
| GPU and CPU execution | Two backends of one semantic | Unqualified | Analytic fixtures; explicit routing |
| Decoding | One provider per path | Same | Keep |
| Audio execution | One streaming model | Preview/export differ | Share primitives |
| Playback | `AudioSession` + transport | Same | Lifecycle-joined |
| Export | `ExportQueue` → runtime | Same | Content-aware validation |
| Workers/resources | One shutdown coordinator | Split | Join and cancel |

## 4. Dependency direction (prohibited inversions)

Allowed: UI → frontend orchestration → integration boundary → Rust backend → execution engines → platform.
Prohibited: engines calling the UI; the TS mirror becoming a second domain authority; the shell defining render semantics; persistence writing representations the VCS does not understand.

## 5. Operation lifecycle

Every mutating operation follows the same conceptual lifecycle (synchronous for edits, job-based for long work):

1. **Request** - typed command with arguments.
2. **Validate** - shape, ranges, units at the boundary.
3. **Authorize / check revision** - expected `RevisionFence`.
4. **Execute** - Rust domain operation on the authoritative state.
5. **Commit or publish job state** - new revision + receipt, or job id with state.
6. **Return result/event** - receipt with minted id mappings, or progress events.
7. **Reconcile frontend state** - apply on commit, roll back on decline, resync on conflict.
8. **Release resources** - slots, frame references, workers, temp files.

## 6. Async job contract (playback, render, export, import, VCS)

Each job has: a stable **job id**; an **owner** (the service that created it); **state** (queued/running/succeeded/failed/cancelled); **progress**; a **cancellation** path that stops work and joins workers; a **completion** result delivered exactly once; and **cleanup** of every resource. The ExportQueue and PreviewRenderService adopt this contract; the shutdown coordinator cancels and joins all of them.

## 7. Communication architecture

Keep the hybrid, fix the defects in each mechanism (evidence in `STATE_OWNERSHIP_AND_IPC_CONTRACTS.md` §6):

- **Commands** for mutations - fenced, idempotent, with receipts.
- **Events** for progress/status - with explicit ordering and backpressure.
- **A bounded streaming channel** for preview frames - admission based on in-flight bytes with an explicit oversized policy.
- **No new shared-memory transport** without measurement showing the current one is the bottleneck.

## 8. What to keep, consolidate, replace, eliminate

**Keep:** Rust `Store` + fencing/receipts; one command registry; shared evaluation→graph for preview and export; GStreamer preview / FFmpeg export split; VCS library; audio DSP depth; adopted third-party components.

**Consolidate:** TS mirror (one gate); media inventories (one registry); persistence (one authority per purpose); transition/effect registries (one generated table); keyframe samplers (one core); VCS switches (one source); dispatch entries (one entry with operation classes).

**Replace:** presence-based export validation → specification-based; one-shot preview resampler → streaming; whole-buffer sequence export → streaming; unbounded AI responses → bounded.

**Eliminate (only after proof):** legacy `CpalSink` internals, dead caches already removed, uncalled `octavius_compute_scopes` (wire or remove), empty crate directories.

## 9. What this target does not do

It does not merge crates, does not replace Tauri, does not drop the TS mirror, and does not change the GPU/CPU split. It removes competing *authorities*, not working implementations.
