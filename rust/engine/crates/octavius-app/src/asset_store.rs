//! Project-owned native media storage (Phase 0).
//!
//! WHY THIS EXISTS
//! ---------------
//! The default ingest path writes browser `blob:`/OPFS references into
//! `details.src`, which the native resolver deliberately cannot open
//! (`octavius_media::resolve_media_source` returns `None` for `blob:` by
//! design). Removing the browser preview while media still lives in the
//! webview would therefore blacken the monitor. The fix is to make media
//! native *first*: every imported asset is copied into a project-owned
//! directory on disk, addressed by content hash, and `native_path` always
//! names a real file the Rust decoder can open.
//!
//! LAYOUT
//! ------
//! ```text
//! <base>/projects/project-<id>/assets/<hash16>.<ext>
//! ```
//! `base` is chosen by the host (the Tauri shell passes its app-data
//! directory); this crate only derives the project-scoped suffix. Filenames
//! are content-addressed, so re-importing identical bytes dedupes instead of
//! duplicating, and the original filename never reaches the filesystem
//! (it stays on the `MediaAsset.name` field, where the UI reads it).
//!
//! This module owns *storage*. Probing, hashing and reducer dispatch stay in
//! `media_ops` / `octavius-media`, which already own those decisions.

use std::fs;
use std::path::{Path, PathBuf};

/// Typed failure for project-asset storage. Every variant names the path it
/// failed on (Lock 7: never a silent black monitor, never a bare `0B` row).
#[derive(thiserror::Error, Debug)]
pub enum AssetStoreError {
    #[error("project has no usable id or name for an asset directory")]
    EmptyProjectIdentity,
    #[error("import source is not a file: {path}")]
    NotAFile { path: String },
    #[error("create directory {dir}: {error}")]
    CreateDir { dir: String, error: String },
    #[error("hash file {path}: {error}")]
    Hash { path: String, error: String },
    #[error("copy {from} to {to}: {error}")]
    Copy {
        from: String,
        to: String,
        error: String,
    },
    #[error("write file {path}: {error}")]
    Write { path: String, error: String },
}

/// An asset now owned by the project's native storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAsset {
    /// Absolute path of the stored copy — the canonical native identity.
    pub path: PathBuf,
    /// SHA-256 of the stored bytes (hex).
    pub hash: String,
    /// Exact byte size of the stored copy.
    pub size_bytes: u64,
}

/// Keep only filesystem-safe characters, capped so overlong project names
/// cannot produce absurd directory names.
fn sanitize_component(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(64)
        .collect()
}

/// Lowercase alphanumeric extension, capped; anything unusable becomes `bin`
/// (honest "we do not know", matching `mime_for_extension`'s fallback).
fn clean_extension(file_name: &str) -> String {
    Path::new(file_name)
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| {
            s.to_ascii_lowercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(8)
                .collect::<String>()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "bin".to_string())
}

/// The project's asset directory: `<base>/project-<id>/assets`.
///
/// Prefers the stable project id; falls back to the project name so an
/// unnamed-but-titled project still gets a deterministic directory. Fails
/// loudly when neither yields anything usable.
pub fn project_assets_dir(
    base_dir: &Path,
    project_id: &str,
    project_name: &str,
) -> Result<PathBuf, AssetStoreError> {
    let id = sanitize_component(project_id);
    let dir_name = if id.is_empty() {
        let name = sanitize_component(project_name);
        if name.is_empty() {
            return Err(AssetStoreError::EmptyProjectIdentity);
        }
        format!("project-{name}")
    } else {
        format!("project-{id}")
    };
    Ok(base_dir.join(dir_name).join("assets"))
}

/// Content-addressed destination for one asset, creating the directory.
/// Same bytes always land on the same path, so re-imports dedupe.
fn stored_destination(
    base_dir: &Path,
    project_id: &str,
    project_name: &str,
    file_name: &str,
    hash: &str,
) -> Result<PathBuf, AssetStoreError> {
    let dir = project_assets_dir(base_dir, project_id, project_name)?;
    fs::create_dir_all(&dir).map_err(|e| AssetStoreError::CreateDir {
        dir: dir.to_string_lossy().into_owned(),
        error: e.to_string(),
    })?;
    let stem: &str = hash.get(..16).unwrap_or(hash);
    Ok(dir.join(format!("{stem}.{}", clean_extension(file_name))))
}

fn stored_asset_of(path: &Path, hash: String) -> Result<StoredAsset, AssetStoreError> {
    let size_bytes = fs::metadata(path)
        .map(|m| m.len())
        .map_err(|e| AssetStoreError::Hash {
            path: path.to_string_lossy().into_owned(),
            error: e.to_string(),
        })?;
    Ok(StoredAsset {
        path: path.to_path_buf(),
        hash,
        size_bytes,
    })
}

