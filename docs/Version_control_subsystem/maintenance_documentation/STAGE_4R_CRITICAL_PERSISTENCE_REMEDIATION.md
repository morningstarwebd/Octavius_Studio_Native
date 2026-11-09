# Stage 4R — Critical Persistence Remediation (implementation complete, pending independent re-audit)

**Date:** 2026-11-09 · **Ruling:** Stage 4 verdict FAILED; Stage 4R authorized narrowly by the user's Stage 4R directive. HEAD `189f806e`; no commits, no pushes, no lockfile/manifest edits. **Do not treat this record as an acceptance record — independent re-audit is required before Phase 6.**

**Scope:** C-1 (chunk GC), C-2 (rollback safety), C-3 (dry-run observational), regression tests, C-5 reference-projection audit. No unrelated fixes were applied.

## 1. C-1 — GC now retains reachable chunks (FIXED, verified)

**Files:** `rust/engine/crates/octavius-vcs/src/maintenance/gc.rs` (sweep compares full sha-256 reconstructing prefix + suffix; the 2-char directory prefix is prepended to the 62-hex filename); `src/objects_chunked.rs::list_chunk_hashes` (returns full hashes, matching `manifest_chunk_hashes`).

**Verification evidence:**

- `gc_chunk_probe` fresh after rebuild: `reachable_chunks=25`, `pruned_chunks=0`, dry-run `would_prune=[]`.
- `gc_baseline` fresh: 3-commit repo, dry-run `pruned=0/0/0/0`, no file changes (only `.lock` diagnostic — by design, it is the one volatile file written on lock acquire).
- `gc_safety_test::reachable_snapshot_survives_real_gc_and_reopens` — real GC (non-dry-run) executed on a populated repo, then a **fresh `VcsEngine::open_or_init` + `load_active_project()` round-trip**; canonical hash equals pre-GC hash.
- `gc_safety_test::safety_pinned_commits_survive_gc_and_chunks_decode` — real GC; pinned snapshot manifest and every chunk file decode afterwards.

## 2. C-2 — Rollback registers safety ref in authoritative manifest (FIXED, verified)

**Files:** `rust/engine/crates/octavius-vcs/src/operations/history.rs::rollback_branch` (registers `SafetyRef { commit: old_head, reason: branch_rollback:<branch>, created_at: now_ms, expires_at: None }` into `refs.json::safety` before `update_branch_head` is called); `src/maintenance/gc_roots.rs` (4b projection loop now skips `<id>.meta.json` companions — they carry metadata, not a bare commit id).

**Verification evidence:**

- `gc_safety_test::rollback_registers_safety_ref_in_manifest_and_projection` — after rollback, `refs.json` lists exactly one safety ref with the pre-rollback HEAD; projection file exists alongside its `.meta.json`.
- `gc_safety_test::safety_pinned_commits_survive_gc_and_chunks_decode` — after rollback + real GC, the rolled-back-from commit and all its chunks survive.
- `gc_lease` fresh (rebuilt probe): `c3 commit survives GC via safety ref` PASS; `c2 survives lease release via safety-ref ancestry` PASS; total 6/6 PASS.
- `gc_scale_test.rs::clear_safety_refs` (test helper) now clears both the projection files and the `refs.json::safety` entries — without this the old "safety-pin is clearable" test semantics would silently change (the manifest entry would outlive the file deletion).
- `generation_invariants_test::test_consecutive_compensations_generation_strictly_monotonic` remains green (two saves per rollback + their monotonic generations, asserted).

## 3. C-3 — Dry-run GC is observational (FIXED, verified)

**Files:** `src/maintenance/gc.rs` (passes `dry_run` into `collect_roots`); `src/maintenance/gc_roots.rs` (takes `read_only: bool`; uses `build_dag_index_in_memory` in dry-run — no `objects/dag-index.json` write); `src/dag_index.rs` (extracted `compute_and_verify_entries` + `build_index`; `build_dag_index_in_memory` builds and validates the index without persisting).

**Verification evidence:**

