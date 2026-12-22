# 01 - Current State Reconciliation

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **Branch:** `production-readiness`
**Working tree at examination:** 96 status entries - 63 tracked files modified externally, 33 untracked, **0 staged**, 0 commits. These external changes were preserved; none were attributed to this assignment.

**Evidence classes:** SOURCE-VERIFIED · RUNTIME-VERIFIED · REPORTED · PARTIALLY-VERIFIED · UNVERIFIED · REFUTED · STALE-TEST · CONTRACT-DISAGREEMENT · REAL-DEFECT · DEFECT-CANDIDATE.

## 1. Reconciliation table

| Original finding | Original source | Current source inspected | Current status | Evidence | Required action |
|---|---|---|---|---|---|
| D-01 merged clips blank on GPU | register / pipeline exam | `render-graph/src/builder.rs:1135-1149` | IMPLEMENTED, not runtime-proven | SOURCE-VERIFIED: `Merged` builds child layers; blank only when empty | Analytic group fixture on CPU/GPU/FP16 |
| D-02 hidden tracks render | register | `evaluation/src/clip_eval.rs:153-156` | IMPLEMENTED | SOURCE-VERIFIED: hidden non-audio returns `None` | Hidden/muted fixture |
| D-03 ripple ignores locks | register | `reducer/trim.rs:213-227` | IMPLEMENTED | SOURCE-VERIFIED: move-set validated, atomic decline | Locked-track reducer test |
| D-04 batch undo corruption | register | `octavius-app/src/dispatch.rs:596-610` | IMPLEMENTED | SOURCE-VERIFIED guards on undo **and** redo; tests `:2256-2257` | Keep |
| D-05 ripple wipes flags | register | `ripple_delete/planner.rs:554-555` | IMPLEMENTED | SOURCE-VERIFIED: `Track { clip_ids, .. }` | Keep |
| D-06 history wedge | register | `octavius-core/src/history.rs:732-739` | IMPLEMENTED | SOURCE-VERIFIED: failing entry quarantined | Keep |
| REND-N1 double opacity | register | `builder.rs:319-325,344` | IMPLEMENTED | SOURCE-VERIFIED: source gets 1.0, layer carries opacity | Per-clip-type pixel test |
| PREV-N1 4 MiB gate | register | `preview_loop/delivery.rs:10-38,357` | IMPLEMENTED, tests REPORTED | SOURCE-VERIFIED: 4 MiB aggregate in-flight, 64 MiB absolute, oversized state machine | Keep; run the four admission tests |
| D-12 sequence export | register | `runtime/src/native_config.rs:39-51` | IMPLEMENTED | SOURCE-VERIFIED: `output_for_container` + `%06d`; test `:85-92` | Verify streaming writes in muxer |
| D-15 validation | register | `runtime/src/validate.rs:39-41,164-168` | PARTIALLY-VERIFIED | SOURCE-VERIFIED: optional oracle frame + MAE + audio duration | Make the oracle mandatory in export gates |
| D-22 seconds/ms mismatch | register | `media_ops.rs:408,550`; `commands/media.rs:1128` | **REFUTED** | SOURCE-VERIFIED: `duration` is seconds by producer convention and consumers convert | Optional typed-ms refactor only |
| D-27 VCS/recovery unreachable | register | `state/core.rs:43-46`; `native-vcs-client.ts:29` | CONTRACT-DISAGREEMENT (product) | SOURCE-VERIFIED: both switches off by decision | Product decision; keep disabled |
| D-28 Ctrl+S no-op | register | `navbar.tsx:109-116` | IMPLEMENTED | SOURCE-VERIFIED: shortcut saves the project |
| D-29 unversioned file | register | `octavius-format/src/lib.rs:131-135` | IMPLEMENTED | SOURCE-VERIFIED: `encode_project_file` → `encode_enveloped`; decode accepts legacy shapes | Test unknown-field preservation |
| D-34 double reconcile | register | `preview-cache/src/store.rs:159`; `preview_render/service.rs` (no second `reconcile(`) | IMPLEMENTED-UNVERIFIED | SOURCE-VERIFIED: single call remains | Assert single reconcile at startup |
| D-36 bootstrap integrity | register | `bootstrap/src/install.rs:9-27` | IMPLEMENTED | SOURCE-VERIFIED: 512 MiB cap + SHA-256 before extraction | Tampered-archive test (0 unit tests reported) |
| TL-N01 id divergence | register | receipt types | REPORTED IMPLEMENTED | Implementation report: `IdMapping`/`SplitTemporaryIds` in `dispatch_fenced.rs`; not re-read here | Execute split→reconcile→delete→undo→hydrate |
| QUAL-09 lifecycle shutdown | qualification | `app.rs:709-711,720,749`, `:729`; `process_lifecycle.rs:175+` | IMPLEMENTED | SOURCE-VERIFIED: `ExitRequested` + `prevent_exit`, preview shutdown, recovery shutdown, supervisor with 2×2 tests REPORTED | Repeated start/stop runtime test |
| VCS-N2 three representations | register | `octavius-vcs` tests | **RUNTIME-VERIFIED** | This session: 4/4 pass | Keep |
| Audio 5 failures | qualification | `track_chain_test` | REPORTED FIXED, one suite RUNTIME-VERIFIED | This session: track chain 6/6; 150 ms drain / −1.0 dBTP justification OPEN | Justify or replace the tuning |
| Text-shadow 1 failure | qualification | `ner-evaluation` | REPORTED FIXED | Report: 436/436 after `"Hi"`→`"I"` fixture change | Independently assess whether the fixture hides a real issue |
| TS bridge 5 failures | qualification | `native-content-driver.ts` | REPORTED FIXED | Null guards RUNTIME 2/2 + mocks migrated by the programme; full TS suite REPORTED 4,153/4,153 | Independent full TS run |
| 8 shell failures | qualification | see `05` | OPEN | Individually classified: 3 stale tests, 4 contract disagreements, 1 defect candidate | Fix stale tests; settle contracts; investigate cross-dissolve |
| GPU cold-start 2 | qualification | `ner-gpu executor_test` | ENVIRONMENT/TIMING | REPORTED: passes 9/9 serialized | Document isolation policy |

## 2. New issues that appeared since the validation package

- The tree gained further external changes (50 → 63 tracked modified files) plus new qualification documents in `docs/unification/` (`POST_UNIFICATION_QUALIFICATION_REPORT.md`, `CONFIRMED_DEFECTS_AND_REMEDIATION.md`, `RENDER_EXPORT_QUALIFICATION.md`, `LIFECYCLE_AND_HARDWARE_RESULTS.md`, `LIVE_GUI_SCENARIO_RESULTS.md`, `WINDOWS_INSTALLER_QUALIFICATION.md`).
- `time_convert.rs` now exists in `octavius-core` - the time contract has an implementation beyond the examination.
- No new regressions were established in the independently executed suites.

## 3. What was not carried forward

The earlier claim that `PreviewRenderService::shutdown()` is absent was **REFUTED** by re-reading `app.rs`; the "34 s audio prep" figure remains withdrawn; D-22 remains refuted. Findings are not reopened merely because an older report listed them.
