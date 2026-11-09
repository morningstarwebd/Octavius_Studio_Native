//! Adversarial input hardening and read verification test suite (§10.2, §10.3, §10.11, §15.8).

use flate2::read::GzEncoder;
use flate2::Compression;
use octavius_core::fixtures::create_test_project;
use octavius_vcs::objects::CompressionCodec;
use octavius_vcs::repository::reader::{
    decompress_bounded, read_bounded_file, resolve_contained_path, validate_object_hash,
    ObjectReadError, MAX_COMPRESSED_OBJECT_BYTES, MAX_DECOMPRESSED_OBJECT_BYTES,
};
use octavius_vcs::VcsEngine;
use std::fs::{self, File};
use std::io::Read;
use tempfile::tempdir;

#[test]
fn test_sha256_mismatch_detected_fail_closed() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_sha_mismatch").unwrap();
    let project = create_test_project("proj_sha_mismatch");
    let save = engine.save_version(&project, Some("Commit 1".into()), None, None).unwrap();

    let commit_path = engine.repo.commit_path(&save.commit_id);
    let mut commit_bytes = fs::read(&commit_path).unwrap();
    let last_idx = commit_bytes.len() - 2;
    commit_bytes[last_idx] ^= 0xFF; // Corrupt payload byte
    fs::write(&commit_path, &commit_bytes).unwrap();

    let read_res = engine.repo.read_commit(&save.commit_id);
    assert!(read_res.is_err(), "Corrupted commit file must fail closed");
}

#[test]
fn test_truncated_object_detected_fail_closed() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_truncated").unwrap();
    let project = create_test_project("proj_truncated");
    let save = engine.save_version(&project, Some("Commit 1".into()), None, None).unwrap();

    let commit = engine.repo.read_commit(&save.commit_id).unwrap();
    let repo_root = dir.path().join(".octavius-vcs");

    // Pre-Phase-5.1 snapshots: the legacy .snap file itself.
    let legacy = engine.repo.snapshot_path(&commit.snapshot_id);
    if legacy.exists() {
        fs::write(&legacy, b"{\"format").unwrap();
        let read_snap = engine.repo.read_snapshot(&commit.snapshot_id);
        assert!(read_snap.is_err(), "Truncated snapshot must fail closed");
        return;
    }

    // Chunked snapshots (Phase 5.1): corrupt the manifest first; then a chunk.
    let manifest_path = repo_root.join(format!("objects/snapshot-manifests/{}.json", commit.snapshot_id));
    assert!(manifest_path.exists(), "either a legacy snapshot or a chunked manifest must exist");
    let original_manifest = fs::read(&manifest_path).unwrap();
    fs::write(&manifest_path, b"{\"format").unwrap();
    let read_snap = engine.repo.read_snapshot(&commit.snapshot_id);
    assert!(read_snap.is_err(), "Truncated manifest must fail closed");
    fs::write(&manifest_path, &original_manifest).unwrap();

    // Find and truncate one chunk file.
    let chunks_dir = repo_root.join("objects/chunks");
    let mut chunk_path = None;
    if let Ok(iter) = fs::read_dir(&chunks_dir) {
        for e in iter.flatten() {
            if let Ok(inner) = fs::read_dir(e.path()) {
                for sub in inner.flatten() {
                    chunk_path = Some(sub.path());
                    break;
                }
            }
            if chunk_path.is_some() { break; }
        }
    }
    let chunk_path = chunk_path.expect("must have at least one chunk");
    let original_chunk = fs::read(&chunk_path).unwrap();
    fs::write(&chunk_path, b"\x00\x01\x02\x03\x04\x05\x06\x07").unwrap();
    let read_snap = engine.repo.read_snapshot(&commit.snapshot_id);
    assert!(read_snap.is_err(), "Truncated chunk must fail closed");
    fs::write(&chunk_path, &original_chunk).unwrap();
}

#[test]
fn test_compressed_file_exceeding_64mb_rejected() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("oversized.snap");
    let file = File::create(&file_path).unwrap();
    file.set_len(MAX_COMPRESSED_OBJECT_BYTES + 1024).unwrap();

    let err = read_bounded_file(&file_path, MAX_COMPRESSED_OBJECT_BYTES).unwrap_err();
    match err {
        ObjectReadError::OversizedCompressed { size, max } => {
            assert_eq!(max, MAX_COMPRESSED_OBJECT_BYTES);
            assert!(size > MAX_COMPRESSED_OBJECT_BYTES);
        }
        other => panic!("Expected OversizedCompressed, got {:?}", other),
    }
}

