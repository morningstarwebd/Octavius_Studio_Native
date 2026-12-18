# EO03-TEPA-A — Closeout Addendum (provenance, corrections, verification)

**Date:** 2026-12-18
**Scope:** closes EO03-TEPA-A on the existing evidence. No benchmark, build or test was re-run for this addendum; all checks below are read-only against files already in the repository.
**Companion:** `EO03_TEPA_A_BASELINE_REPORT.md` (measurement report, corrections applied in place and listed in §3).

---

## 1. Revision provenance

All four TEPA-A run logs print `git commit: unknown` (the harness calls `git rev-parse --short HEAD`; `rust/export/crates/runtime/examples/export_profile.rs:69` falls back to `"unknown"` when git is not on `PATH`). No binary SHA-256 was recorded for the smoke, baseline, variance or Part C runs. Revision attribution therefore rests on the following recorded facts:

| Batch | Run log mtime (local) | Revision evidence | Limitation |
|---|---|---|---|
| `smoke-640x360` | 2026-12-17 05:49 | `baseline/environment.txt`: HEAD `6e531fa13`, branch `rename/catalogue-rebrand`, captured 2026-12-16T22:42:07Z | no binary hash; working-tree state not snapshotted |
| `baseline-720p` (3 runs) | 2026-12-17 05:50 | same environment capture; no commit between `6e531fa13` (03:35) and the run | no binary hash; pre-Part-B build (no `raster.graph_build` / `media_fetch_only` counters in log) |
| `variance-720p` (1 run) | 2026-12-17 06:10 | same | no binary hash; single run |
| `part-c-720p` (1 run) | 2026-12-17 06:38 | Part B edits were in the working tree; committed later as `22620416a` (18:35:23). `git log` shows no other commit touched `renderer/src/{types,pipeline}.rs` or `runtime/src/pipeline.rs` between `6e531fa13` and `22620416a` | no binary hash; revision consistent with `22620416a`'s tree but not recorded by the run |

Part B commit `22620416a` (`perf(export): add stage instrumentation for export profiling`) contains exactly the three files and 25 insertions described in the report: `renderer/src/types.rs` (+3), `renderer/src/pipeline.rs` (+1), `runtime/src/pipeline.rs` (+21). It is an ancestor of HEAD `06ff08093`.

`baseline/input-hashes-sha256.txt` records `export_profile.rs` `45f1c1e1…` and `profile.rs` `459a53fe…` (both still current) and `runtime/src/pipeline.rs` `872d0a18…` (pre-instrumentation; current is `de634273…`, i.e. the `22620416a` version).

**Not established:** a byte-level binding of any TEPA-A measurement binary to a source tree. The EO07/EO10 batches record binary hashes; the TEPA-A batches do not.

## 2. Verification performed at closeout (read-only)

1. **Output equivalence.** `sha256` of every exported file is `658addaba89cc57777225e6980911764dfc3c8877dc589102b53fce4fa72b44f`:
   `baseline-720p/out-0..2.mp4`, `variance-720p/out-0.mp4`, `part-c-720p/out-0.mp4`, `eo07-sequential-720p/out-0..2.mp4`, `eo10-audio-node-skip-720p/{baseline,eo10}/out-0..2.mp4`.
   This is the evidence that the Part B instrumentation and the later EO07/EO10 changes are output-neutral.
2. **Input identity.** `source.mp4` `c046a39e3e8fbe698e09badcd52ebdc5fa5a1b5643e55ab9595ae82f764b7526` and `source.wav` `1c90dfea4fcf76746b321d763b3212fb275e146576dac1da6fc981fafab463e4` are identical in `baseline-720p`, `variance-720p`, `part-c-720p`, `eo07-sequential-720p`.
3. **Table reconciliation.** Every numeric cell of the report's §2/§3 tables matches the raw logs (`baseline-720p`, `variance-720p`, `part-c-720p`). Top-level sum: 3,280.2 + 1,005.6 + 568.3 + 209.1 + 158.6 + 129.3 + 41.4 + 6.2 + 4.7 + 0.7 + 0.1 = 5,404.2 ms (95.1% of 5,685.5 ms); gap 281.3 ms. `media_fetch_only` 1,041.2 + `media_upload` 211.7 + `media_alloc` 13.6 = 1,266.5 ms of `media_fetch` 1,371.2 ms; remainder 104.7 ms. `other_nodes` 978.8 + `graph_build` 2.9 = 981.7 ms.
4. **Part B diff review.** `git show 22620416a` contains timers and counters only; no control-flow or output change.
5. **Part B unit tests.** `profile.rs` defines four `#[test]` functions; the report's "4 passed" was not re-run at closeout (no evidence gap required it).

## 3. Corrections applied to the baseline report

| # | Original statement | Correction |
|---|---|---|
| 1 | Header: repository state `rename/catalogue-rebrand` (`6e531fa13` + uncommitted Part B edits) | Recorded as measurement-time state; Part B is committed as `22620416a`; closeout tree is `production-readiness` @ `06ff08093`. |
| 2 | Variance `SETTLE=2000`, `FreeRAM=2.65 GB`; Part C `SETTLE=2000`, `FreeRAM=1.28 GB` | Not present in any run log (`OCTAVIUS_PROFILE_SETTLE_MS` is read at `export_profile.rs:225` but never printed; free RAM is not logged). Treated as unrecorded session observations; removed from the evidence headers. Cross-run comparisons do not rely on them. |
| 3 | Finding 4: "Instrumentation overhead is negligible: Part C ran faster than Part A and all 3 baseline runs" | **Withdrawn.** Part C is n=1 and the baseline range is 8.0–14.5 s, so the timing comparison cannot bound instrumentation cost. Output neutrality (§2.1) is the supported statement. |
| 4 | Table column "Part A Controlled" | Renamed "Variance run (n=1)"; it is the single `variance-720p` run, not part of the 3-run baseline. |
| 5 | No run-count caveat | Added: variance and Part C are single runs; values describe one run on this host, not a mean. |

## 4. Residual gaps (recorded, not blocking reuse)

- No binary hash for the smoke, baseline, variance or Part C binaries.
- Host free memory and settle time were not captured in the TEPA-A run logs.
- Part C is a single run; its breakdown is one sample, not a distribution.
- `part-c-720p` was launched through `cargo run --release` (the log includes the 6m27s build) while the baseline log contains no build output; invocation differed.
- Output equivalence for Part C is evidenced by hash comparison and by `eo07-sequential-720p/verification.txt`, not by a file inside `part-c-720p/`.

## 5. Closeout verdict

The measurements are valid for the purpose they were collected for — locating where export time goes on this host and providing decision-rule inputs — and are preserved. The unsupported causal claim is withdrawn, the unrecorded host values are removed from the evidence, and the provenance limits are stated. **EO03-TEPA-A is closed on this evidence; no benchmark was re-run.**
