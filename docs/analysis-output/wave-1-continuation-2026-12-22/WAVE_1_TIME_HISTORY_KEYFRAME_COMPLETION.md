# Wave 1 - Time, History and Keyframe Completion

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
Read-only revalidation; no shared file was edited.

## TIME-01 - Canonical source-time mapping

| Requirement | Status | Evidence |
|---|---|---|
| Consistent rational representation | **PARTIAL** | Tick domains in `temporal.rs`; `time_convert.rs` (new, owned) reported by the implementation programme; `wire_time.rs` (this programme) |
| CFR/VFR handling | **REPORTED** | `SourceFrameMap::{Cfr, Vfr}` per implementation report; not re-read line by line |
| Reverse playback and speed | **NOT PROVEN** | `timeline_ops.rs:30-39 source_at_ms` still uses f64 speed and `trim.to - rel`; a separate implementation from `time_convert` |
| Same interpretation in editing, preview and export | **UNVERIFIED** | Caller migration not audited; export uses its own time mapping in `runtime/pipeline.rs` |
| Wire-time uncertainty preserved | **IMPLEMENTED (this programme)** | `wire_time.rs`, `FrameResult::{Certain, Ambiguous}`, 6/6 tests |

**Remaining work:** replace `source_at_ms` and the TS overwrite mapping with `time_convert`'s mapping, then add cross-language goldens. Blocked by ownership of `time_convert.rs` and `reducer.ts`.

## TIME-02 - Content versus viewport duration

**COMPLETE (this programme).**
- `content_upper_ms` (`commands/playback.rs:118`) returns `content_end_ms` - the playable content extent - while `select_duration` keeps the 10 s working viewport.
- Evidence: `octavius-core selectors --lib` 11/11; the three worker-clock tests now pass; final shell suite 1,357/1,358 (only cross-dissolve fails).

## HIST-01 - History

| Requirement | Status | Evidence |
|---|---|---|
| Consistent undo/redo semantics | **PARTIAL** | Batch guard on undo and redo (`dispatch.rs:596-610`); quarantine of a failing entry (`history.rs:732-739`) |
| Correct inverse operations | **PARTIAL** | Five entry forms; exact inverse capture limited (implementation report / earlier research) |
| Stable identity through undo/redo | **UNVERIFIED** | Depends on the unexecuted id-mapping integration workflow |
| History policy from canonical command semantics | **NOT IMPLEMENTED** | No descriptor exists |
| Memory limits | **IMPLEMENTED (source)** | Byte budget in `History`; not measured |

## KEYFRAME-01 - Keyframe architecture

| Requirement | Status | Evidence |
|---|---|---|
| Consistent create/edit/delete/evaluate | **UNVERIFIED** | Three samplers still exist: UI, `octavius-core::keyframes`, `evaluation::keyframe_eval` |
| History integration | **UNVERIFIED** | No keyframe-specific history test executed |
| Remove duplicate semantics only where equivalence is proven | **NOT STARTED** | `keyframes.rs` is owned by the other programme; a golden corpus does not exist yet |

**Required before any unification:** a golden corpus of keyframe tracks (linear, bezier, hold, legacy handles, presets) producing identical samples from all three implementations. Without it, merging is unsafe.

## Conclusion

TIME-02 complete. TIME-01, HIST-01 and KEYFRAME-01 are not complete; all three depend on files whose ownership has not been released.
