# KNOWN_ISSUES

## #1 — lumetri-types.ts cannot be mechanically split (source-text contract test)

- `tests/hsl-feather-contract.test.ts` reads `src/features/editor/engine/lumetri-types.ts` **by path** and asserts `/feather\s*:\s*number/` appears in its text (comment-stripped). Splitting moves `RefineParams` into a part file → path gone (and facade text contains only re-exports) → assertion fails.
- Evidence: split attempt #2 produced exactly one new failure — "the field is declared in the model, not only implied by the control"; rollback eliminated it; restore hash-verified byte-identical.
- Unblocking requires an explicit decision (see DECISIONS #3): change that test to read the new location or to assert behaviorally (`createLumetriModule`/`LUMETRI_DEFAULTS`), or keep the file unsplit.
- **Status: ROLLED BACK, file pristine.**

## #2 — css-keyframes.ts cannot be mechanically split (source-text contract test)

- `tests/degraded-transitions-parity.test.ts` reads `src/features/editor/player/animated/css-keyframes.ts` **by path** and asserts `flipEntry ... rotateY` (≤ 400 chars) and a `case "flip" ... rotateY` arm. Same failure class as #1.
- Evidence: attempt #2 new failure — "the TS flip animations are genuinely 3D rotateY (so native degradation is inherent)"; rollback; hash-verified.
- Unblocking: same decision needed as #1 — repoint the test at the committed parts (acceptable test-side change, not an assertion weakening) or keep the file unsplit.
- **Status: ROLLED BACK, file pristine.**

## #3 — generated files carry expanded Biome `format` attribution

- Baseline: 1 `format` fingerprint (the original `video-transitions.ts`).
- After split: the same fingerprint is reported on all three generated files
  (`index.ts`: single-line re-exports exceed Biome's default 80-col width;
  `transitions-base.ts` / `transitions-extended.ts`: moved content, same format findings).
- Same diagnostic **kind**, same fingerprint set; **count** rose 1 → 3; nothing new was introduced semantically. No autofix applied (mechanical restructuring stays format-clean).
- Fix (next tool iteration, not part of this pilot): wrap generated re-export lists one name per line or to the repo's dominant width, and verify with `biome format`.

## #4 — test-gate TAP parsing missed nested subtests

- The `node --test` TAP output indents nested subtest `not ok` lines; the gate's regex only matched top-level `not ok`. Consequence: `tests/perf-probe.test.ts` (nested subtest) is invisible to BOTH the baseline and final counts.
- Not a correctness hole for attribution (unchanged in both), but a known observability gap. A nested-subtest-aware parser (strip leading whitespace) is the planned fix.

## #5 — timing-flaky pre-existing test

- `tests/perf-probe.test.ts — marksOverlapping attributes by time window, heaviest first` failed at baseline (full suite) and passes 4/4 subsequent runs (1 isolated ×3 + full suite). It busy-waits 12 ms and asserts `performance.now()` window ordering; nothing in the pilot can influence it (no reference to any restructured file). Recorded, not "fixed", not suppressed.

## #6 — adopted-transitions.ts is not mechanically splittable

- `ADOPTED_TRANSITIONS` (a single array-literal const) exceeds the 500-line budget; the tool refuses pre-write with full audit. Correct outcome: BLOCKED for automation. Manual restructuring required (split the catalog by category into `adopted-transitions/<category>.ts` + composed `index.ts`), if the user wants it later.

## #7 — Pre-existing failures (untouched)

- The six deterministic failing tests (B2 #1–#6 in BASELINE.md) are unrelated to this work and remain failing exactly as on the baseline. They are **not** attributable to the restructuring and were not modified.

## #8 — FILE_INVENTORY is machine-generated

- 526 rows: 276 eligible >500 (`PENDING`) + 250 watchlist 400–500. Only the four pilot-relevant files carry explicit statuses; the remainder are intentionally still `PENDING`. The 400–500 list is a maintenance-watchlist, not an authorization.

## #9 — Backups are large-ish text but authoritative

- `.split_backup_*` dirs hold original copies; they are git-ignored conventions of this project's tooling and must never be deleted during this task.

## #10 — biome gate and per-file baselines are repo-bound

- The Biome/tsc gates run with the package's own `node_modules` and configs; a package with no `biome.json` upward from it fails closed rather than skip. `apps/desktop` (Tauri) has no Biome config — any future TS split there needs an explicit decision (separate gate or exclusion), not a silent bypass.
