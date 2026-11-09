# CHANGELOG

Chronological record. ISO timestamps are Europe/Berlin-free local times as printed by the tools (`Get-Date`), date 2026-11-09.

## 2026-11-09 — repository and tooling before the pilot

- Branch created: `chore/octavius-oversized-file-modularization` from `audio-effect-cleanup` @ `955ebbff`.
  Working-tree changes (splitter + helper) carried over unchanged; `main` untouched; nothing pushed.
- `FILE_INVENTORY.csv` generated programmatically from the live repository
  (`scanned=2689, already_ok=2326, to_split=276, skipped_data=8, skipped_tests=79`).
- `BASELINE.md` written: tsc clean (0 errors), `pnpm test` 3863/3843/7 failing (pre-existing, enumerated), biome 20 error-level diagnostics on the 3 pilot candidates, Rust NOT RUN (TypeScript-only).

## 2026-11-09 — tool reliability fixes (pre-apply)

- **Fix (Critical, data loss class)**: `rust_line_depths` / Rust item extraction split on raw `\n` and silently collapsed multiline items; now preserves line endings.
- **Fix**: TypeScript block handling rewritten to the TypeScript Compiler API via `tools/ts_split_helper.mjs` (regex removed for declaration boundaries).
- **Fix**: TS entry point re-exports grouped per part (Biome-friendly); local `export { a as b }` lists resolved against the declaring part.
- **Fix**: helper CLI contract corrected (`scan <abs-file>`); index.ts emitted with double quotes (Biome `quoteStyle: double`).
- **Fix**: `backup_file` used process-global `ROOT`; now takes the root parameter. CRLF/BOM handling corrected; comment/blank pull-back predicate now tolerates the UTF-8 BOM (`lumetri-types.ts` starts with `\ufeff` and was losing its `/**` header line out of every chunk).
- **Fix**: chunk sizing reserves 4 lines in TS parts (imports pushed parts past 500); Rust reserve 3.
- **Fix**: TS entries cap — entry file (facade) excluded from the 500-line part limit (boilerplate by design).
- **Fix**: `node_test_suite` gate ran the default spec reporter and parsed TAP `not ok` lines — with the repo's failing tests it saw nothing and looked like a crash; now uses `--test-reporter=tap` and parses its output.
- Self-test suite: **11/11 PASS** (exports, decorators, regex literals, multiline decls, macros, CRLF roundtrip, collision refusal, restore byte-exact, oversized-decl refusal, external-consumer-crate visibility).

## 2026-11-09 — pilot attempt #1 (three files)

- `--apply` with the three selected files. **fail-closed at baseline, zero files modified**:
  1. `lumetri-types.ts` — original file carries a UTF-8 BOM; split output dropped the `/**` header line → integrity multiset check failed → skipped, nothing written.
  2. `node_test_suite` — unparsable output interpreted as crash (see gate fix above) → baseline unavailable → ABORT, no files modified.

## 2026-11-09 — pilot attempt #2

- BOM fix + TAP gate fix; re-run `--apply`. All three splits applied; tsc gate 0 new diagnostics; Biome gates passed.
- Post-apply test gate: **2 NEW test failures**:
  - `tests/hsl-feather-contract.test.ts` — "the field is declared in the model, not only implied by the control" (reads `engine/lumetri-types.ts` **as text** and asserts `/feather\s*:\s*number/`).
  - `tests/degraded-transitions-parity.test.ts` — "the TS flip animations are genuinely 3D rotateY (so native degradation is inherent)" (reads `player/animated/css-keyframes.ts` **as text**, asserts flip rotateY usage).
- **Rollback of the affected transactions**: `--restore .split_backup_20261109_110525` — 3 originals restored (hash-verified), 9 created files removed. No files hand-edited.
- Verification after rollback: the three originals are byte-identical to `HEAD` (`git hash-object` vs `git rev-parse HEAD:<path>`).

## 2026-11-09 — pilot attempt #3 (independent re-apply, successful)

- Re-applied **only** `video-transitions.ts` (its transaction was green: no source-text coupling) with semantic names `transitions-base`, `transitions-extended`.
- New transaction: `--apply --only '^apps/editor-ui/src/features/editor/data/video-transitions\.ts$'` — exit 0.
  - Backup: `.split_backup_20261109_111542`
  - tsc gate: 0 new diagnostics (baseline 0)
  - biome gate: no rollback (same diagnostic fingerprint set; see KNOWN_ISSUES for width attribution)
  - test gate: no new failures
