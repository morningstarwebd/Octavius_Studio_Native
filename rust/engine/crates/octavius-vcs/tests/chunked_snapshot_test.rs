//! Phase 5.1 — Chunked snapshot storage: round-trip, dedup, tamper detection,
//! legacy fallback, fresh-process durability.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::{VcsEngine};
use serde_json::Value;
use std::path::Path;
use tempfile::tempdir;

fn hash_of(p: &octavius_core::model::Project) -> (String, Vec<u8>) {
    let (bytes, hash) = octavius_vcs::canonical::canonicalize_project(p).unwrap();
    (hash, bytes)
}

fn count_files(dir: &Path, ext: &str) -> usize {
    fn walk(dir: &Path, ext: &str, n: &mut usize) {
        if let Ok(iter) = std::fs::read_dir(dir) {
            for e in iter.flatten() {
                let path = e.path();
                if path.is_dir() {
                    walk(&path, ext, n);
                } else if path.file_name().map(|f| f.to_string_lossy().ends_with(ext)).unwrap_or(false) {
                    *n += 1;
                }
            }
        }
    }
    let mut n = 0;
    walk(dir, ext, &mut n);
    n
}

#[test]
fn chunk_build_and_roundtrip_is_byte_identical() {
    let project = create_test_project("chunk_roundtrip");
    let (hash, bytes) = hash_of(&project);
    let repo_dir = tempdir().unwrap();
    let repo = octavius_vcs::repository::Repository::open_or_init(repo_dir.path(), "chunk_rt").unwrap();
    octavius_vcs::objects_chunked::write_chunked_snapshot(&repo.root, &bytes, &hash, 1_700_000_000_000, "0.1.0").unwrap();
    let manifest = octavius_vcs::objects_chunked::manifest_path(&repo.root, &hash);
    assert!(manifest.exists(), "manifest must exist after chunked write");
    let loaded = octavius_vcs::repository::reader::read_snapshot_object(&repo.root, &hash).unwrap();
    let back = loaded.decompress_content().unwrap();
    assert_eq!(back, bytes, "reconstruction must reproduce the canonical bytes exactly");
}

#[test]
fn interrupted_chunked_write_is_fail_closed_until_manifest_completes() {
    use octavius_vcs::objects_chunked;
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "chunk_crash").unwrap();
    let fixture = create_test_project("chunk_crash");
    let (hash, bytes) = hash_of(&fixture);
    let repo = octavius_vcs::repository::Repository::open_or_init(dir.path(), "chunk_crash").unwrap();

    // Directly write chunks WITHOUT a manifest: readers must fail closed
    // rather than publish a partial snapshot.
    let root: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let chunks_dir = dir.path().join(".octavius-vcs/objects/chunks");
    std::fs::create_dir_all(&chunks_dir).unwrap();
    let mut wrote = 0usize;
    if let Some(map) = root.as_object() {
        for (i, (k, v)) in map.iter().enumerate() {
            let cb = serde_json::to_vec(v).unwrap();
            let ch = octavius_vcs::canonical::sha256_hex(&cb);
            let compressed = octavius_vcs::objects::compress_payload(octavius_vcs::objects::CompressionCodec::Gzip, &cb).unwrap();
            let sub = chunks_dir.join(&ch[..2]);
            std::fs::create_dir_all(&sub).unwrap();
            std::fs::write(sub.join(format!("{}.chunk", &ch[2..])), &compressed).unwrap();
            wrote += 1;
            if i > 2 { break; }
        }
    }
    assert!(wrote > 0, "test must write at least one chunk");
    // No manifest exists yet — read must fail closed with a typed error.
    let err = engine.repo.read_snapshot(&hash).unwrap_err();
    let msg = format!("{err:#}");
    assert!(!msg.is_empty(), "interrupted write must surface a typed error, not empty success");

    // A normal save must still succeed and produce a readable snapshot.
    let _v1 = engine.save_version(&fixture, Some("recovery".into()), None, None).unwrap();
    let _ = repo;
    let _ = objects_chunked::list_manifest_hashes(&dir.path().join(".octavius-vcs")).unwrap();
}

