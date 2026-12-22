# Qualification Failure Root Causes

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
The December 22 qualification report itself is not in the permitted documentation set, so groups whose test identities are not recoverable from source or from the 2026-12-21 logs are marked **UNVERIFIED**. No failure is marked resolved - no test was executed in this assignment.

## QUAL-05 - TypeScript bridge/workflow (5)

| Field | Result |
|---|---|
| Test files | `tests/integrated-four-panel-workflow.test.ts` (2), `tests/native-command-snapshot.test.ts` (1), `tests/native-content-driver-contract.test.ts` (2) `[package]` |
| Exact failing assertion | `TypeError: Cannot read properties of null (reading 'fence')`; also "native declined SET_SELECTION / ADD_TRACK" `[package]` |
| Expected vs actual | Expected a fenced dispatch outcome; actual: `null` project envelope |
| First divergence | `native-content-driver.ts:425-429` (re-read this session): `envPending` is checked, but `const env = await envPending; confirmedFence = env.fence;` has no null guard. Test side: `native-content-driver-contract.test.ts:158-159` mocks every invoke as `null` except `octavius_dispatch` `[package]` |
| Root cause | Two causes, both real: the driver assumes the awaited envelope is non-null; the test mocks predate the fenced envelope contract |
| Classification | Product robustness defect **and** stale test fixtures |
| Minimal correction | `if (!env) return { status: "offShell" };` after the await; update the three mocks to model `octavius_project_envelope` |
| Targeted regression | A test that a null/malformed envelope returns a declined/offShell outcome and never throws |

## QUAL-06 - Playback audio (5)

| Field | Result |
|---|---|
| Test identities | **UNVERIFIED** - not available in the permitted documents |
| Categories reported | Compressor automation, 64-frame crossfade, structural replacement, live track-chain |
| Candidate source path | `audio_session.rs` - `create* :1764-1872`, `set_effect_param :2732`, `set_clip_keyframes :2953`, `set_clip_range_effects :3000`, `render_into :3300` |
| Classification | Unclassified until the assertions are read |
| Minimal correction | None proposed - the root cause is not established |
| Evidence needed | Failing test names, assertions, expected/actual buffers, and whether they reproduce with `--test-threads=1` (the assessment says they do) |

## QUAL-07 - Tauri shell (8)

Identities from the executed 2026-12-21 run `[package]`; the Dec 22 summary names categories. Save-copy's exact identity is **UNVERIFIED**.

| Test | Category | Classification | First divergence |
|---|---|---|---|
| `worker_progress_staleness_is_exposed_for_heartbeat_analysis` | - | Unclassified | Needs root cause |
| `scene_fps_is_the_projects_scene_fps_not_the_transport_fps` | Scene FPS | Contract disagreement | Two fps readers; authority undecided |
| `a_native_import_asset_url_reaches_the_rendered_frame` | - | Unclassified | Needs root cause |
| `decoder_hooks_exist_at_the_real_sites` | Decoder instrumentation | Stale test | Asserts source text, not behaviour |
| `a_two_video_cross_dissolve_blends_both_decoded_sources_through_the_cache` | Cross-dissolve | Real defect candidate | Needs root cause |
| `preview_diagnostics_explain_an_empty_native_timeline` | Empty-timeline diagnostics | Contract disagreement | Empty-timeline contract undecided |
| `transport_play_checked_refuses_empty_timeline_pra06fu11` | Empty-timeline refusal | Contract disagreement | Test expects refusal; code returns `Ok(TransportState)` `[package]` |
| `transport_play_refuses_an_empty_timeline` | Empty-timeline refusal | Contract disagreement | Same |

The three `worker_clock` failures reproduce with `--test-threads=1` (47 passed, 3 failed) `[package]` - not load flakes.

## QUAL-08 - Text-render IR (1)

| Field | Result |
|---|---|
| Test identity | **UNVERIFIED** |
| Pipeline | Text layout → effect expansion → shadow bounds → probe padding → render geometry |
| Relevant code | `rust/export/crates/evaluation` text evaluation; `render-graph/src/builder.rs:785-793` text node with bounds and opacity |
| First divergence | Not established |
| Evidence needed | Test name, expected vs actual shadow bounds, probe padding calculation |

## QUAL-09 - Lifecycle

Not a test failure. Established in `LIFECYCLE_AND_RESOURCE_OWNERSHIP.md`: preview shutdown unwired, export exit-time cancellation unwired, `ShutdownCoordinator` unwired, recovery `mark_clean`/`shutdown` uncalled. No proven leak; incomplete graceful shutdown.

## QUAL-10 - Bootstrap/archive validation

| Field | Result |
|---|---|
| Location | `rust/export/crates/bootstrap/src/install.rs:17-48` `[package]` (external changes exist in this file) |
| Confirmed gap | Download → extract with no SHA-256/signature verification and no size bound; `mangled_name()` mitigates classic Zip-Slip |
| Classification | Real security gap |
| Minimal correction | Verify a pinned digest (or signed manifest) before extraction; abort before writing on mismatch; add a size bound |
| Targeted regression | Tampered archive aborts with no files written |

## GPU cold-start timing (2)

Fail under parallel execution, pass serialized `[package]`. Classification: test-isolation/performance question, not automatically a rendering defect. Needed: shared GPU resource contention check, initialization ordering, and whether the threshold is realistic. Do not weaken assertions without evidence.

## Summary

| Group | Identities known | Root cause established |
|---|---|---|
| TS bridge (5) | Yes | Yes (source-confirmed mechanism) |
| Playback audio (5) | No | No |
| Shell (8) | Partially | 3 groups: stale test / contract disagreement; 3 unclassified |
| Text-shadow (1) | No | No |
| Lifecycle | N/A | Yes (ownership gaps) |
| Bootstrap | Yes | Yes (verification gap) |
| GPU timing (2) | Yes | Isolation/perf hypothesis only |
