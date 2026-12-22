# Wave 1 Integration Handoff Matrix

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Rule:** map the concurrent programme's delivered functionality against each Wave 1 requirement. Do not duplicate what it already delivered. Status vocabulary: SATISFIED · PARTIAL (needs adaptation) · BLOCKED · UNIMPLEMENTED.

| Requirement | Concurrent delivery (source-verified) | Status | Action |
|---|---|---|---|
| **CMD-01** Canonical command semantics | `IdMapping` receipt (`dispatch_fenced.rs:56-72`, populated for split `:330-353`); atomic delete request validation (`reducer/clips.rs:8-11`); idempotent receipt replay (`:202-210`); batch rollback/poisoning (`:341`, `:155-159`) | **PARTIAL** | Remaining: one exhaustive `CommandSemantics` descriptor (no `CommandSemantics` symbol exists), per-command history policy, and an audit that no clipboard command reaches a silent no-op. Do not re-implement identity - it exists. |
| **CMD-02** Integration qualification | No executed split-to-hydration workflow | **BLOCKED** | Requires the integration harness (`RUST_TS_INTEGRATION_HARNESS_PLAN.md`) and ownership of `dispatch_fenced.rs` |
| **TIME-01** Canonical source-time mapping | `time_convert.rs` (new, owned) with `SourceFrameMap`, `source_at`, `ms_to_timeline_frame`, `audio_source_at` (REPORTED); `wire_time.rs` (this programme, 6/6) | **PARTIAL** | `timeline_ops.rs:30-39 source_at_ms` is still a separate implementation with `.max(0.0)` and `trim.to - rel`. Needs caller migration to the one mapping plus cross-language goldens. |
| **TIME-02** Content vs viewport duration | Delivered by this programme: `content_upper_ms` = content extent; `select_duration` unchanged | **SATISFIED** | `octavius-core selectors` 11/11; three worker-clock tests pass |
| **HIST-01** History | Batch guards undo/redo (`dispatch.rs:596-610`); failing-entry quarantine (`history.rs:732-739`); merged batch entries | **PARTIAL** | Remaining: explicit per-command `HistoryStrategy`, stable identity through undo/redo (depends on CMD-02), memory-limit measurement |
| **KEYFRAME-01** Keyframe architecture | Not delivered; `keyframes.rs` modified only slightly (+9/-10); three samplers remain | **UNIMPLEMENTED** | Needs a golden corpus across the three samplers before any unification |

## Overlap warning

The concurrent programme already delivered: id mapping, atomic delete, idempotency, batch guards, history quarantine, hidden-track gating, compound expansion, opacity-once, oversized admission, sequence output patterns, bootstrap verification, Ctrl+S, and the project envelope. **None of these may be re-implemented.**

## Cross-dissolve

Keep as an independently tracked failure: residual **17.468** against the test's asserted `0.25·A + 0.5·B` law with tolerance `< 2.0`. No tolerance or blend change without captured frames and an established reference equation.

## What cannot be mapped yet

- Exact tests the concurrent programme ran for the shared files (its report lists suite-level results only).
- Whether its `time_convert` API is final.
- Its keyframe intentions (none recorded).
