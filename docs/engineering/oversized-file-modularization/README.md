# Oversized File Modularization — Project Overview

**Branch:** `chore/octavius-oversized-file-modularization`
**Accepted base:** `audio-effect-cleanup` @ `955ebbff` (`main` untouched)
**Published commits (accepted):** `955ebbff` → `9d9082e4` (harden splitter + video-transitions pilot) → `2a69f1fb` (pilot acceptance + migrated contract tests + `source_path_deps.py` discovery) → `082cd775` (donor-path layout resolution, isolated).
**Status:** Phase 2 (controlled batches) — 2026-11-09

## Why this exists

The repo contains 276 production source files above the 500-line maintainability threshold. This project restructures them into small, single-responsibility modules without changing any existing editor capability, algorithm, API, test, or user workflow. Behavior preservation is the primary objective; file size is the tertiary one.

## What is changing / what is not

- **Changing:** file layout only. Declarations move verbatim (plus minimum mechanical edits for linkage: forced top-level exports inside parts, import rewrites).
- **NOT changing:** runtime behavior, algorithms, data models, public APIs, build configuration, dependencies, feature flags, user-facing behavior. Tests change ONLY where a source-text contract test must follow the module — assertion logic unchanged.

## Current state (2026-11-09)

| Item | State |
|---|---|
| `data/video-transitions.ts` (738) | **SPLIT & VERIFIED** |
| `engine/lumetri-types.ts` (530) | **SPLIT & VERIFIED** (+ contract test migrated) |
| `player/animated/css-keyframes.ts` (546) | **SPLIT & VERIFIED** (+ contract test migrated) |
| `ai/capability-map/categories/project-system.ts` (508) | **SPLIT & VERIFIED** (declarative registry) |
| `ai/capability-map/categories/media-effects.ts` (696) | **SPLIT & VERIFIED** (declarative registry) |
| `data/adopted-transitions.ts` (924) | **SPLIT & VERIFIED** (112 trans; donor order preserved; Rust parity reader migrated) |
| Front-end contract tests (2) | migrated & GREEN |
| Rust parity gates (2 files) | migrated & GREEN (panel 4/4, param 8/8 — donor path resolved) |
| Pilot batch | **6 split files total**, 3 pilot-accepted + 3 registry batch |
| `pnpm typecheck` | **exit 0**, 0 errors |
| `pnpm test` | **exit 1** — same 6 deterministic pre-existing failures; **zero new** |
| Biome | **0 diagnostics on all generated files**; facades included |
| Benchmarks | **NOT RUN** |
| Rust | `cargo test -p integration-tests --test transition_panel_parity --test transition_param_parity` **exit 0** (4+8) |

## Benchmarking

NOT RUN (no subsystem with benchmark infrastructure was touched in this pilot-only cycle).

## Documents in this directory

- `BASELINE.md` — recorded pre-pilot baseline (branch; tsc 0; tests 3863/3843/7; biome 20; Rust NOT RUN)
- `FILE_INVENTORY.csv` — machine-generated; 6 VERIFIED / 1 BLOCKED / 522 PENDING
- `ARCHITECTURE_MAP.md` — all six split modules mapped
- `CHANGELOG.md` — full chronological record
- `DECISIONS.md` — D1–D13 + D14 (declarative-registry classification)
- `TEST_RESULTS.md` — verification ledger (commands, exit codes, comparisons)
- `BENCHMARKS.md` — NOT RUN
- `EXCLUSIONS.md` — standing exclusions + full batch ledger
- `ROLLBACK.md` — backup inventory (7 transaction backups; all restores verified)
- `KNOWN_ISSUES.md` — open issues (#3–#10 unchanged)
- `FINAL_REPORT.md` — engineering report for the whole arc

## What still blocks progress

- The 56 eligible `.ts` > 500 lines all fall under exclusion classes documented in `EXCLUSIONS.md` (forbidden domains, invisibly-implicative files). The three registry batch files were the last mechanical candidates within reach; the remaining candidates require domain-knowledge rewrites that are out of scope for automated splitting.
- `generate_gallery_golden.ts` still imports a dead sibling path (not edited — frozen tooling; documented).