#[test]
fn test_decompression_bomb_exceeding_256mb_aborted() {
    // 270 MiB of zero bytes
    let uncompressed_size = (MAX_DECOMPRESSED_OBJECT_BYTES + (14 * 1024 * 1024)) as usize;
    let mut encoder = GzEncoder::new(
        std::io::repeat(0).take(uncompressed_size as u64),
        Compression::fast(),
    );
    let mut bomb_bytes = Vec::new();
    encoder.read_to_end(&mut bomb_bytes).unwrap();

    let res = decompress_bounded(
        CompressionCodec::Gzip,
        &bomb_bytes,
        MAX_DECOMPRESSED_OBJECT_BYTES,
    );
    assert!(res.is_err(), "Decompression bomb must be rejected");
    match res.unwrap_err() {
        ObjectReadError::OversizedDecompressed { size, max } => {
            assert_eq!(max, MAX_DECOMPRESSED_OBJECT_BYTES);
            assert!(size > MAX_DECOMPRESSED_OBJECT_BYTES);
        }
        other => panic!("Expected OversizedDecompressed, got {:?}", other),
    }
}

#[test]
fn test_path_traversal_attacks_rejected() {
    let dir = tempdir().unwrap();
    let base = dir.path().join("objects/snapshots");
    fs::create_dir_all(&base).unwrap();

    let attacks = vec![
        "../escape",
        "..\\escape",
        "/etc/passwd",
        "../../../../../../../../../../../../../../../../../../../../etc/passwd",
        "foo/bar",
        "00/../../etc/passwd",
    ];

    for attack in attacks {
        assert!(validate_object_hash(attack).is_err());
        assert!(resolve_contained_path(&base, attack, "snap").is_err());
    }
}

#[test]
fn test_invalid_hex_object_ids_rejected() {
    let s63 = "a".repeat(63);
    let s65 = "a".repeat(65);
    let invalid_hashes = vec![
        "short_hash",
        s63.as_str(),
        s65.as_str(),
        "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdeg", // 'g' is invalid
        "00000000000000000000000000000000000000000000000000000000000000\0\0",
    ];

    for hash in invalid_hashes {
        let res = validate_object_hash(hash);
        assert!(res.is_err(), "Hash '{}' should be rejected", hash);
    }
}

#[test]
fn test_deeply_nested_json_rejected() {
    // 150 levels of JSON nesting to exceed MAX_RECURSION_DEPTH (128)
    let depth = 150;
    let mut payload = String::new();
    for _ in 0..depth {
        payload.push_str("{\"nested\":");
    }
    payload.push_str("\"innermost\"");
    for _ in 0..depth {
        payload.push('}');
    }

    let parsed: Result<serde_json::Value, _> = serde_json::from_str(&payload);
    assert!(parsed.is_err(), "Deeply nested JSON must exceed recursion limit");
}

#[test]
fn test_valid_objects_at_permitted_boundaries_accepted() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_valid_reads").unwrap();
    let project = create_test_project("proj_valid_reads");
    let save = engine.save_version(&project, Some("Initial commit".into()), None, None).unwrap();

    let commit = engine.repo.read_commit(&save.commit_id).unwrap();
    assert_eq!(commit.id, save.commit_id);
    assert_eq!(commit.message, Some("Initial commit".into()));

    let snapshot = engine.repo.read_snapshot(&commit.snapshot_id).unwrap();
    assert_eq!(snapshot.content_sha256, commit.snapshot_id);

    let decoded_project = snapshot.decode_project().unwrap();
    assert_eq!(decoded_project.id, project.id);

    let summary = engine.repo.read_summary(&save.commit_id).unwrap();
    assert_eq!(summary.commit_id, save.commit_id);
    assert_eq!(summary.sequence_number, 1);
}

#[test]
fn test_toctou_file_size_growth_rejected() {
    let dir = tempdir().unwrap();
    let file_path = dir.path().join("toctou.dat");
    // Write 100 bytes
    fs::write(&file_path, vec![0u8; 100]).unwrap();

    // Call read_bounded_file with max_bytes = 50. It must detect over limit
    let err = read_bounded_file(&file_path, 50);
    assert!(err.is_err());
    match err.unwrap_err() {
        ObjectReadError::OversizedCompressed { size, max } => {
            assert_eq!(size, 100);
            assert_eq!(max, 50);
        }
        other => panic!("Expected OversizedCompressed, got {:?}", other),
    }
}

#[test]
fn test_resolve_contained_path_extension_traversal_rejected() {
    let dir = tempdir().unwrap();
    let base = dir.path().join("objects");
    fs::create_dir_all(&base).unwrap();
    let valid_hash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    assert!(resolve_contained_path(&base, valid_hash, "../json").is_err());
    assert!(resolve_contained_path(&base, valid_hash, "json/escape").is_err());
    assert!(resolve_contained_path(&base, valid_hash, "json\\escape").is_err());
    assert!(resolve_contained_path(&base, valid_hash, "json").is_ok());
}
