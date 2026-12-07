//! Crash-recovery journal and session lifecycle management.
//!
//! Uses OS-level file locking for crash detection, avoiding fragile PID polling.
//! Implements a trailing debounce with a maximum-wait limit to prevent starvation
//! during continuous editing sessions.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const SNAPSHOT_FILE: &str = "snapshot.octavius";
pub const SESSION_META_FILE: &str = "session.json";
pub const LOCK_FILE: &str = "session.lock";

/// Metadata stored in `<session>/session.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMeta {
    pub session_id: String,
    pub pid: u32,
    pub started_unix_ms: i64,
    pub updated_unix_ms: i64,
    pub revision: u64,
    pub project_id: String,
    pub project_name: String,
    pub project_path: Option<String>,
    pub clean_exit: bool,
}

/// A candidate snapshot available for recovery on startup.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryCandidate {
    pub session_id: String,
    pub path: String,
    pub project_id: String,
    pub project_name: String,
    pub project_path: Option<String>,
    pub updated_unix_ms: i64,
    pub revision: u64,
}

/// OS-level session lock handle. When held, other processes and scanners
/// detect this session as active. When dropped (or on process crash),
/// the OS automatically releases the handle.
pub struct SessionLock {
    _file: File,
    pub lock_path: PathBuf,
}

impl SessionLock {
    /// Attempts to acquire an OS-level exclusive lock on `path`.
    pub fn try_acquire(path: &Path) -> io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // share_mode(0) requests exclusive lock without sharing
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .share_mode(0)
                .open(path)?;
            Ok(Self {
                _file: file,
                lock_path: path.to_path_buf(),
            })
        }

        #[cfg(not(windows))]
        {
            use std::os::unix::io::AsRawFd;
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(path)?;
            let fd = file.as_raw_fd();
            let res = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
            if res != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                _file: file,
                lock_path: path.to_path_buf(),
            })
        }
    }

    /// Checks if a lock file can be acquired without maintaining the hold.
    /// Returns `true` if free/stale (owner dead), `false` if currently held by a live session.
    pub fn is_stale(path: &Path) -> bool {
        if !path.exists() {
            return true;
        }

        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            match OpenOptions::new()
                .read(true)
                .write(true)
                .share_mode(0)
                .open(path)
            {
                Ok(_) => true,
                Err(err) => {
                    // os error 32: ERROR_SHARING_VIOLATION
                    !(err.raw_os_error() == Some(32) || err.kind() == io::ErrorKind::PermissionDenied)
                }
            }
        }

        #[cfg(not(windows))]
        {
            use std::os::unix::io::AsRawFd;
            let Ok(file) = OpenOptions::new().read(true).write(true).open(path) else {
                return true;
            };
            let fd = file.as_raw_fd();
            let res = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) };
            if res == 0 {
                unsafe { libc::flock(fd, libc::LOCK_UN) };
                true
            } else {
                false
            }
        }
    }
}

/// Recovery root directory under the system data/cache directory.
pub fn recovery_root(base_dir: &Path) -> PathBuf {
    base_dir.join("Recovery")
}

/// Active crash recovery session.
pub struct RecoverySession {
    pub session_id: String,
    pub session_dir: PathBuf,
    pub lock: SessionLock,
    pub meta: SessionMeta,
    dirty_since: Option<Instant>,
    last_snapshot_at: Instant,
    active: Arc<AtomicBool>,
}

impl RecoverySession {
    /// Initializes a new recovery session with an exclusive OS lock.
    pub fn start(
        base_dir: &Path,
        project_id: &str,
        project_name: &str,
        project_path: Option<&str>,
        initial_revision: u64,
    ) -> io::Result<Self> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let pid = std::process::id();
        let session_id = format!("{now}-{pid}");
        let session_dir = recovery_root(base_dir).join(&session_id);
        fs::create_dir_all(&session_dir)?;

        let lock_path = session_dir.join(LOCK_FILE);
        let lock = SessionLock::try_acquire(&lock_path)?;

        let meta = SessionMeta {
            session_id: session_id.clone(),
            pid,
            started_unix_ms: now,
            updated_unix_ms: now,
            revision: initial_revision,
            project_id: project_id.to_string(),
            project_name: project_name.to_string(),
            project_path: project_path.map(|s| s.to_string()),
            clean_exit: false,
        };

