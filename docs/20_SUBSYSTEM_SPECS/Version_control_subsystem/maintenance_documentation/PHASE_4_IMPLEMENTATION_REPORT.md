# Octavius Studio VCS — Phase 4: Operations and Portability — Implementation Report

**Date:** 2026-11-09 · **Status:** Implemented + verified; independent audit runs next; acceptance is the directive ruling. HEAD `189f806e`; uncommitted.

## 4.1 Revert (Production API `VcsEngine::revert_commit`, append-only)

Design (the directive forbids blind snapshot replacement):
- The revert delta is expressed as a **three-way merge against the commit's own boundary**: `base = X`, `ours = HEAD`, `theirs = parent(X)`. Fields X didn't touch or already-current keep current; X-touched fields revert to parent; later edits to the same paths merge cleanly if disjoint, else typed conflicts.
- Multi-parent (merge) commits revert against their **first parent** (git `-m 1` semantics; uniform, documented in `operations/delta_apply.rs`).
- Root commit revert: refused (`InvalidInput`) — no snapshot to invert against; beats inventing an empty tree.
- Conflicts: typed `MergeConflict`s; caller may pass `ConflictResolutionMap` (same resolution workflow as combine, including informats/arms); on unsupported resolution scopes the operation fails closed publishing NOTHING with **byte-preserved error specificity** ("Resolution failed (nothing published): …UnsupportedResolutionScope…") (existing Phase-3 contract; combine path and delta path both upgraded to it).
- Success: validated by the publication gate (`validate_publication_gate`), transaction `TransactionType::RevertCommit`, snapshot + commit, single parent = HEAD (never a rewrite), branch ref advanced, reflog action `revert`, working file sync; `expected_head_commit_id` staleness guard (`WouldBlock`) identical to combine.
- Revert is NOT reachability-restricted to commits on-branch at the *API* level? It IS restricted (commit must be reachable from HEAD or == HEAD), because reverting an unrelated commit from another line is meaningless for the active line (typed refusal instead of a destructive merge).

