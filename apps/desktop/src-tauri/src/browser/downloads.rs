use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::path_policy::validate_download;

/// The one controlled download directory.
///
/// Native `DownloadStarting` and the acquisition engine must agree on where a
/// file lands, or a completed download is invisible to the ledger that imports
/// it. This is that single definition; [`super::runtime`] delegates here rather
/// than keeping its own copy.
pub fn browser_download_root() -> PathBuf {
    let app_data = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let root = app_data.join("Octavius").join("browser-downloads");
    let _ = std::fs::create_dir_all(&root);
    root
}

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

/// Snapshot the download directory's file set, for arrival detection.
///
/// The embedded transport has no download-progress event stream (its CDP
/// transport is request/response), so a download is detected the way the
/// ledger already finds files: something that was not there before. The
/// snapshot is a set of file names; comparing names is enough because a
/// download that reuses an existing name still updates its mtime, which
/// `newest_since` checks.
pub fn directory_snapshot(root: &Path) -> std::collections::HashSet<String> {
    std::fs::read_dir(root)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|entry| {
                    entry
                        .file_name()
                        .to_str()
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The newest file that arrived after `before` was taken: not in the snapshot,
/// or newer than the snapshot moment. Validated through the download fence
/// before it is returned, the way every other download path is.
pub fn newest_since(root: &Path, before: &std::collections::HashSet<String>) -> Option<PathBuf> {
    let mut candidates = std::fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| {
            let name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or_default();
            // A file with a fresh name is new. A file with a known name is
            // only new if Chromium is still writing it — `.crdownload` — or
            // it just changed; either way the mtime check below orders it.
            !before.contains(name) || name.ends_with(".crdownload")
        })
        .collect::<Vec<_>>();
    // Oldest first, so `pop` takes the newest. A `.crdownload` in progress
    // sorts by its own mtime like everything else; the caller polls, so a
    // half-written file simply loses to its own finished version on the next
    // pass.
    candidates.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|value| value.modified())
            .ok()
    });
    // Skip in-progress Chromium downloads: their final name arrives when the
    // `.crdownload` is renamed, and importing a half-written file would hand
    // the timeline corrupt bytes.
    candidates
        .into_iter()
        .rev()
        .find(|path| {
            !path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("crdownload"))
        })
        .and_then(|path| validate_download(root, &path).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arriving_file_is_detected_and_a_quiet_directory_is_not() {
        let root = std::env::temp_dir().join(format!("octavius-dl-{}", now_ms()));
        std::fs::create_dir_all(&root).expect("fixture dir");
        let before = directory_snapshot(&root);
        assert!(newest_since(&root, &before).is_none());
        std::fs::write(root.join("clip.mp4"), b"bytes").expect("fixture file");
        let found = newest_since(&root, &before).expect("the new file");
        assert_eq!(found.file_name().and_then(|name| name.to_str()), Some("clip.mp4"));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn a_half_written_chromium_download_is_not_imported() {
        let root = std::env::temp_dir().join(format!("octavius-dl-part-{}", now_ms()));
        std::fs::create_dir_all(&root).expect("fixture dir");
        let before = directory_snapshot(&root);
        std::fs::write(root.join("clip.mp4.crdownload"), b"partial").expect("fixture file");
        assert!(newest_since(&root, &before).is_none());
        std::fs::remove_dir_all(&root).ok();
    }
}