- Verification ledger written: `TEST_RESULTS.md` (commands, exit codes, comparisons, flaky-test note).
- Byte check: original `video-transitions.ts` deleted; new facade resolves `@/features/editor/data/video-transitions`; public export surface **12/12 identical**.
- No deep imports into part files from `src/`.

## 2026-11-09 — pilot acceptance (section A of authorization)

- `index.ts` facades switched to Biome-formatter multiline shape (tab-indented, one name per line, trailing comma); generator fixed permanently (`emit_group()`) so every future split emits Biome-clean facades.
- Biome read-only re-check on the split module: 6 diagnostics (4 `noParameterAssign` moved with `getTransitionDef`; `format` fingerprint now on the 2 part files, not the facade — 0 NEW kinds, 0 NEW rule violations vs baseline-categories).
- Export surface re-verified with TypeScript Compiler API: **12/12 identical** (types + values).
- Cyclic dependency re-verified: `index → {base, extended}`, `extended → base`; base → ∅. No cycles.
- No unrelated cleanup; bodies byte-intact (77 lines force-exported `const`→`export const`; zero other line changes).

## 2026-11-09 — contract-test migration (section B of authorization)

- `tests/hsl-feather-contract.test.ts`: `TYPES_SRC` re-pointed `engine/lumetri-types.ts` → `engine/lumetri-types/model.ts` (new authoritative declaration location for `RefineParams`); comment-stripped text assertion on `/feather\s*:\s*number/` unchanged. Verified RED pre-split (missing new path), then GREEN post-split.
- `tests/degraded-transitions-parity.test.ts`: `TYPES` join now reads `gallery-keyframes.ts` + `frame-based-style.ts` (both new authoritative locations, fed unchanged to the original `stripComments` + 3 regexes); `existsSync` guard now checks both files. RED pre-split, GREEN post-split.
- Both files re-split transactionally (crash back-up/restore used twice to land the generator fix); current backup: `.split_backup_20261109_120749`. Originals again verified byte-identical pre-split.
- Biome cycle discovered during verification: `gallery-keyframes` imported `computeFrameBasedStyle` solely because tool usage-regex matched a **comment** mentioning the name → spurious `import`. **Tool fixed**: sibling-usage and external-binding detection now match on comment-stripped text only; selftest extended to 12/12. Cycle eliminated; adjacency re-verified clean.
- pnpm test (post-migration): 3863 tests / 3844 pass / 6 fail — the same 6 deterministic pre-existing failures; both migrated tests pass (9/9 in the two files).

## 2026-11-09 — source-path dependency discovery (section C of authorization)

- New tool: `tools/source_path_deps.py` — read-only. Classifies hits as import-specifier (informational: facade preserves the module path), filesystem-read (BLOCKER), rust-source-token (BLOCKER, Rust tests read TS by path), text-reference (informational; frozen audits/docs). Exit 1 iff blockers.
- Applied to all pilot subjects: lumetri-types → **CLEAR**; css-keyframes → **CLEAR**; video-transitions → **2 blockers**: `rust/export/tests/tests/transition_panel_parity.rs:36` (`const REL = "apps/.../video-transitions.ts"` flowing into `fs::read_to_string`) and `rust/export/tests/tests/transition_param_parity.rs:110` (`read("apps/.../video-transitions.ts")`).
- **Confirmed by executing the Rust gate pre-fix**: all 4 `transition_panel_parity` tests FAILED ("cannot locate video-transitions.ts") and 4 of 8 `transition_param_parity` tests failed.
- **Migrated the two Rust parity tests** (narrow; same class as the front-end migration): both now read `video-transitions/transitions-base.ts` + `transitions-extended.ts` joined (assertion logic untouched). Re-run: `transition_panel_parity` 4/4 PASS; `transition_param_parity` 6/8 — the 2 failures are `the_repository_has_a_donor_inventory_to_check_against` and `every_adopted_catalogue_row_names_a_real_donor_transition`, both caused by a hard-coded donor path (`filmcraft-main/filmcraft-main/...`) that does not exist in this checkout; **proven pre-existing by git stash** (fails identically on HEAD) and unrelated to this work.
- `rust/export/scripts/generate_gallery_golden.ts` imports `../video-editor/.../css-keyframes.js` — stale sibling-repo path, already broken in this layout; NOT edited (frozen migration tool, out of scope). Documented in KNOWN_ISSUES #12.
- Frozen audits (`rust/engine/tools/audit/*.json`, `.cjs`, `.txt`, `transitions_registry.rs` doc-comment, `.json` n6_n7/transition_gap/n8_n9, BACKLOG) — historical snapshots of the old layout, intentionally untouched.

