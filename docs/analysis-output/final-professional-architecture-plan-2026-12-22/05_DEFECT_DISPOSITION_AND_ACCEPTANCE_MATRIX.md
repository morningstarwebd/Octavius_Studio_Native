# 05 - Defect Disposition and Acceptance Matrix

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Disposition vocabulary:** FIX (proposed), STALE-TEST (correct the test), CONTRACT-DECISION (product/engineering decision required), DEFECT-CANDIDATE (investigate first), REFUTED, ENVIRONMENT-BLOCKED, ACCEPTED-LIMITATION (needs approval).

## 1. Tauri shell failures (8)

| Failure | Evidence | Disposition | Acceptance test |
|---|---|---|---|
| `a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` (`slot_tests.rs:321`, residual 17.539 vs < 2.0) | SOURCE-VERIFIED test; defect-candidate | **DEFECT-CANDIDATE** - capture A/B/output, alpha, pixel format, colour context; establish the intended blend equation; fix the side that violates it. Never loosen the tolerance first | Frame-level reproducer with documented expected values |
| `scene_fps_is_the_projects_scene_fps_not_the_transport_fps` (`tests.rs:688`, both readers 30.0 at root fps 0) | SOURCE-VERIFIED | **CONTRACT-DECISION** - define scene FPS for an invalid/missing project rate; then fix the losing side | Decided contract + a test asserting it |
| `decoder_hooks_exist_at_the_real_sites` (`decoder_instrumentation_tests.rs:14`) | SOURCE-VERIFIED: hook exists (`process.rs:130,135`), asserted text moved to `:137 max_edge: stream_w.max(stream_h)` | **STALE-TEST** - assert behaviour or the current site | Updated assertion passes |
| `save_copy_keeps_working_path_and_later_save_targets_original_nav01` (`project_io_capability_tests.rs:224`) | SOURCE-VERIFIED: helper reads bare JSON `value["id"]`; the save writes the D-29 envelope | **STALE-TEST** - decode the envelope or use the canonical decoder; do not change the save format | Test passes with the envelope |
| `save_copy_overwrites_existing_destination_nav01` | same | **STALE-TEST** | same |
| `preview_diagnostics_explain_an_empty_native_timeline` (`worker_clock_tests.rs:174`, expected 0.0, got 10,000.0) | SOURCE-VERIFIED via `content_upper_ms` = `select_duration` (`commands/playback.rs:118`) | **CONTRACT-DECISION** - content duration vs visible working area. Recommended: empty content = 0; viewport may default to 10 s; transport refuses | `TimelineExtent` test |
| `transport_play_checked_refuses_empty_timeline_pra06fu11` (`:689`) | Expected `Err`, got `Ok` because content is 10 s | **CONTRACT-DECISION** (same) | Transport refusal test |
| `transport_play_refuses_an_empty_timeline` (`:154`) | same | **CONTRACT-DECISION** (same) | same |

## 2. GPU timing (2)

`media_streaming::cold_start_*` fail under parallel load (120.5 / 136.5 ms), pass 9/9 serialized (REPORTED).
**Disposition: ENVIRONMENT-BLOCKED / test-isolation.** Required: document a reproducible policy (serialize GPU tests or raise the threshold with measured justification). Do not weaken assertions without evidence.

## 3. Audio

| Item | Evidence | Disposition |
|---|---|---|
| 5 playback failures | Track chain RUNTIME-VERIFIED 6/6 here; audio_session 3 tests REPORTED fixed | **FIX (reported)** - independent re-run of the audio_session tests still required |
| 150 ms Lane B settle drain | SOURCE-EXISTS, justification absent | **CONTRACT-DECISION** - prefer an explicit adoption acknowledgement or measurable state transition; if the fixed wait stays, justify it |
| −1.0 dBTP limiter headroom | SOURCE-EXISTS, justification absent | **CONTRACT-DECISION** - establish the product true-peak ceiling from the limiter design and measured output, not a fixture |

## 4. Text render IR

`probe_padding_and_effects_diagnostics` was reported fixed by using `"I"` instead of `"Hi"` (REPORTED 436/436). **Disposition: PARTIALLY-VERIFIED.** Independently assess whether the narrower fixture hides a multi-character layout or glyph-padding issue; keep the real assertion if it does.

## 5. TypeScript bridge

Null-envelope guards RUNTIME-VERIFIED (2/2, this programme); mocks migrated by the implementation programme; full TS suite REPORTED 4,153/4,153. **Disposition: FIX (reported).** Independently re-run the full suite before closing.

## 6. D-22 media duration

**REFUTED at current source.** `MediaAsset.duration` is seconds (`media_ops.rs:408`) and consumers convert (`:550`, `commands/media.rs:1128`). Do not reopen as a confirmed defect. A typed-millisecond refactor may be recommended separately - it is a design improvement, not a bug fix.

## 7. Shutdown wiring

The old claim that `PreviewRenderService::shutdown()` is absent is **REFUTED**: `app.rs:709-711` handles `ExitRequested` with `prevent_exit`; `:720,749` shut down preview; `:729` shuts down recovery; `WorkerSupervisor` has 2×2 tests. **Disposition: FIX (reported) - runtime qualification required** (repeated start/stop, exit during export).

## 8. Unverified scenarios - required proof

| Scenario | Required proof |
|---|---|
| ID-mapping integration | Split → receipt → reconcile → select → move → delete → undo → hydrate with identity checks |
| Media leases and GC | Import → reference → lease vs GC → remove last reference → reclaim → crash reconciliation, all executed |
| Preview decode/delivery/play/seek/pause/resume | Live instrumented run on a qualified host with fixed media |
| A/V synchronization | Measured offsets across seek/pause/resume |
| Representative multi-clip export | Decoded output compared against the render oracle (video, audio, metadata) |
| Crash recovery | Kill during edit/save → restart → candidate → recover → verify state and media |
| Project switching | Unsaved-changes guard, recovery close, identity reset |
| Live WebView2 editing | Interactive session on a host where the window creates |
| Real-device audio | Mono/stereo/multichannel callback coverage |
| Clean-machine installation | MSI on a clean Windows VM: install, upgrade, uninstall, user-data preservation |

## 9. Summary

| Disposition | Count |
|---|---|
| STALE-TEST (safe, exact cause) | 3 |
| CONTRACT-DECISION | 6 (empty timeline ×3, scene FPS, audio drain, limiter) |
| DEFECT-CANDIDATE | 1 (cross-dissolve) |
| FIX reported, needs independent run | 5 (TS suite, audio session, text IR, shutdown, id mapping) |
| REFUTED | 2 (D-22, old shutdown claim) |
| ENVIRONMENT-BLOCKED | 2 (GPU timing policy, live GUI/install) |

No failing test is deleted or weakened in this plan.