Tests (`delta_apply_test.rs`, 11/11): basic undo + append-only single-parent commit; subsequent-commit preservation; destructive marker restored; conflict publishes nothing + HEAD unchanged + **fresh-process reopen identical**; staleness guard; root refusal; cherry-pick cross-line apply, ancestry guard (already incorporated), root refusal; **multi-parent merge commit cherry-picked against first-parent base** (new line; both sides' delta applied; append-only on new line); same for `user journey` wiring.

## 4.2 Cherry-pick

- Same machinery: `base = parent(X)`, `ours = HEAD`, `theirs = X`. Result is a single-parent commit on the active branch.
- Already-incorporated source refused (`InvalidInput`) — ancestry guard against silent double application.
- Multi-parent supported (first-parent base); root refused; staleness guard; typed conflicts + resolution workflow; fail closed with error specificity.

## 4.3 Render dependency manifest — `operations/render_manifest.rs`

Deterministic, canonical, byte-identical across runs; pure function of the project + engine ABI; rebuilt on demand (never persisted — cannot drift; `CommitObject.render_manifest_id` left unused deliberately this phase).

- Kinds (only what the native render path demonstrably loads):
  - `media_asset` — project media registry; path from `native_path`|`source_url`; integrity from `provenance.sha256` when recorded (verified byte-identically).
  - `upload` — uploaded records; path from `native_path`|`file_path`|`object_url`; no recorded hash (exists-check only).
  - `font` — custom faces (`post_script_name`); URL entries (`http/https/ftp` skipped as non-file in verification; not fetched), relative→`fonts/<face>`.
  - `mask_segmentation_runtime` — SAM2 model `facebook/sam2.1-hiera-tiny` (`rust/export/crates/mask-intel/constants.json`); REQUIRED only when rotoscope/mask state exists (clip `is_rotoscope_subject` | `rotoscope_matte_set_id` | any `mask*` details key), otherwise `required: false`.
  - `render_abi` — `export-snapshot:2` (`ner_protocol::snapshot::SNAPSHOT_VERSION`, rust/export/crates/protocol/src/snapshot.rs:6) — render ABI, required.
- **Deliberately NOT manifested** (would be invented semantics, documented): LUTs (no LUT anywhere in the render path), effect/transition "plugins" (built-in static families, no external files).
- `verify_render_manifest(resolver)` — pure; `ok` iff no missing required FS entries and no hash mismatches; URL entries reported in `skipped_non_file` (distinct from verified/missing); never substitutes defaults.
- Tests (`dependency_manifest_test.rs`, 6/6): determinism (same build, round-tripped project), coverage (media/upload/font/abi/mask), mask-required detection (both `rotoscope_matte_set_id` and `maskOpacity` routes), verify missing/integrity reporting on in-memory bytes, JSON snapshot stability.

## 4.4 Tauri command integration

New commands appended to `commands/vcs.rs` (additive only; no existing command changed):
- `octavius_vcs_revert_commit` / `octavius_vcs_cherry_pick` — typed DTOs (`VcsDeltaResponse::Published{commit_id, message, project}` | `Conflict{conflicts, partial_project}`); resolutions pass through `ConflictResolutionMap`; on resolution failure the engine returns `conflict_rejected` with the native message verbatim; on success the store is hydrated, the authoritative `.octavius` file is synced, saved-revision is set, `octavius://vcs-changed` emitted — **nothing claims success before native publication succeeds** ✓.
- `octavius_vcs_list_milestones` (read; existing `Repository::list_milestones`).
- `octavius_vcs_render_dependency_manifest` (typed `RenderManifest` DTO).
- `octavius_vcs_verify_render_dependencies(asset_dir?)` — file resolver with explicit optional `asset_dir` fallback; reports per-entry verified/missing/skipped/hash-failed; never fetches URLs.
- Stable error taxonomy for the new commands (additive): `stale_head | conflict_rejected | invalid_operation | not_found | permission_denied | internal`.
- Long-running commands are `async fn` (Tauri runs async commands off the UI thread).
- Verification for the shell: `cargo check --no-default-features --all-targets` — **exit 0** (one pre-existing broken shell test initializer fixed: `ExportRequest.project_override` in `worker_clock_tests.rs` — unrelated to Phase 4, one-line stale-field fix, documented).

Test coverage for the shell commands: thin DTO adapters — the pipeline decisions are exercised at engine level (444/0 vcs tests) and `map_vcs_err`/`map_vcs_err_string` are unit-tested (the shell has no command-State harness; recorded as a limitation).

## 4.5 Phase 3 regression / cross-phase verification

- One deliberate behavior change in the engine (documented): resolution failure in `combine_branches` now returns `Err(InvalidData "Resolution failed (nothing published): …")` instead of `Ok(Conflict)` — per the directive's requirement that unsupported conflict scopes be **clearly identified** and refs/working state preserved unchanged; failure paths publish nothing, as before. `resolution_scope_test.rs` updated to pin the specificity assertion (Kind=InvalidData + message). Delta operations carry the same behavior.
- R4 (`combine_branches` stale-base fallback) **closed this phase**: the merge base now comes from `find_unique_merge_base` (MCA); ambiguous bases and unrelated histories fail closed with typed errors (no silent lca guess, no `unwrap_or(ours)`).
- Suite re-measured: **vcs 444 passed / 0 failed**; full workspace at the phase gate (core 219 / format 12 = **675 total**); line scan **196 / 185 / 11 warnings / 0 violations**.

## 6. Git state

HEAD `189f806e`; uncommitted; nothing staged, committed, pushed. `apps/desktop/src-tauri/src/worker_clock_tests.rs` has the one-line stale-field fix (pre-existing broken test).

## Known limitations

- Shell verification is `cargo check`-level plus tiny unit tests for error mapping; there is no Tauri command test harness in-repo (hydration/emission mocked nowhere); engine-level behavior covers the decision logic. (Audit note L-3: the exact pre-existing warning count is not stable across check profiles; treat as "an environment-defined number, known-failing nothing" rather than a figure; measured ≥139 across two profiles.)
- If post-publication hydration/file-sync fails (e.g., disk full, project file locked), the native commit IS published, and the command returns `internal` while state may be diverged; the UI must refresh VCS state (the `octavius://vcs-changed` event and the statefile stay authoritative). Idempotent re-save is the documented recovery path. (Audit note L-4.)
- URL dependency availability is not verified offline (`skipped_non_file`); network verification is a product decision.
- `CommitObject.render_manifest_id` stamping deferred (manifest is rebuilt on demand).
- `find_unique_merge_base` has unit tests in-tree; the ambiguous-base refusal is wired in `combine_branches` (5-line call site) with no bespoke engine-level fixture (audit note L-1 — kept LOW/deliberate; no contrived history fabrication).
- Editor-facing TypeScript consumption of the new commands is out of scope for this session (Phase 6 owns the presentation layer).