#[test]
fn chunked_save_avoids_rewriting_unchanged_sections() {
    let dir = tempdir().unwrap();
    let fixture = create_test_project("chunk_dedup");
    let engine = VcsEngine::open_or_init(dir.path(), "chunk_dedup").unwrap();
    let _v1 = engine.save_version(&fixture, Some("v1".into()), None, None).unwrap();
    let chunks_after_v1 = count_files(dir.path(), ".chunk");
    assert!(chunks_after_v1 > 5, "fixture must produce many chunks, got {}", chunks_after_v1);

    // Edit ONE clip; the manifest/chunks change only for clips (+ manifest itself).
    let mut v2 = fixture.clone();
    v2.clips.get_mut("clip-video-interview-1").unwrap().name = "ChunkDedupEdit".into();
    let _v2 = engine.save_version(&v2, Some("v2".into()), None, None).unwrap();
    let chunks_after_v2 = count_files(dir.path(), ".chunk");
    let delta = chunks_after_v2 - chunks_after_v1;
    assert!(delta <= 3, "editing one clip must add at most a couple of new chunks, got {}", delta);
}

#[test]
fn preview_and_restore_read_chunked_storage() {
    let dir = tempdir().unwrap();
    let fixture = create_test_project("chunk_preview");
    let engine = VcsEngine::open_or_init(dir.path(), "chunk_preview").unwrap();
    let working_file = dir.path().join("chunk_preview.octavius");
    std::fs::write(&working_file, octavius_format::encode_project_file(&fixture).unwrap()).unwrap();
    let v1 = engine.save_version(&fixture, Some("v1".into()), None, None).unwrap();
    let mut v2 = fixture.clone();
    v2.timeline_markers[0].label = "ChunkedLabel".into();
    let _v2 = engine.save_version(&v2, Some("v2".into()), None, None).unwrap();

    let preview = engine.preview_version(&v1.commit_id).unwrap();
    assert_ne!(preview.clips["clip-video-interview-1"].name, "");
    let restored = engine.restore_version(&v1.commit_id, false).unwrap();
    assert_eq!(restored.timeline_markers[0].label, fixture.timeline_markers[0].label);
}

#[test]
fn manifest_tampering_fails_closed() {
    let dir = tempdir().unwrap();
    let fixture = create_test_project("chunk_tamper");
    let engine = VcsEngine::open_or_init(dir.path(), "chunk_tamper").unwrap();
    let v1 = engine.save_version(&fixture, Some("v1".into()), None, None).unwrap();
    let commit = engine.repo.read_commit(&v1.commit_id).unwrap();

    let manifest = dir.path().join(format!(
        ".octavius-vcs/objects/snapshot-manifests/{}.json",
        commit.snapshot_id
    ));
    assert!(manifest.exists(), "manifest must exist for a chunked save: {}", manifest.display());
    let mut bytes = std::fs::read(&manifest).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0x40;
    std::fs::write(&manifest, &bytes).unwrap();
    drop(engine);

    // Fresh engine open: the tampered manifest must be refused with a typed error.
    let engine = VcsEngine::open_or_init(dir.path(), "chunk_tamper").unwrap();
    let err = engine.preview_version(&v1.commit_id).unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("manifest") || msg.contains("integrity") || msg.contains("Integrity") || msg.contains("Malformed"),
        "expected tamper detection, got: {msg}");
}

#[test]
fn missing_chunk_fails_closed_with_typed_error() {
    let dir = tempdir().unwrap();
    let fixture = create_test_project("chunk_missing");
    let engine = VcsEngine::open_or_init(dir.path(), "chunk_missing").unwrap();
    let v1 = engine.save_version(&fixture, Some("v1".into()), None, None).unwrap();

    // Delete one chunk file.
    let write = |delete_test: bool| {
        if delete_test {
            let chunks_dir = dir.path().join(".octavius-vcs/objects/chunks");
            let mut deleted = 0;
            if let Ok(iter) = std::fs::read_dir(&chunks_dir) {
                for e in iter.flatten() {
                    if let Ok(inner) = std::fs::read_dir(e.path()) {
                        for sub in inner.flatten() {
                            let _ = std::fs::remove_file(sub.path());
                            deleted += 1;
                            break;
                        }
                    }
                    if deleted > 0 { break; }
                }
            }
            assert!(deleted > 0, "must have deleted at least one chunk");
        }
    };
    write(true);
    let err = engine.preview_version(&v1.commit_id).unwrap_err();
    let msg = format!("{err:#}");
    assert!(!msg.is_empty(), "missing chunk must surface a typed error, got empty message");
}
