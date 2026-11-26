# Candidate budgets

**These are proposals, not measured results.** Ratify or revise them during P0 *before*
the run starts. A budget changed after the run is not a budget; it is an excuse.

## Proposed editor budgets (to ratify)

| ID | Metric | Candidate threshold | Basis / status |
|---|---|---|---|
| B1 | 48-file batch import → usable media panel | ≤ 60 s on stated machine | Proposed; no prior measurement at this scale |
| B2 | UI during import remains responsive | no long task > 250 ms attributable to import | Proposed from prior 998/1014 ms long tasks being suspicious |
| B3 | single frame seek (Tauri lane) | p95 ≤ 50 ms | Prior web-fallback 17 ms/seek; native unknown |
| B4 | ruler scrub p95 | ≤ 50 ms | Proposed |
| B5 | panel expansion duration | 420 ms ± 20 ms (WAAPI) | Measured in prior run; treat as spec, not budget |
| B6 | 56-track / 1,200-clip full zoom-out paint | p95 ≤ 200 ms | Proposed |
| B7 | 100+ effect apply | p95 ≤ 150 ms per apply | Proposed |
| B8 | 900-caption render | p95 ≤ 100 ms | Proposed |
| B9 | keyframe add/batch | p95 ≤ 50 ms | Proposed |
| B10 | bounded export throughput | ≥ 1.0× realtime for the worst-case 2 min region | Proposed; debug build may fail legitimately |
| B11 | save → crash → fresh reopen integrity | 100% hash match, zero silent edit loss | Mandatory, not negotiable |
| B12 | console errors per phase | 0 unclassified errors | Mandatory; Env-class errors require label |

## Repo-derived budgets (do not repurpose)

`specs/canonical-text-schema/perf-budgets.json`:
- TS evaluator: 500 ms total / 50 ms per sample / 100 MB.
- Rust evaluator: 200 ms total / 20 ms per sample.
- Golden writer: 1,000 ms total.
- Parity gate: 500 ms TS / 500 ms Rust.

These govern the canonical text pipeline only. They are listed so nobody mistakes them
for editor budgets.

## Ratification record (fill during P0)

| ID | Ratified value | Decision by | UTC | Notes |
|---|---|---|---|---|
| B1 | ≤ 60 s | Autonomous execution agent | 2026-11-25T12:08:27Z | 48-file batch import -> usable media panel |
| B2 | no long task > 250 ms attributable to import | Autonomous execution agent | 2026-11-25T12:08:27Z | UI during import remains responsive |
| B3 | p95 ≤ 50 ms | Autonomous execution agent | 2026-11-25T12:08:27Z | Single frame seek (Tauri lane) |
| B4 | p95 ≤ 50 ms | Autonomous execution agent | 2026-11-25T12:08:27Z | Ruler scrub p95 |
| B5 | 420 ms ± 20 ms | Autonomous execution agent | 2026-11-25T12:08:27Z | WAAPI panel expansion duration |
| B6 | p95 ≤ 200 ms | Autonomous execution agent | 2026-11-25T12:08:27Z | 56-track / 1,200-clip full zoom-out paint |
| B7 | p95 ≤ 150 ms per apply | Autonomous execution agent | 2026-11-25T12:08:27Z | 100+ effect apply |
| B8 | p95 ≤ 100 ms | Autonomous execution agent | 2026-11-25T12:08:27Z | 900-caption render |
| B9 | p95 ≤ 50 ms | Autonomous execution agent | 2026-11-25T12:08:27Z | Keyframe add/batch |
| B10 | ≥ 1.0× realtime | Autonomous execution agent | 2026-11-25T12:08:27Z | Bounded export throughput (2 min worst case) |
| B11 | 100% hash match, zero silent edit loss | Autonomous execution agent | 2026-11-25T12:08:27Z | Mandatory save -> crash -> fresh reopen integrity |
| B12 | 0 unclassified errors | Autonomous execution agent | 2026-11-25T12:08:27Z | Mandatory console error hygiene |

## Pass/fail rule

A workload passes only when every ratified budget for it is met **and** zero P0/P1
findings are open in that area. A failure is reported with the measured distribution,
not a narrative.
