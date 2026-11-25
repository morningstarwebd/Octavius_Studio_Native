# Phase 5 Acceptance Record — REOPENED (2026-11-09, Stage 4)

**Status:** OPEN — BLOCKING FOR PHASE 6 AND PHASE 7.
**Authority:** user directive accepting Stage 4's verdict (Stage 4 failed).
**Scope:** records the two Critical defects discovered during Stage 4 verification; no code change has been made. HEAD `189f806e`; nothing staged/committed/pushed.

---

## 1. C-1 — GC deletes every reachable chunk (critical, reproducible)

**File / function:** `rust\engine\crates\octavius-vcs\src\maintenance\gc.rs`, chunk sweep ("\// 8d. Chunks — collect only those unreferenced by any SURVIVING manifest") and `crates\octavius-vcs\src\objects_chunked.rs` (`list_chunk_hashes`: strips `.chunk` but keeps the 2-character directory prefix, producing 62-character file names).

**Mechanism of failure:**

- `roots.reachable_snapshots` × `manifest_chunk_hashes` (full 64-character hashes) → `referenced_chunks`.
- The sweep computes `file_name` (62 characters, prefix-stripped because the 2-char directory is not part of the filename) and compares against an unprefixed `surviving_chunks` set → the `.contains` never matches.
- The sweep therefore deletes **all** chunk files, including chunks belonging to reachable snapshots.

**Observed result on a scratch repo (`%TEMP%\opencode\stage2_probe\stage4\gc_chunk_probe`):**

- `manifest_chunk_hashes` returns 24 chunks for each of the 2 reachable snapshots (correct).
- `garbage_collect(…, dry_run=true)` still reports `reachable_chunks = 25` and lists all 25 as `would_prune` — the skip branch never fires.
- `garbage_collect(…, dry_run=false)` reports `pruned_chunks = 26`; `snapshot-manifests` 1 remain, `chunks` are 25 (of which all are collected), `commits` are 2 still reachable — yet every chunk of every snapshot is gone.
- A fresh-process `load_active_project()` fails: the repository is unreadable after the run; `verify_integrity` reports `corrupt_snapshots > 0`.

**Blast radius:**

- Any chunked-snapshot repository where real `garbage_collect(…, dry_run=false)` has been called since Phase 5. The mismatch is unconditional; `reachable_chunks` is computed correctly but never consulted in the sweep.
- The Phase 5 acceptance criterion "GC protects all live and recoverable data — MET" is void.
- Phase 4's safety-network story for rollback is also broken (see C-2).

**Existing test gap:** the GC suite asserts `would_prune` contents and `pruned_commits` ordering across many phases but never asserts that a chunk belonging to a reachable snapshot survives, nor that `load_active_project()` decodes successfully after a real non-dry-run GC.

## 2. C-2 — `rollback_branch`'s advertised safety reference is erased by the next manifest write (critical)

**File / function:** `rust\engine\crates\octavius-vcs\src\operations\history.rs::rollback_branch` combined with `repository\mod.rs::update_branch_head` and `repository\refs_manifest.rs::save → sync_projections`.

**Mechanism of failure:**

- `rollback_branch` writes `refs/safety/rollback_<branch_id>_<ts>.txt` via `let _ = …` (swallowing any error), then calls `repo.update_branch_head(branch_id, target_commit_id, "rollback", …)`.
- `update_branch_head` calls `manifest.save(&self.root, …)`.
- `sync_projections` rewrites HEAD, `refs/heads/*`, `refs/milestones/*`. It also loops over `refs/safety/` and **deletes every file whose id is not in `manifest.safety`** — `manifest.safety` is `{}` because `rollback_branch` never registers the safety reference in the manifest.
- The safety file is therefore deleted in the same rollback call; `manifest.safety` stays empty forever.

**Direct evidence:**

- Before rollback: `refs/safety/` empty.
- After `rollback_branch` (successful): safety file was written (`safety after rollback` shows only files my probe wrote, not a rollback safety one); `refs.json` shows `"safety": {}`.
- Real GC then prunes the formerly reachable-but-rolled-back-from history unconditionally.

**Blast radius:**

- The user-facing rollback operation appears to succeed but leaves no safety reference. Whatever the rollback was intended to protect (the rolled-from branch) is exposed to the next GC pass.
- This is not a false positive: the combined Interaction with C-1 means a single `rollback_branch` followed by GC can make the entire history unrecoverable.

