# M-5 Backend Completion Execution Log — 2026-11-12

**Repository:** `d:\Octavius_Studio_Native`  
**Branch:** `typescript-cleanup`  
**HEAD:** `184ce970d0c870d70465aa4d98a10af4c02ccc74`  
**Protected File:** `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/Production/What_to_do.md` (NEVER opened, read, modified, renamed, or deleted)  
**Git Mutation Policy:** Zero commits, zero pushes, zero branch switches, zero resets/cleans/stashes.

---

## Step 0 — Execution Baseline (2026-11-12 04:35–04:39 +05:30)

- **Git status snapshot:** 48 entries (`git status --short` SHA-256: `E0444F290B8DB8BF8CB2E4BED7F4C54D6CEEB925CF200F1526BEB815BC34BC96`, `git diff` SHA-256: `83D1964AF658A9C4979D87A9AD8504B2E90D30D86105D66A290BF77F2530BF07`).
- **Baseline full suite:** `cargo test -p octavius-vcs` (run from `rust/engine`) → Exit `0`, `76` `test result:` lines, `566` passed, `0` failed.
- **Baseline release build:** `cargo build -p octavius-vcs --release` (run from `rust/engine`) → Exit `0`.
- **N-1 runtime symlink check:** `cargo test -p octavius-vcs --test n1_symlink_hardening_test -- --nocapture` → Exit `0`, `12` passed, `0` failed; the 4 file-symlink witnesses printed `SKIP: file symlinks unavailable on this host (A required privilege is not held by the client. (os error 1314))`. Directory-reparse/non-regular-entry witnesses executed without skip. Status for N-1 runtime file-symlink verification remains **NOT VERIFIED** on this unprivileged Windows host.

---

## Step 1 — Round 7 Independent Read-Only Audits (M-5 Batch A)

Three independent read-only `vcs-auditor` subagents were dispatched in parallel against the immutable Step 0 snapshot:

### Auditor A (`cc7847af`) — Areas 1–3 (Publication Protocol & Publisher Coverage)
- **Verdict:** **PASS** (with 4 low-severity observations)
- **Summary:** Area 1 (canonical manifest evidence), Area 2 (publication ordering & on-disk CAS), and Area 3 (publisher coverage, no nested double transactions, no duplicate `RefsPublished` breadcrumbs, projection sync isolation) passed source inspection.
- **Observations:**
  - `A-O1`: `safety.rs` reuses `TransactionType::CreateMilestone` / `DeleteMilestone` with `metadata` tags rather than dedicated safety-ref enum variants.
  - `A-O2`: `TransactionManager::commit` called outside `compensation_error` in 10 operations (independently escalated to Critical Finding `B-F1` by Auditor B).
  - `A-O3`: Untracked `Repository` low-level mutators (`create_milestone`, `set_head_branch`, `update_branch_head`, free functions) remain CAS-guarded via funnel with `before_evidence: None` and `"untracked_*"` ids; all `VcsEngine` / `VcsOperations` entry points use guarded/evidenced paths.
  - `A-O4`: `ConflictResolver::abandon_conflict` post-publication working-file / `Abandoned` append failure handling.