        let meta_bytes = serde_json::to_vec_pretty(&meta)?;
        crate::atomic_write(&session_dir.join(SESSION_META_FILE), &meta_bytes)?;

        Ok(Self {
            session_id,
            session_dir,
            lock,
            meta,
            dirty_since: None,
            last_snapshot_at: Instant::now(),
            active: Arc::new(AtomicBool::new(true)),
        })
    }

    /// Marks the project dirty at the given revision.
    pub fn mark_dirty(&mut self, revision: u64) {
        if self.dirty_since.is_none() {
            self.dirty_since = Some(Instant::now());
        }
        self.meta.revision = revision;
    }

    /// Checks if a snapshot should be written according to trailing debounce
    /// and the max-wait limit.
    pub fn should_snapshot(&self, debounce: Duration, max_wait: Duration) -> bool {
        if let Some(dirty_at) = self.dirty_since {
            let elapsed_since_dirty = dirty_at.elapsed();
            let elapsed_since_last = self.last_snapshot_at.elapsed();

            // Condition 1: Max-wait exceeded since first dirty change
            if elapsed_since_dirty >= max_wait {
                return true;
            }

            // Condition 2: Debounce period elapsed since last change
            if elapsed_since_last >= debounce {
                return true;
            }
        }
        false
    }

    /// Writes a recovery snapshot payload.
    pub fn save_snapshot(&mut self, payload: &[u8]) -> io::Result<()> {
        let snapshot_path = self.session_dir.join(SNAPSHOT_FILE);
        crate::atomic_write(&snapshot_path, payload)?;

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        self.meta.updated_unix_ms = now_ms;

        let meta_bytes = serde_json::to_vec_pretty(&self.meta)?;
        crate::atomic_write(&self.session_dir.join(SESSION_META_FILE), &meta_bytes)?;

        self.dirty_since = None;
        self.last_snapshot_at = Instant::now();
        Ok(())
    }

    /// Marks the session clean (e.g. after a permanent save or file open).
    pub fn mark_clean(&mut self, saved_revision: u64) -> io::Result<()> {
        self.dirty_since = None;
        self.meta.revision = saved_revision;

        // Optionally remove old recovery snapshot file since state is saved
        let snapshot_path = self.session_dir.join(SNAPSHOT_FILE);
        if snapshot_path.exists() {
            let _ = fs::remove_file(snapshot_path);
        }

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        self.meta.updated_unix_ms = now_ms;
        let meta_bytes = serde_json::to_vec_pretty(&self.meta)?;
        crate::atomic_write(&self.session_dir.join(SESSION_META_FILE), &meta_bytes)?;
        Ok(())
    }

    /// Performs graceful shutdown cleanup: marks clean_exit and removes session directory.
    pub fn shutdown(mut self) -> io::Result<()> {
        self.active.store(false, Ordering::Relaxed);
        self.meta.clean_exit = true;
        // Release the session directory cleanly
        let _ = fs::remove_dir_all(&self.session_dir);
        Ok(())
    }
}

/// Scans `<base_dir>/Recovery/` for recovery candidates from previous crashed sessions.
/// Active sessions (holding their OS lock) are completely skipped.
pub fn scan_recovery_candidates(
    base_dir: &Path,
    active_session_id: Option<&str>,
) -> Vec<RecoveryCandidate> {
    let root = recovery_root(base_dir);
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };

    let mut candidates = Vec::new();

    for entry in entries.filter_map(|e| e.ok()) {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }

        let id = entry.file_name().to_string_lossy().into_owned();
        if Some(id.as_str()) == active_session_id {
            continue;
        }

        let lock_path = dir.join(LOCK_FILE);
        if !SessionLock::is_stale(&lock_path) {
            // Live session running in another window/process, do not disturb
            continue;
        }

        let meta_path = dir.join(SESSION_META_FILE);
        let snapshot_path = dir.join(SNAPSHOT_FILE);

        if snapshot_path.is_file() && meta_path.is_file() {
            if let Ok(meta_bytes) = fs::read(&meta_path) {
                if let Ok(meta) = serde_json::from_slice::<SessionMeta>(&meta_bytes) {
                    if !meta.clean_exit {
                        candidates.push(RecoveryCandidate {
                            session_id: id,
                            path: snapshot_path.to_string_lossy().into_owned(),
                            project_id: meta.project_id,
                            project_name: meta.project_name,
                            project_path: meta.project_path,
                            updated_unix_ms: meta.updated_unix_ms,
                            revision: meta.revision,
                        });
                        continue;
                    }
                }
            }
        }

        // Only a genuinely empty session directory is safe to remove. A scan
        // must never destroy recoverable bytes: unreadable metadata and a
        // `clean_exit` flag are not evidence that the snapshot is disposable.
        if !snapshot_path.exists() && !meta_path.exists() {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    // Sort newest first
    candidates.sort_by_key(|b| std::cmp::Reverse(b.updated_unix_ms));
    candidates
}

