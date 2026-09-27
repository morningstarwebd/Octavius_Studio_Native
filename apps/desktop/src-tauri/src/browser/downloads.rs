use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::path_policy::validate_download;

pub fn newest_download(root: &Path, filename: &str) -> Result<PathBuf, String> {
    // Exact staged-artifact match first (download event IDs map to exact
    // filenames recorded by the worker); substring/newest fallback only for
    // legacy callers that pass a bare filename hint.
    if !filename.is_empty() {
        let exact = root.join(filename);
        if exact.is_file() {
            return validate_download(root, &exact);
        }
    }
    let mut candidates = std::fs::read_dir(root)
        .map_err(|error| format!("DOWNLOAD_FAILED: {error}"))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| {
            filename.is_empty()
                || path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .is_some_and(|value| value.contains(filename))
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|value| value.modified())
            .ok()
    });
    let path = candidates.pop().ok_or("DOWNLOAD_FAILED")?;
    validate_download(root, &path)
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis() as u64)
        .unwrap_or_default()
}