### Auditor B (`86f5f23f`) — Areas 4–5 (Recovery, Error Handling, B1/B2, `RefsPublishedCommitLost`)
- **Verdict:** **FAIL**
- **B1 Check:** **PASS** (no fabricated sequence number `2` when `read_journal` fails).
- **B2 / RefsPublishedCommitLost / Area 4 / Area 5 Findings:**
  - `B-F1 (CRITICAL)`: `TransactionManager::commit` called outside `compensation_error` across 10 operations (`switch_branch`, `restore_version`, `rollback_branch`, `Repository::create_branch`, `create_milestone_guarded_with_tags`, `update_milestone`, `delete_milestone`, `create_safety_ref`, `move_safety_ref`, `delete_safety_ref`), so `RefsPublishedCommitLost` never appends `RecoveryRequired`, leaving the transaction `Pending` (which `check_recovery_required` does not block).
  - `B-F2 (CRITICAL)`: `TransactionManager::commit` (`src/transaction/manager.rs:282`) uses `TransactionEvent::read_journal(...)?` without marking the error as `RefsPublishedCommitLost`; in `save_version`/`combine_branches`/`delta_apply`, a transient journal read error there routes into `compensation_error` -> `recover_via_compensation` and could roll back a durably published commit.
  - `B-F3 (HIGH — Round 6 B2)`: Refusal branches in `src/transaction/conflict.rs:54-64, 126-134, 157-167`, `src/migration/v1_to_v2.rs:418-446` (plus L329-339 `Committed` append untagged), and `src/migration/recovery.rs:164-181, 195-212, 235-252` log journal read/append errors only to `stderr` (`eprintln!`) and omit them from the returned `io::Error` (and `v1_to_v2.rs:423` claims `"journal already contains the diagnostic entry"` on read failure).
  - `B-F4 (HIGH — Area 4)`: `linked_compensation_on_disk` (`src/transaction/recovery.rs:94`) swallows `TransactionManager::scan_all_views(repo_root).ok()?`, allowing a corrupt journal scan failure to return `None` and fork a duplicate `CompensatingRollback` transaction instead of failing closed.
  - `B-F5 (MEDIUM — Area 4/5)`: `run_compensation` (`src/transaction/recovery.rs:673-679`) omits `current.sync_projections(repo_root)?` when resuming an already-`Published` compensation after `RefsProjectionSyncLost`; `ConflictResolver::resolve_conflict` (`src/transaction/conflict.rs:199-244`) omits `RepoLock::acquire`.

### Auditor C (`8eaa52b1`) — Area 6 (Permanent Witness Quality)
- **Verdict:** **FAIL**
- **Findings:**
  - `C-F1`: Missing discriminating witness for Round 6 B1 (sequence fabrication prevention in `next_seq_for` / `resolve_post_publication_failure` / `migration/recovery.rs` / `migration/v1_to_v2.rs`).
  - `C-F2`: Missing discriminating witness for Round 6 B2 (`RecoveryRequired` append failure & refusal error propagation).
  - `C-F3`: `m5_resolve_post_publication_failure_never_reports_complete_when_committed_append_fails` fails to reach the `Committed` append failure branch (Windows `share_mode(0)` blocks `read_journal` in `next_seq_for` before `append`), is `#[cfg(windows)]`-only, and zero tests exercise `RefsPublishedCommitLost` in `TransactionManager::commit` / `compensation_error` / `migrate_v1_to_v2`.
  - `C-F4`: Missing multi-thread/multi-process concurrent CAS contention witness for `save_verified` / `save` / `publish_refs_transitions`.
  - `C-F5`: Non-reaching / contradictory compensation-crash witnesses in `tests/compensation_crash_test.rs` (`cw2`, `cw3`, `cw4` do not reach their intended code paths; `cw7` weak assertion; `cw10` silently accepts `Err(_)`).
  - `C-F6`: Non-reaching R2 best-effort stage test `r2corr_torn_journal_fails_closed_at_every_best_effort_stage` (never calls `note_stage_best_effort`), subprocess `proj_id` mismatch in `r2corr_subprocess_fresh_process_refuses_torn_journal`, misleading comment in `r2corr_pending_publication_without_breadcrumbs_commits`.
  - `C-F7`: Weak assertions in `cb1_branch_projection_loss_recovers_from_manifest` (`recovery_publication_test.rs`, never verifies `refs/heads` projection rebuild) and `r1_mutations_and_gc_block_with_corrupt_transaction_fresh_process` (`repository_open_recovery_test.rs`, GC check skipped on `open_or_init` `Err`).


