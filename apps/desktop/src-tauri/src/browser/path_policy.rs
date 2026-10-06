use std::path::{Path, PathBuf};

/// Extensions accepted for **inbound** downloads into the controlled root.
///
/// Built from the canonical media registry so a file the editor can decode is
/// also a file the browser agent can hand to the project. The old list named
/// thirteen extensions, so the agent could fetch an `.mxf`, a `.wma` or a
/// `.caf` into the controlled root and was then told `DOWNLOAD_TYPE_REJECTED`
/// — the format looked unavailable in the editor even though the pipeline could
/// have opened it.
///
/// The fence is unchanged in kind: the path must canonicalise to inside the
/// controlled root, the extension must be media the registry recognises, and the
/// file must be non-empty and under the size cap. `pdf` stays allowed because
/// downloads were already permitted to carry it.
///
/// `pub(crate)` so `upload_policy`'s tests can assert the outbound list is
/// genuinely a separate fence rather than a copy. Not public: nothing outside
/// this module should reach for the download list.
pub(crate) fn allowed_extensions() -> Vec<&'static str> {
    use std::sync::OnceLock;
    static CACHE: OnceLock<Vec<&'static str>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let mut out = ner_decoder::formats::all_extensions();
            out.push("pdf");
            out.sort_unstable();
            out
        })
        .clone()
}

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
    if !allowed_extensions().iter().any(|e| *e == extension) {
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

    /// Every media format the editor can decode must also be able to enter the
    /// project through the agent. This is the regression that motivated the
    /// registry: the old thirteen-extension list rejected most of the product's
    /// own supported formats.
    #[test]
    fn accepts_every_media_extension_the_editor_supports() {
        let root =
            std::env::temp_dir().join(format!("octavius-browser-policy-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        for ext in ner_decoder::formats::all_extensions() {
            let file = root.join(format!("clip.{ext}"));
            std::fs::write(&file, b"test").unwrap();
            assert!(
                validate_download(&root, &file).is_ok(),
                "{ext} is in the media registry and must be downloadable"
            );
            let _ = std::fs::remove_file(&file);
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn still_rejects_an_executable() {
        let root =
            std::env::temp_dir().join(format!("octavius-browser-policy-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        for ext in ["exe", "bat", "ps1", "sh", "jar", "zip", "dll", "so"] {
            let file = root.join(format!("payload.{ext}"));
            std::fs::write(&file, b"MZ").unwrap();
            assert!(
                validate_download(&root, &file).is_err(),
                "{ext} must stay rejected: the fence is still a fence"
            );
            let _ = std::fs::remove_file(&file);
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
