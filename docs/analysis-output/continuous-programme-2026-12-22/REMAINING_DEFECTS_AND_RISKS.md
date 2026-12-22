# Remaining Defects and Risks

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`

## Open defects

| ID | Defect | Severity | Status | Next action |
|---|---|---|---|---|
| R-01 | Cross-dissolve residual 17.468 vs the asserted `< 2.0` | P1 | **RESOLVED** | Two defects, both in the test's expected-value model, not in production: (1) the expected blend was expressed in encoded sRGB while the compositor works in linear light - corrected; (2) the progression assertion compared samples at different progress values against ONE fixed incoming frame - replaced with a per-sample, time-varying source model that verifies exact expected pixels at the verified progress values (p = 0.5/0.75/0.874 measured directly from `compute_transition_overlap`/`compute_transition_progress`: render window [750,1250]). Executed result: mean error 0.215/0.169/0.149, max 0.849/0.751/0.648; shell suite **1,360 passed, 0 failed, 2 ignored** |
| R-02 | CMD-01 exhaustive command semantics absent | P1 | Not implemented | Build the descriptor over the real command enum with no wildcard |
| R-03 | TIME-01: `source_at_ms` independent of `time_convert` | P1 | Not implemented | Migrate callers after shared golden vectors |
| R-04 | HIST-01 per-command history policy | P2 | Not implemented | Depends on R-02 |
| R-05 | KEYFRAME-01: three samplers, no corpus | P2 | Not implemented | Build the golden corpus first |
| R-06 | PA-12 command universe not classified | P1 | Not done | Inventory from the Rust enum, TS definitions and bridge |
| R-07 | PA-08 remaining blanket normalization | P2 | Partial | Explicit policy per field with negative controls |
| R-08 | PA-10 step outcome comparison | P2 | Partial | Compare `applied` per step in the state loop |
| R-09 | Audio 150 ms drain / -1.0 dBTP not justified as production semantics | P2 | Open question | A/B measurements against a spec |
| R-10 | Media leases/GC not exercised end to end | P1 | Unverified | Integration test with crash reconciliation |
| R-11 | `UPDATE_CLIP` reported a committed outcome but changed no canonical project state (8/8 rates) | P2 | **RESOLVED** | Root cause: the harness sent `{ patch: {...} }`, a shape neither the Rust command (`commands.rs:194-207`, flat optional fields) nor the TS arm reads, so the command was ineffective yet counted as applied. Payload corrected; parity re-run passes. The policy for a genuinely ineffective command (no-op vs commit) remains a CMD-01 input |

## Risks

- **Concurrent working tree:** 68+ externally modified tracked files; a stale hash can silently mix owners. Mitigation: hash-check before every edit, reconcile instead of overwrite.
- **Reported-but-unverified suites:** TS, evaluation and audio results are claims until re-run.
- **Green tests are not product correctness:** live runtime remains unqualified.
- **Tolerance drift:** never adjust a test to fit output; establish the intended equation first.

## Known-red baseline that must stay visible

`octavius-tauri-shell --lib`: 1 failure (cross-dissolve), 2 ignored. No test was deleted or weakened.