### Round 8 & Round 9 — M-5 Batch A Acceptance (`vcs-auditor`)
- **Final M-5 Batch A Verdict:** **PASS (`3/3 vcs-auditor`)** at verified checkpoint `DIFF_SHA256=23c491ea...` (`576 passed, 0 failed`).
- **Preserved M-5 Batch A Changes:**
  - `rust/engine/crates/octavius-vcs/src/transaction/recovery.rs`: journal integrity & recovery publication guarantees.
  - `rust/engine/crates/octavius-vcs/src/repository/refs_manifest.rs` & `repository/mod.rs`: atomic CAS (`RefsManifestCasMismatch`) and reference invariants.
  - `rust/engine/crates/octavius-vcs/src/operations/save.rs` & `migration/recovery.rs`: save/migration safety pins and recovery gates.
  - Witness suites `operations/m5_batch_a_fault_tests.rs`, `compensation_crash_test.rs`, `r2_journal_integrity_correction_test.rs`, `recovery_publication_test.rs`, `repository_open_recovery_test.rs`.

### Stage 1 & N-1 Gap Status (Verified Honestly)
- **Stage 1 Successor Witnesses:** The four previously truncated untracked test files (`compensation_crash_test.rs`, `r2_journal_integrity_correction_test.rs`, `recovery_publication_test.rs`, `repository_open_recovery_test.rs`) remain reconstructed successor witnesses rather than byte-identical originals. All four compile and pass inside `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs`.
- **N-1 Symlink Hardening (`tests/n1_symlink_hardening_test.rs`):** Source guard via `symlink_metadata` is in place. Runtime run on this Windows host returned `test result: ok. 12 passed; 0 failed; 0 ignored`, with 4 file-symlink runtime cases emitting `SKIP: file symlinks unavailable on this host (A required privilege is not held by the client. (os error 1314))`. OS file-symlink runtime rejection remains **unverified** on this unprivileged Windows host and requires a privileged/Developer-Mode Windows runner (or POSIX runner) for full runtime witness execution.

### Section 8 Remediations & Audit-Fix Pass (`DIFF_SHA256=df785703d36139d45fa0433dd6a2ae7bf560beee28a58b5d94b7438323042d11`)
1. **Multi-Scalar Conflict ID Disambiguation (`src/merge/conflict.rs`):** `MergeConflict::new` includes non-empty `path` in `id` (`{et}:{ei}:{p}:{kind:?}:{occurrence}`) so multiple divergent scalar fields on the same entity do not collide on resolution lookup (`conflict_id: id.clone()`).
2. **Effect Path Disambiguation (`src/merge/effects.rs`):** `merge_effect_fields` uses `clip.applied_effects.{ours.id}.kind` and `clip.applied_effects.{ours.id}.enabled`. *(Note: `dedup`/`ModifiedDeleted` arms still emit `"clip.applied_effects"` and fail closed with `DuplicateResolution` if multiple effects hit `ModifiedDeleted` on one clip.)*
3. **Per-Field Resolution Scoping & Fail-Closed Wildcards (`src/merge/resolve_scope.rs`, `src/merge/mod.rs`):**
   - Removed `ScopeOutcome::NotProjectScope` and removed the dead Phase 2 whole-entity replacement fallback in `resolve_merge_conflicts`.
   - Added single-field resolution for `track` (`track` whole, `track.name`, `track.order`, `track.locked`, `track.muted`) and `clip` (`clip` whole, `clip.name`, `clip.asset_id`, `clip.label`, `clip.link_group_id`, `clip.track_id`, `clip.display` / `.from` / `.to`, `clip.trim` / `.from` / `.to`, all 10 `clip.transform.*` scalar fields, and 5 `clip.rotoscope_*` / `clip.is_rotoscope_subject` scalar fields). Item 16 fields and wildcard `_` arms return `ScopeOutcome::Unsupported` (fail-closed).
4. **Branch-Switch Dirty Check Hardening (`src/operations/branch.rs`):** `switch_branch` resolves active HEAD commit across attached branch or detached HEAD via `RefsManifest`, propagates repository read errors via `?` instead of swallowing `Err`, and refuses switches with `WorkingTreeDirty` when the on-disk working file hash differs from `current_commit.snapshot_id`.
5. **Fail-Closed History & Blocking Transaction APIs (`src/lib.rs`):**
   - `VcsEngine::list_versions` propagates `read_commit` and non-`NotFound` `read_summary` errors via `?`.
   - Exported `PublicationStage` and added `BlockingTransactionSummary`, `VcsEngine::list_blocking_transactions`, `VcsEngine::abandon_conflict`, and `VcsEngine::resolve_conflict`.
