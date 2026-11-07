//! Canonical Commit & Snapshot Envelope v2 Tests (§10.2, §10.3, §C2, Task 4.1).
//!
//! Verifies:
//! - Commit ID is SHA-256 of canonical immutable commit payload bytes.
//! - Branch ID changes do NOT alter commit identity.
//! - Repository sequence number changes do NOT alter commit identity.
//! - Actual commit content changes produce distinct commit IDs.
//! - Deterministic serialization across JSON map insertion orders.
//! - Transient UI differences do not alter snapshot identity.
//! - Compression/decompression preserves canonical snapshot identity.
//! - Repository restart and reload preserves identity consistency.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::canonical::{canonicalize_project, sha256_hex, sort_json_value};
use octavius_vcs::objects::{CommitObject, CompressionCodec, SnapshotObject};
use octavius_vcs::VcsEngine;
use serde_json::{json, Value};
use tempfile::tempdir;

#[test]
fn test_commit_identity_branch_and_sequence_independence() {
    let parents = vec!["parent_commit_aaa".to_string()];
    let snapshot_id = "snap_deadbeef12345678".to_string();
    let created_at = 1700000000;
    let message = Some("Feature implementation".to_string());
    let author = Some("Lead Editor".to_string());

    // Commit 1 on branch "main" with sequence number 10
    let c1 = CommitObject::create(
        parents.clone(),
        snapshot_id.clone(),
        10,
        created_at,
        message.clone(),
        author.clone(),
        2,
        "0.2.0".to_string(),
        "main".to_string(),
    );

    // Commit 2 on branch "feature/director-cut" with sequence number 42
    let c2 = CommitObject::create(
        parents.clone(),
        snapshot_id.clone(),
        42,
        created_at,
        message.clone(),
        author.clone(),
        2,
        "0.2.0".to_string(),
        "feature/director-cut".to_string(),
    );

    // Branch ID and sequence number MUST NOT alter commit identity (§C2, R4)
    assert_eq!(
        c1.id, c2.id,
        "Commit IDs must be identical across different branches and sequence numbers"
    );
    assert!(!c1.id.is_empty());

    // Canonical payload bytes must also be identical
    let bytes1 = c1.canonical_payload_bytes().unwrap();
    let bytes2 = c2.canonical_payload_bytes().unwrap();
    assert_eq!(bytes1, bytes2);
    assert_eq!(sha256_hex(&bytes1), c1.id);
}

#[test]
fn test_actual_content_change_produces_distinct_commit_id() {
    let parents = vec!["parent_commit_aaa".to_string()];
    let snapshot_1 = "snap_1111111111111111".to_string();
    let snapshot_2 = "snap_2222222222222222".to_string();

    let c1 = CommitObject::create(
        parents.clone(),
        snapshot_1,
        1,
        1700000000,
        Some("Initial".into()),
        None,
        2,
        "0.2.0".into(),
        "main".into(),
    );

    let c2 = CommitObject::create(
        parents,
        snapshot_2,
        1,
        1700000000,
        Some("Initial".into()),
        None,
        2,
        "0.2.0".into(),
        "main".into(),
    );

    assert_ne!(
        c1.id, c2.id,
        "Different snapshots must produce distinct commit identities"
    );
}

#[test]
fn test_deterministic_serialization_and_map_order_independence() {
    // Map with keys in order A
    let mut map_a = serde_json::Map::new();
    map_a.insert("format".into(), json!("octavius.commit"));
    map_a.insert("schema_version".into(), json!(2));
    map_a.insert("parents".into(), json!(["p1"]));
    map_a.insert("snapshot_id".into(), json!("snap_123"));
    map_a.insert("created_at".into(), json!(1000));
    map_a.insert("message".into(), json!("commit msg"));
    map_a.insert("project_schema_version".into(), json!(2));
    map_a.insert("application_version".into(), json!("0.2.0"));

    // Map with keys in inverted/different order
    let mut map_b = serde_json::Map::new();
    map_b.insert("application_version".into(), json!("0.2.0"));
    map_b.insert("message".into(), json!("commit msg"));
    map_b.insert("snapshot_id".into(), json!("snap_123"));
    map_b.insert("format".into(), json!("octavius.commit"));
    map_b.insert("created_at".into(), json!(1000));
    map_b.insert("schema_version".into(), json!(2));
    map_b.insert("parents".into(), json!(["p1"]));
    map_b.insert("project_schema_version".into(), json!(2));

    let sorted_a = sort_json_value(Value::Object(map_a));
    let sorted_b = sort_json_value(Value::Object(map_b));

    let bytes_a = serde_json::to_vec(&sorted_a).unwrap();
    let bytes_b = serde_json::to_vec(&sorted_b).unwrap();

    assert_eq!(bytes_a, bytes_b, "Key insertion order must not affect canonical bytes");
    assert_eq!(sha256_hex(&bytes_a), sha256_hex(&bytes_b));
}