/// Copy an on-disk source into project-owned storage.
///
/// The source is hashed first; when identical bytes are already stored the
/// copy is skipped and the existing path is returned (dedupe, not a second
/// file). The returned path is what `MediaAsset.native_path` must carry.
pub fn ingest_media_file(
    base_dir: &Path,
    project_id: &str,
    project_name: &str,
    source: &Path,
) -> Result<StoredAsset, AssetStoreError> {
    if !source.is_file() {
        return Err(AssetStoreError::NotAFile {
            path: source.to_string_lossy().into_owned(),
        });
    }
    let hash =
        octavius_media::media_hash::sha256_of_file(source).map_err(|e| AssetStoreError::Hash {
            path: source.to_string_lossy().into_owned(),
            error: e.to_string(),
        })?;
    let file_name = source
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("asset");
    let dest = stored_destination(base_dir, project_id, project_name, file_name, &hash)?;
    if !dest.exists() {
        fs::copy(source, &dest).map_err(|e| AssetStoreError::Copy {
            from: source.to_string_lossy().into_owned(),
            to: dest.to_string_lossy().into_owned(),
            error: e.to_string(),
        })?;
    }
    stored_asset_of(&dest, hash)
}

/// Store raw bytes (the blob/OPFS migration path) into project-owned storage.
///
/// Same content addressing as [`ingest_media_file`]: identical bytes land on
/// the identical path. `file_name` supplies only the extension + nothing else.
pub fn ingest_media_bytes(
    base_dir: &Path,
    project_id: &str,
    project_name: &str,
    file_name: &str,
    bytes: &[u8],
) -> Result<StoredAsset, AssetStoreError> {
    let mut hasher = octavius_media::media_hash::Sha256::new();
    hasher.update(bytes);
    let hash = hasher.hex_digest();
    let dest = stored_destination(base_dir, project_id, project_name, file_name, &hash)?;
    if !dest.exists() {
        fs::write(&dest, bytes).map_err(|e| AssetStoreError::Write {
            path: dest.to_string_lossy().into_owned(),
            error: e.to_string(),
        })?;
    }
    stored_asset_of(&dest, hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("octavius-asset-store-{name}"));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn project_dir_prefers_the_stable_id() {
        let dir =
            project_assets_dir(Path::new("/base"), "abc-123_X", "My Movie!").expect("dir derives");
        assert_eq!(
            dir,
            Path::new("/base").join("project-abc-123_X").join("assets")
        );
    }

    #[test]
    fn project_dir_falls_back_to_name_then_fails_loudly() {
        let dir =
            project_assets_dir(Path::new("/base"), "!!!", "My Movie!").expect("name fallback");
        assert_eq!(
            dir,
            Path::new("/base").join("project-MyMovie").join("assets")
        );
        let err = project_assets_dir(Path::new("/base"), "!!!", "???").unwrap_err();
        assert!(matches!(err, AssetStoreError::EmptyProjectIdentity));
    }

    #[test]
    fn ingest_copies_source_and_dedupes_identical_bytes() {
        let base = scratch("dedupe");
        let a = base.join("a.mp4");
        let b = base.join("b.mp4");
        std::fs::write(&a, b"same-bytes").unwrap();
        std::fs::write(&b, b"same-bytes").unwrap();

        let first = ingest_media_file(&base, "proj-1", "P", &a).expect("ingest a");
        let second = ingest_media_file(&base, "proj-1", "P", &b).expect("ingest b");
        assert_eq!(first.path, second.path, "identical bytes share one file");
        assert_eq!(first.size_bytes, 10);
        assert_eq!(first.hash.len(), 64);
        assert!(first
            .path
            .starts_with(base.join("project-proj-1").join("assets")));
        assert_eq!(first.path.extension().and_then(|s| s.to_str()), Some("mp4"));
        assert_eq!(std::fs::read(&first.path).unwrap(), b"same-bytes");
    }

    #[test]
    fn ingest_rejects_a_missing_source() {
        let base = scratch("missing");
        let err = ingest_media_file(&base, "p", "P", &base.join("nope.mp4")).unwrap_err();
        assert!(matches!(err, AssetStoreError::NotAFile { .. }));
    }

    #[test]
    fn ingest_bytes_round_trips_with_content_addressing() {
        let base = scratch("bytes");
        let bytes = b"blob-migration-payload";
        let first = ingest_media_bytes(&base, "p", "P", "clip.MP4", bytes).expect("store");
        let second = ingest_media_bytes(&base, "p", "P", "other-name.mp4", bytes).expect("store");
        assert_eq!(first.path, second.path);
        assert_eq!(
            first.path.extension().and_then(|s| s.to_str()),
            Some("mp4"),
            "extension is cleaned, original name never reaches disk"
        );
        assert_eq!(std::fs::read(&first.path).unwrap(), bytes);
    }

    #[test]
    fn unknown_extensions_fall_back_to_bin() {
        let base = scratch("ext");
        let stored = ingest_media_bytes(&base, "p", "P", "weird", b"x").expect("store");
        assert_eq!(
            stored.path.extension().and_then(|s| s.to_str()),
            Some("bin")
        );
    }
}
