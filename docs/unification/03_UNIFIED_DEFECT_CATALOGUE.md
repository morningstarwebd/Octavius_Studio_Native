# 03 - Unified Defect Catalogue

**Purpose:** the full cross-checked defect set that the unification programme must close. This is a consolidation of `analysis-output/forensic-2026-12-21/DEFECT_REGISTER.json` (the machine-readable authority) with the live cross-checks recorded in `01_EVIDENCE_AND_CROSS_CHECKS.md`.

**Counts:** 43 registered defects revalidated (39 confirmed, 3 partially confirmed, 1 superseded) + 46 new findings recorded + 91 additional lower-severity items referenced by id in the register.

**Severity:** P0 silent wrong output · P1 data integrity or broken advertised feature · P2 · P3 · S2/S3 security/legal.

**Rule:** a defect enters this catalogue with its evidence class. It leaves only when its regression test passes after the fix.

## P0 - silent wrong output

| ID | Defect | Location | Class |
|---|---|---|---|
| D-01 | Merged/compound clips render fully transparent on the GPU path | `render-graph/src/builder.rs:1134-1147`; CPU at `renderer/src/timeline/clips.rs:1246` | VERIFIED (source re-read; runtime blank not yet captured) |
| D-02 | Hidden video tracks still render | `snapshot/src/project_state.rs:229`; no reader in evaluation/rendering | VERIFIED (source re-read) |

## P1 - data integrity, delivery trust, broken advertised features

| ID | Defect | Location | Class |
|---|---|---|---|
| D-03 | Ripple trim moves clips on locked tracks | `octavius-core/src/reducer/trim.rs:206-232` vs `locks.rs:115-147` | VERIFIED (source) |
| D-04 | Undo during an open batch corrupts history | `octavius-app/src/dispatch.rs:423-431, 570-578` | VERIFIED (source) |
| D-05 | Ripple delete wipes track `solo` and `applied_effects` | `ripple_delete/planner.rs:509-517` | VERIFIED (source) |
| D-12 | Sequence/image export always fails in the Tauri path; whole render buffered in RAM | `runtime/src/native_config.rs:40-42`; `muxer/src/lib.rs:444-459` | VERIFIED (source) |
| D-15 | Export validation cannot prove content, codec or audio duration | `runtime/src/validate.rs:70-150` | VERIFIED (source; refined - it does decode one frame) |
| D-17 | No preview parity oracle; `PROOF_RECORDED = false` | `octavius-app/src/preview_default.rs:86, 94` | VERIFIED (source) |
| D-18 | Audio session prep 2.4-3.5 s, rebuilt every structural edit | `octavius-playback/src/audio_session.rs` | HISTORICAL instrumentation; not re-measured ("34 s" withdrawn) |
| D-22 | Extracted-audio dedupe stores seconds as `duration_ms` | `commands/media.rs:1128`; `commands/audio_lab.rs:310` (locations corrected) | VERIFIED (source) |
| D-27 | VCS and native recovery unreachable in release builds | `state/core.rs:43-46`; `native-vcs-client.ts:29,472` | VERIFIED (source) |
| D-43 | Caption accuracy unmeasured | `octavius-captions/tests/eval_real_audio.rs` (ignored) | UNVERIFIED |
| R-N1 | Opacity applied twice on GPU (text/caption; shape/matte with dest rect) | `builder.rs:324,343,791`; `composite.rs:174` | SOURCE-CONFIRMED; no pixel test |
| R-N7 | FP16 profile supports 7 transition kinds; preflight gates none | `gpu/src/executor/fp16.rs:37-47` | VERIFIED (source) |
| P-N1 | 4 MiB delivery gate drops every frame above 1024×1024 | `preview_loop/delivery.rs:10,326` | VERIFIED (source + arithmetic) |
| EXPORT-N1 | Missing-source guard uses window length as absolute time | `runtime/src/pipeline.rs:682-710`; correct helper `snapshot/src/validate.rs:307-315` | SOURCE-CONFIRMED |
| MEDIA-N1 | TS mirror replaces full media record with a lossy partial | `upload-store.ts:988-1001` | SOURCE-CONFIRMED |
| AUDIO-N6 | Volume automation 100× discontinuity (unit mismatch) | `audio/src/rack/automation_helpers.rs:164-191` | SOURCE-CONFIRMED |
| TL-N01 | TS mints `nanoid`, Rust mints UUIDs; unknown-id delete succeeds | `octavius-core/src/reducer/clips.rs:409-412`; `engine-core/reducer.ts:866-882` | STRONG HYPOTHESIS (resurrection not executed) |
| NEW-02 | VCS snapshot hash ≠ disk project hash in 4 tests | `octavius-vcs/tests/three_representation_test.rs:40` | STRONG HYPOTHESIS on root cause |
| D-41 | CI runs a minority of suites; the release gate builds no artifact | `.github/workflows`; `scripts/ci` | VERIFIED (source) |