#[test]
fn test_transient_ui_does_not_alter_snapshot_identity() {
    let mut p1 = create_test_project("Envelope Test Project");
    p1.ui.playhead_time = 0.0;
    p1.ui.zoom = 1.0;
    p1.ui.scroll_x = 0.0;

    let mut p2 = p1.clone();
    p2.ui.playhead_time = 8452.33;
    p2.ui.zoom = 4.5;
    p2.ui.scroll_x = 1200.0;
    p2.ui.selection = vec!["clip_foo".to_string(), "clip_bar".to_string()];

    let (bytes1, hash1) = canonicalize_project(&p1).unwrap();
    let (bytes2, hash2) = canonicalize_project(&p2).unwrap();

    assert_eq!(
        hash1, hash2,
        "Transient UI playhead/zoom/scroll modifications must not alter snapshot hash"
    );
    assert_eq!(bytes1, bytes2);
}

#[test]
fn test_snapshot_compression_codec_independence() {
    let p = create_test_project("Compression Invariant Project");
    let (bytes, content_hash) = canonicalize_project(&p).unwrap();

    let snap_gzip = SnapshotObject::new_v2(&bytes, &content_hash, 2, CompressionCodec::Gzip).unwrap();
    let snap_none = SnapshotObject::new_v2(&bytes, &content_hash, 2, CompressionCodec::None).unwrap();

    // Identity is strictly the uncompressed project SHA-256 (§10.2, §10.3)
    assert_eq!(snap_gzip.content_sha256, content_hash);
    assert_eq!(snap_none.content_sha256, content_hash);
    assert_eq!(snap_gzip.content_sha256, snap_none.content_sha256);

    // Both codecs decompress to identical canonical bytes
    assert_eq!(snap_gzip.decompress_content().unwrap(), bytes);
    assert_eq!(snap_none.decompress_content().unwrap(), bytes);
}

#[test]
fn test_commit_file_stores_canonical_bytes_matching_id() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_canonical_id").unwrap();
    let p = create_test_project("Stored Commit Canonical Bytes");

    let save_res = engine.save_version(&p, Some("Testing commit storage".into()), None, None).unwrap();
    let commit_id = save_res.commit_id;

    // Direct filesystem check of stored commit file (§10.3)
    let commit_path = engine.repo.commit_path(&commit_id);
    assert!(commit_path.exists());
    let file_bytes = std::fs::read(&commit_path).unwrap();

    // In v2, SHA-256 of stored commit file bytes equals commit ID
    let file_hash = sha256_hex(&file_bytes);
    assert_eq!(
        file_hash, commit_id,
        "Stored commit file bytes must hash directly to commit ID (§10.3)"
    );

    // Reading commit parses cleanly and verifies checksum
    let loaded = engine.repo.read_commit(&commit_id).unwrap();
    assert_eq!(loaded.id, commit_id);
    assert_eq!(loaded.message.as_deref(), Some("Testing commit storage"));
}

#[test]
fn test_restart_and_reload_identity_consistency() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let p = create_test_project("Restart Reload Consistency");

    let (commit_id, snapshot_id) = {
        let engine = VcsEngine::open_or_init(repo_dir, "proj_restart_id").unwrap();
        let res = engine.save_version(&p, Some("Initial version".into()), None, None).unwrap();
        let commit = engine.repo.read_commit(&res.commit_id).unwrap();
        (res.commit_id, commit.snapshot_id)
    };

    // Reopen repository in a fresh process session
    let recovered_engine = VcsEngine::open_or_init(repo_dir, "proj_restart_id").unwrap();
    let loaded_commit = recovered_engine.repo.read_commit(&commit_id).unwrap();
    let loaded_snap = recovered_engine.repo.read_snapshot(&snapshot_id).unwrap();

    assert_eq!(loaded_commit.id, commit_id);
    assert_eq!(loaded_snap.content_sha256, snapshot_id);

    // Hydrated project matches original
    let hydrated = loaded_snap.decode_project().unwrap();
    assert_eq!(hydrated.name, "Restart Reload Consistency");
}
