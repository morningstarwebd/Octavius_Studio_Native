//! OS-level exclusive repository lock (§10.6, §10.8).
//!
//! OS lock is the sole authority across processes.
//! Timestamp-based stale-lock breaking is prohibited.

use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const REPO_LOCK_FILE: &str = "lock";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockDiagnostic {
    pub pid: u32,
    pub started_at_ms: i64,
    pub operation: String,
}

pub struct RepoLock {
    _file: File,
    pub path: PathBuf,
}

impl RepoLock {
    /// Attempts to acquire an OS-level exclusive lock on `.octavius-vcs/lock`.
    pub fn acquire(repo_root: &Path, operation: &str) -> io::Result<Self> {
        let lock_path = repo_root.join(REPO_LOCK_FILE);
        if let Some(parent) = lock_path.parent() {
            fs::create_dir_all(parent)?;
        }

        #[cfg(windows)]
        let file = {
            use std::os::windows::fs::OpenOptionsExt;
            match OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .share_mode(0)
                .open(&lock_path)
            {
                Ok(f) => f,
                Err(e) if e.raw_os_error() == Some(32) || e.kind() == io::ErrorKind::PermissionDenied => {
                    return Err(io::Error::new(
                        io::ErrorKind::WouldBlock,
                        format!("RepositoryLocked: lock file {:?} is held by another process", lock_path),
                    ));
                }
                Err(e) => return Err(e),
            }
        };

        #[cfg(not(windows))]
        let file = {
            use std::os::unix::io::AsRawFd;
            let f = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&lock_path)?;
            let fd = f.as_raw_fd();
            let res = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
            if res != 0 {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    format!("RepositoryLocked: lock file {:?} is held by another process", lock_path),
                ));
            }
            f
        };

        let mut lock = Self {
            _file: file,
            path: lock_path,
        };

        // Write diagnostic record
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let diag = LockDiagnostic {
            pid: std::process::id(),
            started_at_ms: now_ms,
            operation: operation.to_string(),
        };
        if let Ok(bytes) = serde_json::to_vec_pretty(&diag) {
            let _ = lock._file.set_len(0);
            let _ = lock._file.write_all(&bytes);
            let _ = lock._file.sync_data();
        }

        Ok(lock)
    }
}
