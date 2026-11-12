# Octavius Studio VCS — Phase 6 Backend Integration Contract (2026-11-12)

> **Scope:** Phase 6 Desktop UI integration contract for `octavius-vcs` (`VcsEngine`) and `apps/desktop/src-tauri/src/commands/vcs.rs`.
> **Baseline:** Branch `typescript-cleanup`, `HEAD=184ce970d0c870d70465aa4d98a10af4c02ccc74`, verified backend code snapshot `DIFF_SHA256=df785703d36139d45fa0433dd6a2ae7bf560beee28a58b5d94b7438323042d11`.

---

## 1. Public Rust Facade (`VcsEngine`)

Defined in `rust/engine/crates/octavius-vcs/src/lib.rs`:

- **Lifecycle & State:**
  - `VcsEngine::open_or_init(project_dir: &Path, project_id: &str) -> io::Result<Self>` (runs fail-closed `TransactionManager::recover_interrupted_transactions` before exposing repo).
  - `load_active_project(&self) -> io::Result<Project>` (calls `TransactionManager::check_recovery_required`; refuses on active `Conflict` or `RecoveryRequired` transactions).
- **Versioning, Branches, History & Diff:**
  - `save_version(&self, project: &Project, message: Option<String>, author: Option<String>, thumbnail_bytes: Option<&[u8]>) -> io::Result<SaveVersionResult>`
  - `save_candidate_version(&self, active_project: &Project, mutations: &[(SubsystemId, SubsystemState)], message: Option<String>, author: Option<String>, thumbnail_bytes: Option<&[u8]>) -> io::Result<(SaveVersionResult, Project)>`
  - `get_graph_view(&self) -> io::Result<GraphView>`
  - `list_versions(&self) -> io::Result<Vec<CommitSummary>>` (fail-closed on corrupt commit/summary objects; only synthesizes summary when `read_summary` returns `NotFound`).
  - `dag_index(&self) -> io::Result<CommitDagIndex>`
  - `history_page(&self, anchor: Option<&str>, offset: usize, limit: usize) -> io::Result<Vec<DagIndexEntry>>`
  - `compare_versions(&self, base_commit_id: &str, target_commit_id: &str) -> io::Result<SemanticDiffReport>`
  - `switch_branch(&self, target_branch_id: &str) -> io::Result<Option<Project>>`
  - `create_branch(&self, name: &str, from_commit_id: Option<String>, color: Option<String>) -> io::Result<BranchRef>`
  - `restore_version(&self, commit_id: &str, create_new_version: bool) -> io::Result<Project>`
  - `preview_version(&self, commit_id: &str) -> io::Result<Project>`
  - `rollback_branch(&self, branch_id: &str, target_commit_id: &str) -> io::Result<Project>`
- **Merge, Revert & Cherry-Pick:**
  - `combine_branches(&self, source_commit_id: &str, resolutions: Option<&ConflictResolutionMap>, expected_head_commit_id: Option<&str>) -> io::Result<CombineResult>`
  - `revert_commit(&self, commit_id: &str, resolutions: Option<&ConflictResolutionMap>, expected_head_commit_id: Option<&str>) -> io::Result<DeltaResult>`
  - `cherry_pick(&self, source_commit_id: &str, resolutions: Option<&ConflictResolutionMap>, expected_head_commit_id: Option<&str>) -> io::Result<DeltaResult>`
- **Milestones, Render Dependencies, Integrity, Migration & Blocking Tx Recovery:**
  - `create_milestone(&self, commit_id: &str, name: &str, description: Option<String>, color: Option<String>, is_protected: bool) -> io::Result<MilestoneRef>`
  - `delete_milestone(&self, milestone_id: &str) -> io::Result<()>`
  - `update_milestone(&self, milestone_id: &str, name: Option<&str>, description: Option<&str>, protected: Option<bool>) -> io::Result<MilestoneRef>`
  - `unprotect_milestone(&self, milestone_id: &str) -> io::Result<MilestoneRef>`
  - `render_dependency_manifest(&self) -> io::Result<RenderManifest>`
  - `verify_integrity(&self) -> io::Result<IntegrityReport>`
  - `migrate_v1_to_v2(&mut self) -> io::Result<MigrationReport>`
  - `list_blocking_transactions(&self) -> io::Result<Vec<BlockingTransactionSummary>>` (`#[serde(rename_all = "camelCase")]`: `txnId`, `operation`, `status`, `publicationStage`, `refsGenerationBefore`, `compensationStarted`, `compensationCompleted`).
  - `abandon_conflict(&self, txn_id: &str) -> io::Result<()>`
  - `resolve_conflict(&self, txn_id: &str, resolved_project: &Project) -> io::Result<()>`

