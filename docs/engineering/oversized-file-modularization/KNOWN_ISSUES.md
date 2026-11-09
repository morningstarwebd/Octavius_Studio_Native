# KNOWN_ISSUES

## #1 — lumetri-types.ts CAN NOW BE SPLIT; test migration executed and file split

- Status: **RESOLVED 2026-11-09**. `tests/hsl-feather-contract.test.ts` `TYPES_SRC` re-pointed to `lumetri-types/model.ts` (new authoritative declaration location); assertion unchanged; test verified RED pre-split, GREEN post-split. File split transactionally; facade 32/32 identical.
- Original workflow (record): split refused after source-path contract test failed.
- Compliance with authorization-B's narrow-fix approval: yes — assertion intent preserved verbatim.

## #2 — css-keyframes.ts CAN NOW BE SPLIT; test migration executed and file split

- Status: **RESOLVED 2026-11-09**. `tests/degraded-transitions-parity.test.ts` reads both new parts (`gallery-keyframes.ts` + `frame-based-style.ts`); regexes, comment stripper, and assertion text unchanged; `existsSync` guard extended to both files. RED pre-split, GREEN post-split. File split transactionally; facade 7/7 identical.
- Compliance with authorization-B: yes.

## #3 — Biome `format` fingerprint now on parts (not facades)

- Baseline: 1 `format` diagnostic (the original file).
- After: facades are format-clean (generator fix, applied permanently). Format fingerprint reports per split part (their bodies were unformatted at baseline and are preserved verbatim by mandate) — count 1→2 within each split panel, **0 new diagnostic kinds, 0 new rule violations**.
- No autofix applied; moved content not reformatted.

## #11 — Rust parity gates read TS by path; both migrated (this turn)

- `rust/export/tests/tests/transition_panel_parity.rs::panel_source()` and `transition_param_parity.rs::read(...)` accepted hard-coded `apps/editor-ui/src/features/editor/data/video-transitions.ts` — both now read `video-transitions/transitions-base.ts` + `transitions-extended.ts` (assertion logic unchanged).
- Verified: `transition_panel_parity` 4/4 PASS (was 0/4 after the pilot); `transition_param_parity` 6/8 — the 2 remaining failures (`the_repository_has_a_donor_inventory_to_check_against`, `every_adopted_catalogue_row_names_a_real_donor_transition`) are pre-existing on HEAD (proven by `git stash` bisect) and unrelated to this work.
- Discovered via the new `source_path_deps.py` gate — the pilot could not have found it with TS-only tooling.

## #4 — test-gate TAP parsing misses nested subtests

(unchanged)

## #5 — timing-flaky pre-existing test

(unchanged)

## #6 — adopted-transitions.ts is not mechanically splittable

(unchanged; BLOCKED, original untouched)

## #12 — Rust donor-path tests fail pre-existing in this checkout

- `transition_param_parity.rs` (and its sibling donor-path references) resolve `filmcraft-main/filmcraft-main/crates/project/src/vtransition.rs` — the actual tree has `filmcraft-main/crates/project/src/vtransition.rs`.
- git stash proves identical failures on HEAD. **Not caused by this work; left untouched** (the user's layout expectation vs this checkout — needs its own decision).
- `rust/export/scripts/generate_gallery_golden.ts` similarly imports `../video-editor/.../css-keyframes.js` (sibling-repo path, dead in this layout). **Not edited** — frozen migration tool, outside authorization; one-line specifier fix documented here if the owner wants it.

## #7 — Pre-existing failures (untouched)

(unchanged)

## #8 — FILE_INVENTORY is machine-generated

(unchanged)

## #9 — Backups are large-ish text but authoritative

(unchanged)

## #10 — biome gate and per-file baselines are repo-bound

(unchanged)