6. **Desktop Tauri IPC Boundary (`apps/desktop/src-tauri/src/commands/vcs.rs`, `apps/desktop/src-tauri/src/app.rs`):**
   - Updated `map_vcs_err`: matches `RefsManifestCasMismatch` in both `InvalidInput | InvalidData` (matching `refs_manifest.rs`) and `_` -> `"concurrent_cas"`; `RecoveryRequired | AbandonRefused` -> `"recovery_required"`; `WorkingTreeDirty` -> `"working_tree_dirty"`; `BranchIdentityMismatch` -> `"branch_mismatch"`; `Conflict:` -> `"conflict_blocking"`.
   - Added and registered 8 `VcsCommandError` IPC handlers (`octavius_vcs_history_page`, `octavius_vcs_update_milestone`, `octavius_vcs_unprotect_milestone`, `octavius_vcs_verify_integrity`, `octavius_vcs_garbage_collect`, `octavius_vcs_list_blocking_transactions`, `octavius_vcs_abandon_conflict`, `octavius_vcs_resolve_conflict`), propagating `hydrate_and_broadcast` errors and emitting `"octavius://vcs-changed"` on mutations (total registered VCS commands: 31).
7. **Discriminating Regression & E2E Tests (`tests/resolution_scope_test.rs`, `tests/e2e_lifecycle_test.rs`):** Added `multi_scalar_conflicts_on_same_entity_resolve_independently_by_path`, `switch_branch_refuses_dirty_working_file_on_detached_head_and_fails_closed_on_corrupt_head_commit`, `list_versions_fails_closed_on_corrupt_commit_object`, and `engine_blocking_transaction_listing_and_conflict_resolution_e2e`.

### Final Verification & Independent Audits (`DIFF_SHA256=df785703d36139d45fa0433dd6a2ae7bf560beee28a58b5d94b7438323042d11`)
- `cargo test --manifest-path rust/engine/Cargo.toml -p octavius-vcs`: `TEST_EXIT=0 LINES=76 PASSED=580 FAILED=0 IGNORED=0` *(with 4 N-1 file-symlink tests self-skipping on `os error 1314`)*.
- Targeted verification on exact snapshot:
  - `--test resolution_scope_test --test resolution_inner_test --test merge_publication_validation_test`: `8 passed` + `3 passed` + `5 passed` (`EXIT=0`).
  - `--test e2e_lifecycle_test --test user_journey_e2e`: `5 passed` + `1 passed` (`EXIT=0`).
  - `--test n1_symlink_hardening_test -- --nocapture`: `12 passed; 0 failed` (`4 SKIP` on `os error 1314`).
- `cargo build --manifest-path rust/engine/Cargo.toml -p octavius-vcs --release`: `REL_EXIT=0` (`1m 27s`).
- `cargo clippy --manifest-path rust/engine/Cargo.toml -p octavius-vcs --lib -- --no-deps`: `LIB_CLIPPY_EXIT=0` (61 pre-existing warnings).
- `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml -p octavius-tauri-shell --lib`: `TAURI_LIB_EXIT=0` (1 unused import warning). *(Running `cargo test` on `octavius-tauri-shell` fails to compile due to pre-existing `apps/desktop/src-tauri/src/tests/helpers.rs:180` missing `format` field on `octavius_core::model::Track`.)*
- **Independent Audit Verdicts:**
  - **Final Auditor 1 (`ccca802b`) — Track 1 (Tx/Recovery/Branch/GC/M-3/M-4/M-5/N-1):** **PASS** (0 blocking findings; 2 non-blocking: `TransactionManager::begin` calls `get_head_branch()?` on detached HEAD; `switch_branch` with missing working file records `target_hash: Some(...)` while skipping `stage_target`).
  - **Final Re-Auditor 2 (`925edf3f`) — Track 2 (Merge/Resolution/Effects/Conflict IDs/VcsEngine):** **Source-level clean (0 blocking code defects); subagent verdict `INCONCLUSIVE`** solely because read-only auditor lacked `run_command` to hash `git diff HEAD` and invoke `cargo test`; caller verified `DIFF_SHA256` and executed all 3 suites cleanly above.
  - **Final Re-Auditor 3 (`f60b7a15`) — Track 3 (Tauri IPC Boundary & E2E):** **Source-level clean (0 blocking code defects); subagent verdict `INCONCLUSIVE`** solely because read-only auditor lacked `run_command`; caller verified `DIFF_SHA256`, `e2e_lifecycle_test`, `user_journey_e2e`, and `octavius-tauri-shell --lib` check cleanly above.