---

## 2. Tauri IPC Command Catalog (31 Registered Commands)

All 31 commands are registered in `apps/desktop/src-tauri/src/app.rs` (`tauri::generate_handler![]`) and implemented in `apps/desktop/src-tauri/src/commands/vcs.rs`.

### A. Legacy String-Error Commands (`Result<T, String>`)
| Command | Arguments | Return Type | Events Emitted |
|---|---|---|---|
| `octavius_vcs_current_state` | — | `VcsStateReport` | — |
| `octavius_vcs_save_version` | `message?, description?, thumbnail_base64?` | `SaveVersionResponse` | `octavius://vcs-changed` |
| `octavius_vcs_get_graph` | — | `GraphView` | — |
| `octavius_vcs_list_versions` | — | `Vec<CommitSummary>` | — |
| `octavius_vcs_compare_versions` | `base_commit_id?, target_commit_id` | `SemanticDiffReport` | — |
| `octavius_vcs_switch_branch` | `target_branch_id` | `Option<Value>` | `octavius://project-changed` *(if Some)*, `octavius://vcs-changed` |
| `octavius_vcs_create_branch` | `name, from_commit_id?, color?` | `BranchRef` | `octavius://vcs-changed` |
| `octavius_vcs_restore_version` | `commit_id, create_new_version` | `Value` | `octavius://project-changed`, `octavius://vcs-changed` |
| `octavius_vcs_preview_version` | `commit_id` | `Value` | — |
| `octavius_vcs_historical_export` | `commit_id, output_path, asset_dir, fps, width, height, container?, codec?, audio_codec?, quality?` | `String` | Export events via `queue_native_export` |
| `octavius_vcs_combine_branches` | `source_commit_id, resolutions?, expected_head_commit_id?` | `CombineResponse` (`Success` \| `Conflict`) | On `Success`: `octavius://project-changed`, `octavius://vcs-changed` |
| `octavius_vcs_create_milestone` | `commit_id, name, description?, color?, is_protected` | `MilestoneRef` | `octavius://vcs-changed` |
| `octavius_vcs_delete_milestone` | `milestone_id` | `()` | `octavius://vcs-changed` |
| `octavius_vcs_rollback_branch` | `branch_id, target_commit_id` | `Value` | `octavius://project-changed`, `octavius://vcs-changed` |
| `octavius_vcs_scan_recovery` | — | `Vec<RecoveryCandidate>` | — |
| `octavius_vcs_recover_candidate` | `candidate_path` | `Value` | `octavius://project-changed`, `octavius://vcs-changed` |
| `octavius_vcs_discard_recovery_candidate` | `candidate_path` | `bool` | — |
| `octavius_vcs_trigger_recovery_snapshot` | — | `bool` | — |

### B. Structured `VcsCommandError` Commands (`Result<T, VcsCommandError>`)
`VcsCommandError` JSON shape: `{ "category": string, "message": string }`.