Further P1s recorded by id in the register (mechanism in `DEFECT_REGISTER.json`): D-10, D-11, D-13, D-14, R-N2, R-N8, R-N14, P-N4, MED-N-01, MED-N-04/05/06/07, PER-N-01/02/03/04/13, EXP-N-01/02/03/06/18, VCS-N2.

## P2/P3 - selected (full list in the register)

| ID | Defect | Class |
|---|---|---|
| D-06 | Failed undo permanently wedges history (`history.rs:728-730`) | VERIFIED (source) |
| D-07 | Three display→source mappings | SOURCE-CONFIRMED |
| D-16 | 23 unreachable transition `from_str` arms | VERIFIED (compiler) |
| D-19 | Window-boundary effect state reset | SOURCE-CONFIRMED |
| D-20 | Preview one-shot resampler vs export streaming | SOURCE-CONFIRMED |
| D-23/D-24 | Fingerprint loss; three inventories, no GC | SOURCE-CONFIRMED |
| D-26 | VFR probed but unused | UNVERIFIED magnitude |
| D-28 | Ctrl+S silent no-op (`navbar.tsx:126`) | VERIFIED (source) |
| D-29 | Unversioned project file; unknown fields dropped | VERIFIED (source) |
| D-30 | VCS restore overwrites newer edits without revision check | SOURCE-CONFIRMED |
| D-31 | Recovery session lifecycle on project switch | SOURCE-CONFIRMED |
| D-32 | Shutdown does not stop workers/Chromium | VERIFIED (source) |
| D-33 | Software-decode marker survives abnormal exit | HISTORICAL + SOURCE |
| D-34 | Preview cache reconciled twice on the main thread | VERIFIED (source) |
| NEW-01 | 5 editor contract tests fail in the fenced path | VERIFIED (runtime); stale mocks + missing null guard |
| NEW-03 | 8 shell library failures (3 deterministic worker-clock) | VERIFIED (runtime) |
| R-N3/4/5 | Keyframe sampler drift | SOURCE-CONFIRMED |
| A-N1 | cpal 3× stride bug on >2-channel devices | SOURCE-CONFIRMED |

## S2/S3 - security and legal

| ID | Defect | Class |
|---|---|---|
| D-37 | Bundled FFmpeg GPLv3 with no corresponding-source offer found | VERIFIED (licence text + bundle config) |
| D-36 | Bootstrap runtime download/extract has no hash/signature/size check | VERIFIED (source) |
| D-39 | SSRF checks literal IPs only | SOURCE-CONFIRMED; exploitability UNVERIFIED |
| D-40 | CSP allows `unsafe-eval`/`unsafe-inline`; broad asset scopes | VERIFIED (config) |
| SH-N-05/07 | Recorded in the register | SOURCE-CONFIRMED |

## Known-red test baseline (must stay visible)

- 5 editor TS failures: integrated-four-panel ×2, native-command-snapshot ×1, native-content-driver-contract ×2.
- 8 shell library failures (3 deterministic worker-clock failures reproduce with `--test-threads=1`).
- 4 VCS three-representation failures.
- 1 evaluation text-shadow failure.
- 2 GPU `cold_start` load flakes (pass isolated).
- 1 `diff-based-undo` timing flake (passes alone).

**Policy:** no failing test is deleted or weakened to get green. Each is fixed or explicitly quarantined with a tracked reason.

---

## Master-register requirements (accepted correction)

- **The counts are not unique defects.** 43 registered + 46 new + 91 referenced may overlap. `DEFECT_REGISTER.json` remains the machine-readable authority with deduplication and traceability; this catalogue is the human-readable consolidation.
- **Every defect ID becomes an explicit master-checklist entry** (`00_MASTER_UNIFICATION_CHECKLIST.md`) - never a grouped line such as "fix remaining rendering findings". Each entry names its exact affected behaviour, owner, implementation requirement, regression test and dependency.
- **Each row carries:** Finding ID · Severity · Evidence class · Current location (rechecked) · Required behaviour · Implementation owner · Shared dependencies · Regression test · Integration test · Status · Evidence (commands, logs, revision).
- **TL-N01 and NEW-02 stay hypotheses** until their reproduction/instrumentation requirements are satisfied. They are not marked fixed because the surrounding architecture changed.
- **A defect leaves the open checklist only after its regression test passes after the last relevant mutation.** It may also leave as *Superseded with evidence* or *Accepted limitation with approval* - never by silently disappearing.
