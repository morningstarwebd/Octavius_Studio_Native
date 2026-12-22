# Defect Root Cause Report

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Rule:** the first point where behaviour diverges from the contract is recorded - not the line where a test panicked. Classifications: real defect · stale test · wrong fixture · contract disagreement · environment · resolved.

## 1. Tauri shell - the eight failures

| # | Test | Reproduction | First divergence | Root cause | Classification | Severity | Fix |
|---|---|---|---|---|---|---|---|
| 1 | `a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` | `cargo test -p octavius-tauri-shell --lib slot_tests` | Blended output: mean colour `|M − pred| = 17.539` against the asserted two-layer law `M = 0.25·A + 0.5·B` (tolerance < 2.0), `slot_tests.rs:321` | Not established. Either the compositor's cross-dissolve output differs from the documented two-layer opacity law, or the law/expected alpha handling in the test is wrong | **Real defect candidate** | P1 | Deferred - needs a frame-level investigation with the actual A/B source frames |
| 2 | `scene_fps_is_the_projects_scene_fps_not_the_transport_fps` | `--lib preview_pipeline::tests` | `root fps 0`: both readers returned 30.0, so `assert_ne!(scene, transport_fps)` failed (`tests.rs:688`) | The test wants to document divergence for out-of-range root fps, but both readers default to 30.0 at fps 0 | **Contract disagreement** | P2 | Deferred - decide scene-FPS semantics for an empty/invalid project, then fix the losing side |
| 3 | `decoder_hooks_exist_at_the_real_sites` | `--lib decoder_instrumentation_tests` | `assert!(process.contains("max_edge: decode_config.max_edge"))` (`decoder_instrumentation_tests.rs:14`) | The hook exists (`process.rs:130 record_decode`, `:135 spawn_w`) but the source line is now `max_edge: stream_w.max(stream_h)` (`:137`). The test asserts obsolete source text | **Stale test** | P3 | Proposed: assert the current site or, better, behaviour |
| 4 | `save_copy_keeps_working_path_and_later_save_targets_original_nav01` | `--lib project_io_capability_tests` | `value["id"].as_str().expect("id")` (`project_io_capability_tests.rs:224`) | The helper parses the project file as bare JSON, but saves now write the D-29 envelope `{format, schema_version, project}` - `value["id"]` is null | **Stale test helper** | P2 | Proposed: decode the envelope (`value["project"]["id"]`) or use `octavius_format::decode` |
| 5 | `save_copy_overwrites_existing_destination_nav01` | same | same | same | **Stale test helper** | P2 | same |
| 6 | `preview_diagnostics_explain_an_empty_native_timeline` | `--lib worker_clock_tests` | `assert_eq!(0.0, view.native_duration_ms)` - actual 10000.0 (`worker_clock_tests.rs:174`) | `content_upper_ms` = `select_duration(project)` (`commands/playback.rs:118`) returns 10,000 ms for an empty project | **Contract disagreement** | P2 | Deferred - decide whether an empty sequence has 0 or a default 10 s duration |
| 7 | `transport_play_checked_refuses_empty_timeline_pra06fu11` | same | Expected `Err("play-refused-empty-timeline")`, got `Ok` (`:689`) | Same 10,000 ms default makes the timeline non-empty for the refusal predicate | **Contract disagreement** | P2 | Same decision |
| 8 | `transport_play_refuses_an_empty_timeline` | same | `assert_eq!(0.0, content_upper_ms(&app))` - actual 10000.0 (`:154`) | Same | **Contract disagreement** | P2 | Same decision |

**Net:** of the eight, 2 are stale tests with a precise cause (save-copy), 1 is a stale source-text assertion (decoder), 3 share one contract question (empty-timeline duration), 1 is a real defect candidate (cross-dissolve), 1 is a contract question about scene FPS. None were deleted or weakened.

## 2. GPU cold-start timing (2 tests)

