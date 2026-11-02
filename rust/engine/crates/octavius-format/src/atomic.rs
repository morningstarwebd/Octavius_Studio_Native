//! Crash-safe, durable atomic file persistence.
//!
//! Adapted from FilmCraft's format crate with Windows replacement resilience,
//! retry backoff for transient locks, unique PID-counter temp paths, and safe
//! stale-temp cleanup.

#[allow(unused_imports)]
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::sleep;
use std::time::{Duration, SystemTime};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Generates a unique temporary path in the same directory as the target file
/// so the atomic rename never crosses filesystem boundaries.
pub fn temp_path(path: &Path) -> PathBuf {
    let dir = parent_dir(path);
    let stem = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project".into());
    let pid = std::process::id();
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(".{stem}.{pid}-{n}.tmp"))
}

pub fn parent_dir(path: &Path) -> PathBuf {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Atomically and durably replaces `path` with `data`.
///
/// 1. Writes data to a unique temp file in the same directory.
/// 2. Flushes file buffers via `sync_all()`.
/// 3. Closes file handle.
/// 4. Replaces target file via atomic rename (with Windows retry backoff).
/// 5. Fsyncs parent directory on POSIX (documented no-op on Windows).
/// 6. Cleans up temp file on failure.
pub fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent)?;
        }
    }

    let tmp = temp_path(path);

    let write_res = (|| -> io::Result<()> {
        {
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)?;
            f.write_all(data)?;
            f.sync_all()?;
        }

        rename_with_retry(&tmp, path)
    })();

    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }

    sync_dir(&parent_dir(path));
    Ok(())
}

/// Renames `from` over `to` with retry backoff on Windows for transient locks
/// (e.g. search indexing, anti-malware scanning).
fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    let mut backoff = Duration::from_millis(5);
    for attempt in 0..6 {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(err) => {
                #[cfg(windows)]
                {
                    // Retry on sharing violations (32) or access denied (5)
                    let raw = err.raw_os_error();
                    if (raw == Some(32) || raw == Some(5)) && attempt < 5 {
                        sleep(backoff);
                        backoff *= 2;
                        continue;
                    }
                }
                #[cfg(not(windows))]
                let _ = (attempt, &mut backoff);

                return Err(err);
            }
        }
    }
    fs::rename(from, to)
}

/// Best-effort directory fsync (persists rename on POSIX; documented no-op on Windows).
pub fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    {
        if let Ok(d) = File::open(dir) {
            let _ = d.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Safely cleans up stale temp files in `dir` matching `.{prefix}.*.tmp`
/// that are older than `max_age` and not owned by the current active process.
pub fn cleanup_stale_temp_files(dir: &Path, prefix: &str, max_age: Duration) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let current_pid = std::process::id();
    let now = SystemTime::now();
    let mut removed = 0;

    let target_prefix = format!(".{prefix}.");
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if file_name.starts_with(&target_prefix) && file_name.ends_with(".tmp") {
            // Check file age
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if let Ok(age) = now.duration_since(modified) {
                        if age < max_age {
                            // File is recent; do not delete as another writer might be active
                            continue;
                        }
                    }
                }
            }

            // Parse pid if possible
            if let Some(rest) = file_name.strip_prefix(&target_prefix) {
                if let Some(pid_str) = rest.split('-').next() {
                    if let Ok(pid) = pid_str.parse::<u32>() {
                        if pid == current_pid {
                            // Belongs to current process and was skipped above, keep it
                            continue;
                        }
                    }
                }
            }

            if fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("octavius-atomic-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn replaces_and_leaves_no_temp_files() {
        let d = test_tmpdir("replace");
        let p = d.join("test.octavius");
        atomic_write(&p, b"initial payload").unwrap();
        atomic_write(&p, b"updated payload").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"updated payload");

        let files: Vec<_> = fs::read_dir(&d)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(files.len(), 1, "{files:?}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn failed_write_preserves_original_file() {
        let d = test_tmpdir("preserve");
        let p = d.join("original.octavius");
        atomic_write(&p, b"original content").unwrap();

        // Writing over an existing non-empty directory target fails on rename
        let dir_target = d.join("locked_dir");
        fs::create_dir_all(dir_target.join("nested")).unwrap();
        assert!(atomic_write(&dir_target, b"should fail").is_err());

        assert_eq!(fs::read(&p).unwrap(), b"original content");
        let _ = fs::remove_dir_all(&d);
    }
}