## 2026-11-09 — dependency sweep: batch-1 candidates (section D of authorization)

- Ran `source_path_deps.py` + domain analysis + indivisibility checks over **all 57** eligible `.ts` files > 500 lines (`FILE_INVENTORY.csv`): **0 additional files meet Batch 1 criteria** (see EXCLUSIONS.md for the full ledger with per-file reasons).
- Batch 1 therefore executed on **0 additional files**; the only eligible-leaf `.ts` > 500 files outside forbidden domains were the three pilot subjects (video-transitions ✓, lumetri-types ✓, css-keyframes ✓).
- Authorization section D was not unfilled — it's unfilled because the pool is empty under the authorized criteria, not because of effort. Decision recorded in DECISIONS.md D13; **Batch 1 stopped here without touching forbidden domains.**

## 2026-11-09 — Registry batch (declarative-data, authorized)

- **DONOR-PATH RESOLUTION (section 6 of authorization)** — isolated commit `082cd775`:
  `transition_param_parity.rs` now resolves the donor inventory across both plausible layouts
  (`filmcraft-main/crates/...` flattened checkout first, `filmcraft-main/filmcraft-main/crates/...` nested upstream second).
  Assertions unchanged; `the_repository_has_a_donor_inventory_to_check_against` and
  `every_adopted_catalogue_row_names_a_real_donor_transition` both PASS (8/8).
  Baseline bisect: the two tests FAIL identically on `2a69f1fb` (pre-fix); PASS on HEAD after fix.

- **REGISTRY SPLITS** — executed in exact steps (backup → dry-run → trans-split → AST surface check):
  1. `data/adopted-transitions.ts` (924) → `adopted-transitions/` (types, defs, catalog-base 27 rows, catalog-legacy 16 rows, catalog-extended 69 rows, catalog, queries, index). Runtime snapshot equality (112 rows byte-identical, order preserved — load-bearing; `adoptedReadyCount()` 111/0/1 identical; `getAdoptedTransition('wave')` identical; `getAdoptedByGroup('Wipe')` 16 rows identical). Rust partarr reader (`adopted_rows`) migrated from single file to the three family parts, 12/12 parity assertions pass.
  2. `ai/capability-map/categories/media-effects.ts` (696) → `media-effects/` (effects-keyframes 14, audio-and-masks 12, grading-and-motion 19). Runtime snapshot equality (45 rows).
  3. `ai/capability-map/categories/project-system.ts` (508) → `project-system/` (project-read 14, project-manage 12, project-export 7). Runtime snapshot equality (33 rows).
  - All three keep the **original import path working exactly as before** (facade files). Deep-import scan: none outside facades.
  - Export surface verification via TS Compiler API before/after: identical (7/7, 1/1, 1/1).
  - Biome read-only on all generated files: **0 diagnostics** (16 files fixed by format+organizeImports pass once; now clean).
  - `pnpm typecheck` 0 errors; `pnpm test` 3863/3844/6 — the same 6 pre-existing failures; **zero new**; Rust gates `transition_panel_parity` 4/4 + `transition_param_parity` 8/8 — exit 0.
  - tsc diagnostics fingerprint: 0 new. Biome kinds: 0 new.
  - Backups are git journals (`git status` clean of generated artifacts). No tool transaction journals were created for these splits (hand-built registry restructure) — rollback is via standard git restore of the transformed files only.

## Not done (explicitly out of scope)

- Rust restructuring not started. Test-file splitting not started. The 56 eligible `.ts` > 500 lines remain untouched (documented with reasons in EXCLUSIONS.md).
