# Independent audit — native clipping subsystem (2026-11-26)

Auditor: fresh-context agent with no implementation history. Read-only source inspection; it did not execute tests or modify files. Verdict on first pass: **FAIL**.

## Findings and remediation status

| Sev | Finding | Status after remediation |
|---|---|---|
| **Critical** | Deleting a persisted result set deleted MP4s that already-imported timeline clips reference in place → committed project content silently breaks. | **Fixed**: `octavius_clipping_delete` now refuses while any clip or media asset references files in `sets/<clip_id>/` (`CLIPPING_RESULTS_IN_USE`); the results dialog asks for confirmation. Pure helper `paths_reference_set` has a unit test. |
| **High** | Every preview `output_path` omitted the `sets/` directory, so no video preview could load. | **Fixed**: DTO conversion now receives `ClipSetStore::root()` (`data_root/sets`). |
| **High** | Corrupt/id-mismatched persisted sets were reported as "no results" and could be overwritten by a new run. | **Fixed**: `ClipSetStore::exists` distinguishes missing from corrupt; corrupt sets return a typed error. |
| **High** | Re-running a job overwrote published media before the new set was validated; cancel/failure could leave metadata paired with partial MP4s; no single-flight guard. | **Fixed**: renders go into a job-private staging dir, are published with job-unique filenames by rename, metadata is saved last; a second job for the same clip is rejected while one is running. |
| **Med-High** | `render_outputs` from persisted JSON were not validated on load/import → path traversal could import an arbitrary file. | **Fixed**: `ClipSetStore::validate_output_name` runs on save and load; test added. |
| **Medium** | Import batch had no relationship validation; rollback bumped revision without notifying UI. | **Fixed**: `validate_project_relationships` runs on the candidate batch before publication; failure path emits `octavius://project-changed`. Full adapter `validate_all` publication gate is still **Deferred**. |
| **Medium** | Ranking used summed segment duration instead of Trimora's span duration. | **Fixed**: `hard_constraints` uses `ClipCandidate.duration` (span); dedicated regression test added. |
| **Medium** | Embeddings were FNV+IDF, not the Python offline fallback. | **Fixed**: MD5 bucket, raw counts, L2 norm — byte-exact fallback port; tests updated. |
| **Low** | Stale `asset_fingerprint` never compared; job entries grew without bound; caption-engine cancel mapped to MediaIo; chunk-plan values computed then discarded. | **Partially fixed**: job entries now removed on terminal events; caption cancel mapped to `Cancelled`. Fingerprint check and dead chunk-plan computation remain **Deferred** (no output effect; documented). |

## Verified as accurate

Stage order for clip-producing stages; candidate triple generation/pruning/duration penalty/flow; feature text-only path; segmentation interpolation and merge; ranking hard constraints, stage penalties, final blend and tie-break; ffmpeg concat arguments; artifact-only branch isolation; artifact-only semantic branches; line limits for new files; UI/native separation; historical-preview and stale-revision guards in import; contract test presence.

## Claim corrections made

- Implementation report no longer claims MD5/IDF equivalence; it now states byte-exact fallback.
- Ranking-duration claim corrected to span, matching `production_pipeline.py:811`.
- Test counts updated to **38 engine / 4 frontend**.
- "Independently audited" status updated from Deferred to Done-with-remediation, with explicit note that no second independent audit has run.

## Remaining work before acceptance

1. Second independent audit of the remediated code.
2. Real E2E with an installed Whisper model, including the critical sequence: import clips → delete results → verify imported clips still play → save → fresh-process reopen.
3. Full publication gate (`create_core_subsystem_registry().validate_all`) in `clipping_import`, not just relationship validation.
4. Cancel mid-ffmpeg (currently checked between clips only), fingerprint-based stale-result detection, and removal of the unused chunk-plan computation.
5. Tests for the Tauri commands/events and DTO path construction (currently only static contract assertions + a Rust helper unit test).
