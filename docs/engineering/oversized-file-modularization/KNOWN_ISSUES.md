# KNOWN_ISSUES

## #1 — lumetri-types.ts CAN NOW BE SPLIT (RESOLVED 2026-11-09)

- `tests/hsl-feather-contract.test.ts` re-pointed `TYPES_SRC` to `lumetri-types/model.ts`; assertion `/feather\s*:\s*number/` unchanged; RED pre-split, GREEN post-split.
- File split transactionally; facade 32/32 identical.

## #2 — css-keyframes.ts CAN NOW BE SPLIT (RESOLVED 2026-11-09)

- `tests/degraded-transitions-parity.test.ts` reads `gallery-keyframes.ts` + `frame-based-style.ts` joined; regexes/assertions unchanged. RED pre-split, GREEN post-split. File split; facade 7/7 identical.

## #3 — Biome `format` fingerprint now on parts (not facades)

- facades format-clean (generator fix). Moved bodies unformatted at baseline preserved verbatim by mandate; count per split panel 1→2; **0 new diagnostic kinds, 0 new rule violations**.

## #4 — test-gate TAP parsing misses nested subtests

- TAP parser regex matched top-level `not ok` only; nested subtest output (perf-probe) is invisible to both baseline and final gate comparison. Unchanged, bounded.

## #5 — Timing-flaky pre-existing test

- `tests/perf-probe.test.ts` — `marksOverlapping` fails/passes with timing noise; identical behavior on baseline; unaffected by this work.

## #6 — adopted-transitions.ts BLOCKER (RESOLVED 2026-11-09)

- Originally refused by tool (single 924-line declaration). Resolved 2026-11-09 by the registry-batch split (see #14). Tool refusal logic unchanged and still correct — the file is manually-split with runtime snapshot verification instead.

## #7 — Pre-existing failures (untouched)

- The six deterministic failing tests (audio-presets de-hum ×1, audio-visualization-contract ×4, frontend-conventions transition-all ×1) are unrelated to this work.

## #8 — FILE_INVENTORY is machine-generated

- 526 rows; 6 VERIFIED, 1 other BLOCKED status removed (adopted-transitions verified). The 400–500 list is a maintenance watchlist, not an authorization.

## #9 — Backups are authoritative; never deleted

- `.split_backup_*` dirs contain original bytes; not tracked; kept permanently.

## #10 — biome gate and per-file baselines are repo-bound

- `apps/desktop` has no Biome config — any future TS split there needs an explicit decision, not a silent bypass.

## #11 — Rust parity gates read TS by path (RESOLVED)

- `transition_panel_parity`, `transition_param_parity` — migrated to read the split module's parts (assertion logic unchanged). `adopted_rows()` reads catalog-base + catalog-legacy + catalog-extended (same order). 4/4 + 8/8 PASS.
- `generate_gallery_golden.ts` still imports `../video-editor/src/features/editor/player/animated/css-keyframes.js` — frozen migration tool, **not edited**; one-line fix available if owner wants it.

## #12 — Rust donor-path resolution (RESOLVED)

- Donor registry path was hard-coded to a nested layout (`filmcraft-main/filmcraft-main/...`); this checkout ships flattened (`filmcraft-main/crates/...`). `donor_vtransition_path()` now resolves across both layouts. All assertions unchanged; both previously-failing tests now pass.

## #14 — Registry-batch admission criteria (new finding)

- Three eligible `.ts` files previously called "indivisible" were admitted because they are plain declarative catalogs with full order-sensitive snapshot equality — verifiable, manually restructured, mechanically verified.
- The 56 remaining eligible `.ts` files stay excluded on the standing criteria (forbidden domains). See `EXCLUSIONS.md` for the ledger.
- this does NOT open the door to arbitrary manual rewrites; the admission bar is: (a) pure data-only module (no executable constructs), (b) verifiable order-sensitive snapshot equality, (c) no side effects at init, (d) no public API change beyond the facade.
