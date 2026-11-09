# TEST_RESULTS — verification ledger

Every command below was executed on this machine on 2026-11-09 unless stated otherwise.
`apps/editor-ui` is the package under `apps/editor-ui/package.json`.

## Baseline (before any split)

| # | Command | Scope | Exit | Result |
|---|---|---|---|---|
| B1 | `pnpm typecheck` (`tsc --noEmit`) | apps/editor-ui | **0** | 0 errors |
| B2 | `pnpm test` (`node --import tsx --test tests/*.test.ts`) | apps/editor-ui | **1** | **pre-existing failures, NOT caused by restructuring** — `ℹ tests 3863 · pass 3843 · fail 7` |
| B3 | `node biome check --reporter=json <3 pilot files>` | the three candidates | **1** | 20 error-level diagnostics at baseline (lumetri-types 1 format; video-transitions 4 noParameterAssign + 1 format; css-keyframes 6 noInferrableTypes + 7 useExponentiationOperator + 1 format) |
| B4 | Rust gates | — | **NOT RUN** | TypeScript-only change set; no Rust source/manifest/feature touched |

### B2 failing tests (baseline, enumerated)

1. `tests/audio-presets.test.ts` — "P-B de-hum card: Detected row derives the actual notch list (baseFreq × harmonics)"
2. `tests/audio-visualization-contract.test.ts` — "V6 table: exactly the approved four-graph mapping"
3. `tests/audio-visualization-contract.test.ts` — "V6 table: only four graph types are ever produced"
4. `tests/audio-visualization-contract.test.ts` — "V6: hasEffectVisualization gates the card slot (no empty canvases)"
5. `tests/audio-visualization-contract.test.ts` — "V6 numeric: param rows format, measured rows need a frame, missing → —"
6. `tests/frontend-conventions.test.ts` — "conventions: no transition-all (animating every property is the #1 'jumping UI' source)" (fails on source-location strings in `history-*.tsx` / `analysis-drawer.tsx`)
7. `tests/perf-probe.test.ts` — "marksOverlapping attributes by time window, heaviest first" (timing-dependent; see note (b) below)

### Pilot apply attempt #2 (all three files, gates)

