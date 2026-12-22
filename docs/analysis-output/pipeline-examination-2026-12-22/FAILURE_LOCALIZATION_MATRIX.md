# Failure Localization Matrix

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
**Sources:** the December 22 qualification summary supplied in the assignment, plus the 2026-12-21 executed suite logs in `analysis-output/forensic-2026-12-21/`. The December 22 qualification report itself is **not** in the permitted documentation set, so exact test identities for some categories are marked **UNVERIFIED**.

**Rule:** the matrix records where behaviour first diverges from the contract - not the line where a test panicked. A failure is classified as one of: real defect · stale test · wrong fixture · contract disagreement · unclassified.

## 1. Overview

| QUAL | Area | Count | Status |
|---|---|---|---|
| QUAL-05 | TypeScript bridge / workflows | 5 | Root cause largely established (stale mocks + missing null guard) |
| QUAL-06 | Playback audio | 5 | **UNVERIFIED** - no test identities in the permitted documents |
| QUAL-07 | Tauri shell | 8 | Partially established; exact Dec 22 identities not available |
| QUAL-08 | Text-render IR (evaluation) | 1 | Location not established |
| QUAL-09 | Lifecycle | (not a test) | Established gap: `PreviewRenderService::shutdown` has no shell caller; export cancel/join missing `[package]` |
| QUAL-10 | Bootstrap coverage | (security review) | Archive verification gap confirmed from source |

## 2. QUAL-05 - TypeScript bridge failures

| # | Test | First divergence | Classification | Evidence |
|---|---|---|---|---|
| 1-2 | `tests/integrated-four-panel-workflow.test.ts` | The driver receives a `null` project envelope and dereferences it (`native-content-driver.ts:429`, `:510`) instead of failing closed | Real robustness gap + stale mocks | `[package]` NEW-01: `TypeError: Cannot read properties of null (reading 'fence')` |
| 3 | `tests/native-command-snapshot.test.ts` | Same envelope contract; snapshot expectation vs actual command shape | Stale fixture / contract disagreement (unresolved) | `[package]` |
| 4-5 | `tests/native-content-driver-contract.test.ts` | Test mock returns `Promise.resolve(null)` for every invoke except `octavius_dispatch` (`[package]` cites `:158-159`), while the fenced driver now calls `octavius_project_envelope` first | Stale test mock | `[package]`; the newer `tests/fenced-dispatch-contract.test.ts` mocks the envelope, corroborating it |

**Contract owner:** the fenced envelope contract (`dispatch_fenced.rs:31` `ProjectEnvelope`, TS mirror `native-content-driver.ts:72`). The driver must treat a malformed envelope as a hard, non-panicking error; the tests must model the envelope. Both sides are wrong today - one for crashing, the others for mocking the wrong contract.

**Note:** line numbers `:429`/`:510` come from the package; re-read the current file before editing.

## 3. QUAL-06 - Playback audio failures

**Five failures reported under the categories: compressor automation, 64-frame crossfade, structural replacement, live track-chain.** Their exact test names and assertions are not in the permitted documentation, so this is recorded as **UNVERIFIED**.

Investigation path already established from source:

| Pipeline stage | Location | Why it is a candidate |
|---|---|---|
| Session preparation | `audio_session.rs:1764-1872` (`create*`) | Prep is rebuilt on structural edits `[package]` |
| Window boundaries | `WindowState :173`, `ClipPrepState :257` | Fresh rack state per window `[package]` D-19 |
| Effect automation | `set_effect_param :2732`, `set_clip_keyframes :2953`, `set_clip_range_effects :3000` | Compressor automation and crossfade both flow through these |
| Render | `render_into :3300` | Final buffer assembly, channel mapping |
| Export audio | `rust/export/crates/audio` | Preview/export execution styles differ `[package]` |

**Do not change the shared audio architecture before the root cause is established.** Required: the failing test names, their assertions, and whether they reproduce with `--test-threads=1` (the assessment says they do).

## 4. QUAL-07 - Tauri shell failures

The eight failures from the executed 2026-12-21 run (from `[package]`), matched against the categories named in the December 22 summary:

