# Octavius Studio VCS — Phase 4 Acceptance Record

**Date:** 2026-11-09 · **Ruling authority:** the autonomous execution directive (2026-11-09) + this session's evidence ledger. **Phase 4 accepted at engine + persistence level** (the Tauri shell is compile-verified and typed-DTO-verified per its harness limit; editor-facing TypeScript adoption is Phase 6). HEAD `189f806e`; nothing staged/committed/pushed.

## 1. Directive §5.5 — Phase 4 acceptance criteria

| Criterion | Status | Evidence |
|---|---|---|
| Revert and cherry-pick work through production APIs | **MET** | `VcsEngine::revert_commit`/`cherry_pick` → `operations/delta_apply.rs`; verified via production path in `delta_apply_test.rs` (11/11 incl. fresh-process reopen; multi-parent first-parent merge-commit pick; ancestry refusal; conflict no-op with reopen) |
| Typed conflicts preserved | **MET** | Conflict results carry `MergeConflict`s; delta + combine paths expose them; resolutions flow via `ConflictResolutionMap`; unsupported scope → publish nothing with error specificity |
| Dependency manifests are deterministic | **MET** | Double-build equality + round-trip stability pinned by tests; entries sorted; sha256 over sorted entries |
| Missing dependencies are explicitly reported | **MET** | `verify_render_manifest`: `missing_required`, `integrity_failed`, `skipped_non_file` — never substituted; ok only when no required FS resource is missing or hash-mismatched |
| Tauri commands are connected and tested | **MET (documented limit)** | `cargo check --all-targets` exit 0; new commands registered in `app.rs`; error taxonomy `stale_head/conflict_rejected/invalid_operation/not_found/permission_denied/internal`; `map_vcs_err*` unit-tested; **no State-level command harness exists** — engine-level behavior is the tested decision layer (limit recorded, not invented) |
| Editor-facing errors preserve useful information | **MET** | Resolution failure returns "Resolution failed (nothing published): …" (native message verbatim, never swallowed); staleness → `stale_head`; no success is claimed before publication |
| Fresh-process and persistence tests pass | **MET** | `durability_item*` suites green; whole suite 675/0 |
| No accepted Phase 3 regression | **MET** | schema census 120/120/0 collisions; 13 tier-10 adapters; Items 9–16 suites green; HEAD unchanged |
| Independent Phase 4 audit passes | **MET** | PASS WITH ADVISORIES (no CRITICAL/HIGH/MEDIUM); addendum in `PHASE_4_INDEPENDENT_AUDIT.md` |

## 2. Decisions taken / behavior changes

1. **R4 closed** (directive-tracked): `combine_branches` uses `find_unique_merge_base`; ambiguous/unrelated bases fail closed pre-transaction.
2. Resolution failure semantics (combine + delta paths) upgraded to error specificity per the fail-closed + "preserve specificity" directive requirement; nothing published on failure (unchanged invariant).
3. Root revert/cherry-pick refused (no base snapshot exists; typed refusal beats invented empty trees).
4. Multi-parent commits operate on first-parent with documented `-m 1` semantics.
5. Manifest is derived on-demand (no persisted state — cannot drift); RL pack commit `render_manifest_id` stamping deliberately deferred.
6. Legacy blind-snapshot `history::cherry_pick`/`revert_commit` removed; CLI updated; no callers remained.
7. `worker_clock_tests.rs` stale-field initializer fixed (pre-existing breakage, unrelated to Phase 4; documented).
8. Manifest coverage boundaries: no LUT engine exists — LUT entries would be invented; effect/transition resources are built-in static — not manifested; URL deps are reported `skipped_non_file` (never fetched by the VCS).

## 3. Residuals carried forward (documented)

- L-1/L-2/L-4/L-3 dispositions in the Phase 4 audit addendum; error-specificity contract is now InvalidData + "Resolution failed (nothing published): …".
- TypeScript adoption of the new commands is not in scope (Phase 6).
- URL dependency availability remains a network-verification product decision; offline verification cannot establish it.
- `CommitObject.render_manifest_id` stamping deferred.

## 4. Next

**Phase 5** — Storage and Scale. Phase 6/7 NOT authorized. HEAD `189f806e`; nothing staged/committed/pushed.