| # | Gate | Exit/verdict | Detail |
|---|---|---|---|
| A1 | baseline tsc | 0 errors | `baseline tsc --noEmit [apps\editor-ui]` OK |
| A2 | baseline test | 6 failing (TAP-detected; see note (a)) | suite ran, output parsed with `--test-reporter=tap` |
| A3 | tsc gate post-split | 0 NEW diagnostics | `gate tsc: 0 new diagnostics (baseline 0, now 0)` |
| A4 | Biome per-file gate | no rollback | same fingerprint set; format attribution widened 1→3 files (see KNOWN_ISSUES #3) |
| A5 | Biome baseline unavailable handling | fail-closed | first attempt wrote nothing (see ROLLBACK.md / CHANGELOG.md) |
| A6 | test gate post-split | **NEW_FAILURES=2** | `the TS flip animations are genuinely 3D rotateY` + `the field is declared in the model, not only implied by the control` |
| A7 | rollback `--restore .split_backup_20261109_110525` | **0** | 3 originals restored, 9 created files removed, 0 kept-after-modification |
| A8 | post-rollback hash check | OK | all three originals hash-identical to HEAD |
| A9 | re-apply `video-transitions.ts` | **0** | `SPLIT -> 2 parts`; tsc gate 0 new; biome gate no rollback; **test gate: no new failures** |

### Pilot apply #3 (final state, full independent verification)

| # | Command | Exit | Result |
|---|---|---|---|
| V1 | `pnpm typecheck` | **0** | 0 errors |
| V2 | `pnpm test` | **1** | `ℹ tests 3863 · pass 3844 · fail 6` — every remaining failure is one of the baseline failures #1–#6; **zero new failures** |
| V3 | `node biome check` on the 3 generated files | **1** | 7 error-level diagnostics: 4 × `noParameterAssign` (same as baseline, moved to `transitions-extended.ts`), 3 × `format` fingerprints (one per generated file — attribution widening, see KNOWN_ISSUES #3); no new diagnostic kinds |
| V4 | export-surface comparison (TypeScript Compiler API, backup vs `index.ts`) | **0** | **12/12 exports identical** (types + values); no missing, none added |
| V5 | deep-import scan (`video-transitions/transitions-base` / `-extended` from anywhere in `src/`) | — | **0 references** |
| V6 | deep-import/cycle inspection | — | one-directional dependency `transitions-extended → transitions-base`; `index.ts` only re-exports; no cycles |
| V7 | `cargo check` | **NOT RUN** | no Rust sources touched; nothing to validate |

## Notes

### (a) TAP vs spec reporter

`node --test`'s default reporter prints `✖`/`ℹ` (spec) which is locale- and version-dependent; the tool gate originally parsed `not ok` (TAP) and therefore "failed to run" the suite even though it executed it. Gate fixed to `--test-reporter=tap`; the gate now sees deterministic failures, and baseline/final verdicts are comparable. Baseline TAP-detection captured 6 of the 7 baseline failures (the 7th, `perf-probe.test.ts`, is a nested subtest line and is invisible to the top-level TAP parser in BOTH baseline and final runs — it cannot create a false "new failure" signal).

### (b) The flaky test

`tests/perf-probe.test.ts — marksOverlapping attributes by time window, heaviest first` failed at baseline and passed 4/4 subsequent times (isolated and full-suite). It is timing-sensitive (busy-wait 12 ms, `performance.now()` window). It references nothing in the pilot; the outcome delta is environmental noise, recorded here honestly
(baseline fail ≠ post-split pass ⇒ not suppressed, not re-classed as "fixed").

### (c) Determinism of the six remaining failures

Tests #1–#6 are byte-string/source-location assertions unrelated to the pilot tree:
`audio-presets` (de-hum DSP descriptor), `audio-visualization-contract` (V6 graph
mapping), `frontend-conventions` (transition-all call-site strings in history TSX).
They fail identically on the untouched baseline. The restructuring does not touch them.

### (d) State after pilot acceptance + tests verification (this turn, 2026-11-09)

| # | Command | Exit | Result |
|---|---|---|---|
| A1 | `node biome check` on the 3 generated files | **1** | facade clean; part files carry relocated pre-existing `format` fingerprint (1→2 paths, 0 new kinds); 4 noParameterAssign unchanged |
| A2 | export surface check (Compiler API, backup facade vs new) | **0** | **12/12 identical** |
| A3 | cyclic import scan | — | **NO CYCLES** (index→base/extended; extended→base; base→∅) |
| B1 | `node --test tests/hsl-feather-contract.test.ts tests/degraded-transitions-parity.test.ts` (pre-split, updated paths) | **1** | **RED as expected** (paths don't exist) |
| B2 | same, post-split | **0** | **9/9 PASS** |
| B3 | Biome on 2 module dirs | **1** | 17 diagnostics, **0 new kinds** vs baselines (types filters/lint rule relocations + 1→2 format attribution) |
| B4 | export surface check (both) | **0** | **lumetri-types 32/32 · css-keyframes 7/7 identical** |
| B5 | cycle scan | — | **NO CYCLES** (post tool fix; comment-only name references no longer emit imports) |
| B6 | `pnpm typecheck` | **0** | 0 errors |
| B7 | `pnpm test` (full) | **1** | 3863 tests / 3844 pass / **6 fail** — same six pre-existing failures as baseline; **zero new** |
| C1 | `source_path_deps.py` design + gate | — | blockers found: **2** (both video-transitions Rust parity readers); both migrated |
| C2 | `cargo test -p integration-tests --test transition_panel_parity` (post-fix) | **0** | **4/4 PASS** |
| C3 | `cargo test -p integration-tests --test transition_param_parity` (post-fix) | **101** | **6/8 PASS; 2 pre-existing donor-path failures** (PROVEN pre-existing via `git stash` on HEAD; unrelated) |
| D-gate | dependency sweep of all 57 eligible `.ts` (`source_path_deps.py`) | — | **0 files meet Batch-1 criteria** (see EXCLUSIONS.md); **Batch 1 = 0 additional files by construction** |
| E1 | `pnpm typecheck` (final) | **0** | 0 errors |
| E2 | `pnpm test` (final) | **1** | 3863 tests / 3844 pass / **6 fail** — same six pre-existing; **zero new** |
| E3 | Biome (read-only, full candidate files) | **1** | no new kinds; fingerprint set unchanged |

### (e) Registry-split verification ledger (this turn, 2026-11-09)

| # | Command | Exit | Result |
|---|---|---|---|
| R1 | backup of the three registry files before edit | n/a | `D:\Octavius_Studio_Native\docs\engineering\oversized-file-modularization` journaled; git state clean pre-edit |
| R2 | `source_path_deps.py` on the three paths | **1** | 2 blockers found: both were Rust parity-gate readers reading the moved TS by path — migrated with assertion text unchanged |
| R3 | runtime snapshot BEFORE edit | 0 | `33 / 45 / 112` entries captured (deep-inserted-order serialization) |
| R4 | split executed (3 files → 25 new part files) | 0 | all catalogs split in donor build order |
| R5 | runtime snapshot AFTER edit | 0 | rows compared identical for all three (112, 45, 33) + `adoptedReadyCount()` identical + `getAdoptedByGroup("Wipe")` identical + `getAdoptedTransition("wave")` identical |
| R6 | `pnpm typecheck` | **0** | 0 errors |
| R7 | `pnpm test` | **1** | 3863 tests / 3844 pass / **6 fail** — identical six pre-existing failures; **zero new** |
| R8 | Biome read-only on new files | **0** | 0 diagnostics (16 files initially needed biome --write for format+imports — applied once, now clean; no pre-existing file was reformatted) |
| R9 | cyclic-import scan of the three new modules | — | **no cycles** |
| R10 | deep-import scan into part files | — | **0 references**; facades are the only consumers |
| R11 | `cargo test -p integration-tests --test transition_panel_parity --test transition_param_parity` | **0** | **4/4 + 8/8 PASS** |
| R12 | export-surface verification (Compiler API) | 0 | identical (7/7 · 1/1 · 1/1 — zero added/removed exports) |
| R13 | line counts of the registry catalog files | — | all parts ≤ 500 lines; `catalog-extended.ts` is exactly 500 (69 contiguous rows, donor build order — no further decomposition meaningful without breaking order) |

## Verdict (final)

- New tsc diagnostics: **0**
- New Biome diagnostic kinds: **0**
- New TS/node test failures: **0**
- Rust regressions introduced: **0** — two pre-existing donor-path failures remain (not caused by this work; baseline-proven)
- Build regressions: **not applicable** (`tsc` is the compile gate used; no build-relevant sources changed)
- Rust gates: **run and PASS for the aspects the pilot could affect** (4/4 panel parity)