## 3. Medium finding — C-3: dry-run GC mutates the dependency-index cache

In `s4_gc_baseline`, `garbage_collect(…, dry_run=true)` modified `.octavius-vcs/dag-index.json`. Dry-run must be observational; it must not write repository files.

## 4. Medium finding — C-5 (projection audit scope)

The `sync_projections` deletion-by-projection-removal pattern that C-2 relies on is applied uniformly for `refs/heads/`, `refs/milestones/`, and `refs/safety/`. Any authority manifest that does not register every externally materialized reference (milestones, safety, leases, detached head via `head.detached_commit`) will have those files silently removed by the next `RefsManifest::save`. A full audit of all reference materialization against the manifest is required.

## 5. Stage 4 verdict and disposition

- **Stage 4 FAILED** — two reproducible Critical defects.
- **Phase 5 verdict reopened** — the GC safety claim is struck.
- **Phase 6: BLOCKED.** No editor integration.
- **Phase 7: NOT AUTHORIZED.** No final production acceptance.
- **Stage 4R** — targeted remediation requested by the user; not authorized by this record. Repair, regression, and independent audit to be scoped separately.

## 6. C-4 and contention note

The two-process saver contention probe produced:
- `CHILD_A`: 3/3 lock-rejected saves (Windows `share_mode=0` exclusion), 0 commits published.
- `CHILD_B`: 3/3 succeeded, 3 new commits, final integrity is healthy, log is clean — no corruption.
- The asymmetry is an artifact of the scheduling order of the two spawned children in that run; it is not an engine property. The assertion that matters — that integrity survives OS-lock arbitration — holds.

## 7. Interaction of C-1 and C-2

Rollback never protected the rolled-from history (C-2). A running GC after the rollback (C-1) in this repository deletes every chunk of every manifest, including the rolled-from branch tip and everything beneath it, while leaving a `refs.json` generation that appears consistent. Recovery of the pre-rollback state from disk after GC-apply is not possible in this repository. Migration recovery is owned by Stage 4's crash matrix in the full test suite; that does not cover the invariant violation introduced by C-1.

## 8. Proven and not proven

**Proven by evidence:**
- C-1 exists; C-2 exists; C-3 exists (Medium); C-5 scope (Medium, by inspection).
- Crash matrix (child-process aborts, §10.8 recovery): 54/54 in test suite.
- Fail-closed behavior of every rejected operation: zero partial publication (HEAD/refs/reflog/lock unchanged in every rejection case).
- Conflict taxonomy: ScalarDivergence, OrderConflict, ModifiedDeleted, DanglingReference all reachable in production paths and exercised. `ModifiedDeleted` and `OrderConflict` refuse to publish in the failing-modifier direction. `DanglingReference` refuses to publish in both directions.

**Not proven / NOT VERIFIED:**
- `OrderAmbiguous`: not produced in this stage; `OrderConflict` is the closest observed bucket.
- `project.relationships`: arm is `Unsupported` by inspection; no valid-side topology produced the conflict.
- Real GC on any user-material Octavius project repository was never found (no `.octavius-vcs` directories under the project root on this machine); all observed repos are scratch fixtures. Whether any such history ran GC cannot be established from this machine.

## 9. Required repair sequence (requested — not authorized)

1. C-1: restore a canonical full-length hash comparison in the chunk sweep; and the `list_chunk_hashes`/`surviving_chunks` type contract must be the same value.
2. C-2: register the rollback safety reference in `manifest.safety` before (or with) the atomic save; keep it un-projected only after the save manifest records it.
3. C-3: dry-run GC must not write `dag-index.json` nor any other repository file.
4. C-5: full projection audit for all reference classes (heads, milestones, safety, leases, detached head).
5. Regression: fresh test that saves 3 commits, runs real non-dry-run GC on a chunked repository, reopens the repository, and asserts HEAD loads and the canonical hash matches the pre-GC snapshot.
6. Re-audit C-1/C-2 with the same probe suite used to discover them; retire this document only when both Critical items are closed with evidence.

## 10. Repository boundaries — nothing staged/committed/pushed by this reopening

HEAD `189f806e36f6b8b1659f32c3699ac0224753dc97`. 132 modified/untracked files; 62 maintenance documents; one new document (`PHASE_5_ACCEPTANCE_RECORD_REOPENING_2026-11-09.md`) added by this reopening. No commits have been made.