- `gc_safety_test::dry_run_is_observational` — all files under `.octavius-vcs` hashed before and after dry-run; byte-identical except `.octavius-vcs/lock` (by-design volatile diagnostic; see Stage 2 S2-3).
- `gc_baseline` fresh: dry-run makes no repository-file changes besides the lock (previously it mutated `objects/dag-index.json`).
- `gc_chunk_probe` fresh: dry-run `would_prune=[]`; nothing changed.

## 4. Regression tests (added)

`tests/gc_safety_test.rs` (6 tests):

| Test | Result |
|---|---|
| `rollback_registers_safety_ref_in_manifest_and_projection` | PASS |
| `reachable_snapshot_survives_real_gc_and_reopens` | PASS |
| `safety_pinned_commits_survive_gc_and_chunks_decode` | PASS |
| `dry_run_is_observational` | PASS |
| `projection_is_rebuilt_by_next_manifest_save` | PASS |

**Suite-wide measures:** 699/0 full suite run (694 baseline + 5 new tests), all crash/durability suites green, including the rolled-forward rollback GC path (`gc_scale_test`'s `clear_safety_refs` updated to also clear the manifest map — its previous semantics were file-only, which after C-2 would silently restore the safety pin).

## 5. C-5 — Reference-projection audit (separate workstream, read-only inspection)

All six reference classes, their manifest representation, projection behavior, creation/deletion path, GC-root participation, and recovery behaviour after interrupted sync:

| Reference | Authoritative | Projection | Create/Update | Delete/Unregister | GC root | Recovery |
|---|---|---|---|---|---|---|
| Branch heads | `refs.json::branches` (+`refs/heads/<id>`) | `refs/heads/<id>` + `.meta.json` | `save_version`→`save_merge_commit`→create_branch | never (no delete op exists) | yes | next sync reconstructs |
| Detached HEAD | `refs.json::head.detached_commit` | `HEAD` file | operation sets it | same | yes | next sync reconstructs |
| Milestones | `refs.json::milestones` | `refs/milestones/<id>` + `.meta.json` | `create_milestone` | `delete_milestone` (checks `protected`) | yes (manifest) | next sync reconstructs — but see MF-1 |
| Safety refs (rollback) | `refs.json::safety` (registered by rollback after C-2) | `refs/safety/<id>` or `<id>.txt` + `.meta.json` | `rollback_branch` (after C-2: registered first) | none | yes | next sync |
| Safety refs (explicit API) | same `refs.json::safety` map | same projection | `safety.rs::create_safety_ref` / `move_safety_ref` | no remove API exposed | yes | next sync |
| Active leases | `leases/<id>.json` (not manifest; deliberate) | file is the record | `acquire_lease` | `release_lease` or GC expired-lease prune (real run only) | yes (pin) | GC protects until expiry |
| Active transactions | `transactions/` journal | n/a (journal-cultivated) | `begin` | GC covers active tx; abandoned tx recovered | yes | `recover_interrupted_transactions` |

**Catalog of projections that were never audited before this stage:** safety refs. Finding: after C-2, the projection file is written with the authoritative id + `.meta.json`; `refs_manifest.rs::sync_projections` deletes only files whose base name (suffix stripped `.meta.json`) is not in the corresponding manifest map — i.e., orphans in `refs/safety/` not present in the manifest are silently removed (expected behavior for an authoritative manifest; consistent with milestones).

**Reference-projection mismatch / silent drop candidates inspected:**

1. No branch deletion API exists — dropped branches cannot create orphan projections. (Elevated `repo_read_commit` errors propagate; the manifest never loses a live branch.)
2. Milestone deletion goes through `RefsManifest::save` → `sync_projections` → projection files removed correctly; protected flag enforced.
3. Detached HEAD — no mutation path exists in current public API; projection follows `manifest.head`; cannot be silently dropped.
4. Active transactions pin the pre- and target heads; GC covers them only while the view passes `blocks_mutations()` or is pending-pinned; clean-up of expired or long-lived abandoned transactions is outside scope but safe.

**C-5 findings (for separate authorization, NOT fixed):**

- **MF-1 (Low):** `create_milestone` does not validate that `commit_id` is a 64-hex existing commit; an invalid commit id is only caught at first GC roots load (`GC aborted: ...unreadable`) or never, leaving a permanently unusable repo until the milestone is removed. Not a data-loss defect; a UX/validation gap. Classify: Low.
- **MF-2 (Low):** `delete_milestone` rejects protected milestones but does not confirm the milestone exists or that the underlying object file survives; not a data-loss defect.
- **MF-3 (Info):** `release_lease` silently no-ops on missing file — intentional idempotence; documented.
- **No new silent-drop defects were identified.** The projection-sync deletion convention (remove files not listed in the authoritative manifest) is consistent across heads, milestones and safety — and is fail-closed: missing projection → re-created on next sync; unlisted file → deleted on next sync.

**Milestone commit_id validation gap (MF-1) is out of this stage's authorized scope** and is documented for a separate authorization decision.

## 6. Verification summary

| Check | Result |
|---|---|
| Engine tests | **699/0 passed** (694 baseline + 5 new) |
| format tests | 12/12 passed |
| core tests | 219/219 passed |
| Crash / durability suites (crash_integration 20/20, crash_recovery 1/1, subprocess_crash 5/5, subprocess_crash_post_publication 7/7, migration_crash 12/12, journal_integrity 4/4, cross_process_lock 4/4, gc_scale 8/8) | all PASS |
| gc_chunk_probe fresh (open/manifest/reopen paths) | all PASS |
| gc_safety_test (5 tests — real GC, reopen, canonical hash match) | all PASS |
| Repository immutability during this stage | HEAD `189f806e`; 132 modified/untracked files; 0 staged |

## 7. Files changed by Stage 4R (8 files)

1. `rust/engine/crates/octavius-vcs/src/maintenance/gc.rs` — `dry_run` threaded into roots collection; chunk-sweep full-hash comparison (C-1 fix).
2. `rust/engine/crates/octavius-vcs/src/maintenance/gc_roots.rs` — `read_only` flag; skip `.meta.json` companions when reading safety projections.
3. `rust/engine/crates/octavius-vcs/src/objects_chunked.rs` — `list_chunk_hashes` returns full hashes (consistent with `manifest_chunk_hashes`).
4. `rust/engine/crates/octavius-vcs/src/dag_index.rs` — extracted `compute_and_verify_entries` + `build_index`; added `build_dag_index_in_memory`.
5. `rust/engine/crates/octavius-vcs/src/operations/history.rs` — `rollback_branch` registers safety ref in `RefsManifest::safety` before `update_branch_head`.
6. `rust/engine/crates/octavius-vcs/tests/gc_safety_test.rs` — new regression test file (5 tests).
7. `rust/engine/crates/octavius-vcs/tests/gc_scale_test.rs` — `clear_safety_refs` helper now also clears `manifest.safety`.
8. Removed stale `use std::fs;` from history.rs (no longer needed).

Plus untracked `PHASE_5_ACCEPTANCE_RECORD_REOPENING_2026-11-09.md` documenting the original findings and the current state; `PHASE_5_ACCEPTANCE_RECORD.md` header carries the same note.

## 8. Explicitly not done

- No acceptance of Phase 5 (reopening note remains; independent audit required).
- No Phase 6 work.
- No commits, pushes, formatting sweeps, or lockfile/manifest edits.
- No MF-1/MF-2/MF-3 fixes (out of scope).
- No benchmark rerun (decided by user pending independent verification).

## 9. Independent re-audit required

This record is an implementation report. It is NOT an acceptance record. Stage 4R completion is only meaningful after independent re-audit of:

- Real GC followed by HEAD snapshot decode and canonical hash equality on a repo with both rich chunks and empty partially-written snapshots,
- Real rollback followed by real GC followed by readout of the safety-pinned history,
- Dry-run on a large repo with an intentionally corrupt manifest (must not write and must fail loudly without altering the repo),
- The exact C-1 probe configuration that originally found the defect (this document's §1 is reproducible from `%TEMP%\opencode\stage2_probe\stage4\*`).