| # | Test (2026-12-21 run) | Location | Category (Dec 22 summary) | Classification | First divergence |
|---|---|---|---|---|---|
| 1 | `preview_diag::tests::worker_progress_staleness_is_exposed_for_heartbeat_analysis` | `preview_diag.rs:1490` | (not named) | Unclassified | Needs root cause |
| 2 | `preview_pipeline::tests::scene_fps_is_the_projects_scene_fps_not_the_transport_fps` | `preview_pipeline/tests.rs:688` | Scene FPS | Contract disagreement | Two fps readers; which is authoritative is not decided |
| 3 | `media_providers::tests::video_tests::a_native_import_asset_url_reaches_the_rendered_frame` | `media_providers/tests/video_tests.rs:364` | (not named) | Unclassified | Needs root cause |
| 4 | `tests::decoder_instrumentation_tests::decoder_hooks_exist_at_the_real_sites` | `tests/decoder_instrumentation_tests.rs:14` | Decoder instrumentation | Stale test (asserts source text) | Test asserts a source string, not behaviour |
| 5 | `media_providers::tests::slot_tests::a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` | `slot_tests.rs:291` | Cross-dissolve cache blending | Real defect candidate | Needs root cause - substantive rendering discrepancy |
| 6 | `worker_clock_tests::preview_diagnostics_explain_an_empty_native_timeline` | `worker_clock_tests.rs:174` | Empty-timeline preview diagnostics | Contract disagreement | Empty-timeline contract not decided |
| 7 | `worker_clock_tests::transport_play_checked_refuses_empty_timeline_pra06fu11` | `worker_clock_tests.rs:689` | Empty-timeline transport refusal | Contract disagreement | Test says refuse; code returns `Ok(TransportState)` `[package]` |
| 8 | `worker_clock_tests::transport_play_refuses_an_empty_timeline` | `worker_clock_tests.rs:154` | Empty-timeline transport refusal | Contract disagreement | Same |

The December 22 summary also names **save-copy behaviour**, which is not in the 2026-12-21 list - its exact test identity is **UNVERIFIED**.

The three `worker_clock` failures reproduce deterministically with `--test-threads=1` (`[package]`: 47 passed, 3 failed, 2.59 s) - they are not load flakes. The two GPU cold-start failures pass serialized and are treated as a test-isolation/performance question, not rendering defects.

## 5. QUAL-08 - Text-render IR (evaluation 435/436)

| Field | Value |
|---|---|
| Failing suite | `ner-evaluation` - 1 text-shadow failure `[package]` |
| Pipeline | Text layout → effect expansion → shadow bounds → probe padding → final render geometry |
| Relevant source | `rust/export/crates/evaluation` (text/clip evaluation), `render-graph/src/builder.rs` text nodes (`:785-793` opacity/bounds) |
| First divergence | **Not established.** The failing test name and assertion are not in the permitted documents |
| Classification | Unclassified (real defect vs fixture vs contract) |
| Needed | The test name, expected vs actual shadow bounds, and the probe padding calculation |

## 6. QUAL-09 - Lifecycle

| Field | Value |
|---|---|
| Shutdown entry points | `app.rs:660-683` (`CloseRequested`: detach surface, `ner_gpu::mark_shutdown`, end historical session, detach frame stream) and `app.rs:702-724` (`RunEvent::Exit`: stop playback, clear decoder marker) |
| Gap 1 | `PreviewRenderService::shutdown()` exists (`preview_render/service.rs:189`) but has **no shell caller** `[package]` |
| Gap 2 | No explicit active-export cancellation and join path was established `[package]` (ExportQueue `commands/export.rs:584`) |
| Gap 3 | No single coordinator stops bake/reader workers, clock, render, delivery and Chromium in reverse order `[package]` |
| First divergence | Exit handling stops playback and marks GPU shutdown, but worker and export resources are not joined |
| Classification | Real defect (resource ownership) |
| Needed | Repeated start/stop cycle test asserting no orphaned threads/children; shutdown timeout diagnostics |

## 7. QUAL-10 - Bootstrap coverage

| Field | Value |
|---|---|
| Location | `rust/export/crates/bootstrap/src/install.rs:17-48` `[package]` |
| What exists | HTTP download into memory, ZIP extraction, `mangled_name()` path sanitisation (mitigates classic Zip-Slip) |
| What is missing | SHA-256 or signature verification, size bound before extraction |
| Classification | Real security gap |
| Contract | C4/C5 of `docs/unification/02` - verify before extract, reject on mismatch |
| Needed | Tampered-archive test proving installation aborts before writing any file |

## 8. What the matrix establishes

- **Established root causes:** the TS envelope failures (stale mocks + missing null guard), the decoder-instrumentation stale test, the empty-timeline contract disagreement.
- **Established real defects:** lifecycle ownership, bootstrap verification.
- **Unclassified, requiring the actual Dec 22 report:** the five playback audio failures, save-copy, text-shadow, cross-dissolve, media-provider video, preview diagnostics.
- No failure in this matrix has been "fixed" - the assignment is read-only.
