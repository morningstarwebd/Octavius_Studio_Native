# 02 - File-Level Audit

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Rule:** every path below was read or searched in this session unless marked `[package]` (evidence package). Line numbers must be refreshed before editing.

Columns: responsibility · state owned · defect/uncertainty · proposed change · can remain untouched?

| Area | Files / symbols | Responsibility | Defect or uncertainty | Proposed change | Untouched? |
|---|---|---|---|---|---|
| Core dispatch | `octavius-app/src/dispatch.rs` (`Store`, `undo:596`, `redo`, `end_batch:423-431`), `dispatch_fenced.rs` (`RevisionFence:24`, `ProjectEnvelope:31`, `TransactionReceipt:47`, `dispatch_fenced:193`, `undo_fenced:314`, `replace_project_lifecycle:356`) | Canonical mutation, fencing, receipts, history | Two entry paths must not carry separate semantics; receipt id-mapping integration not re-read here | One command descriptor drives both entries; receipt carries `IdMapping` | No |
| Core model | `octavius-core/src/model.rs`, `reducer/*` | Project document, timeline, transitions | Multiple invariants enforced in different places; nullable fields; track order | Invariant table (04 §command pipeline) enforced before commit | No |
| History | `octavius-core/src/history.rs:695-794` | Undo/redo entries | Five entry forms; limited exact inverses; snapshot-heavy `[package]` | Per-command history policy (04 §undo) | No |
| Time | `octavius-core/src/{temporal,time,timebase,time_convert,wire_time}.rs` | Time domains, rational conversion, uncertainty | Multiple source-time mappings; `wire_time` only covers the wire boundary | One `SourceTimeMap` consumed by editing, preview, export (04 §time) | No |
| Timeline ops | `octavius-core/src/{timeline_ops,reducer/trim,locks,ripple_delete/*}.rs` | Editing algebra, locks, ripple | Fixed defects now in tree; prepare/apply split not universal | Immutable `EditPlan` (04 §plan) | No |
| App services | `octavius-app/src/lib.rs:12-36` (25 modules), `media_ops.rs`, `persistence_ops.rs`, `asset_store.rs`, `export_manager.rs` | Application commands, media, persistence | Media inventory fragmentation; save-time synthesis (`persistence_ops.rs:76-77,102-162`) | One media registry; save writes what memory holds | No |
| Playback | `octavius-playback/src/audio_session.rs:1500-3300` | Audio session, windows, rack, output | Preview vs export execution styles; window state; device layout `[package]` | Shared streaming primitives; explicit state continuity (04 §audio) | No |
| Media | `octavius-media/src/{lib,registry,media_probe,blob_registry}.rs` | Probe, asset identity, blob leases | Registry/leases REPORTED, not exercised; `MediaAsset.duration` seconds convention | Exercise leases and GC; typed duration refactor | No |
| Persistence | `octavius-format/src/lib.rs:131-175`, `recovery.rs:161-286`, `persistence_ops.rs:61-209` | Envelope, decode, atomic save, journal | Recovery session lifecycle only partially wired; VCS/disk/memory canonicalization not re-proved | Lifecycle state machine (04 §lifecycle) | No |
| Desktop shell | `apps/desktop/src-tauri/src/app.rs:13-15,458-724`, `state/core.rs` (72 fields), `process_lifecycle.rs:175-227`, `preview_render/service.rs:143-567`, `preview_loop/delivery.rs:10-38,357` | Lifecycle, registry, preview, admission, shutdown | Supervisor now tested but wired state must be proven at runtime; admission tests not run | Repeated start/stop + admission tests | No |
| Export commands | `commands/export.rs` (`ExportQueue:584`, cancel tokens `:587-589`, `:1229-1277`) | Export job orchestration | Exit-time cancellation; progress/cleanup paths | Join export tasks on shutdown | No |
| Export runtime | `runtime/src/{pipeline:173,validate:70,native_config:39-51}.rs`, `muxer` | Render, encode, mux, validate | Content validation optional; sequence streaming unverified | Mandatory oracle comparison in gates | No |
| Rendering | `render-graph/src/builder.rs`, `evaluation/src/*`, `gpu/src/*`, `renderer/src/timeline/*` | Semantic evaluation, graph, backends | CPU/GPU parity not oracle-proven; cross-dissolve candidate; FP16 telemetry deferred | Golden corpus (06) | No |
| Preflight / capabilities | `preflight/src/{validator,capability/*}.rs` | Support validation | Multiple allowlists historically; generator contract | One generated capability schema (04 §capability) | No |
| Frontend bridge | `dispatch-facade.ts:232-391`, `native-content-driver.ts:320-673`, `native-persistence-client.ts:74-233`, `native-vcs-client.ts:24-507` | Command construction, receipts, reconciliation | Parity gate narrowed; VCS switch duplicate | Expand parity; one VCS switch | No |
| Frontend store | `engine-core/reducer.ts:426`, `store/upload-store.ts:85-99` | Optimistic mirror, media view | 95 reducer arms vs 118 registry strings; media mirror can be lossy | Common universe classification; merge full records | No |
| Frontend workflow | `apps/editor-ui/src/features/editor/**` (shortcuts, context menus, drag/drop, panels) | Presentation and interaction | Fragmented menus/shortcuts/drag `[package]` | Registry-driven shortcuts/menus (04 §frontend) | No |
| Tests / CI | `verify/timeline-parity.mjs`, `.github/workflows`, `scripts/ci/windows-release-gate.ps1` | Gates | Parity subset; release gate builds no installer historically | Expand gates (06) | No |
| VCS | `octavius-vcs/src/*`, `commands/vcs.rs`, `native-vcs-client.ts` | Explicit version history | Disabled product surface; one-switch decision | Keep disabled until product release | Library yes, product no |
| Agent tools | `apps/editor-ui/src/features/editor/ai/**`, browser tools `[package]` | Agent commands | Must use the same command contract | Route through canonical dispatch (04 §agent) | No |

## Files that can remain untouched during the corrective programme

- Adopted third-party components and their vendored trees (FilmCraft-derived, RNNoise, cpal fork) - preserved per project decision.
- `octavius-vcs` internals while the product switch is off (library is sound; 4/4 invariant passes).
- `packaging/` and installer configuration until release qualification (`WINDOWS_INSTALLER_QUALIFICATION.md` is BLOCKED by environment).
- Documentation in `analysis-output/` and `docs/unification/` - this assignment must not overwrite prior reports.

## Discovery notes

Paths above were located by direct reads and `Select-String` searches. Where the assignment listed a path that did not exist (e.g. `apps/desktop/src-tauri/src/media_ops.rs` - it is `rust/engine/crates/octavius-app/src/media_ops.rs`), the real path is used and the discrepancy is recorded rather than repeated.