- **Reproduction:** `ner-gpu --test executor_test` under default parallel threads → `media_streaming::cold_start_*` at 120.5 ms / 136.5 ms; serialized `--test-threads=1` → 9/9 pass.
- **First divergence:** wall-clock threshold exceeded while other tests hold the GPU - a shared-resource contention effect, not a pixel difference.
- **Classification:** environment / test-isolation, **not** an established rendering defect.
- **Severity:** P3.
- **Fix:** deferred - document a reproducible timing policy or serialise the GPU tests. Do not weaken assertions without measurement.

## 3. Playback audio (5)

- **Tests:** `deterministic_batch_7_preview_and_export_acceptance`, `lane_b_fallback_swap_crossfade_max_delta`, `stage_e_structural_replacement_preserves_live_mode_and_position`, `track_chain_applies_in_live_playback`, `track_chain_automation_ramps_live` (from the qualification report).
- **Status:** the implementation programme reports all five fixed. I independently re-ran `track_chain_test -- --test-threads=1`: **6/6 pass** (RUNTIME).
- **Fix as reported:** a 150 ms Lane B settle drain (`pump_until_adoption`) and `-1.0 dBTP` limiter headroom in the fixtures.
- **Assessment:** the green suite is real, but **the 150 ms drain and the -1.0 dBTP headroom are not yet established as correct production behaviour**. The drain is a wait-for-adoption timeout; the headroom lowers the limiter ceiling in the test signal. Either could be a legitimate timing/level model or a test-specific workaround. They require specification-level justification (expected adoption latency, true-peak target) before acceptance.
- **Severity:** P2 until justified.

## 4. Text-render IR (1)

- **Test:** `text_render_ir::tests::probe_padding_and_effects_diagnostics` - `green starts at 273, fill ends at 276`.
- **Status:** reported fixed by using the narrow glyph `"I"` instead of `"Hi"`; `ner-evaluation` reported 436/436.
- **Independent verification:** not run in this session (the export suite is heavy). Classification: **reported resolved, unverified**.

## 5. TypeScript bridge (5)

- **Tests:** `integrated-four-panel-workflow` ×2, `native-command-snapshot` ×1, `native-content-driver-contract` ×2.
- **Root cause (established earlier):** two production null-safety bugs (`env.fence` after `await` without a null guard) plus three stale mocks still modelling `octavius_dispatch`.
- **Fix:** the null guards were added in this programme (`native-content-driver.ts`, 3 sites; regression test 2/2 RUNTIME); the mocks were migrated by the implementation programme.
- **Status:** TS suite reported 4,153/4,153 green. Classification: **resolved**.

## 6. Media and D-22

- **D-22:** traced this session. `MediaAsset.duration` is stored in **seconds** (`media_ops.rs:408` `duration_ms / 1000.0`) and consumers convert back (`media_ops.rs:550`, `commands/media.rs:1128` `* 1000.0`). The suspected seconds→milliseconds defect is **refuted at current source**. A typed-millisecond refactor remains a design improvement, not a bug fix.
- **Upload-store merge:** deferred by the programme; no evidence of data loss was established in this pass. Unverified.

## 7. Lifecycle (QUAL-09)

- **Claim:** `PreviewRenderService::shutdown()` was never called.
- **Recheck:** the handler now exists - `app.rs:709-711` `ExitRequested` with `api.prevent_exit()`, `preview_render.shutdown()` at `:720` and `:749`, recovery `shutdown()` at `:729`; `WorkerSupervisor` with 2×2 tests in `process_lifecycle.rs:259-324`.
- **Status:** implemented at source; runtime qualification (repeated start/stop) reported 2/2. Live WebView2 remains blocked.

## 8. Summary

| Group | Count | Real defect | Stale test | Contract question | Environment | Resolved (reported) |
|---|---|---|---|---|---|---|
| Shell | 8 | 1 | 3 | 4 | 0 | 0 |
| GPU timing | 2 | 0 | 0 | 0 | 2 | 0 |
| Audio | 5 | 0 | 0 | 1 (justification) | 0 | 5 (1 verified here) |
| Text-shadow | 1 | 0 | 0 | 0 | 0 | 1 (unverified) |
| TS bridge | 5 | 2 (null guard) | 3 | 0 | 0 | 5 |
