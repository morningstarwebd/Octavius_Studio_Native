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

## Not done (explicitly out of pilot scope)

- No batch after the pilot; Rust workstreams not started; test-file splitting not started; `adopted-transitions.ts` refused by tool (single declaration > 500 lines — manual restructuring required); the two source-text-coupled files require a test-side decision (see KNOWN_ISSUES.md).
