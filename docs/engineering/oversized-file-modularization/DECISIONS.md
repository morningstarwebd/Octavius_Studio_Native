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

## D10. Generated facades must be Biome-clean (tool fix, not one-off edit)

- **Decision:** facade re-exports are emitted tab-indented, one name per line, trailing comma (Biome `quoteStyle: double`, `indentStyle: tab`); single-name groups stay single-line. Implemented in `emit_group()` used by the TS generator; `video-transitions/index.ts` (committed hand-fixed at pilot) matches exactly what the tool now emits.
- **Consequence:** every future split ships a format-clean facade; the partial-line-compensation problem found at pilot (1→3 format fingerprints) cannot recur from facades.

## D11. Name-usage detection matches code, not comments

- **Decision:** sibling-import and external-import pruning heuristics run on comment-stripped body text (`_strip_comments_for_scan`, mirrors the repo contract-test comment stripping).
- **Why:** the css-keyframes split emitted a spurious `import { computeFrameBasedStyle }` purely because a JSDoc `*` comment mentions the name. tsc caught it only through the runtime cycle, not at compile time (both files compiled). A behavioral cycle check is now part of B-phase verification (`cycles*.py` used for every split).
- **Consequence:** parts no longer import siblings for comment-only references; selftest 12/12 covers the fixture.

## D12. Cross-language contract tests read TS by path — they ARE part of the verification chain

- **Decision:** when a Rust or TS contract test reads a TS source file by literal path, the test follows the declaration to its new authoritative location(s); if the declaration is split, the read joins BOTH parts. Assertion logic, comment-stripping, and regexes are never modified.
- **Evidence this cycle:** two front-end contract tests (`hsl-feather-contract`, `degraded-transitions-parity`) migrated identically; two Rust parity tests (`transition_panel_parity`, `transition_param_parity`) migrated the same way; `git stash` before/after proved the two `donor-path` failures pre-exist on HEAD and are unrelated.
- **Consequence:** any future file split must run `source_path_deps.py` first; path-pinned files split only after read sites migrate. This is now a gate, not a preference.

## D13. Batch 1 executed on zero additional files (authorized criteria exhausted)

- **Decision:** after pilot + B, zero eligible `.ts` files > 500 lines in the authorized envelope (leaf utilities / data-independent, zero or trivially few dependencies, not rendering/WebGL/audio/playback/export/timeline/masks/Rust-integration domains, path-dependency-free, mechanically splittable) remain in the 276-file inventory. Full ledger in EXCLUSIONS.md.
- **Alternatives rejected:** silently include forbidden-domain files to "fill" a 10-file quota; split single-array catalogs manually to meet the count; relax the criteria without the owner's explicit sign-off.
- **Consequence:** authorization sections D–G produce no new splits and no new TS changes this cycle; the batch decision stands for the owner to re-authorize (e.g. allow registry-catalog files, allow manual data restructuring of adopted/media-effects/project-system, or allow indivisibility-exempt carve-outs).

## D9. Documentation as you go

- **Decision:** `BASELINE.md` written before any split; `CHANGELOG.md` per operation; `FILE_INVENTORY.csv` machine-generated, never hand-counted; this file logs every non-obvious call.

## D14. Declarative-registry classification and equivalence gating

- **Decision:** a separate candidate class `declarative-registry` is introduced — static transition registries, effect catalogs, preset catalogs, metadata registries, configuration tables, large declarative arrays, other data-only definitions. Files in otherwise sensitive subsystems are eligible provided no EXECUTION logic moves (the module-init work stays verbatim, the composed order stays intact).
- **Eligibility rules:** the catalog must be data-only (no computed spreads, no non-deterministic calls, no side effects at init other than object construction); field types must be scalars/plain objects; ordering verified load-bearing → parts concatenate in the original index order.
- **Execution rules:** (1) `source_path_deps.py` before every split; (2) runtime snapshot equality BEFORE→AFTER (entries serialized with deep-equality via `JSON.stringify` with stable insertion order); (3) function outputs and group queries verified identical (wave query, wipe group, ready counts); (4) fallback rollback via git restore if any gate fails.
- **Outcome this cycle:** 3/3 candidates split and equivalently verified. Rust parity reader migrated by path to the three family parts (the semantics of the gate unchanged).
- **What this did NOT authorize:** touching any of the 56 eligible `.ts` > 500 lines that rely on forbidden domains. This class is exactly the three registry files, plus the prior three pilot files.