| Command | Arguments | Return Type | Events Emitted |
|---|---|---|---|
| `octavius_vcs_revert_commit` | `commit_id, resolutions?, expected_head_commit_id?` | `VcsDeltaResponse` (`Published` \| `Conflict`) | On `Published`: `octavius://project-changed`, `octavius://vcs-changed` |
| `octavius_vcs_cherry_pick` | `source_commit_id, resolutions?, expected_head_commit_id?` | `VcsDeltaResponse` (`Published` \| `Conflict`) | On `Published`: `octavius://project-changed`, `octavius://vcs-changed` |
| `octavius_vcs_list_milestones` | — | `Vec<MilestoneRef>` | — |
| `octavius_vcs_render_dependency_manifest` | — | `RenderManifest` | — |
| `octavius_vcs_verify_render_dependencies` | `request: { asset_dir? }` | `ManifestVerificationReport` | — |
| `octavius_vcs_history_page` | `anchor?, offset, limit` | `Vec<DagIndexEntry>` | — |
| `octavius_vcs_update_milestone` | `milestone_id, name?, description?, protected?` | `MilestoneRef` | `octavius://vcs-changed` |
| `octavius_vcs_unprotect_milestone` | `milestone_id` | `MilestoneRef` | `octavius://vcs-changed` |
| `octavius_vcs_verify_integrity` | — | `IntegrityReport` | — |
| `octavius_vcs_garbage_collect` | `grace_period_secs?, dry_run` | `GcReport` | — |
| `octavius_vcs_list_blocking_transactions` | — | `Vec<BlockingTransactionSummary>` | — |
| `octavius_vcs_abandon_conflict` | `txn_id` | `bool` | `octavius://project-changed` *(when active project loads)*, `octavius://vcs-changed` |
| `octavius_vcs_resolve_conflict` | `txn_id, resolved_project` | `Value` | `octavius://project-changed`, `octavius://vcs-changed` |

*(Note: Frontend Tauri UI for Phase 6 should consume `VcsCommandError.category` for branching UX and may parse legacy `Result<_, String>` errors if needed until legacy commands are migrated in a separate API change.)*

---

## 3. `VcsCommandError` Taxonomy & Required UI Handling

Implemented in `map_vcs_err` (`apps/desktop/src-tauri/src/commands/vcs.rs:626-665`):

| `category` | Triggering Backend Conditions | Expected UI Behavior |
|---|---|---|
| `stale_head` | `ErrorKind::WouldBlock` (e.g., `expected_head_commit_id` moved) | Reload graph/HEAD and prompt user to retry combine/revert/cherry-pick against current HEAD. |
| `concurrent_cas` | `RefsManifestCasMismatch` (`InvalidData` / `InvalidInput` / `Other`) | Refresh VCS state (`octavius_vcs_current_state`) and retry if appropriate. |
| `conflict_blocking` | Message contains `"Conflict:"` | Call `octavius_vcs_list_blocking_transactions` and prompt user to either `octavius_vcs_resolve_conflict` or `octavius_vcs_abandon_conflict`. |
| `recovery_required` | Message contains `"RecoveryRequired"` or `"AbandonRefused"` | Display non-dismissible recovery alert; inspect `.octavius-vcs/transactions` / integrity; never overwrite user files silently. |
| `working_tree_dirty` | Message contains `"WorkingTreeDirty"` | Prompt user to save a version or discard edits before switching branches or rolling back. |
| `branch_mismatch` | Message contains `"BranchIdentityMismatch"` | Reload active branch indicator and re-validate target operation. |
| `conflict_rejected` | `InvalidInput \| InvalidData` + `"Resolution failed"` | Inform user that the selected resolution scope/state cannot be safely auto-resolved (`UnsupportedResolutionScope` or validation error); offer manual resolution or cancel. |
| `not_found` | `ErrorKind::NotFound` | Refresh lists/graph; target commit/branch/milestone/tx no longer exists. |
| `invalid_operation` | Other `InvalidInput \| InvalidData` | Inline validation message (e.g., invalid JSON payload, fast-forward/no-op refusal). |
| `permission_denied` | `ErrorKind::PermissionDenied` | Surface OS file-permission error (read-only working file or locked path). |
| `internal` | Engine open failure (`map_vcs_err_string`) or uncategorized `io::Error` | Log full `message` and show diagnostic error banner. |

---

## 4. Merge & Conflict Resolution ID Contract

- **Conflict Identifier Format (`src/merge/conflict.rs`):**
  - When `path` is non-empty: `"{entity_type}:{entity_id}:{path}:{kind:?}:{occurrence}"`
  - When `path` is empty: `"{entity_type}:{entity_id}:{kind:?}:{occurrence}"`
  - UI resolution maps (`ConflictResolutionMap`) **must** key by exact `conflict.id` returned by `CombineResponse::Conflict` / `VcsDeltaResponse::Conflict` and **must not** synthesize IDs from entity IDs alone.
