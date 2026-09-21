//! Native asset staging: paths in, content-addressed registry out.
//!
//! Replaces the HTTP `/import` multipart endpoint (`http_server.rs`). Large
//! media must never cross IPC as `&[u8]`; callers hand over a source [`Path`],
//! staging hashes incrementally (8 KiB chunks) and hard-links-or-copies into
//! the assets dir. The returned [`StagedAsset::id`] is the boundary-safe
//! `runtime://sha256:{hash}` string the existing resolver
//! (`octavius-media::source::resolve_media_source`) already understands.

use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::error::AssetError;

/// A staged asset: content hash plus its canonical location.
#[derive(Debug, Clone)]
pub struct StagedAsset {
    /// Boundary identifier, `runtime://sha256:{hex}`. Minted here, resolved
    /// by the shared `resolve_media_source`; never stored inside the engine.
    pub id: String,
    /// Hex digest alone (for manifest embedding).
    pub hash: String,
    /// Canonical staged path under the assets dir.
    pub path: PathBuf,
    /// Original file size in bytes.
    pub size_bytes: u64,
}

/// Hash `source` incrementally without loading it into memory.
pub fn hash_file(source: &Path) -> Result<(String, u64), AssetError> {
    let mut file = std::fs::File::open(source)
        .map_err(|_| AssetError::MissingSource(source.to_string_lossy().into_owned()))?;
    let mut hasher = Sha256::new();
    let mut size_bytes = 0u64;
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf).map_err(|e| AssetError::Stage {
            path: source.to_string_lossy().into_owned(),
            reason: e.to_string(),
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        size_bytes += n as u64;
    }
    Ok((hex::encode(hasher.finalize()), size_bytes))
}

/// Stage `source` into `assets_dir`, keyed by content hash.
///
/// Idempotent: a previous stage of identical content short-circuits before
/// any copy. Prefers hard-link, falls back to copy (cross-device safe).
pub fn stage_path(source: &Path, assets_dir: &Path) -> Result<StagedAsset, AssetError> {
    if !source.is_file() {
        return Err(AssetError::MissingSource(
            source.to_string_lossy().into_owned(),
        ));
    }
    let (hash, size_bytes) = hash_file(source)?;
    std::fs::create_dir_all(assets_dir).map_err(|e| AssetError::Stage {
        path: assets_dir.to_string_lossy().into_owned(),
        reason: e.to_string(),
    })?;

    let extension = source
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();
    let dest = assets_dir.join(format!("{hash}{extension}"));
    if !dest.is_file() {
        if std::fs::hard_link(source, &dest).is_err() {
            std::fs::copy(source, &dest).map_err(|e| AssetError::Stage {
                path: source.to_string_lossy().into_owned(),
                reason: e.to_string(),
            })?;
        }
    }
    Ok(StagedAsset {
        id: format!("runtime://sha256:{hash}"),
        hash,
        path: dest,
        size_bytes,
    })
}

/// True when `src` is a staged-asset reference minted by [`stage_path`].
pub fn is_staged_id(src: &str) -> bool {
    src.starts_with("runtime://sha256:")
        && src.len() == "runtime://sha256:".len() + 64
        && src["runtime://sha256:".len()..]
            .chars()
            .all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_is_idempotent_and_content_addressed() {
        let dir = std::env::temp_dir().join("ner-stage-test");
        let _ = std::fs::create_dir_all(&dir);
        let src = dir.join("probe.bin");
        std::fs::write(&src, vec![7u8; 1024]).unwrap();
        let assets = dir.join("assets");
        let first = stage_path(&src, &assets).unwrap();
        let second = stage_path(&src, &assets).unwrap();
        assert_eq!(first.id, second.id);
        assert!(is_staged_id(&first.id));
        assert!(first.path.is_file());
    }

    #[test]
    fn missing_source_errors_loudly() {
        let dir = std::env::temp_dir().join("ner-stage-test-missing");
        let err = stage_path(Path::new("/definitely/not/here.mp4"), &dir).unwrap_err();
        assert!(matches!(err, AssetError::MissingSource(_)));
    }
}