/// A recovery session id is exactly one directory name under
/// `<base_dir>/Recovery`. Persisted ids are untrusted input; this is the
/// library boundary, not the desktop caller.
fn validate_session_id(session_id: &str) -> io::Result<()> {
    let invalid = session_id.is_empty()
        || session_id.len() > 255
        || session_id == "."
        || session_id == ".."
        || session_id.contains('/')
        || session_id.contains('\\')
        || session_id.contains(':')
        || session_id.chars().any(|c| c.is_control());
    if invalid {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Invalid recovery session id {session_id:?}: must be one safe path component"),
        ));
    }
    Ok(())
}

/// Discards a recovered or rejected recovery candidate directory.
pub fn discard_candidate(base_dir: &Path, session_id: &str) -> io::Result<()> {
    validate_session_id(session_id)?;
    let root = recovery_root(base_dir);
    let dir = root.join(session_id);
    if dir.exists() {
        // Defense in depth: even a valid-looking id must resolve inside the
        // recovery root. A pre-existing symlink must never redirect a delete.
        let canonical_root = root.canonicalize()?;
        let canonical_dir = dir.canonicalize()?;
        if !canonical_dir.starts_with(&canonical_root) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Recovery candidate {dir:?} escapes recovery root {root:?}"),
            ));
        }
        fs::remove_dir_all(&canonical_dir)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_lock_lifecycle() {
        let temp_dir = std::env::temp_dir().join(format!("octavius-lock-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let lock_path = temp_dir.join("test.lock");

        assert!(SessionLock::is_stale(&lock_path));

        let lock = SessionLock::try_acquire(&lock_path).unwrap();
        // While held, lock must not be stale
        assert!(!SessionLock::is_stale(&lock_path));

        drop(lock);
        // After drop, lock is stale/free
        assert!(SessionLock::is_stale(&lock_path));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn recovery_debounce_and_max_wait() {
        let temp_dir = std::env::temp_dir().join(format!("octavius-recovery-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);

        let mut session = RecoverySession::start(&temp_dir, "proj-1", "Test Project", None, 1).unwrap();
        assert!(!session.should_snapshot(Duration::from_millis(100), Duration::from_millis(500)));

        session.mark_dirty(2);
        assert!(!session.should_snapshot(Duration::from_millis(200), Duration::from_millis(1000)));

        std::thread::sleep(Duration::from_millis(250));
        assert!(session.should_snapshot(Duration::from_millis(200), Duration::from_millis(1000)));

        session.save_snapshot(b"{\"test\":true}").unwrap();
        assert!(!session.should_snapshot(Duration::from_millis(200), Duration::from_millis(1000)));

        let _ = session.shutdown();
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn scan_and_discard_candidates_test() {
        let temp_dir = std::env::temp_dir().join(format!("octavius-scan-discard-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);

        // Simulate crashed session 1
        let mut session = RecoverySession::start(&temp_dir, "proj-1", "Crashed Proj", None, 15).unwrap();
        session.save_snapshot(b"{\"project\":\"data\"}").unwrap();
        let session_id = session.session_id.clone();
        let session_dir = session.session_dir.clone();

        // Simulate crash: drop lock without calling shutdown()
        drop(session.lock);

        // Active session scanning from another process:
        let candidates = scan_recovery_candidates(&temp_dir, None);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].session_id, session_id);
        assert_eq!(candidates[0].revision, 15);
        assert_eq!(candidates[0].project_name, "Crashed Proj");

        // Discard candidate
        discard_candidate(&temp_dir, &session_id).unwrap();
        assert!(!session_dir.exists());

        // Subsequent scan must be empty
        let candidates_after = scan_recovery_candidates(&temp_dir, None);
        assert_eq!(candidates_after.len(), 0);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
