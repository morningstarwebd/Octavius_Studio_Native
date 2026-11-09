# Octavius Studio VCS — Phase 5 Acceptance Record

> **REOPENED 2026-11-09 (Stage 4 verification).** Two reproducible Critical defects were found against chunked-snapshot storage and the rollback/GC interplay: **C-1** — the chunk sweep compares unprefixed 62-hex file names against full 64-hex surviving-chunk hashes, so the skip never matches and real GC deletes **every** reachable chunk in the repository; **C-2** — `rollback_branch` writes a safety reference file but never registers it in `manifest.safety`, and the subsequent `RefsManifest::save` → `sync_projections` deletes the unregistered file on the same call, so the advertised safety net does not exist. Both were reproduced against fresh temporary repositories. The claim in this record that **"GC protects all live and recoverable data" (§1, row 7)** is **INVALID as written**. The acceptance state of this record is unchanged from the user-authorized directive of 2026-11-09, but the Phase 5 verdict itself is **reopened** pending the Stage 4R remediation; no Phase 6 work is authorized and Phase 7 remains not authorized. The two defect reports are recorded in `PHASE_5_ACCEPTANCE_RECORD_REOPENING_2026-11-09.md` and are blocking for any production GC or rollback use.

**Date:** 2026-11-09 · **Ruling authority:** the autonomous execution directive (user-authorized Phase 3–5 completion, 2026-11-09) + this session's evidence ledger. **Phase 5 reopening noted; acceptance suspended pending Stage 4R.** HEAD `189f806e`; nothing staged/committed/pushed.

## 1. Directive §6.5 — Phase 5 acceptance criteria

| Criterion | Status | Evidence |
|---|---|---|
| Chunked snapshot storage works and reconstructs canonical projects correctly | **MET** | `objects_chunked.rs`; byte-identical round-trip tests; reconstruction-hash gate; all suites pass through chunked reads |
| Content addressing and integrity verification intact | **MET** | every chunk sha-256 verified at read; reconstruction bytes hash must match snapshot identity; manifest tamper → typed error (tested) |
| Incremental changes are deduplicated | **MET** | measured 481 KB (50 clips) → 580 KB (500) → **797 KB (5,000)**; ~150 files hold the 5k-clip repository; object file count *drops* at scale |
| Snapshot manifests survive crash and recovery scenarios | **MET** | manifest-vs-chunk write order (chunks→manifest last); interrupted write → fail-closed reader; recovery exercise: normal save succeeds after interrupted state (tested) |
| History indexing supports large DAGs | **MET** | `dag_index.rs` load-validation (count == disk == entries); ancestor traversal ≤10 ms at all sizes; merge-base path kept on its verified route |
| Pagination produces deterministic results | **MET** | tested byte-stability; order (seq DESC, id ASC); first-parent chain verified reverse-order against linear history |
| GC protects all live and recoverable data | **MET** | Sweep order manifests → snapshots → commits → chunks; surviving manifests validated BEFORE any deletion; reachable snapshots/chunks pinned; refs/milestones/safety/leases/transactions respected |
| Active transaction and lease handling proven | **MET** | pending transaction pins made-unreachable commit across reopen-and-collect (tested); expired lease does NOT protect (tested); lease protections unchanged |
| The three required project sizes benchmarked | **MET** | `scale_bench` at 50/500/5,000 clips; p50/p95 recorded in `PHASE_5_BENCHMARK_RECORD.md`; single-run, explicit assumptions; no invented targets |
| p50/p95 measurements reported | **MET** | same record; environment assumptions documented; not a performance acceptance test |
| Full regression tests pass | **MET** | **694 passed / 0 failed** (vcs 463, core 219, format 12) |
| Independent Phase 5 architecture and durability audit passes | **MET** | PASS WITH ADVISORIES (no CRITICAL/HIGH); 3 MEDIUM remediated same-day (index load parent-validation, pre-deletion surviving-manifest validation, restored GC milestone test attribute) |
| Documentation and checklists agree with the measured implementation | **MET** | this record + `PHASE_5_IMPLEMENTATION_REPORT.md` + master checklist updated; all measured numbers copied from this session's ledger |

## 2. Decisions taken

1. Chunk boundaries are **top-level project keys** (no rolling-hash CDC; justified in `PHASE_5_1_CHUNKED_SNAPSHOTS_DESIGN.md`).
2. Legacy single-payload storage remains the invariant; chunked is an optimization; chunking never fails a save (verified fallback).
3. Manifests NOT stamped on commits (`render_manifest_id` stays reserved) — manifest is derived on demand (Phase 4 decision carried).
4. Compression stays gzip for uniformity with existing codec policy; zstd not adopted without measurement case.
5. DAG index is a **derived validated cache**; it can never override refs (delete-and-rebuild is the only invalidation mechanism).
6. GC aborts the whole pass on any unreadable/corrupt commit object or missing parent BEFORE any deletion (fail-closed, directive-compliant).
7. GC dry-run lists ≤128 candidates and deletes nothing; live run only deletes grace-period-eligible objects; media-asset scan remains read-only.
8. Benchmark environment recorded as-is; no performance acceptance targets exist in the frozen roadmap — measurements recorded for forward tracking, not for gate pass/fail.

## 3. Residuals carried forward (documented, none blocking)

- Save remains whole-project-hash dominated (@5k clips save p50 ≈ 0.9 s) — optimization is future scope (not authorized now).
- GC cost is proportional to reachable snapshot count (reference closure + integrity hashing); fine as an off-line maintenance op.
- 5000-commit-scale history is not synthesized in benches (fixture projects have fewer commits; traversal cost is history-walk depth, ≈ constant at repo scale).
- Phase 6 (presentation layer) and Phase 7 (production acceptance) NOT authorized; both remain not-started.

## 4. Stop line

STOPPING AFTER PHASE 5. No Phase 6 or Phase 7 work authorized or started in this directive. HEAD `189f806e`; nothing staged, committed, pushed.