---

## 2026-11-12 (Phase 6 readiness closure — fixes and verification audit)

This addendum closes the four items from the Phase-6 review of this report. No M-5 work was reopened; no Batch B work was started; `What_to_do.md` untouched; no commits/pushes/stashes/resets/cleans/branch changes. HEAD `184ce970d0c870d70465aa4d98a10af4c02ccc74` unchanged.

### Issue A — Tauri shell tests (CLOSED)
- Root cause confirmed: `apps/desktop/src-tauri/src/tests/helpers.rs:180` `Track` literal missed the `format: Option<AudioTrackFormat>` field (`octavius-core::model::Track`, model.rs:250-270). No production code changed; test fixture only.
- Fix: `format: None` added (idiom matches `octavius-core/src/fixtures.rs`).
- Evidence: `cargo test -p octavius-tauri-shell --lib map_vcs_err_classifies_expected_kinds` → 1 passed. Full shell test target `cargo test -p octavius-tauri-shell --lib` → **1067 passed, 0 failed** ("test result: ok. 1067 passed"); zero compile errors.

### Issue B — N-1 symlink runtime evidence (UNABLE TO CLOSE ON THIS HOST — status preserved)
- This Windows host cannot create file symlinks: `New-Item -ItemType SymbolicLink` → "Administrator privilege required"; `mklink` → "You do not have sufficient privilege"; Developer-Mode check `HKLM\...\AppModelUnlock` → key unreadable/absent; no WSL distro installed. The 4 file-symlink witnesses remain `SKIP: file symlinks unavailable on this host (A required privilege is not held by the client. (os error 1314))` — verbatim above; `cargo test -p octavius-vcs --test n1_symlink_hardening_test -- --nocapture` → `12 passed; 0 failed` with exactly those 4 SKIP lines. The passing tests are NOT evidence for the 4 skipped cases.
- Do NOT modify production code to work around the host limitation. To close this item, run on a Developer-Mode or elevated Windows host (or Linux/POSIX runner with the engine toolchain), from repo root `rust/engine`, and record the verbatim output:
  1. `cargo test -p octavius-vcs --test n1_symlink_hardening_test -- --nocapture` — expect 12 passed, 4 EXECUTED (no SKIP lines), assertions intact.
  2. Confirm junction/reparse-point cases also execute (they already execute unprivileged on this host).
- Status remains **NOT VERIFIED** for OS file-symlink rejection until that run.

### Issue C — Two auditor observations (DISPOSITIONED)
**Observation 1 — `TransactionManager::begin` requires an attached HEAD.**
- `begin()` calls `get_head_branch()` (`src/transaction/manager.rs:163`), which returns `NotFound` ("HEAD is detached") when `refs.json` has `head.branch == None` (`src/repository/mod.rs:257-264`). Every mutating transaction therefore requires branch attribution (rollback by-name, GC roots, Committed attribution, baseline for `save_verified`/`abandon_conflict`). **Nothing in the product can enter the detached state** (every mutator sets `head.branch = Some(...)`; `set_head_branch`/`publish_head_branch` always attach). The refusal is an intentional fail-closed precondition, not a defect. Left unchanged; no test was needed to change semantics. Documented in the Phase-6 contract (§6, caveat 2/3).

