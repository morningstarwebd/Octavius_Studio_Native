# Wave 1 Dependency and Release Decision

**Date:** 2026-12-22 · **HEAD:** `0402ce46d`

## 1. Integration agreement status

**NOT ESTABLISHED.** The concurrent programme was identified from its artifacts, but no formal handoff (completion declaration, file hashes, contract list, ownership release) could be obtained. Per the assignment, the exact missing dependency is documented and the work stops at that boundary.

## 2. Dependency graph

```
concurrent owner: declare complete + release ownership
        │
        ▼
exclusive ownership of dispatch_fenced.rs / history.rs / keyframes.rs / reducer/* / time_convert.rs / reducer.ts / state/core.rs
        │
        ├──► CMD-01 descriptor + history policy
        ├──► CMD-02 split-to-hydration harness (needs verify/timeline-parity.mjs too)
        ├──► TIME-01 caller migration to one source map
        ├──► HIST-01 per-command strategy + identity through undo
        └──► KEYFRAME-01 golden corpus before unification
                    │
                    ▼
             Wave 1 completion
```

Independent of ownership: cross-dissolve investigation (read-only), and the already-completed TIME-02.

## 3. Release decision

| Decision | Value |
|---|---|
| Wave 1 declared complete | **NO** |
| Reason | Required contracts not fully implemented; integration workflows not executed; ownership not reconciled |
| What is accepted | TIME-02 (verified); the concurrent programme's delivered identity/idempotency work (source-verified); the executed suites that are green |
| What is not accepted | CMD-01, CMD-02, TIME-01, HIST-01, KEYFRAME-01 as complete |
| Cross-dissolve | Preserved as an open failure (17.468); no tolerance or blend change |

## 4. Conditions to unblock

1. The owner declares its changes complete.
2. An agreed snapshot with per-file SHA-256 is recorded (HEAD `0402ce46d` baseline).
3. Exclusive ownership is reassigned for the specific files.
4. The integration harness extension is executed.
5. Any unexpected hash change invalidates the baseline and stops the work.

## 5. What can proceed now

- Read-only cross-dissolve investigation using the existing failing test (captured frames + reference equation).
- Documentation of the handoff and harness plan (this deliverable set).
- No production source changes in shared files.

## 6. Risk of proceeding without the handoff

Overwriting in-progress external work; two competing implementations of the same contract; duplicated id-mapping or time-mapping logic; regressions that cannot be attributed. These are exactly what the assignment forbids.

## 7. Final state

HEAD `0402ce46d`, branch `production-readiness`, 0 staged, 0 committed, 0 pushed. Wave 1 remains open pending ownership resolution.
