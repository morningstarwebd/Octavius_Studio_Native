# Octavius Studio VCS — Master Implementation Plan & Execution Checklist

**Document Reference:** `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/implementation/VCS_PRODUCTION_ARCHITECTURE_AND_IMPLEMENTATION_PLAN.md` (v3.1 frozen architecture + Addendum v1.2)  
**System Target:** Production-grade, fail-closed, crash-safe, content-addressed native Version Control Subsystem (`octavius-vcs`, `octavius-core`, `octavius-format`, Tauri bridge, presentation layer).

---

## 1. System Overview & Architectural Mandate

### Core Mission
Octavius Studio requires a native, deterministic, non-lossy version control subsystem. Previous implementations suffered from critical flaws:
1. **Silent "Ours" Retention:** Divergent changes in `clip.details`, keyframes, masks, and audio were silently discarded in favor of `ours`.
2. **Invisible Clips:** Merged clips were inserted into project clip maps without updating authoritative track membership (`track.clip_ids`).
3. **Partial Resolution Commits:** Unresolved conflicts were committed without full user resolution.
4. **Non-Transactional Operations:** Merge, branch switch, and recovery could leave repositories in split-brain or corrupt states.
5. **Branch Leaks in Commits:** Branch names and repo-local ordinals were hashed into commits, breaking deduplication and branch interchange.
6. **Unbounded Input & Missing Verification:** Reads decoded without hash verification, and decompression lacked safety caps.

### Absolute Principles
- **Never silently keep ours**: Divergence is merged or conflicted, never defaulted.
- **Fail-closed conflict handling**: No commit with unresolved conflicts.
- **Strict 400-Line Limit (§20.2)**: Every handwritten source and test file must be $\le 400$ physical lines (warning at 320 lines). Split by cohesive domain responsibility.
- **Modular Directory Architecture (§20.3)**: Split monoliths into `identity/`, `merge/`, `repository/`, `storage/`, `transaction/`, `relationships/`, `schema/`, `migration/`, `maintenance/`.
- **Five-Tier Testing Strategy (§20.4)**: T0 (Immediate/Lints/Line size), T1 (Unit tests), T2 (Subsystem integration), T3 (Phase acceptance), T4 (Extended verification / scale / benchmarks).
- **Audit & Evidence Per Step (§20.7)**: Every change produces a verifiable report with line counts, tests run, invariants satisfied, and residual gaps.

---

## 2. Phase-by-Phase Master Checklist

### Phase 0: Baseline & Infrastructure Setup (§20 Baseline & §14.0)
- [x] **Task 0.1: Baseline Audit & Line-Size Checker Tool**
  - [x] Implement automated physical line counter tool conforming strictly to §20.2 (normalizing CRLF/LF, counting comments/docs/blanks, failing at >400 lines).
  - [x] Record baseline inventory of existing `octavius-vcs` files and identify files exceeding 400 lines (`merge.rs`, `diff.rs`, `operations.rs`, `repository.rs`, `maintenance.rs`, `user_journey_e2e.rs`).
- [x] **Task 0.2: Directory & Crate Architecture Preparation (§20.3)**
  - [x] Establish package module structure: `merge/`, `schema/`, `relationships/`, `transaction/`, `storage/`, `repository/`, `identity/`.
- [x] **Task 0.3: `manifest-lite` Specification & Implementation (§14.0, §5, §C1, §C3)**
  - [x] Create property schema descriptors, value types, collection kinds (`unordered_set`, `ordered_stack`, `temporal_ordered`, `geometric_ordered`, `linguistic_ordered`, `ordered_membership`, `keyed_map`).
  - [x] Define temporal semantics `(TemporalKind { Position, Duration, SampleIndex }, TimeDomain, Unit)` with rejection of duration-as-position.
  - [x] Build coverage map of all existing `Project` fields to eliminate arbitrary wildcard `_ => {}` match arms.

---

### Phase 0-1: Merge Fail-Closed (§14 P0-1, §7.3.1, §7.4, §9.4-§9.6)
*Objective: Eliminate silent ours and incorrect set preservation. Merge totality and fail-closed conflict accumulation.*
- [x] **Task 1.1: Base-Relative Presence Table (§5.5, §7.4)**
  - [x] Implement 3-way presence truth table: Unchanged vs Modified vs Added vs Removed across Base, Ours, Theirs.
  - [x] Handle one-sided deletion vs unchanged (delete), one-sided deletion vs modification (conflict), and both-deleted.
  - [x] Ensure non-short-circuiting accumulating merge (never abort on first conflict).
- [x] **Task 1.2: Normative Ordered-Sequence Algorithm (§7.3.1, §20.10, §20.11)**
  - [x] Implement sparse adjacency graph (adjacent pairs only, $\le 2(n-1)$ edges) with $O(n \log n + a \log a)$ target.
  - [x] Implement cycle & blocked-node detection via Strongly Connected Components (SCC) and reachability.
  - [x] Generate `OrderConflict` carrying `cycle_ids` and `deferred_ids` without emitting blocked nodes.
  - [x] Handle additions anchored to common neighbors with `OrderAmbiguous` emission when ambiguous.
  - [x] Build canonical `OrderDecision` tracking with total sort key and `order_decisions_id` SHA-256 calculation.
- [x] **Task 1.3: Conflict Types & Resolution Completeness (§9.4–§9.5)**
  - [x] Implement deterministic conflict IDs with occurrence counters and sorting by `(subsystem_rank, entity_type, entity_id, property_path, conflict_kind)`.
  - [x] Implement typed `Resolution` with exhaustive legal resolution rules per conflict kind.
  - [x] Require resolution map to cover every conflict exactly once before allowing commit.
- [x] **Task 1.4: Common Ancestor & Merge Base (§9.6, §C5, I13)**
  - [x] Implement Unique Maximal Common Ancestor (MCA) detection.
  - [x] Refuse with `AmbiguousMergeBase` when $|MCAs| > 1$ (no arbitrary tie-breaks).
  - [x] Refuse with `UnrelatedHistories` when no common ancestor exists.
- [x] **Task 1.5: Authoritative `refs.json` Manifest (§10.6, Invariant I15)**
  - [x] Single authoritative `refs.json` file written atomically via temporary file and rename.
  - [x] Strictly monotonic generation check (`generation > expected`).
  - [x] Rebuildable projections for `HEAD` and loose `refs/heads/*`.
