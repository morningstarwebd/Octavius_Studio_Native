# Wave 1 and PA Acceptance Reconciliation

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`
Status vocabulary: IMPLEMENTED-SOURCE-VERIFIED · IMPLEMENTED-INTEGRATION-TESTED · PARTIAL · NOT IMPLEMENTED · BLOCKED.

## 1. Wave 1 requirements

| Requirement | Status | Evidence |
|---|---|---|
| **CMD-01** Canonical command semantics (one descriptor, history policy, no silent clipboard no-op, applied/no-op/error) | **PARTIAL** | IdMapping + atomic delete + idempotency implemented (`dispatch_fenced.rs:56-72,202-210,330-357`; `reducer/clips.rs:8-11`). No exhaustive `CommandSemantics` descriptor exists; history policy still per-entry-form. |
| **CMD-02** Integration qualification | **PARTIAL** | The fenced identity scenario now executes (split → mappings → move → delete → undo → redo → hydration) in `verify/timeline-parity.mjs`. The complete workflow including save → hydrate through the real project file is not yet covered. |
| **TIME-01** Canonical source-time mapping adopted by callers | **PARTIAL** | `time_convert.rs` exists (owner-delivered); `timeline_ops.rs:30-39 source_at_ms` remains a separate implementation; caller migration not verified. |
| **TIME-02** Content vs viewport duration | **IMPLEMENTED-INTEGRATION-TESTED** | `content_upper_ms` = content extent; `select_duration` unchanged; core selectors 11/11; the three worker-clock tests pass in the final shell run. |
| **HIST-01** History policy and identity | **PARTIAL** | Batch guards (`dispatch.rs:596-610`), quarantine (`history.rs:732-739`); no per-command strategy; identity through undo/redo partially exercised by the new identity scenario. |
| **KEYFRAME-01** Keyframe architecture | **NOT IMPLEMENTED** | Three samplers remain; no golden corpus. |

## 2. PA-01..PA-12

| ID | Criterion | Status | Evidence |
|---|---|---|---|
| PA-01 | Split produces valid identity mappings | **PASS (executed)** | Identity scenario: 2 mappings, `entityKind = clip`, temporary ids `tmp-left-1`/`tmp-right-1` named in the receipt |
| PA-02 | Mapped ids exist in the committed project | **PASS (executed)** | Assertion over every mapping |
| PA-03 | Invalid deletion rejected without mutation | **PASS (executed)** | Unit test `dispatch_fenced.rs:584` plus the harness: unknown-id delete returns `applied = false`, no committed receipt, project unchanged |
| PA-04 | Undo restores the expected state | **PASS (executed)** | Hydrated TS undo matched the Rust step |
| PA-05 | Redo restores the edited state | **PASS (executed)** | Matched |
| PA-06 | Hydration preserves ids and semantics | **PASS (executed, subset)** | Fresh EngineStore from the Rust project addressed the mapped id and followed move/delete/undo/redo. Revision/envelope semantics and selection not yet asserted |
| PA-07 | Revision progression correct | **PASS (executed)** | `base.revision + 1 == result.revision`; undo fence reported |
| PA-08 | Relevant fields compared, not canonicalized away | **PARTIAL** | The identity scenario compares real ids; the state loop still uses the documented exclusions (`sceneMoveableRef`, empty arrays, `solo:false`) |
| PA-09 | All eight rates pass | **PASS for state parity** | 144 operations across 8 rates, 0 diffs. The identity scenario runs at one rate |
| PA-10 | Applied / no-op distinguished | **PARTIAL (improved)** | Receipt outcomes asserted for split and move; history depth asserted for delete/undo/redo (adds one, pops one, restores one); unknown-id decline asserted. The main state loop still does not compare `applied` step by step |
| PA-11 | Idempotent retry | **PASS at unit level** | `dispatch_fenced.rs:466-475` receipt replay test; not repeated in the harness |
| PA-12 | Common-universe command coverage | **NOT DONE** | The common universe is not yet classified; clipboard/speed/reverse/merged not in the script |

## 3. Summary

| Status | Count |
|---|---|
| PASS (executed in the harness) | PA-01, PA-02, PA-03, PA-04, PA-05, PA-06 (subset), PA-07, PA-09 (state) |
| PASS at unit level only | PA-11 |
| PARTIAL | PA-08, PA-10, CMD-01, CMD-02, TIME-01, HIST-01 |
| NOT DONE | PA-12, KEYFRAME-01 |

Nothing is listed as complete that was not executed or source-verified.
