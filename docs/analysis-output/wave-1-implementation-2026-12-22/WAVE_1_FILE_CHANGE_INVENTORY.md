# Wave 1 - File Change Inventory

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **0 staged, 0 committed**

## 1. Files changed by this programme

| File | Reason | Verification |
|---|---|---|
| `rust/engine/crates/octavius-core/src/wire_time.rs` (new) | Implements the C1 wire-uncertainty contract (`FrameResult`, `frame_from_wire_ms`) | `cargo test -p octavius-core wire_time` → 6/6 |
| `rust/engine/crates/octavius-core/src/lib.rs` | Register `pub mod wire_time;` | compiles in the same run |
| `apps/editor-ui/src/features/editor/bridge/native-content-driver.ts` | Three null-envelope guards after `await envPending` (resync, fenced dispatch, batch) | `tsc --noEmit` exit 0; regression 2/2 |
| `apps/editor-ui/tests/null-envelope-contract.test.ts` (new) | Regression test for the null-envelope contract | 2/2 pass |
| `apps/desktop/src-tauri/src/commands/playback.rs` | `content_upper_ms` now returns playable content extent, not the stored/visible duration | `octavius-core selectors --lib` 11/11; shell suite pending |
| `apps/desktop/src-tauri/src/tests/project_io_capability_tests.rs` | Save-copy helper reads the versioned envelope (or a bare project) | shell suite pending |
| `apps/desktop/src-tauri/src/tests/decoder_instrumentation_tests.rs` | Source-text assertion updated to the current decoder site | shell suite pending |
| `apps/desktop/src-tauri/src/preview_pipeline/tests.rs` | Scene-FPS divergence asserted only where the contract allows it (>120 fps clamp) | shell suite pending |

## 2. Pre-existing changes owned by other programmes (NOT mine)

Recorded at the start of this assignment: **63 tracked files modified, 33 untracked, 0 staged.** They span `apps/desktop/src-tauri`, `apps/editor-ui`, `rust/engine`, `rust/export`, `scripts/ci` and `verify/`. They were preserved untouched. The concurrent programme's own record is in `analysis-output/autonomous-implementation-2026-12-22/`.

## 3. Files I deliberately did not touch (concurrently owned)

`dispatch_fenced.rs`, `dispatch.rs`, `history.rs`, `keyframes.rs`, `reducer/*`, `time_convert.rs`, `engine-core/reducer.ts`, `audio_session.rs`, `render-graph/builder.rs`, `evaluation/clip_eval.rs`, `preflight/*`, `state/core.rs`, `app.rs`, `preview_loop/delivery.rs` - all carry tracked or untracked modifications from the implementation programme.

## 4. Documentation produced

`analysis-output/wave-1-implementation-2026-12-22/` (7 reports) plus the earlier packages in `analysis-output/` and `docs/unification/`.

## 5. Baseline hashes

File hashes of the changed files are recorded in `WAVE_1_TEST_AND_ACCEPTANCE_RESULTS.md` (section "Hashes") so another owner can detect unexpected changes.
