# 00 - Executive Decision

**Date:** 2026-12-22 · **HEAD:** `0402ce46d` · **Branch:** `production-readiness`
**Assignment:** read-only architecture planning. No production code, tests or existing reports were modified.

## Diagnosis

Octavius is a real, large NLE whose architecture has converged on the right authorities - Rust owns project state, Tauri is the integration boundary, React/TS is the editor experience, evaluation and rendering are shared between preview and export - but whose *guarantees* are not yet proven. Core automated suites are green on this host (independently re-run: `octavius-core` 341/341, `octavius-app` 294/294, VCS three-representation 4/4, playback track chain 6/6, `wire_time` 6/6, TS null-envelope 2/2, `tsc` clean). Live editor workflows, representative exports, crash recovery and clean-machine installation remain unqualified, and eight shell tests plus audio-stability concerns remain open.

The largest risks are not missing architecture. They are **unproven equivalence and incomplete ownership**: CPU vs GPU semantics, TS mirror vs Rust reducer, preview vs export audio, and worker/resource lifecycle.

## Target

One authority per responsibility, one explicit contract per boundary, and an executing gate that proves every claimed equivalence. The target model is in `04_TARGET_ARCHITECTURE_AND_CODE_CONTRACTS.md`; the ownership graph is in `08_EXECUTION_GRAPH_AND_OWNERSHIP.md`.

## Key decisions

1. **Keep the unification.** No rewrite, no rollback, no crate merging for appearance.
2. **Rust is authoritative** for project, timeline, history, media identity, persistence and job state; TS keeps presentation and a gated optimistic projection.
3. **Keep both CPU and GPU backends** and require them to obey one declared semantics; route unsupported operations explicitly.
4. **VCS stays disabled** until a deliberate product release decision; save and recovery must not depend on it.
5. **Do not accept green tests as production qualification.** Every work item carries an acceptance test and evidence class.
6. **Fix stale tests and stale contracts before touching working implementation.** Two save-copy tests and the decoder instrumentation assertion have exact, safe root causes.

## Priority

Editing/time correctness → project and media lifecycle → rendering/colour/export → playback/audio → frontend/agent → runtime and release qualification. Details: `03_DETAILED_IMPLEMENTATION_PLAN.md` and `08_EXECUTION_GRAPH_AND_OWNERSHIP.md`.

## Cross-references

| Document | Purpose |
|---|---|
| `01_CURRENT_STATE_RECONCILIATION.md` | What is still true at this HEAD |
| `02_FILE_LEVEL_AUDIT.md` | Every inspected file family and its disposition |
| `03_DETAILED_IMPLEMENTATION_PLAN.md` | Work items with dependencies and acceptance |
| `04_TARGET_ARCHITECTURE_AND_CODE_CONTRACTS.md` | Exact interfaces and code designs |
| `05_DEFECT_DISPOSITION_AND_ACCEPTANCE_MATRIX.md` | Every defect, disposition and evidence |
| `06_TEST_STRATEGY_AND_RELEASE_GATES.md` | Test pyramid, workflows and release gates |
| `07_SIMPLIFICATION_DECISIONS.md` | Accept / modify / defer / reject |
| `08_EXECUTION_GRAPH_AND_OWNERSHIP.md` | Waves, owners, file boundaries |
| `09_RISK_COMPATIBILITY_AND_MIGRATION.md` | Data/format/API risk and rollback |
| `10_PROFESSIONAL_EDITOR_GAP_MATRIX.md` | Capability versus professional workflows |

VERDICT: PASS for this planning deliverable; no implementation is authorised by it.
