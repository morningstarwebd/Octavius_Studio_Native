# Wave 0 - Baseline and Defect Results

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Rule:** only corrections whose expected behaviour is established were implemented. Test results are labelled EXECUTED, REPORTED or BLOCKED.

## 1. The eight shell failures - classification and action

| # | Failure | Cause established | Action taken |
|---|---|---|---|
| 1 | `a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` (`slot_tests.rs:321`) | NOT established - residual `17.468` (rerun) against the asserted two-layer law `0.25*A + 0.5*B` (< 2.0) | **Investigated only.** See `REMAINING_BLOCKERS_AND_NEXT_WAVE.md`. No tolerance was changed. |
| 2 | `scene_fps_is_the_projects_scene_fps_not_the_transport_fps` (`preview_pipeline/tests.rs:688`) | CONTRACT: both readers share the fallback (valid fps → timebase → 30.0); they can only diverge above 120 fps where the transport clamps | **Fixed** the assertion to the contract (`>120.0` diverges, otherwise equal). |
| 3 | `decoder_hooks_exist_at_the_real_sites` (`decoder_instrumentation_tests.rs:14`) | STALE: hook exists (`process.rs:130,135`) but the asserted text is now `max_edge: stream_w.max(stream_h)` (`:137`) | **Fixed** the assertion to the current site. |
| 4-5 | `save_copy_*_nav01` (`project_io_capability_tests.rs:224`) | STALE: helper parsed bare JSON while saves write the D-29 envelope | **Fixed** the helper to read `project` or a bare root. Save format untouched. |
| 6-8 | three `worker_clock` empty-timeline tests | CONTRACT: `content_upper_ms` returned the stored/visible 10,000 ms, so an empty project was playable | **Fixed** `content_upper_ms` to return playable content extent; the 10 s working viewport remains `select_duration`. |

## 2. Independent execution results

| Run | Result | State |
|---|---|---|
| `cargo test -p octavius-core selectors --lib` | **11 passed, 0 failed** | EXECUTED after the change |
| `cargo test -p octavius-tauri-shell --lib -- --test-threads=1` (first full run) | **1,356 passed, 2 failed, 2 ignored** | EXECUTED |
| - of the 8 baseline failures | 7 now pass; cross-dissolve remains | EXECUTED |
| - new regression: `preview_diagnostics_name_blob_sourced_clips` | Fixture inserted an orphan clip with no root track | FIXED: track added to the root sequence |
| `cargo test ... --lib preview_diagnostics` | **2 passed, 0 failed** | EXECUTED after the fixture correction |
| Final full shell rerun | in progress at report time | see `WAVE_1_TEST_AND_ACCEPTANCE_RESULTS.md` |

## 3. Other independently executed suites

| Suite | Result |
|---|---|
| `octavius-core --lib` | 341/341 |
| `octavius-app --lib` | 294/294 (1 ignored) |
| `octavius-vcs three_representation` | 4/4 |
| `octavius-playback track_chain` (serialized) | 6/6 |
| `wire_time` | 6/6 |
| TS null-envelope regression | 2/2 |
| editor `tsc --noEmit` | exit 0 |
| Full TypeScript suite | REPORTED 4,153/4,153 (not re-run in this pass) |
| Audio-session tests | REPORTED fixed (3 tests); track chain EXECUTED 6/6 |
| Multi-character text-render regression | REPORTED 436/436; an independent multi-character check was NOT executed |
| Preview admission tests | REPORTED 1/1; not re-run |
| GPU tests | REPORTED: parallel timing flakes, 9/9 serialized; policy still undocumented |

## 4. Not done

- Cross-dissolve equation not established.
- GPU timing policy not written.
- Full TS suite not independently re-run.
