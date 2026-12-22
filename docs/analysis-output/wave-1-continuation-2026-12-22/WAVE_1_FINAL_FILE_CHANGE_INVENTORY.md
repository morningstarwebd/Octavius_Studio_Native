# Wave 1 - Final File Change Inventory

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **0 staged, 0 committed, 0 pushed**

## 1. Files changed by this programme

| File | Change | Reason | Verification |
|---|---|---|---|
| `rust/engine/crates/octavius-core/src/wire_time.rs` (new) | Wire-uncertainty boundary (`FrameResult`, `frame_from_wire_ms`) | C1 contract | 6/6 tests |
| `rust/engine/crates/octavius-core/src/lib.rs` | `pub mod wire_time;` | Registration | compiles |
| `apps/editor-ui/src/features/editor/bridge/native-content-driver.ts` | 3 null-envelope guards | Fail closed, not throw | tsc 0; 2/2 |
| `apps/editor-ui/tests/null-envelope-contract.test.ts` (new) | Regression | QUAL-05 | 2/2 |
| `apps/desktop/src-tauri/src/commands/playback.rs` | `content_upper_ms` = content extent | Empty timeline not playable | selectors 11/11; shell suite |
| `apps/desktop/src-tauri/src/tests/project_io_capability_tests.rs` | Save-copy helper reads the envelope | Stale test | shell suite |
| `apps/desktop/src-tauri/src/tests/decoder_instrumentation_tests.rs` | Assertion at the current site | Stale test | shell suite |
| `apps/desktop/src-tauri/src/preview_pipeline/tests.rs` | Scene-FPS divergence only for >120 fps | Contract | shell suite |
| `apps/desktop/src-tauri/src/tests/worker_clock_tests.rs` | Root-track fixture correction | Regression caused by the duration change | preview_diagnostics 2/2 |

Hashes (SHA-256 first 16, captured after the last edit): `wire_time 045ddef851773534` · `lib.rs b9891646f9534c5d` · `native-content-driver 7a96e71fc00a6721` · `null-envelope test ff846525d843332f` · `playback.rs 4bb936f1496865e9` · `project_io tests 980b15a653d2f56e` · `decoder tests 8a89e65fec623136` · `preview_pipeline tests aa9e2d94cf4318dd` · `worker_clock tests 7699824ddc32a595`.

## 2. Pre-existing / external changes (not mine)

At this assignment: **68 tracked files modified, 36 untracked, 0 staged.** They belong to the concurrent implementation programme and span the shell, engine, export stack, editor UI and CI. Preserved untouched. The other programme's record: `analysis-output/autonomous-implementation-2026-12-22/`.

## 3. Files deliberately not touched

`dispatch_fenced.rs` (+160/-21, active) · `dispatch.rs` · `history.rs` · `keyframes.rs` · `reducer/*` · `time_convert.rs` · `engine-core/reducer.ts` · `state/core.rs` · `audio_session.rs` · render crates.

## 4. Documentation produced

- `analysis-output/wave-1-implementation-2026-12-22/` (7 reports)
- `analysis-output/wave-1-continuation-2026-12-22/` (6 reports, this set)
- earlier: `analysis-output/pipeline-examination-2026-12-22/`, `analysis-output/deep-code-reconciliation-2026-12-22/`, `analysis-output/unified-architecture-validation-2026-12-22/`, `analysis-output/final-professional-architecture-plan-2026-12-22/`, `docs/unification/*`.

## 5. Provenance rule

Every entry above states whether it is this programme's or another owner's. No external change is claimed as this programme's work.