- [x] **Task 1.6: P0-1 Verification & Gate Acceptance (T3 Gate Complete)**
  - [x] Generated mandatory 4-column `manifest-lite` coverage report over all 25+ fields of `Project`.
  - [x] Authoritative `refs.json` initialization, projection sync, and corruption fail-closed tests passing.
  - [x] Media asset and marker presence merge and modification-vs-deletion tests passing.
  - [x] Persistent work-area marks (`ui.markIn`, `ui.markOut`) preserved across hashing, commit, restore, merge, and restart.
  - [x] Opaque and partially supported subsystems fail-closed verified: one-sided changes preserved, identical changes merge cleanly, divergent changes conflict explicitly.
  - [x] Temporal-kind validation tests (Duration vs Position, Domain mismatch, negative duration, conflict emission) passing.
  - [x] Multi-conflict simultaneous accumulation test fixture (§15.6, Invariant I2) passing.
  - [x] Normative 9-step acceptance scenario (§15.2: Create -> Save -> Commit -> Branch -> Rename -> Add -> Merge -> Restore -> Restart -> Verify) passing.
  - [x] Raw test execution output captured (54 passed, 0 failed across 8 suites). Full traceability matrix documented.

---

### Phase 0-2: Relationship Integrity (§14 P0-2, §7, §C4)
*Objective: A merged clip is never invisible; edges are merged once and projected. Structural referential closure enforced at all 4 boundaries.*
- [x] **Task 2.1: `RelationshipEdge` Model & Extraction (§7, §8)**
  - [x] Defined first-class `RelationshipEdge { from, to, kind, order }` with typed `EdgeKind` and `EdgeKey`.
  - [x] Extracted edges from project: `SequenceContainsTrack`, `TrackContainsClip`, `ClipReferencesAsset`, `ClipContainsKeyframeTrack`, `ClipReferencesTransition`, `ClipReferencesMarker`, `FolderContainsUpload`.
  - [x] Preserved single-source-of-truth: `Track.clip_ids` is the sole authoritative ordered membership; `Clip.track_id` is a validated derived projection.
- [x] **Task 2.2: Edge Merging & Authoritative Projection (§7.5, §8.2)**
  - [x] Implemented base-relative concurrent move detection (`detect_relationship_conflicts`): moving a clip to different destination tracks produces typed `ConflictKind::DanglingReference`.
  - [x] Implemented `reconstruct_dual_projections`: updates derived `clip.track_id` from authoritative `Track.clip_ids` and normalizes `clip.effect_ids` to `applied_effects` stack order after non-conflicting merge.
  - [x] Preserved `clip.keyframe_ids` as uninterpreted legacy data without synthetic generation.
  - [x] Implemented fine-grained composite keyframe merge (`merge_composite_keyframe_tracks`) using composite key `(clip_id, canonical_property_path)` preserving Bézier handles, interpolation, and exact sub-frame timing.
  - [x] Explicit clip deletion prunes orphaned keyframe tracks to preserve referential closure.
- [x] **Task 2.3: Relationship Closure Validator & P0-2 Gate (§7.6, §15.2, Invariants I4, I5, I15)**
  - [x] Built `validate_project_relationships` validating referential integrity at all four critical boundaries:
    - **Merge boundary**: `three_way_merge` and `resolve_merge_conflicts`.
    - **Save boundary**: `VcsOperations::save_version`.
    - **Restore boundary**: `VcsOperations::restore_version` and `switch_branch`.
    - **Hydration boundary**: `SnapshotObject::decode_project`.
  - [x] Validated failure modes: `OrphanedClip`, `DanglingClipReference`, `DuplicateClipMembership`, `DualProjectionMismatch`, `DanglingTrackReference`, `DanglingRootSequence`, `DanglingTransitionClip`, `DanglingMarkerClip`, `DanglingFolderReference`, `DanglingKeyframeClip`.
  - [x] Verified external media degradation: offline/missing external assets do not break internal project topology.
  - [x] Passed normative `branch_rename_vs_add_with_restart_and_hydration` fixture with engine close, reopen, and hydration.
  - [x] Suite test count: 21 passing tests in `relationship_integration_test.rs`; total crate test count reaches 75 passing tests across 9 suites.
  - [x] Strict line limits maintained: all Phase 0-2 implementation and test files $\le 318$ physical lines.

---

