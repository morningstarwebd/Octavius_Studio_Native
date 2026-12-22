# Wave 1 - Time and Keyframe Results

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Scope:** TIME-01 (canonical source-time map), TIME-02 (content vs viewport duration), KEYFRAME-01.

## TIME-01 - canonical timeline/source mapping

| Item | Status | Evidence |
|---|---|---|
| `time_convert.rs` exists | **IMPLEMENTED (external, source-verified existence)** | `rust/engine/crates/octavius-core/src/time_convert.rs` (untracked - owned by the concurrent programme) |
| `SourceFrameMap::{Cfr, Vfr}`, `PrerollPolicy`, `source_at`, `ms_to_timeline_frame`, `audio_source_at` | **REPORTED** | Implementation report `WORKSTREAM_RESULTS.md` W-B; not re-read line by line here |
| Cross-language golden test | **REPORTED** | `apps/editor-ui/tests/d07-rational-time-golden.test.ts` exists (source-verified) |
| Wire uncertainty preserved | **IMPLEMENTED (this programme)** | `wire_time.rs` `FrameResult::{Certain, Ambiguous}`, 6/6 tests |
| One mapping used by editing, playback and export | **UNVERIFIED** | Requires caller migration audit; `timeline_ops.rs:30-39 source_at_ms` is still a separate implementation |

Note: `time_convert.rs` is owned by the concurrent programme, so this workstream could not be modified in this pass.

## TIME-02 - zero playable content for an empty timeline

**IMPLEMENTED (this programme).**

- The contract: an empty timeline has **zero content duration**; the UI keeps a separate 10 s working viewport.
- Root cause located: `selectors.rs:84-106 effective_duration_ms` returns the stored sequence duration (creation default 10,000 ms) and falls back to 10,000, so the transport saw an empty project as playable.
- Change: `commands/playback.rs:118 content_upper_ms` now returns `octavius_core::selectors::content_end_ms(&project)` instead of `select_duration(&project)`.
- `select_duration` is unchanged, so the working-area semantics and its own tests are preserved.
- Evidence: `cargo test -p octavius-core selectors --lib` → **11 passed, 0 failed** (this session).
- Shell-side verification of the three worker-clock tests is in `WAVE_0_BASELINE_AND_DEFECT_RESULTS.md`.

## KEYFRAME-01 - unified numeric semantics

**NOT DONE.**

- The three sampler implementations (`engine/keyframe-engine`, `octavius-core::keyframes`, `evaluation::keyframe_eval`) were not unified in this pass; `keyframes.rs` is owned by the concurrent programme (tracked modification).
- No golden corpus proving behaviour preservation was executed.
- UI-specific keyframe editing tools were not touched.

## Conclusion

TIME-02 is complete and verified at the core level. TIME-01 is implemented externally but not proven to be the single mapping. KEYFRAME-01 remains open. Wave 1B/1C are **not complete**.
