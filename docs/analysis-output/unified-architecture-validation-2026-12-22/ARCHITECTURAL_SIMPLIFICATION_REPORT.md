# Architectural Simplification Report

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Rule:** recommend only changes with a measurable benefit (correctness, quality, performance, maintainability, capability). Working systems are not refactored for appearance.

Classes: VERIFIED (source read) · SOURCE-CONFIRMED (evidence package + source) · REPORTED.

## 1. Duplicated systems

| # | Duplicate | Evidence | Consequence | Recommended owner |
|---|---|---|---|---|
| 1 | Media records in `uploads`, `media_assets`, `assets`, UI folders | `model.rs:1170-1201` `[package]`; save-time synthesis `persistence_ops.rs:76-77,102-162` | Save repairs the inventory because it can diverge; no deletion/GC | One registry (Blob/Asset/Reference), `uploads` as a view |
| 2 | Five persistence mechanisms | Project file, LocalStorage, recovery journal, VCS DAG, undo | No declared precedence; recovery only closed through one path | Declared authority per purpose (contract C5) |
| 3 | Transition/effect allowlists | `from_str` arms, SUPPORTED 48, CPU_ONLY 85, VERIFIED 155/133, parity 69, TS 68 `[package]`; 23 unreachable arms (compiler) | Operations advertised but not executable; mid-export failures | One generated capability table |
| 4 | Three keyframe samplers | UI, `octavius-core::keyframes`, `evaluation::keyframe_eval` `[package]` | Drift (legacy handles, in-handle, presets) | `ner-curves` numeric core + golden corpus |
| 5 | Two reducers | `dispatch.rs` vs `engine-core/reducer.ts:426` | 95 TS arms vs 118 registry strings; semantic drift | Keep the mirror; one expanded parity gate |
| 6 | GPU vs CPU render backends | `builder.rs` vs `renderer/timeline` | Blank compounds (now fixed), hidden tracks (fixed), opacity (fixed) - the class persists without an oracle | Analytic oracle; explicit CPU routing |
| 7 | Preview vs export audio execution | `audio_session.rs` vs `rust/export/crates/audio` | Window state resets vs streaming state | Share streaming primitives |
| 8 | VCS switches | `state/core.rs:43-46` + `native-vcs-client.ts:29` | Two switches must agree | One source, two capabilities |

## 2. Unnecessary complexity

| # | Complexity | Evidence | Simplification | Benefit |
|---|---|---|---|---|
| 1 | `AppState` with 72 fields spanning nine concerns | `[package]` | Group ownership by contract at the boundary, not more crates | Lifecycle becomes locatable |
| 2 | `octavius-app` 25 modules | `lib.rs:12-36` | No merge for its own sake; ensure each module has one responsibility | Maintainability |
| 3 | `audio_session.rs` ~11,325 lines | `[package]` | Partition by window/prep/rack only with golden tests first | Risk reduction |
| 4 | Multiple project representations (bare/envelope/VCS/disk/memory) | `format/lib.rs:133-169` | One canonicalization shared by writer, VCS and tests | Ends hash disagreement |
| 5 | Export path always `.mp4` (was) | fixed: `native_config.rs:39-51` | - | Sequence export now derivable |

## 3. Performance bottlenecks

| # | Bottleneck | Evidence | Expected benefit of fixing |
|---|---|---|---|
| 1 | Preview cache reconciled twice on the main thread at startup | `store.rs:158-159`; second call apparently removed (source search) | Startup latency - one reconcile of 689 files / 220.9 MB |
| 2 | Audio session prep rebuilt on every structural edit | 2.4-3.5 s historical `[package]` | Editing responsiveness |
| 3 | Main-thread IPC commands (165 `[package]`) | heavy handlers | UI stalls |
| 4 | Synchronous base64 frame readback on the UI thread | `[package]` | Preview latency |
| 5 | Sequence export buffered the whole render in RAM | `[package]`; path fix landed | Memory |
| 6 | Per-block audio allocations | `[package]` | Audio dropouts |
| 7 | ONNX inference on a main thread | `[package]` | UI stalls during AI features |

## 4. Concrete opportunities ranked

1. **Render oracle + capability table** - converts 5 registries into 1 and makes backend parity checkable (correctness).
2. **Expanded parity gate** - closes the only semantic gap between two reducers (correctness).
3. **Media registry + GC with leases** - removes save-time repair and orphan bytes (data safety).
4. **Lifecycle supervisor wiring** - already implemented; verify at runtime (resource safety).
5. **Audio streaming primitives shared** - preview/export equivalence (quality).

## 5. Not recommended

- No wholesale rewrite, no crate merge for appearance, no rollback of the unification, no removal of working effects/transitions/codecs, no enabling VCS to make tests pass.