**Observation 2 — `switch_branch` target-hash handling.**
- Source evidence (`src/operations/branch.rs:99-103, 104-111`): `target_hash` is recorded on the intent whenever the target branch has a decodable head commit (`target.working_project_hash`, policy `CompleteTarget`) — contrary to the paraphrase in circulated notes. The genuinely weak case is a missing working file: `working_file.exists() == false` → no `stage_target` → `stage_target` is silently skipped while the target hash is recorded (`branch.rs:128-141`). On a crash after refs publication, recovery Case C finds no staging and honestly fails closed to `Conflict` (`recovery.rs:304-347`): publications are never overwritten, mutations blocked, no bytes fabricated.
- New witnesses (`tests/switch_branch_recovery_test.rs`, all green in the full suite 583/583):
  - `switch_to_uncommitted_branch_crash_after_publication_recovers_committed` — no target hash recorded (repository-layer fixture; the public API cannot create an uncommitted branch: `operations::create_branch` resolves "no from" to current HEAD). Fresh-process recovery → `Committed`; HEAD on target branch; working bytes untouched (nothing staged or owed).
  - `switch_with_missing_working_file_crashes_after_publication_fails_closed` — the exact audit observation: CompleteTarget policy + recorded hash + absent working file + crash after publication. Fresh process → `Conflict` (not Committed), mutations blocked, refs untouched at the published image, working file not fabricated. This is the deterministic fail-closed outcome the accepted recovery protocol mandates; the witness pins it.
  - `switch_with_working_file_crash_after_publication_completes_install` — interrupted switch with staged verified target → fresh process installs target bytes (atomic swap), `Committed`, refs on target branch, working file == target snapshot bytes.
- Disposition: the missing-staging wedge is documented as the deliberate refuse-and-block branch of the accepted recovery contract (evidence-based: refuses when it cannot prove the install; never guesses Committed). It is NOT a corruption path. Converting it into an unconditional install or auto-commit would weaken M-5-accepted semantics and needs separate product authorization — not taken here.

### Issue 4 — 31-command contract vs actual registration (VERIFIED)
- `apps/desktop/src-tauri/src/app.rs` `generate_handler![...]`: exactly 31 `octavius_vcs_*` commands registered; 0 contract commands missing; 0 extras among VCS commands.
- Section A (18 legacy `Result<T, String>`): `octavius_vcs_current_state, save_version, get_graph, list_versions, compare_versions, switch_branch, create_branch, restore_version, preview_version, historical_export, combine_branches, create_milestone, delete_milestone, rollback_branch, scan_recovery, recover_candidate, discard_recovery_candidate, trigger_recovery_snapshot` — verified names, arguments, and return types against `commands/vcs.rs` (all present; e.g. `historical_export` matches `commit_id, output_path, asset_dir, fps: u32, width: u32, height: u32, container?, codec?, audio_codec?, quality?` → `String`).
- Section B (13 structured `Result<T, VcsCommandError>`): `revert_commit, cherry_pick, list_milestones, render_dependency_manifest, verify_render_dependencies, history_page, update_milestone, unprotect_milestone, verify_integrity, garbage_collect, list_blocking_transactions, abandon_conflict, resolve_conflict` — async handlers present with the cataloged arguments (`resolutions?, expected_head_commit_id?`, `protect`/`protected` mapping `protected`, `grace_period_secs?, dry_run: bool`).
- `VcsCommandError` JSON shape verified `{ "category": String, "message": String }` (`commands/vcs.rs:621-624`); `map_vcs_err` category mapping matches the contract taxonomy (`WouldBlock→stale_head`, `NotFound→not_found`, `InvalidInput|InvalidData`+`Resolution failed`→conflict_rejected, `RefsManifestCasMismatch`→concurrent_cas, `WorkingTreeDirty`→working_tree_dirty, `BranchIdentityMismatch`→branch_mismatch, else invalid_operation; `PermissionDenied`→permission_denied; message `RecoveryRequired`|`AbandonRefused`→recovery_required, `Conflict:`→conflict_blocking) (`commands/vcs.rs:626-665`); `map_vcs_err_string`→internal, matching the contract (`commands/vcs.rs:667-675`). `map_vcs_err_classifies_expected_kinds` executes green.
- `BlockingTransactionSummary` is `#[serde(rename_all = "camelCase")]` with the contract fields `txnId, operation, status, publicationStage, refsGenerationBefore, compensationStarted, compensationCompleted` (`src/lib.rs:68-78`).
- `VerifyDependenciesRequest { asset_dir? }` matches the contract's `request: { asset_dir? }` shape (`commands/vcs.rs:800-803`).
- Events spot-verified against source: `save_version`/`switch_branch`/`restore_version`/`rollback_branch`/`combine_branches` (success)/`create_branch`/`create_milestone`/`delete_milestone`/`update_milestone`/`unprotect_milestone`/`abandon_conflict`/`resolve_conflict` emit `octavius://vcs-changed`; hydrators (`hydrate_and_broadcast`) emit `octavius://project-changed`; `switch_branch` emits both (project-changed only when a project is returned) — consistent with the contract tables. No runtime IPC round-trip was executed; verification is against source + library compile + test target.

