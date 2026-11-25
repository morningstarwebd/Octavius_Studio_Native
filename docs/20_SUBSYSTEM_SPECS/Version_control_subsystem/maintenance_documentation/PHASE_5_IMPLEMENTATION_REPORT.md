# Octavius Studio VCS — Phase 5: Storage and Scale — Implementation Report

**Date:** 2026-11-09 · **Status:** Implemented + verified; independent audit follows; acceptance is the directive ruling. HEAD `189f806e`; uncommitted.

---

## 5.1 Chunked snapshots and manifests (`objects_chunked.rs` + storage wiring)

Implements `PHASE_5_1_CHUNKED_SNAPSHOTS_DESIGN.md`:

- **Boundaries:** one content-addressed chunk per top-level `project` key; chunk identity = SHA-256 of canonical chunk bytes; gzip compression is a storage detail.
- **Manifest:** `objects/snapshot-manifests/<snapshot_sha256>.json` — SAME identity as the snapshot object; commits unchanged; chunks at `objects/chunks/<2>/<rest>.chunk`.
- **Dedup:** writer skips rewrite of existing chunks (content-addressed identity); a one-clip edit rewrites only the `clips` chunk. Measured: repo grows **481 KB → 580 KB → 798 KB** for 50 → 500 → 5,000 clips (all versions saved); object file count *drops* at scale (149 files for the 5k project — chunk reuse accumulates).
- **Atomic publication order:** chunks (fsync) → manifest LAST. Interrupted write = no manifest → snapshot invisible to readers; normal save still succeeds (verified by `interrupted_chunked_write_is_fail_closed_until_manifest_completes`).
- **Reconstruction:** manifest loaded → per-chunk bounded read → sha-256 verify → decompress bounded verify → root rebuilt via the shared deterministic algorithm → bytes **must hash to the snapshot's own id** — anything else is a typed IntegrityViolation. Synthetic in-memory SnapshotObject returned; all existing call sites untouched.
- **Fallback invariant:** canonical-shape or self-verify failure → legacy single-payload snapshot object written instead. Chunking never fails a save; legacy remains readable forever.
- **No format migration** runs or exists. Historical (pre-5.1) snapshots stay authoritative.

Tests (`chunked_snapshot_test.rs`, 6/6): byte-identical build/reconstruction round-trip; dedup across saves (delta ≤ 3 new chunks on one-clip edit); preview/restore through chunked storage; manifest tamper → typed error; missing chunk → typed error; interrupted write → fail-closed until a fresh save publishes cleanly; `input_hardening_test` retargeted (legacy .snap vs manifest/chunk both covered). Suite paths all flow through the chunked path (all durability/persistence/lifecycle tests exercise it).

## 5.2 DAG indexing and history pagination (`dag_index.rs`)

- Persisted, derived, rebuildable: `objects/dag-index.json`; rebuilt transparently whenever validation fails (schema magic/version, count == on-disk objects == entries, entries strictly sorted by `(sequence_number, commit_id)`, **and every ref head (branches, detached HEAD, milestones, safety refs) present**).
- Fail-closed rebuild: any unreadable commit object, or any parent reference missing from the object set → hard error. The DAG can never be partially loaded for a GC or merge decision.
- `history_page(anchor, offset, limit)` — first-parent traversal; deterministic order (sequence DESC, commit_id ASC); byte-stable across calls.
- `ancestors(start)` — the same set the DAG BFS computes; engine API exposed on `VcsEngine::dag_index()` + `history_page()`.
- GC ancestry expansion now consumes the index (fast, safe); merge MCA (R4 closure) stays on its existing verified path.
- Tests (`dag_index_test.rs`, 4/4): ancestor set agreement with `CommitDag` across a linear history; corrupt/stale/miscount/missing-head indices transparently rebuilt; missing-parent refuses rebuild (fail-closed); pagination determinism + reverse-order verification of a 6-commit chain.

## 5.3 Garbage collection at scale (`gc.rs` + `gc_roots.rs`)

High-risk subsystem; fail-closed by design:

- **Roots (unchanged coverage, hardened failures):** branch heads, detached HEAD, milestones, safety refs (manifest + rollback projections), active leases (commit + snapshot pins), active transactions (before/target heads + target project hash). All ancestry expansion now runs through the validated index.
- **False-positive reachability is impossible:** unreadable/corrupt commit object aborts the pass BEFORE any deletion; missing parent references abort likewise (tested in `dag_index_test.rs`; single hard-error path used by GC).
- **Chunk-aware reachability:** manifests are the chunk reachability anchor — a chunk is kept iff some surviving manifest references it (re-scanned after the manifest sweep). Sweep order: manifests → legacy snapshots → commits → chunks. Chunks of collected snapshots are reclaimed; chunks shared with surviving snapshots are never deleted.
- **Dry-run:** lists up to 128 `<kind>:<id>` candidates and deletes nothing (including lease files — those are pruned only in live runs). Report now echoes `dry_run` and carries `would_prune`.
- **Idempotent:** running GC twice always reports pruned=0 on a second pass; lock is held for the entire pass; everything else (leases, milestones, safety refs, transactions) is respected exactly as before.

Tests (`gc_scale_test.rs`, 8/8): dry-run lists + deletes nothing; idempotent repeat; multi-parent merge ancestry kept; milestone + safety ref protections; detached HEAD protection (detached HEAD pins a commit indistinguishable by refs); **pending transaction pins a commit made unreachable by rollback** (and unpinning the transaction lets GC collect it); expired lease does NOT protect; orphaned chunks reclaimed, live chunks survive. Full storage suite green (`storage_integration_test` repaired with proper self-hashing commit fixtures instead of the `{}`-file forge that the new fail-closed GC correctly rejected).

## 5.4 Benchmarks (measurements, not targets)

See `PHASE_5_BENCHMARK_RECORD.md`. All measurements pass through the real publication path (gate → canonicalize → chunk/manifest write). **Chunk dedup is the headline:** repository size grows sub-linearly with project scale (481 KB @ 50 → 797 KB @ 5,000 clips; ~150 chunk files hold everything). p50 measurements: save 60 ms (50) → 114 ms (500) → 919 ms (5,000); decode 22 → 38 → 285 ms; restore/load similar; ancestor query <10 ms regardless of scale; history page <3 ms; merge-base ≈ constant; single disjoint merge ≈ 238 → 372 ms → 1.94 s; dry-run GC ≈ 193 → 581 → 3,136 ms. Assumptions and environment recorded; nothing is claimed beyond the machine that measured it.

## Git state

HEAD `189f806e`; uncommitted; nothing staged, committed, pushed. Docs untracked as before.

## Known limitations

- The save path is inherently whole-project (hash → gate → write). At 5,000 clips it is ~0.9 s; documented in the benchmark record; no redesign performed or claimed.
- Benchmarks are single-threaded fixture measurements, not a CI harness and not users' real hardware.
- Render manifest pinning (`render_manifest_id` on commits) deferred by decision; manifest is derived on demand.
- `restore_version` with `create_new_version: true` re-publishes through a normal save (chunked dedup applies; no special casing needed).
- Chunked path verification depth on a very large repository is hash-on-read for every chunk loaded; unchanged chunk reuse across commits makes steady-state I/O mostly manifest + delta sections.
- GC reports reference-closure correctly but does not yet estimate *future* retention (e.g., preview cache dirs) — deliberately untouched by this phase.
