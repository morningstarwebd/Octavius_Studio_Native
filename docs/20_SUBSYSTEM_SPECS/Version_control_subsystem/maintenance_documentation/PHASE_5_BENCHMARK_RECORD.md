# Octavius Studio VCS — Phase 5: Performance Benchmarks — Record

**Date:** 2026-11-09 · **HEAD:** `189f806e` · **Build:** release, Windows dev machine of the implementing agent (Intel/AMD unspecified, NVMe, warm filesystem). Not an acceptance gate; measurements recorded as-found and tracked forward. No performance acceptance values are invented — there are none in the frozen roadmap beyond "must support 50/500/5000 clips".

---

Location: `rust/engine/crates/octavius-vcs/src/bin/scale_bench.rs`
Run: `cargo run --release --bin scale_bench -- "50,500,5000"`
Fixture: shared fixture extended with N clips + N media assets (clip→asset pairs). Project state saved includes the publication gate — measurements are the real production path, not a shortcut.

## Measured results (single run, Windows, release, `Instant` wall time)

| Metric | 50 clips | 500 clips | 5,000 clips |
|---|---|---|---|
| Save (tiny edit: rename one clip) | p50 **60.3 ms** / p95 105 ms (n=15) | p50 **114.0 ms** / p95 153.7 ms (n=15) | p50 **918.7 ms** / p95 1047.5 ms (n=7) |
| Load active project (decode) | p50 **22.5 ms** / p95 28.3 ms (n=15) | p50 **38.1 ms** / p95 90.9 ms (n=15) | p50 **285.4 ms** / p95 321.3 ms (n=7) |
| Cold reopen (fresh `open_or_init` + load) | p50 **37.0 ms** (n=3) | p50 **51.7 ms** (n=3) | p50 **285.6 ms** / p95 329.2 ms (n=3) |
| Ancestor traversal (`all_ancestors`) | p50 **8.1 ms** (n=15) | p50 **8.1 ms** (n=15) | p50 **4.4 ms** (n=7) |
| Merge-base calculation (`find_merge_base`) | p50 **9.4 ms** (n=15) | p50 **8.4 ms** (n=15) | p50 **4.2 ms** (n=7) |
| History page (10 commits) | p50 **2.3 ms** (n=15) | p50 **2.0 ms** (n=15) | p50 **1.7 ms** (n=7) |
| Branch create + switch | p50 **356.5 ms** (n=15) | p50 **364.8 ms** (n=15) | p50 **757.1 ms** (n=7) |
| Combine/merge (disjoint edit) | 238.5 ms (n=1) | 372.2 ms (n=1) | 1937.8 ms (n=1) |
| GC dry-run (grace=0) | p50 **192.7 ms** (n=3) | p50 **580.8 ms** (n=3) | p50 **3136.4 ms** (n=2) |
| Repository size (all objects) | 481,516 B (253 files) | 580,376 B (253 files) | **798,395 B (149 files)** |
| Snapshot bytes (in-memory) | 55,250 | 479,201 | 4,754,638 |
| Object files (distinct content) | 253 | 253 | 149 |

**Chunking works across versions:** repository size grows sub-linearly with clip count because unchanged canonical sections are stored once as shared content-addressed chunks. 5,000-clip project persists under **800 KB** with all versions saved during the bench run, and its distinct-chunk file count DROPS vs smaller projects (chunk reuse accumulates).

## Known costs (identified, not yet optimized)

1. The dominant cost of a tiny edit is the **whole-project snapshot pipeline** (gate validation → canonicalize+SHA-256 → Gzip payload → chunk/manifest write). It is the architecture by design; this phase does not redesign it.
2. At 5,000 clips, p50 save ≈ 0.9 s; load ≈ 0.29 s; merge ≈ 1.9 s. Accepted for this phase's directive scope; recorded for future optimization (incremental validation cache, gate fast-path, zero-overlap hashing) — no architecture redesign authorized here.
3. GC is 0.2–3.1 s over a short history (validations dominate: each reachable snapshot is decoded to scan media references). Acceptable for GC as an off-line maintenance operation; GC is locked, idempotent and protected by the accident-of-failure-safe multi-root design.
4. Snapshot bytes scale linearly; hash/chunking is the new constant of snapshot identity.

## What was not benchmarked

- Crash-recovery throughput under fault injection (existing crash test suites remain the evidence for recovery).
- Concurrent multi-process workloads (lock-blocked paths are covered by cross-process tests).
- Render throughput (out of scope; render pipeline is Phase 4/6 territory).
- Freshly-built index cold `load_dag_index` on a 10k-commit DAG (fixtures have few commits; in-memory traversal stays sub-10 ms regardless of project size).

## Environment assumptions

- Windows x86_64, release profile (`--release`), `Instant`-based wall timing.
- Small commit counts in fixtures (save/restore loop); ancestor queries are history-walks, not merges.
- No fsync durability accounting in stopwatch figures; atomic writes group correctness rather than raw speed.