### Phase 0-3: Crash-Safe Operations (§14 P0-3, §10.6, §10.8)
*Objective: No contradictory state after crash or failed operation.*
- [x] **Task 3.1: Transaction Architecture Split (§20.11 #4, §10.8)**
  - [x] Split mutable transaction record into:
    - Immutable `TransactionIntent` (`transactions/<txn_id>.json`, write-once, no mutable status on disk).
    - Append-only `TransactionEvent` journal (`transactions/<txn_id>.events.jsonl` with `seq`).
    - Derived `TransactionView` folded dynamically from events over intent (`TransactionView = fold(events, over intent)`).
- [x] **Task 3.2: Authoritative `refs.json` Manifest & Monotonic Rollback (§10.1, §10.6, §10.8)**
  - [x] Single atomic `refs.json` manifest with strictly monotonic generation counters (`generation > expected`).
  - [x] Rebuildable projections for `HEAD`, `refs/heads/*`, `refs/milestones/*`, never treated as authority.
  - [x] Monotonic `CompensatingRollback`: operational rollback restores ref contents at `generation + 1`, never rewinds or reuses generations.
- [x] **Task 3.3: Native Store Boundary, Staging Protocol & Post-Publication Recovery (§10.8, §15.12)**
  - [x] Staging object protocol: target written and verified out-of-place (`.octavius-vcs/tmp/txn/<txn_id>/project.json`), SHA-256 verified before publication, atomic swap over working file.
  - [x] Same-process post-publication resolution: deterministic resolution into `Complete`, `Compensate`, or `RecoveryRequired`.
  - [x] Command layer blocks mutating commands while `RecoveryRequired` is set until recovery resolves it.
  - [x] Fixed GC transaction key lookups: `TransactionManager::scan_active_views(&repo.root)` protects objects across `Pending`, `Conflict`, and `RecoveryRequired` transactions.
  - [x] OS-level exclusive repository lock (`.octavius-vcs/lock`) via platform file locking; timestamp-based stale-lock breaking prohibited.
  - [x] Refused branch switch on dirty working tree with typed `WorkingTreeDirty`.
- [x] **Task 3.4: P0-3 Verification & Gate Acceptance**
  - [x] Complete 11-boundary subprocess crash matrix tested with actual OS child processes (`std::process::exit(99)`) in `subprocess_crash_test.rs` (boundaries 1–5) and `subprocess_crash_post_publication.rs` (boundaries 6–11).
  - [x] Durability ordering verified with explicit file/directory fsync ordering and power-loss distinction.
  - [x] Conflict and RecoveryRequired isolation verified across all Octavius consumers: `VcsEngine::load_active_project` fail-closed blocks hydration, native project loading, timeline store initialization, autosave, and render/export.
  - [x] Three-representation bit-for-bit SHA-256 agreement verified across HEAD snapshot, disk `.octavius` file, and in-memory store in `three_representation_test.rs`.
  - [x] Cross-process kernel file locking (`share_mode(0)` / `flock(LOCK_EX)`) verified in `cross_process_lock_test.rs`.
  - [x] Monotonic generation progression ($1 \to 6$) and GC active transaction protection verified in `generation_invariants_test.rs`.
  - [x] Independent read-only architectural audit conducted by dedicated research subagent: 100% specification conformance verified across all 9 domains.
  - [x] Total crate test suite passes: **127 tests passed across 17 test suites (0 failed, 0 regressions)**.
  - [x] Physical line limit compliance (§20.2): 92 files scanned, 91 compliant ($\le 320$ physical lines), 1 warning (`src/dag.rs` [380 lines]), 0 violations. Exit code 0.

---

### Phase 1: Repository and Object Foundations (§14 P1, §10.1–§10.5, §11, §C2, §C3) — [CLOSED & VERIFIED]
*Objective: Production object storage, envelope v2, hardened boundaries, reference lifecycle, rational timebase, and migration runner.*
- [x] **Stage 0: Pre-Implementation Independent Audit**
  - [x] Audited existing commit/snapshot envelopes, object storage boundaries, reference manifests, and temporal models.
  - [x] Produced evidence-backed `PHASE_1_PRE_IMPLEMENTATION_AUDIT.md`.
- [x] **Task 4.1: Canonical Commit & Snapshot Envelope v2 (§C2, §10.2, §10.3)**
  - [x] Stripped `branch_id` and `sequence_number` from immutable `CommitPayload`.
  - [x] Content-addressed commit ID: `commit.id = SHA-256(canonical_payload_bytes)`.
  - [x] Verified commit on-disk files store canonical payload bytes (`SHA-256(file) == commit.id`).
  - [x] Implemented `SnapshotObject::new_v2` with `content_sha256` over uncompressed canonical project bytes.
  - [x] Verified deterministic JSON map key sorting and transient UI exclusion (`strip_transient_ui_state`).
  - [x] Verified via 7 tests in `canonical_envelope_v2_test.rs`.
- [x] **Task 4.2: Input Hardening & Read Verification Boundary (§10.2, §10.3, §10.11, §15.8)**
  - [x] Implemented centralized `src/repository/reader.rs` with typed `ObjectReadError`.
  - [x] Enforced `MAX_COMPRESSED_OBJECT_BYTES = 64 MiB` with pre-read file metadata ceiling.
  - [x] Enforced `MAX_DECOMPRESSED_OBJECT_BYTES = 256 MiB` via streaming bounded decompression (`decompress_bounded`) to defeat zip bombs.
  - [x] Enforced `MAX_RECURSION_DEPTH = 128` on deserialization.
  - [x] Verified strict 64-hex lowercase hash format and path containment (blocking directory traversal and symlink escape).
  - [x] Cryptographic verification on every commit, snapshot, and summary read with fail-closed errors.
  - [x] Verified via 10 adversarial tests in `input_hardening_test.rs`.
- [x] **Task 4.3: Reference Lifecycle & Milestones (§10.1.1, §10.6, §15.14)**
  - [x] Implemented Invariant I16: Milestone immutability (`delete_milestone` refuses protected milestones with `PermissionDenied`).
  - [x] Added `update_milestone` and `unprotect_milestone` for explicit lifecycle transitions.
  - [x] Implemented Invariant I15: Head reference validity (`validate_head_ref` verifies branch existence or valid detached commit).
  - [x] Synchronized milestone projections to `refs/milestones/<id>` and `<id>.meta.json`.
  - [x] Extended reflog audit trail to HEAD transitions (`reflog/HEAD`) and safety references (`reflog/safety/`).
  - [x] Verified via 9 tests in `storage_integration_test.rs` and end-to-end in `user_journey_e2e.rs`.
- [x] **Task 4.4: Shared Rational Timebase Persistence (`SequenceTimebase { num, den }`, §4 C3, §5.4)**
  - [x] Defined `SequenceTimebase { num: u32, den: u32 }` and `TimebaseError` in `octavius-core`.
  - [x] Added additive `timebase: Option<SequenceTimebase>` to `Sequence` with backward-compatible serde annotations.
  - [x] Implemented accessor contract: `sequence.timebase()` exact rational, `derive_timebase_from_fps` for known presets under literal rule, and `LegacyAmbiguousRate` for ambiguous rates.
  - [x] Enforced checked `i128` arithmetic (`checked_tick_of`, `checked_frame_at`) with Euclidean division for negative frame semantics and sub-frame truncation.
  - [x] Registered `sequence.timebase.num` and `sequence.timebase.den` as required Integer scalar fields in `core_schema.rs` (`since_schema: 2`).
  - [x] Verified via 10 tests in `schema_integration_test.rs`.
- [x] **Task 4.5: Repository v1 → v2 Migration Runner (§10.1, §10.3, §15.14, Runbook F)**
  - [x] Implemented automated `migrate_v1_to_v2` in `src/migration/v1_to_v2.rs`.
  - [x] OS lock acquisition and automatic recursive repository backup to `.octavius-vcs.bak-<timestamp>` with per-file `sync_all` and directory fsync.
  - [x] Topological commit conversion, snapshot re-canonicalization, timebase inference, and ID mapping.
  - [x] Single-transaction rewrite of `RefsManifest` (branches, milestones, safety refs, HEAD).
  - [x] Reflog rewriting, schema migration ledger in `migrations/schema/v1_to_v2.json`, and `repository.json` bump to schema 2.
  - [x] Verified via 3 tests in `migration_runner_test.rs`.
- [x] **Phase 1 Final Closure Verification (All 6 Mandates Confirmed)**
  - [x] **GC Milestone Semantics (§10.1.1)**: Normative spec mandates milestones are roots while present in `RefsManifest`. Protected milestones cannot be deleted; unprotected can be deleted. Verified in `test_gc_milestone_reachability_protected_and_unprotected_across_reopen`.
  - [x] **Migration Durability & Protocol**: Fully inventoried fsync ordering across marker, backup (`sync_all` + `sync_dir`), objects, manifest, reflog, ledger, and schema publication. Clarified language from physical power-loss to rigorous filesystem durability protocol.
  - [x] **Rational Timebase Edge Cases & Module Extraction**: Extracted `timebase.rs` (73 lines) out of `octavius-core/src/model.rs`. Verified zero num/den, GCD canonicalization, `i128` overflow, negative-value Euclidean division, truncation, and round trips in `test_checked_i128_time_conversions_and_overflow`.
  - [x] **11 Subprocess Crash Boundaries for Migration**: Verified genuine subprocess crashes (`std::process::exit(99)`) in `tests/migration_crash_recovery_test.rs`.
  - [x] **Metadata & Journal Path Security & Bounded Allocation**: Added `src/repository/secure_path.rs` with canonical containment, kernel non-following open (`FILE_FLAG_OPEN_REPARSE_POINT`/`O_NOFOLLOW`), handle metadata inspection, and stream-level bounded line reading (`read_bounded_line`). Verified via 7 tests in `tests/metadata_security_test.rs`.
  - [x] **Total Crate Test Suite**: **182 tests passed across 22 active test suites in `octavius-vcs` (0 failures, 0 regressions)**.
  - [x] **Crate-Wide Integration Test Total**: **396 tests passed (182 in `octavius-vcs` + 202 in `octavius-core` + 12 in `octavius-format`)**.
  - [x] **Physical Line Limit Compliance (§20.2)**: 105 files scanned: 104 compliant ($\le 320$ physical lines), 1 warning (`src/dag.rs` [382 lines] $\le 400$ hard cap), 0 violations.
  - [x] **Final Status**: **PHASE 1 FORMALLY ACCEPTED AND CLOSED**.

---

### Phase 2: Registry Vertical Slice (§14 P2, Appendix B) — [CLOSED & VERIFIED]
- [x] **Task 5.1: `SubsystemAdapter` Trait & Capability Composition**
  - [x] Implemented authoritative typed `SubsystemAdapter` trait in `src/adapter/traits.rs` with operations: `read`, `diff`, `merge`, `plan_restore`, `write`, `validate`, `dependencies`.
  - [x] Implemented `CapabilitySet` bitflags (`READ`, `DIFF`, `MERGE`, `RESTORE_PLAN`, `WRITE`, `VALIDATE`, `DEPENDENCIES`).
  - [x] Implemented `CapabilityTier` (`Full`, `Mergeable`, `RestoreOnly`, `ReadOnly`, `Custom`) as a pure function of `CapabilitySet`.
  - [x] Implemented `SubsystemRegistry` with duplicate ID prevention (`RegistryError::DuplicateAdapter`), schema path ownership uniqueness (`RegistryError::DuplicateSchemaPath`), and missing adapter fail-closed lookup (`RegistryError::MissingAdapter`).
  - [x] Enforced capability check on all adapter operations without silent fallbacks.
  - [x] Implemented candidate-project execution rule (`write_candidate`): candidate cloned, mutated per adapter, validated across all validating adapters, rolled back on error, leaving active project untouched.
  - [x] Implemented typed `AdapterError` hierarchy and `MergeOutcome` (`Merged` vs `Conflicted`).
  - [x] Implemented deterministic `SubsystemCoverageReport` reporting tier, capability set, owned schema paths, and support status.
  - [x] Verified via 6 tests in `tests/adapter_contract_test.rs`.
- [x] **Task 5.2: Core Slice Implementation**
  - [x] Produced exhaustive Property-Ownership Matrix across all 4 adapters with zero path overlap and zero wildcard fallbacks.
  - [x] Implemented `ProjectAdapter` in `src/adapter/project.rs` (config, metadata, root sequence pointer).
  - [x] Implemented `SequenceAdapter` in `src/adapter/sequence.rs` (exact rational timebase `SequenceTimebase { num, den }` without floating-point conversion, checked time math, zero timebase rejection).
  - [x] Implemented `TrackAdapter` in `src/adapter/track.rs` (enforced invariant: `Track.clip_ids` is authoritative ordered membership, ordered sequence merge, duplicate clip rejection).
  - [x] Implemented `ClipAdapter` in `src/adapter/clip.rs` (enforced invariant: `Clip.track_id` is derived validated projection, timing non-negative check, move conflict detection, media asset dependency extraction).
  - [x] Cross-adapter Candidate-Project Rule verified: 4-way coordinated candidate mutation, referential closure, atomic rollback on failure with active project untouched.
  - [x] Verified via 5 tests in `tests/core_adapters_test.rs`.
  - [x] Verified line limits: 115 compliant files ($\le 320$ lines), 1 warning (`src/dag.rs` [382 lines]), 0 violations.
  - [x] Verified zero regressions: 407 passed across 3 crates (193 `octavius-vcs`, 202 `octavius-core`, 12 `octavius-format`).
- [x] **Task 5.3: End-to-End Lifecycle Validation**
  - [x] Executed complete 9-step lifecycle scenario in `tests/e2e_lifecycle_test.rs`: Create $\to$ Save $\to$ Commit $\to$ Branch $\to$ Rename Track vs Add Clip $\to$ Merge $\to$ Restore $\to$ Fresh-Process Restart $\to$ Final Verification.
  - [x] Verified 4 core adapters (`ProjectAdapter`, `SequenceAdapter`, `TrackAdapter`, `ClipAdapter`) integrated into repository lifecycle via `create_core_subsystem_registry()` and `VcsEngine::save_candidate_version`.
  - [x] Verified clean 3-way merge of disjoint edits: Track rename on Branch A and clip addition on Branch B merged cleanly without conflict into a 2-parent merge commit (`parents == [main, feature]`).
  - [x] Verified exact rational timebase round-trip (`SequenceTimebase { num: 24000, den: 1001 }`) with 0 quantization drift and 0 float conversion across commits, branches, merges, restores, and restart.
  - [x] Verified genuine OS child-process restart via `std::process::Command` invoking fresh worker binary; verified cold hydration from disk state without in-memory reuse.
  - [x] Verified negative candidate rejection in `tests/lifecycle_rejection_test.rs`: negative duration, duplicate clip ID, orphaned clip reference, and zero timebase fail closed with active project remaining 100% bit-for-bit unchanged.
  - [x] **Merge Publication Validation Hardening**: Closed validation asymmetry by introducing canonical `validate_publication_gate(project)` in `src/operations/mod.rs:90`, integrated into both `save_version` (`src/operations/save.rs:36`) and `save_merge_commit` (`src/operations/combine.rs:150`). Proved via `tests/merge_publication_validation_test.rs` that clean and resolved merges pass, while invalid adapter mutations fail closed before transaction begin leaving repository state untouched.
  - [x] Verified strict line limits: 119 files scanned, 118 compliant ($\le 320$ lines), 1 warning (`src/dag.rs` [382 lines] $\le 400$ hard cap), 0 violations.
  - [x] Verified total test suite: **417 tests passed across all 3 crates (203 `octavius-vcs` + 202 `octavius-core` + 12 `octavius-format`), 0 failures, 0 regressions**.
  - [x] Independent architectural audit conducted by dedicated research subagent: **PASS (100% Specification Conformance & Zero Regressions)**.
  - [x] **Final Status**: **PHASE 2 FORMALLY ACCEPTED AND CLOSED**.

---

### Phase 3: Editing Adapters (§14 P3)
*Implement adapters in strict order with full property schemas (no duplicate schema ownership):*
- [x] 1. **Project config & metadata** (`project.id`, `name`, `version`, `root_sequence_id`, `background`, `view_timeline`) — *Completed in Phase 2 Task 5.2 via `ProjectAdapter`*
- [x] 2. **Sequence timebase & core sequence** (`sequence.id`, `name`, `fps`, `duration`, `track_ids`, `sequence.timebase.num`, `sequence.timebase.den`) — *Completed in Phase 2 Task 5.2 via `SequenceAdapter`*
- [x] 3. **`clip.transform` & `clip.details` core** (Remaining properties on `Clip`: `clip.transform` [`position.x`, `position.y`, `scale.x`, `scale.y`, `rotation`, `opacity`], core details [`speed`, `volume`, `muted`, `label`, `link_group_id`]; clip identity, asset, track_id, and temporal boundaries were completed in Phase 2 Task 5.2 via `ClipAdapter`) — *Completed 2026-11-08 via new `ClipTransformAdapter` (`clip-transform`, 11 single-owner schema paths) registered in the canonical production registry factory; domain-merge coverage extended to `transform` (all 10 fields) and top-level `label`/`link_group_id`; publication-gate fail-closed regression proven byte-for-byte (`tests/merge_publication_validation_test.rs::test_failed_merge_publication_leaves_repository_byte_identical`); independent audit PASS-with-defects, all defects remediated and re-verified (220 passed). Docs: `PHASE_3_ITEM_3_IMPLEMENTATION_REPORT.md`, `PHASE_3_ITEM_3_INDEPENDENT_AUDIT.md`.*
  - *Post-acceptance follow-ups (boundary list, 2026-11-08/09): (A) flip/anchor ownership implemented and independently audited PASS (15 paths); (B) remaining silent-Ours scalars tracked for later items; (C) rotation unit confirmed DEGREES; (D) candidate mutation ordering enforced via `SubsystemAdapter::write_order`; (E, Item 5 advisories): A1 state-read fail-closed (FIXED), A4 typed-keyframe byte-identical fresh-process reopen test (FIXED), A2 cascade-delete of dependent keyframe tracks inside atomic reducer paths DELETE_CLIP/RemoveTrack/overwrite_clip (RESOLVED 2026-11-09 — 4 new reducer tests, 473/473), A3 ClipAdapter→KeyframeAdapter write-order coupling (OPEN — documented). See INDEX §4.4.*
- [x] 4. **Effects** (Completed 2026-11-08): new `EffectAdapter` (`"effect"`, 3 single-owner schema paths: `clip.applied_effects`, `clip.effect_ids` (derived projection), `project.effects`) registered in the canonical production registry factory; domain-merge coverage extended — `applied_effects` merges by identity with deterministic ordered-stack reconstruction (base-relative presence rules, per-field entries, per-key presence JSON bag for `params` and `project.effects`); `effect_ids` reconstructed from the merged stack. Independent audit → initial **FAIL** (stack merge dropped the modifier's entry on delete-vs-modify; reachable panic on concurrent same-id adds; adapter subview-presence asymmetry; vacuous test; manifest-lite drift) → all remediated same day → re-audit **ACCEPTABLE**. Suite 452 passed / 0 failed. Docs: `PHASE_3_ITEM_4_IMPLEMENTATION_REPORT.md`, `PHASE_3_ITEM_4_INDEPENDENT_AUDIT.md`.
- [x] 5. **Keyframes** (Completed 2026-11-08; independent audit PASS 2026-11-09): Option 1 (deferred migration) — new `KeyframeAdapter` (`"keyframe"`, 3 single-owner schema paths: `project.keyframes_by_clip`, `clip.keyframe_ids`, `project.keyframes`); legacy `project.keyframes` now merged per-key with presence semantics (was whole-map opaque fail-closed); `keyframes_by_clip` merge unchanged (`merge_composite_keyframe_tracks`); whole-track presence merge at the adapter layer; warnings never block, structural corruption fails closed; full save→branch→merge→restore→reopen legacy-preservation E2E; independent audit PASS with advisories (A1 silent-empty coercion; A2 legit delete-clip candidate rejection; A3 ClipAdapter→KeyframeAdapter write-order coupling; A4 no byte E2E for keyframes_by_clip; A5 unused import — fixed same-day). Suite: 467 passed / 0 failed; 0 line-limit violations. Docs: `PHASE_3_ITEM_5_IMPLEMENTATION_REPORT.md`, `PHASE_3_ITEM_5_INDEPENDENT_AUDIT.md`.
- [x] 6. **Masks and mattes** (Completed 2026-11-09, Option 1 — clip-scope only): new `MaskAdapter` (`"mask"`, 7 single-owner paths: `clip.details.masks.masks`, `clip.details.maskAssets.assets`, `clip.is_rotoscope_subject`, `clip.rotoscope_source_track_id`, `clip.rotoscope_matte_set_id`, `clip.rotoscope_matte_version`, `clip.rotoscope_matte_quality`). Effect-level `effectMasks.masks[]` EXPLICITLY NOT owned here (remains EffectAdapter's). Depth: presence-aware ordered bag merge; both-changed divergence → `ScalarDivergence` (ours kept); delete-vs-modify keeps modifier. 13 gate-participating validation rules; `maskAssetId` cross-check enforces referential integrity. Suite: 487 passed / 0 failed. Docs: `PHASE_3_ITEM_6_IMPLEMENTATION_REPORT.md`. — **Consolidated independent audit 2026-11-09: NOT accepted** (audit `PHASE_3_ITEMS_6_7_8_CONSOLIDATED_INDEPENDENT_AUDIT.md`; clause-level FAILs F-1 HIGH, F-6 HIGH; F-2/F-3/F-4/F-12 advisories).
- [x] 7. **Transitions** (Completed 2026-11-09): new `TransitionAdapter` (`"transition"` id `transition`, 2 paths — `project.transitions` (KeyedMap presence-merge via `merge_keyed_map`), `clip.details.transition` (presence-scalar)); validation rules (id/kind/dangling refs/self-ref/duration>0/BETWEEN requires incoming/handles ≥ 0/duration-vs-handle warning/handle telemetry warning); atomic deletion cascade extended to dependent transitions in `timeline_ops::overwrite_clip` and reducer `RemoveTrack` (already present in `reducer/clips.rs::remove_clip_everywhere`). 9 adapters registered; suite 496 passed / 0 failed. Docs: `PHASE_3_ITEM_7_IMPLEMENTATION_REPORT.md` (attention: `opaque_fail_closed` assertion updated to keyed-map presence semantics `project.transitions.tr-diverge` — user-visible change, not a regression). — **Consolidated independent audit 2026-11-09: NOT accepted** (audit PHASE_3_ITEMS_6_7_8_CONSOLIDATED_INDEPENDENT_AUDIT.md; clause-level FAILs F-1 HIGH, F-6 HIGH — **REMEDIATED 2026-11-09, re-audit PASS** PHASE_3_ITEMS_6_7_8_REMEDIATION_REAUDIT.md; F-12/F-13 remain open decisions).
- [x] 8. **Audio** (Completed 2026-11-09): new `AudioAdapter` (`"audio"` id `audio`, 2 paths — flat `clip.details.fadeInMs`, `clip.details.fadeOutMs`; canonical writers: TS UI + native app). Reuse (no ownership): volume/mute → ClipTransformAdapter; automation lanes (ducking/effect params) → KeyframeAdapter; audio effect racks → EffectAdapter; track mute → TrackAdapter; channel/routing/pan/stereo not represented in the project model — not implemented by design. Validation: fades finite/≥0 (Error), exceeds-duration + fades-overlap (Warning). Production merge rides details-bag presence merge (same-key divergence → typed `ScalarDivergence`). 10 adapters registered; suite 506 passed / 0 failed. Docs: `PHASE_3_ITEM_8_IMPLEMENTATION_REPORT.md`. Consolidated audit DONE; F-1/F-6 REMEDIATED 2026-11-09; re-audit PASS; acceptance pending user decision.
- [x] 9. **Captions** (Completed 2026-11-09): new `CaptionAdapter` (`"caption"` id, 1 path — `project.captions`; typed fixture shape `{id,startMs,endMs,text,style?,words?,language?,script?,speaker?}`). Keyed-map presence merge (`merge_keyed_map`); gate rules (id==key, timing closure, non-empty content, well-formed words, optional language/script/speaker/style checks). Word-level Hinglish/Hindi cue bytes preserved verbatim; same-cue concurrent edits fail closed (presence granularity). Fresh-process durability tests added (`durability_item9_test.rs`: sha256 byte-identity across reopen + lifecycle merge + negative rejected save). 11 adapters registered; suite 543 passed / 0 failed. Docs: `PHASE_3_ITEM_9_IMPLEMENTATION_REPORT.md`. Consolidated independent audit DONE 2026-11-09 — PASS WITH ADVISORIES (no CRITICAL/HIGH); hygiene items F-5/F-6/F-7/F-9 closed; acceptance pending user decision. **F-1 reclassified HIGH and remediated 2026-11-09: path-aware conflict-resolution arms + fresh-reopen acceptance tests; F-2/F-3 fixed; suite 578/0; re-audit PASS WITH ADVISORIES (2026-11-09; refs-unchanged pinned). Acceptance pending.**
- [x] 10. **Text** (Completed 2026-11-09): new `TextAdapter` (`"text"` id, 3 paths — `clip.details.text`, `clip.details.fontFamily`, `clip.details.fontUrl`). Reuse: clip identity/tracks (ClipAdapter/TrackAdapter), transform (ClipTransformAdapter), animation tracks (KeyframeAdapter), effects/presets (EffectAdapter), typography styling rides details-bag presence merge (byte-preserved). Bundled fonts (`Inter`, `JetBrains Mono`) ∪ catalog ∪ `project.fonts` reference resolution at gate (`TEXT_FONT_REFERENCE_MISSING` Error). Fresh-process durability included. 12 adapters registered; suite 555 passed / 0 failed. Docs: `PHASE_3_ITEM_10_IMPLEMENTATION_REPORT.md`. Consolidated independent audit DONE 2026-11-09 — PASS WITH ADVISORIES (no CRITICAL/HIGH); hygiene items F-5/F-6/F-7/F-9 closed; acceptance pending user decision. **F-1 reclassified HIGH and remediated 2026-11-09: path-aware conflict-resolution arms + fresh-reopen acceptance tests; F-2/F-3 fixed; suite 578/0; re-audit PASS WITH ADVISORIES (2026-11-09; refs-unchanged pinned). Acceptance pending.**
- [x] 11. **Color grading** (Completed 2026-11-09): new `ColorGradingAdapter` (`"color-grading"` id, 2 paths — `project.global_grading.enabled` (presence scalar), `project.global_grading.params` (recursive presence, was opaque whole-object fail-closed — sub-key edits on both branches now merge cleanly; divergent sub-key edits fail closed at that sub-key)). Sequence-level color space/output confirmed NOT in project model (not invented). Clip-level Lumetri grading stays with EffectAdapter; LUT names ride params (deferred to Item 15). Fresh-process durability + lifecycle test included. 13 adapters registered; suite 569 passed / 0 failed. Docs: `PHASE_3_ITEM_11_IMPLEMENTATION_REPORT.md`. Consolidated independent audit DONE 2026-11-09 — PASS WITH ADVISORIES (no CRITICAL/HIGH); hygiene items F-5/F-6/F-7/F-9 closed; acceptance pending user decision. **F-1 reclassified HIGH and remediated 2026-11-09: path-aware conflict-resolution arms + fresh-reopen acceptance tests; F-2/F-3 fixed; suite 578/0; re-audit PASS WITH ADVISORIES (2026-11-09; refs-unchanged pinned). Acceptance pending.**
- [x] 12. **Media** (Completed + verified 2026-11-09): new `MediaAdapter` (`"media"` id, 14 owned paths) — membership presence keyed on id; per-field scalar + probe/provenance presence merges; deterministic id-sorted output (fixes randomized HashMap order); gate rules incl. MEDIA_REFERENCE_DANGLING (clip→asset must resolve — deletion cannot orphan clips). `clip.asset_id` stays ClipAdapter-owned. Independent audit DONE + verification gaps CLOSED (six merge presence-matrix cases tested through the production merge path; production candidate deletion pipeline test incl. fresh-process reopen and positive counterpart; `MEDIA_REFERENCE_DANGLING` pinned at reject site). Fresh-process durability included; suite **603/0**. Docs: `PHASE_3_ITEM_12_IMPLEMENTATION_REPORT.md`, `PHASE_3_ITEM_12_INDEPENDENT_AUDIT.md`, `PHASE_3_ITEM_12_REAUDIT.md`. F-1/F-2 resolved post-audit (imports cleaned); re-audit PASS WITH ADVISORIES. F-4-adjacent: `media_asset` resolve arm covers whole-entity + `media_asset.name` only — nested paths fail closed (recorded, not fixed; by decision). **ACCEPTED by user 2026-11-09.**
- [x] 13. **Markers** (Completed + audited 2026-11-09): new `MarkerAdapter` (`"markers"` id, 8 owned paths) — `project.timeline_markers` collection; all 7 fields presence-merged (time_ms/end_time_ms f64; color typed enum color1..10; `type` free-form string per model — no invented union); deterministic `(time_ms, id)` ordering (tie-break added); gate rules MARKER_ID_EMPTY/DUPLICATE/TIME_INVALID/REFERENCE_DANGLING (clip-linked markers must resolve — deletion never orphans); `clip_id` owned here (ClipAdapter untouched); `project.markers` dead/legacy map NOT owned; dependencies() emits Custom("clip") per clip-linked marker. Silent-edit-loss class fixed (pre-13 merge ignored notes/color/type/clip_id/end_time_ms). 15 adapters; suite **618/0**; line scan 180/171/9/0. Independent audit DONE — PASS WITH ADVISORIES; same-day closures F-1/F-3/F-4 (type-path pin test added). Docs: `PHASE_3_ITEM_13_IMPLEMENTATION_REPORT.md`, `PHASE_3_ITEM_13_INDEPENDENT_AUDIT.md`. **ACCEPTED by the execution directive 2026-11-09 (Phase 3 acceptance; see PHASE_3_ACCEPTANCE_RECORD.md).**
- [x] 14. **Fonts** (Completed + audited + remediated 2026-11-09): new `FontAdapter` (`"fonts"` id, 6 owned paths — `project.fonts` + `font.{name, post_script_name, url, category, preview}`); membership presence on `post_script_name` (canonical face identity); per-field merge; deterministic order; gate rules FONT_FAMILY_EMPTY/FONT_FACE_EMPTY/FONT_FACE_DUPLICATE/FONT_URL_INVALID; deps emit `DependencyKind::Font`; bundled Inter/JetBrains Mono resolve without registry entries. 16 adapters; resolution arms added post-audit (`font` whole-entity + `font.name`; fresh-reopen tests via `resolution_font_test.rs`); F-2/F-3 closed. Docs: `PHASE_3_ITEM_14_IMPLEMENTATION_REPORT.md`, `PHASE_3_ITEM_14_INDEPENDENT_AUDIT.md`. **ACCEPTED (engine+persistence) 2026-11-09.**

- [x] 15. **Library** (Completed + audited + remediated 2026-11-09): new `LibraryAdapter` (`"library"` id, 25 owned paths — `project.folders` + `project.uploads` + fields); membership presence on id; deterministic id order; gate rules LIBRARY_FOLDER_*/LIBRARY_UPLOAD_*/LIBRARY_FOLDER_REFERENCE_DANGLING/LIBRARY_ASSET_REFERENCE_DANGLING; upload→folder and upload→media_asset relations never silently orphaned (relationships arm first; adapter rule defense-in-depth); bytes NOT stored in snapshots (recorded decision); deps emit `Custom("upload")` + `MediaAsset` per asset_ref; delete-vs-modify → ModifiedDeleted fail-closed both directions. 17 adapters; F-15-01 closed (end-to-end asset-ref gate test). Docs: `PHASE_3_ITEM_15_IMPLEMENTATION_REPORT.md`, `PHASE_3_ITEM_15_INDEPENDENT_AUDIT.md`. **ACCEPTED (engine+persistence) 2026-11-09.**

- [x] 16. **Legacy/reserved collections** (Completed + audited + remediated 2026-11-09): ledger `PHASE_3_ITEM_16_LEGACY_CLASSIFICATION.md` (field-by-field, all persistent Project/Sequence/Track/Clip/UiState/nested fields classified). Merge-layer silent-`ours` class CLOSED: 16 previously un-covered persistent fields now merge fail-closed — `sequence.canvas|background|timebase`, `track.hidden|paired_track_id|track_type|group`, `clip.clip_type|keyframe_ids|metadata|is_merged|merged_clip_data|source_fps|source_duration|insertion_in|insertion_out`; root `version` merged `max()`. HIGH-1 fixed: Clip/Sequence/Track `write()` no longer reset un-owned persistent fields (in-place owned-field mutation; creation-path minimal insert; safe `retain`). HIGH-2 fixed: track/clip Item-16 conflicts refuse resolution (`UnsupportedResolutionScope`) instead of whole-entity overwrite. Classification preserved: `assets`/`markers`/`keyframes` legacy verbatim fail-closed; `ui.*` transient ours-wins; show_upload_modal/view_timeline documented. Docs: implementation report + audit + ledger. **ACCEPTED (engine+persistence) 2026-11-09.**

- [x] **Phase 3 consolidated gate — ACCEPTED 2026-11-09**: all 16 items complete; independent consolidated audit PASS WITH ADVISORIES (no CRITICAL/HIGH); registry 17 adapters / 120 paths / 0 collisions; tier-10 = 13 adapters, F-13/A3 invariant holds; full suite **658 passed / 0 failed**; line scan 192/181/11 warnings/0 violations. Record: `PHASE_3_ACCEPTANCE_RECORD.md`. Docs: `PHASE_3_CONSOLIDATED_INDEPENDENT_AUDIT.md`.

---

### Phase 4: Operations & Portability (§14 P4, §C6, §C7) — **ACCEPTED 2026-11-09**
- [x] **Task 7.1: Revert & Cherry-Pick with Conflict Accumulation**
  - [x] Production ops `revert_commit`/`cherry_pick` return typed conflict states through the delta merge engine (inverse = `three_way_merge(base=X, ours=HEAD, theirs=parent(X))`); conflicts are typed `MergeConflict`s with established `ConflictResolutionMap` resolution workflow; unsupported scopes publish NOTHING with error specificity.
  - [x] Ancestry checks: cherry-pick source must NOT be incorporated into HEAD (refusal `InvalidInput`); revert requires reachability from HEAD (or == HEAD). Root commits refused (no base snapshot). Multi-parent (merge) commits use first-parent base (git `-m 1` semantics, documented).
  - [x] Rejected operations preserve repo state (HEAD unchanged, nothing published); expected-head staleness guard `WouldBlock` identical to combine; fresh-process reopen tests pass.
  - [x] Combined with R4 closure: `combine_branches` now merges against `find_unique_merge_base` (MCA); ambiguous/unrelated bases fail closed pre-transaction.
- [x] **Task 7.2: Render Dependency Manifest (§C7, §10.10, I16)**
  - [x] Deterministic, canonical, on-demand manifest (`operations/render_manifest.rs`): media_asset (recorded `provenance.sha256` integrity), upload, font, mask_segmentation_runtime (SAM2; REQUIRED only with rotoscope/mask state), render_abi (`export-snapshot:2`).
  - [x] LUTs NOT manifested (no LUT engine exists in this codebase — would be invented semantics); effect/transition resources are built-in static families (not manifested) — both decisions documented in the audit; verified on source.
  - [x] `verify_render_manifest` reports missing required / missing optional / integrity failures / skipped non-file (URLs not fetched); `ok` only when no required FS resource is missing or hash-mismatched.
  - [ ] Content-addressed `render_manifest_id` stamping in commit payloads — DELIBERATELY deferred (manifest is derived on demand; commit field remains reserved).
- [x] **Task 7.3: Tauri Command Exposure**
  - [x] New additive async commands `octavius_vcs_revert_commit`, `octavius_vcs_cherry_pick`, `octavius_vcs_list_milestones`, `octavius_vcs_render_dependency_manifest`, `octavius_vcs_verify_render_dependencies` — typed DTOs, tagged JSON (`VcsDeltaResponse::Published|Conflict`), stable error taxonomy (`stale_head|conflict_rejected|invalid_operation|not_found|permission_denied|internal`), publication-then-success only.
  - [x] `cargo check --all-targets` for the shell passes (exit 0); pre-existing broken shell test initializer fixed (`worker_clock_tests.rs` stale `project_override`); mapped errors unit-tested.
  - [x] CombineError specificity upgrade (resolution failure → `InvalidData "Resolution failed (nothing published): …"`) — refs preserved; UI can identify unsupported scopes exactly.

Record: `PHASE_4_IMPLEMENTATION_REPORT.md`, `PHASE_4_INDEPENDENT_AUDIT.md` (PASS WITH ADVISORIES), `PHASE_4_ACCEPTANCE_RECORD.md`. Suite 675/0; shell check exit 0.

---

### Phase 5: Storage & Scale (§14 P5, §10.11) — **ACCEPTED 2026-11-09**
- [x] **Task 8.1: Chunked Snapshots & Manifests**
  - [x] Top-level project-key chunking (one content-addressed chunk per `Project` root key); manifest `objects/snapshot-manifests/<snapshot_sha256>.json` (identity preserved); chunks at `objects/chunks/<2>/<rest>.chunk`; deterministic reconstruction (sha256 of rebuilt bytes == snapshot id — otherwise typed IntegrityViolation); chunk→manifest write order atomic; interrupted write = invisible snapshot; legacy fallback is the invariant; content dedup measured (481 KB @50 clips → 580 KB @500 → **797 KB @5,000**, ~150 chunk files).
  - [x] Byte-identity proofs incl. fresh-process reopen; manifest tamper and missing chunk fail closed; storage suite repaired to the 5.1 reality (self-hashing fixtures; manifest/chunk tamper coverage).
- [x] **Task 8.2: Commit DAG Indexing & History Paging**
  - [x] Persisted derived index `objects/dag-index.json` (format/schema/count/sorted entries/ref-heads-presence + parent-existence validation at load; transparent rebuild from authoritative objects — fail-closed on any violation, any corruption, any ref drift);
  - [x] Engine `history_page(anchor, offset, limit)` — first-parent chain, deterministic (seq DESC, id ASC) ordering, byte-stable; `ancestors()` matches `CommitDag` exactly (tested); GC ancestry consumes the validated index.
- [x] **Task 8.3: Garbage Collection at Scale with Leases & Recovery Safety**
  - [x] Roots: branch heads, detached HEAD, milestones (+ ancestors), safety refs (manifest + rollback projections), active leases (commit+snapshot pins), active transactions (before/target heads + target project hash); ancestry expansion fails closed (any unreadable/corrupt commit aborts pass BEFORE any deletion).
  - [x] Surviving-manifest validation BEFORE deletion (post-audit M-2 fix); chunk sweep only against the validated surviving set; order manifests → snapshots → commits → chunks; dry-run lists ≤128 candidates, deletes nothing; idempotent; locked; orphan chunks reclaimed, referenced chunks never deleted.
- [x] **Benchmark record**: 50/500/5,000 clips (release, recorded on the implementing agent's Windows dev machine) — save p50 60/114/919 ms; load 22/38/285 ms; ancestors/merge-base ≤10 ms; history page ~2 ms; branch create+switch 357/365/757 ms; merge (n=1) 239/372/1938 ms; GC dry-run 193/581/3136 ms; repo 481/580/797 KB — assumptions & environment recorded in `PHASE_5_BENCHMARK_RECORD.md`; no architectural targets invented.

Docs: `PHASE_5_1_CHUNKED_SNAPSHOTS_DESIGN.md`, `PHASE_5_IMPLEMENTATION_REPORT.md`, `PHASE_5_INDEPENDENT_AUDIT.md` (PASS WITH ADVISORIES, MEDIUMs remediated same-day), `PHASE_5_BENCHMARK_RECORD.md`. Suite **694/0**; line scan 203/190/13 warnings/0 violations.

---

### Phase 6: Presentation Layer & UI Integration (§14 P6)
- [ ] **Task 9.1: Presentation Registry & Descriptors**
- [ ] **Task 9.2: Conflict Resolution UI & Native Capability Gating**

---

### Phase 7: Production Acceptance & Independent Audit (§14 P7, §20.9)
- [ ] **Task 10.1: Full Invariants Verification (I1–I18)**
- [ ] **Task 10.2: T3 Complex Project Preservation Lifecycle Fixture (§15.17.1)**
- [ ] **Task 10.3: Multi-Platform Durability & Concurrency Verification (Windows & POSIX)**
- [ ] **Task 10.4: Scale Benchmarks (p50/p95 on 50, 500, 5,000 clips) & Audit Sign-Off**

---

## 3. Immediate Execution Strategy

We proceed step by step. After each item:
1. Complete code changes strictly observing the $\le 400$ physical lines limit.
2. Run format, lint, and targeted cargo test suites (T0/T1/T2).
Screen-recording native motion (2026-11-19): generated keyframes wired into
`keyframesByClip` through `SET_KEYFRAME_TRACKS`; see
`SCREEN_RECORDING_NATIVE_MOTION_IMPLEMENTATION_REPORT.md` and its independent
audit. `session/mod.rs` (435 lines) is a documented grandfathered exception.

3. Produce a structured report detailing:
   - What was implemented
   - Where the code resides and how it works
   - Why it is verified done (invariants, unit tests, line counts)
   - Analysis of potential edge cases and next steps.
