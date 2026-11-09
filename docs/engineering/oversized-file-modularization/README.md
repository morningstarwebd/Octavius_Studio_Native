# Oversized File Modularization — Project Overview

**Branch:** `chore/octavius-oversized-file-modularization`
**Base:** `audio-effect-cleanup` @ `955ebbff2878477a7ba8a3ac3b2d741b1aab3d27` (this branch preserves all pre-existing work; `main` untouched)
**Owner:** Octavius Studio native/editor codebase
**Status:** Phase 0/1 (tool reliability + first controlled pilot) — STARTED 2026-11-09

## Why this exists

The repo contains 276 production source files above the 500-line maintainability
threshold. This project restructures them into small, single-responsibility modules
**without changing a single existing editor capability, algorithm, API, test, or
user workflow**. Behavior preservation is the primary objective; file size is the
tertiary one.

## What is changing / what is not

- **Changing:** file layout only. Declarations are moved verbatim (plus the minimum
  mechanical edits required to keep sibling modules linkable: forced top-level
  exports on part files, generated re-export façades, import rewrites).
- **NOT changing:** runtime behavior, algorithms, data models, tests, public APIs,
  build configuration, dependencies, feature flags, or any user-facing behavior.

## Phases

- Phase 0 — Tool inventory, exclusions, dry-run (done before this doc existed)
- Phase 1 — Restructuring tool reliability hardening (AST-based TS parsing via the
  TypeScript Compiler API; fail-closed gates; unified rollback/journal; fixture
  self-tests 11/11 passing; integrity checks; CRLF preservation). See DECISIONS.md.
- Phase 2 — TypeScript/TSX production source, in controlled batches. **Pilot of 3
  files authorized and executed 2026-11-09; stopped after the pilot as instructed.**
- Phase 3–7 — Rust engine, Rust export, tests, scripts, final audit (NOT STARTED).

## Result of the authorized three-file pilot

Three files were selected per the pilot criteria. Outcome:

| File | Outcome |
|---|---|
| `apps/editor-ui/src/features/editor/data/video-transitions.ts` (738 lines) | **SPLIT** into `video-transitions/index.ts` + `transitions-base.ts` (492) + `transitions-extended.ts` (252). Public export surface byte-identical (12/12 entries). No new tsc/test/biome-kind diagnostics. |
| `apps/editor-ui/src/features/editor/engine/lumetri-types.ts` (530 lines) | **ROLLED BACK** — repository source-text contract test pins the original path and its declaration text; split broke it. Restored byte-identical. |
| `apps/editor-ui/src/features/editor/player/animated/css-keyframes.ts` (546 lines) | **ROLLED BACK** — same class of contract-test failure. Restored byte-identical. |

Full details: `TEST_RESULTS.md`, `KNOWN_ISSUES.md`, `EXCLUSIONS.md`.

## Documents in this directory

- `BASELINE.md` — repository state and baseline measurements before the pilot
- `FILE_INVENTORY.csv` — machine-generated inventory (276 eligible `PENDING` + 250 watchlist rows; pilot files annotated)
- `ARCHITECTURE_MAP.md` — new module layout for the split file
- `CHANGELOG.md` — chronological record of every operation
- `DECISIONS.md` — architectural decisions and reasons
- `TEST_RESULTS.md` — verification ledger (commands, exit codes, results)
- `BENCHMARKS.md` — benchmarks (NOT RUN — see file)
- `EXCLUSIONS.md` — files excluded/blocked and why
- `ROLLBACK.md` — backup locations, restore commands, what was rolled back
- `KNOWN_ISSUES.md` — unresolved issues, honestly recorded
- `FINAL_REPORT.md` — engineering report for this pilot