- **Effect Paths (`src/merge/effects.rs`):** Scalar property conflicts on clip effects use `clip.applied_effects.{effect_id}.kind`, `clip.applied_effects.{effect_id}.enabled`, and `clip.applied_effects.{effect_id}.params...`.
- **Single-Field Scope vs. Fail-Closed Rejection (`src/merge/resolve_scope.rs`):**
  - Project, sequence, track (`name`, `order`, `locked`, `muted`, whole `track`), and enumerated clip fields (`name`, `asset_id`, `label`, `link_group_id`, `track_id`, `display.*`, `trim.*`, `transform.*`, `rotoscope_*`, whole `clip`) resolve per-field without clobbering sibling fields.
  - Complex Item 16 fields (`track.{hidden,paired_track_id,track_type,group}`, `clip.{clip_type,keyframe_ids,metadata,is_merged,merged_clip_data,source_fps,source_duration,insertion_in,insertion_out}`) and any unenumerated `track.*`/`clip.*` paths (e.g., `clip.details.*`, `clip.applied_effects.*`, keyframe/caption/audio/mask tracks) **fail closed** (`Resolution failed (nothing published)`) with zero partial ref mutation.

---

## 5. Locking, Optimistic Concurrency & Crash Recovery Invariants

- **Repository Mutation Lock:** Repository writes acquire `.octavius-vcs/repo.lock` (`RepoLock`) and perform atomic CAS via `RefsManifest::save_verified`.
- **Optimistic Head Checks:** Pass `expected_head_commit_id` on `octavius_vcs_combine_branches`, `octavius_vcs_revert_commit`, and `octavius_vcs_cherry_pick` whenever invoking from UI dialogs so background branch changes fail closed (`stale_head`).
- **Mutation Blocking:** Whenever any journal entry is in `Conflict` or `RecoveryRequired` status, `load_active_project()` and new mutating transactions fail closed until resolved (`octavius_vcs_resolve_conflict`) or abandoned (`octavius_vcs_abandon_conflict`, valid for `Conflict`, refused with `AbandonRefused` for `RecoveryRequired`).
- **Event Subscriptions:** UI stores should subscribe to both `"octavius://vcs-changed"` (refresh branch/history/graph/milestones/blocking txns) and `"octavius://project-changed"` (sync active timeline state).

---

## 6. Known Open Caveats & Pre-Phase 6 Notes

1. **Unprivileged Windows File-Symlink Runtime Skip (`n1_symlink_hardening_test`):** 4 file-symlink tests self-skip on unprivileged Windows hosts (`os error 1314`); CI validation on a Developer-Mode/elevated Windows or POSIX runner is recommended to exercise symlink runtime witnesses end to end.
2. **Tauri Test Harness — RESOLVED (2026-11-12).** `tests/helpers.rs` `Track` literal was missing the `format: Option<AudioTrackFormat>` field; the corrected fixture now compiles and the full `octavius-tauri-shell` test target passes: **1067 passed, 0 failed** (`cargo test --lib`), including `commands::vcs::tests::map_vcs_err_classifies_expected_kinds`.
3. **Detached HEAD `TransactionManager::begin` (documented precondition, 2026-11-12).** `begin()` acquires attribution via `get_head_branch()?` and refuses with `NotFound` (`HEAD is detached`) on a detached HEAD; every mutating transaction is attributed to an attached branch for rollback/GC/recovery semantics. Detached HEAD is unreachable through current product operations (nothing can create it). Disposition recorded in the execution log (2026-11-12 addendum, Issue C): intentional fail-closed precondition, not a defect. UI flows must still keep users attached to a branch for transactional saves/merges.
4. **Clippy & Formatting Baselines:** `cargo clippy -p octavius-vcs --lib -- --no-deps` exits `0` with 61 pre-existing warnings; `cargo clippy --tests` hits pre-existing `tests/input_hardening_test.rs:67` `#[deny(clippy::never_loop)]`.
