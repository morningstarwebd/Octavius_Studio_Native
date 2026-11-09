# DECISIONS

## D1. Branch strategy

- **Decision:** create `chore/octavius-oversized-file-modularization` from the current branch `audio-effect-cleanup` (not from `main`).
- **Reason:** the working tree already contained committed (`955ebbff`) and uncommitted tool work for this exact task; re-basing onto `main` would either duplicate or conflict with it. `main` remains untouched (`3ab38715`).
- **Consequence:** this branch contains the whole `audio-effect-cleanup` history plus the pilot commits on top. Any merge is the user's decision, never automated.

## D2. Three-file pilot target selection (user-authorized; auto-selected)

- **Decision:** select (1) `lumetri-types.ts` (0 imports, types-heavy), (2) `video-transitions.ts` (0 imports, static registry), (3) `css-keyframes.ts` (0 imports, animation maps).
- **Reason:** strictly zero non-type imports, no React/TSX/Rust/WebGL/render-runtime dependencies; categories (types-only, static-registry) most likely to survive mechanical splitting.
- **Outcome:** 1/3 clean, 2/3 blocked by repository source-text contract tests (see KNOWN_ISSUES). Selection heuristic (zero importers, leaf weight) is NOT a sufficient predictor — it missed the path-coupling risk. Future selection must additionally grep tests for the exact source path.

## D3. Source-text contract tests are binding

- **Decision:** when a repository test reads a source file by exact path and asserts on its text (here: `tests/hsl-feather-contract.test.ts`, `tests/degraded-transitions-parity.test.ts`), a mechanical split of that file is REFUSED — the failure is not worked around.
- **Alternatives rejected:** editing the tests to follow the new layout silently (prohibited — restructuring must not rewrite verification); moving the declarations but keeping a text-identical facade (a facade of re-exports can never satisfy `/feather\s*:\s*number/`); leaving the failing tests in place.
- **Consequence:** the two files are recorded ROLLED_BACK/BLOCKED. Unblocking requires an explicit decision to restructure those two tests (e.g. read from the part file or assert behaviorally) or to keep these files unsplit permanently.

## D4. Rollback over partial success

- **Decision:** both failing transactions rolled back immediately rather than kept with failing tests, even though the failures are "only" two assertions.
- **Reason:** the task's own bar is zero new test failures; a pilot that lands failing tests trains reviewers to accept regression. The tool has journaled, hash-checked restore built in; using it is cheaper than investigating after-the-fact breakage.
- **Consequence:** the pilot ships exactly one clean split plus accurate records; zero user-visible behavior change.

## D5. Biome stays read-only; fingerprint-set comparison

- **Decision:** no Biome autofix ever runs as part of restructuring; gate compares diagnostic fingerprints (severity+category+description, path-independent) against baseline.
- **Outcome this pilot:** zero NEW diagnostic kinds; the same pre-existing fingerprint set survives. One attribution artifact: the single baseline `format` fingerprint now appears on all three generated files (see KNOWN_ISSUES #3).

## D6. Fail-closed verification over plausible success

- **Decision:** nonzero tool exit with no recognizable diagnostics = hard failure; unknown test-suite result = abort; `--no-verify` forces exit 1; baseline unavailability aborts before writes.
- **Outcome:** the first apply invocation changed **nothing** (both gates caught real bugs in the tooling and repo interactions before any file was modified).

## D7. Forced part-level exports

- **Decision:** part files carry `export` on every top-level private declaration so sibling parts can import them. Parts are siblings, not public surface; `index.ts` re-exports only the original module surface.
- **Rationale:** the minimum mechanical visibility change; consistent with Rust handling (private items raised only to `pub(in crate::<module>)`).

## D8. Carve-out the indivisible case

- **Decision:** `adopted-transitions.ts` was refused by the tool before writing because `ADOPTED_TRANSITIONS` (a single array literal) exceeds the 500-line budget; it requires a manual data-layout restructure (split the registry by category with a final spread), not a mechanical move. Reported as BLOCKED, not attempted.

## D9. Documentation as you go

- **Decision:** `BASELINE.md` written before any split; `CHANGELOG.md` per operation; `FILE_INVENTORY.csv` machine-generated, never hand-counted; this file logs every non-obvious call.
