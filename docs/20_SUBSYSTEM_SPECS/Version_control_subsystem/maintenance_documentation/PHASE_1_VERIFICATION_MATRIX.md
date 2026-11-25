# Phase 1: Repository and Object Foundations — Verification Matrix

| Requirement / Invariant | Specification Reference | Code Implementation | Verification Test | Result |
|---|---|---|---|---|
| **Canonical Commit Payload v2** | §10.3, §C2 | `src/objects.rs:CommitPayload`, `CommitObject::create` | `canonical_envelope_v2_test::test_commit_identity_branch_and_sequence_independence` | **PASS** |
| **Commit Payload File Hash Equality** | §10.3 (`SHA-256(file) == commit_id`) | `src/repository/objects.rs:write_commit` | `canonical_envelope_v2_test::test_commit_file_stores_canonical_bytes_matching_id` | **PASS** |
| **Deterministic Map Key Canonicalization** | §10.3, §C2 | `src/canonical.rs:sort_json_value` | `canonical_envelope_v2_test::test_deterministic_serialization_and_map_order_independence` | **PASS** |
| **Snapshot Envelope v2 (`content_sha256`)** | §10.2 | `src/objects.rs:SnapshotObject::new_v2` | `canonical_envelope_v2_test::test_snapshot_compression_codec_independence` | **PASS** |
| **Transient UI Exclusion from Identity** | §10.2, §C1 | `src/canonical.rs:strip_transient_ui_state` | `canonical_envelope_v2_test::test_transient_ui_does_not_alter_snapshot_identity` | **PASS** |
| **Work Area Marks Included in Identity** | §10.2, Acceptance Correction | `src/canonical.rs` (`ui.markIn`, `ui.markOut`) | `acceptance_integration_test::test_work_area_marks_survive_commit_restore_restart` | **PASS** |
| **Max Compressed Object Ceiling (64 MiB)** | §10.11, §15.8 | `src/repository/reader.rs:read_bounded_file` | `input_hardening_test::test_compressed_file_exceeding_64mb_rejected` | **PASS** |
| **Max Decompressed Bounded Stream (256 MiB)** | §10.11, §15.8 (Zip Bomb Protection) | `src/repository/reader.rs:decompress_bounded` | `input_hardening_test::test_decompression_bomb_exceeding_256mb_aborted` | **PASS** |
| **Path Traversal & Symlink Escape Rejection** | §10.11, §15.8 | `src/repository/reader.rs:resolve_contained_path` | `input_hardening_test::test_path_traversal_attacks_rejected` | **PASS** |
| **Strict 64-Hex Object ID Validation** | §10.1, §10.11 | `src/repository/reader.rs:validate_object_hash` | `input_hardening_test::test_invalid_hex_object_ids_rejected` | **PASS** |
| **Recursion Depth Limit (128)** | §10.11 | `src/repository/reader.rs:MAX_RECURSION_DEPTH` | `input_hardening_test::test_deeply_nested_json_rejected` | **PASS** |
| **Fail-Closed Corrupt Object Read** | §10.11 | `src/repository/reader.rs:ObjectReadError` | `input_hardening_test::test_sha256_mismatch_detected_fail_closed` | **PASS** |
| **Truncated Object Rejection** | §10.11 | `src/repository/reader.rs:read_bounded_file` | `input_hardening_test::test_truncated_object_detected_fail_closed` | **PASS** |
| **Invariant I15: Head Reference Validity** | §10.1.1, §15.14 | `src/repository/refs_manifest.rs:validate_head_ref` | `storage_integration_test::reference_lifecycle::test_head_reference_validity_invariant_i15` | **PASS** |
| **Invariant I16: Milestone Immutability** | §10.1.1, §15.14 | `src/repository/milestones.rs:delete_milestone` | `storage_integration_test::reference_lifecycle::test_milestone_creation_and_protection_immutability` | **PASS** |
| **Milestone Projections (`refs/milestones/`)** | §10.1, §10.6 | `src/repository/refs_manifest.rs:sync_projections` | `storage_integration_test::reference_lifecycle::test_milestone_creation_and_protection_immutability` | **PASS** |
| **Audit Trail (Branch & Head Reflog)** | §10.6 | `src/repository/reflog.rs` | `storage_integration_test::reference_lifecycle::test_reflog_branch_and_head_audit_trail` | **PASS** |
| **Shared Rational Timebase Model** | §4 C3, §5.4 | `octavius_core::model::SequenceTimebase` | `schema_integration_test::timebase_persistence::test_exact_rational_timebase_round_trips_without_f64_distortion` | **PASS** |
| **Timebase Preset Derivation & Ambiguity** | §C3 Rule 4 | `octavius_core::model::Sequence::timebase` | `schema_integration_test::timebase_persistence::test_sequence_timebase_accessor_contract_and_preset_derivation` | **PASS** |
| **Timebase Schema Registration (`num`/`den`)** | §10.1, §C3 | `src/schema/core_schema.rs` (`since_schema: 2`) | `schema_integration_test::timebase_persistence::test_sequence_timebase_schema_registration` | **PASS** |
| **Snapshot & Hydration Timebase Fidelity** | §C3, §10.2 | `octavius_vcs::objects::SnapshotObject` | `schema_integration_test::timebase_persistence::test_vcs_snapshot_and_hydration_preserves_exact_timebase` | **PASS** |
| **Repository v1 -> v2 Migration Runner** | §F, §15.14 | `src/migration/v1_to_v2.rs:migrate_v1_to_v2` | `migration_runner_test::test_v1_to_v2_migration_upgrades_repository_fully` | **PASS** |
| **Migration Idempotency** | §F | `src/migration/v1_to_v2.rs` | `migration_runner_test::test_v1_to_v2_migration_is_idempotent` | **PASS** |
| **Migration Timebase Inference & Ambiguity** | §F Step 6 | `src/migration/v1_to_v2.rs` | `migration_runner_test::test_v1_to_v2_derives_exact_timebase_and_flags_ambiguous` | **PASS** |
| **Physical Line Limit Compliance ($\le 320$)** | §20.2 | `scripts/check_line_limits.py` | Line limit scanner (100 files, 99 compliant, 0 violations) | **PASS** |