### Reproducible `DIFF_SHA256` definition (per Phase 6 review)
Recipe (this host, this addendum):
1. `git status --porcelain=v1 -uall` from repo root → all modified/staged/untracked entries (build artifacts excluded by git ignore; `git status -uall` lists none).
2. For each entry path (rename entries take the post-move path), compute `sha256` of the working-tree file bytes; missing/deleted → marker `DELETED_OR_MISSING`; directories → `DIRECTORY`.
3. **Exclude `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/Production/` entirely** (protected file never opened/read/modified — the excluded entry's bytes are not hashed).
4. Build one line per entry `{status} {path} {sha256}`, sort by path, join with `\n`, UTF-8 no BOM, then `DIFF_SHA256 = sha256(manifest)`.
Observed: 59 entries processed, 1 protected-excluded, manifest 7634 bytes → **`DIFF_SHA256=7a9b5b1528daeb41bfbe57cafb021a582d1a341f88286c3cf5f4340ca4843991`**. Supersedes the ad-hoc `DIFF_SHA256=df785703...` used in earlier audit notes (which was `git diff` output only).

### Final targeted integration checks (this addendum, 2026-11-12)
- `cargo test -p octavius-vcs` → `77` `test result:` lines, **583 passed, 0 failed** (parent-only = all-lines; 580 + 3 switch witnesses).
- `cargo test -p octavius-tauri-shell --lib` → **1067 passed, 0 failed**; `map_vcs_err_classifies_expected_kinds` passes.
- `cargo build -p octavius-vcs --release` → exit 0.
- `cargo test -p octavius-vcs --test n1_symlink_hardening_test -- --nocapture` → 12 passed, 4 `SKIP` (os error 1314) — unchanged; NOT VERIFIED.
- New file: `rust/engine/crates/octavius-vcs/tests/switch_branch_recovery_test.rs` (3 witnesses).
- Test target compile verified for octavius-tauri-shell; no production code changed in this pass beyond the fixture.

### Phase 6 readiness statement
- Visual workspace work and NON-DESTRUCTIVE UI integration may proceed. The backend is NOT cleared as fully production-ready end-to-end: OS file-symlink rejection awaits verification on a capable host (Issue B); Track 2/Track 3 auditor verdicts remain **INCONCLUSIVE** as originally reported and must NOT be rewritten as independent PASS (the report itself already records why; preserved here). M-5 Batch A acceptance (3/3 auditors) and Track 1 PASS are unchanged. Clippy exit 0 with pre-existing warnings; `never_loop` pre-existing — not touched.
- No acceptance claim added by this pass; this addendum records closure evidence only.
