use std::path::{Path, PathBuf};

/// Extensions accepted for **inbound** downloads into the controlled root.
///
/// `pub(crate)` so `upload_policy`'s tests can assert the outbound list is
/// genuinely a separate fence rather than a copy. Not public: nothing outside
/// this module should reach for the download list.
pub(crate) const ALLOWED_EXTENSIONS: &[&str] = &[
    "mp4", "mov", "webm", "mkv", "mp3", "wav", "m4a", "png", "jpg", "jpeg", "webp", "gif", "pdf",
];

pub fn validate_download(root: &Path, path: &Path) -> Result<PathBuf, String> {
    let canonical_root = root
        .canonicalize()
        .map_err(|error| format!("DOWNLOAD_PATH_REJECTED: {error}"))?;
    let canonical_path = path
        .canonicalize()
        .map_err(|error| format!("DOWNLOAD_PATH_REJECTED: {error}"))?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err("DOWNLOAD_PATH_REJECTED".into());
    }
    let extension = canonical_path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !ALLOWED_EXTENSIONS.contains(&extension.as_str()) {
        return Err("DOWNLOAD_TYPE_REJECTED".into());
    }
    let size = std::fs::metadata(&canonical_path)
        .map_err(|error| error.to_string())?
        .len();
    if size == 0 || size > 2 * 1024 * 1024 * 1024 {
        return Err("DOWNLOAD_TOO_LARGE".into());
    }
    Ok(canonical_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_files_outside_the_controlled_root() {
        let root =
            std::env::temp_dir().join(format!("octavius-browser-policy-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let outside =
            std::env::temp_dir().join(format!("octavius-outside-{}.mp4", uuid::Uuid::new_v4()));
        std::fs::write(&outside, b"not media").unwrap();
        assert!(validate_download(&root, &outside).is_err());
        let _ = std::fs::remove_file(outside);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn accepts_a_controlled_supported_file() {
        let root =
            std::env::temp_dir().join(format!("octavius-browser-policy-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("clip.mp4");
        std::fs::write(&file, b"test").unwrap();
        assert_eq!(
            validate_download(&root, &file).unwrap(),
            file.canonicalize().unwrap()
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
