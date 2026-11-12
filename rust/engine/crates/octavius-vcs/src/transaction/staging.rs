//! Staging object and atomic working-file swap protocol (§10.8).
//!
//! Staging path: `.octavius-vcs/tmp/txn/<txn_id>/project.json`.
//! Working temp: `.<working-file-name>.tmp.<txn_id>` in the project file's directory.

use crate::canonical::sha256_hex;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// Test-only fault injection for the Windows working-file swap protocol (M-3).
///
/// Crate-internal, compiled ONLY under `cfg(test)`. Ordinary library builds,
/// release builds and downstream dependents see no fault-injection API at all.
/// Each armed plan is OWNED by the calling thread and by the exact operation it
/// was armed for: [`swap_fault_take`] consumes bits from the calling thread's
/// `SWAP_FAULTS` slot (never any other thread's, never a process-global), the
/// RAII guard disarms on scope exit, and an unarmed slot makes every check a
/// no-op. No environment variables or external input can arm a fault.
#[cfg(test)]
mod fault_injection {
    use std::cell::RefCell;

    /// Single-shot fault plan attached to the armed operation on this thread.
    #[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
    pub(crate) struct SwapFaults {
        pub(crate) temp_rename_fail: bool,
        pub(crate) restore_fail: bool,
        pub(crate) restore_corrupt: bool,
    }

    /// Identity of a single-shot fault consumed by the matching call site.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(crate) enum SwapFault {
        TempRenameFail,
        RestoreFail,
        RestoreCorrupt,
    }

    thread_local! {
        static SWAP_FAULTS: RefCell<Option<SwapFaults>> = const { RefCell::new(None) };
    }

    /// RAII guard arming exactly one operation's fault plan on the calling thread.
    /// Disarmed on drop; unwind-safe (the slot is always cleared).
    pub(crate) struct SwapFaultGuard(());

    impl SwapFaultGuard {
        pub(crate) fn arm(faults: SwapFaults) -> Self {
            SWAP_FAULTS.with(|cell| *cell.borrow_mut() = Some(faults));
            Self(())
        }
    }

    impl Drop for SwapFaultGuard {
        fn drop(&mut self) {
            SWAP_FAULTS.with(|cell| *cell.borrow_mut() = None);
        }
    }

    /// Consume one fault from the CALLING thread's armed plan. Returns true iff
    /// the armed plan contained that fault (single-shot — it self-clears).
    pub(crate) fn swap_fault_take(fault: SwapFault) -> bool {
        SWAP_FAULTS.with(|cell| match *cell.borrow_mut() {
            Some(ref mut plan) => {
                let bit = match fault {
                    SwapFault::TempRenameFail => &mut plan.temp_rename_fail,
                    SwapFault::RestoreFail => &mut plan.restore_fail,
                    SwapFault::RestoreCorrupt => &mut plan.restore_corrupt,
                };
                std::mem::take(bit)
            }
            None => false,
        })
    }

    /// Unconsumed single-shot bits on the calling thread (witness diagnostics).
    pub(crate) fn swap_fault_snapshot() -> Option<SwapFaults> {
        SWAP_FAULTS.with(|cell| *cell.borrow())
    }
}

#[cfg(test)]
pub(crate) use fault_injection::{
    swap_fault_snapshot, swap_fault_take, SwapFault, SwapFaultGuard, SwapFaults,
};

pub struct StagingManager;

impl StagingManager {
    /// Repository-relative staging object path.
    pub fn staging_ref(txn_id: &str) -> String {
        format!(".octavius-vcs/tmp/txn/{txn_id}/project.json")
    }

    /// Full absolute path to the BEFORE-image staging file for a transaction.
    /// Persisted at begin time so compensation can restore the exact pre-operation
    /// working bytes even if the process dies mid-compensation.
    pub fn before_staging_file_path(repo_root: &Path, txn_id: &str) -> PathBuf {
        repo_root
            .join("tmp")
            .join("txn")
            .join(txn_id)
            .join("project.before.bin")
    }

    /// Writes the BEFORE image and verifies it by re-reading and hashing its bytes.
    /// Must succeed before any publication happens.
    pub fn write_before_staging(
        repo_root: &Path,
        txn_id: &str,
        bytes: &[u8],
        expected_hash: &str,
    ) -> io::Result<PathBuf> {
        let staging_dir = repo_root.join("tmp").join("txn").join(txn_id);
        fs::create_dir_all(&staging_dir)?;
        let staging_path = Self::before_staging_file_path(repo_root, txn_id);
        {
            let mut file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&staging_path)?;
            file.write_all(bytes)?;
            file.sync_data()?;
        }
        let staged = fs::read(&staging_path)?;
        if crate::canonical::sha256_hex(&staged) != expected_hash {
            let _ = fs::remove_file(&staging_path);
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "BEFORE-image staging verification failed after write",
            ));
        }
        Ok(staging_path)
    }

    /// Reads and verifies the BEFORE image for compensation.
    pub fn read_before_staging(
        repo_root: &Path,
        txn_id: &str,
        expected_hash: &str,
    ) -> io::Result<Vec<u8>> {
        let staging_path = Self::before_staging_file_path(repo_root, txn_id);
        let bytes = fs::read(&staging_path)?;
        let actual = crate::canonical::sha256_hex(&bytes);
        if actual != expected_hash {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "BEFORE-image staging hash mismatch: expected {expected_hash}, found {actual}"
                ),
            ));
        }
        Ok(bytes)
    }

    /// Full absolute path to staging file.
    pub fn staging_file_path(repo_root: &Path, txn_id: &str) -> PathBuf {
        repo_root.join("tmp").join("txn").join(txn_id).join("project.json")
    }

    /// Working temp file path adjacent to the working project file.
    pub fn working_temp_path(working_file_path: &Path, txn_id: &str) -> PathBuf {
        let parent = working_file_path.parent().unwrap_or_else(|| Path::new("."));
        let file_name = working_file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("project.octavius");
        parent.join(format!(".{file_name}.tmp.{txn_id}"))
    }

    /// Writes target project bytes to staging, fsyncs file & dir, and verifies SHA-256.
    pub fn write_staging(
        repo_root: &Path,
        txn_id: &str,
        bytes: &[u8],
        expected_hash: &str,
    ) -> io::Result<PathBuf> {
        let path = Self::staging_file_path(repo_root, txn_id);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        // Write and fsync staging file
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&path)?;
        file.write_all(bytes)?;
        file.sync_data()?;

        // Verify SHA-256
        let actual_hash = sha256_hex(bytes);
        if actual_hash != expected_hash {
            let _ = fs::remove_file(&path);
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Staging verification failed: SHA-256 mismatch (expected: {}, actual: {})",
                    expected_hash, actual_hash
                ),
            ));
        }

        // Fsync staging directory if supported
        if let Some(parent) = path.parent() {
            if let Ok(dir) = File::open(parent) {
                let _ = dir.sync_all();
            }
        }

        Ok(path)
    }

    pub const MAX_STAGING_BYTES: u64 = 256 * 1024 * 1024; // 256 MiB

    /// Bounded, secure read of staging bytes with SHA-256 verification.
    pub fn read_staging(staging_path: &Path, expected_hash: &str) -> io::Result<Vec<u8>> {
        if !staging_path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Staging object not found at {:?}", staging_path),
            ));
        }

        // Verify no symlink along components or target file
        if let Ok(sym_meta) = fs::symlink_metadata(staging_path) {
            if sym_meta.file_type().is_symlink() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!("Symlink staging file rejected: {:?}", staging_path),
                ));
            }
        }

        let mut opts = fs::OpenOptions::new();
        opts.read(true);

        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            opts.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
        }

        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.custom_flags(0o400000); // O_NOFOLLOW
        }

        #[cfg(target_os = "macos")]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.custom_flags(0x0100); // O_NOFOLLOW
        }

        let file = opts.open(staging_path)?;
        let meta = file.metadata()?;
        if meta.file_type().is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Symlink staging handle rejected: {:?}", staging_path),
            ));
        }
        if meta.len() > Self::MAX_STAGING_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Staging object at {staging_path:?} exceeds limit of {} bytes", Self::MAX_STAGING_BYTES),
            ));
        }

        let mut reader = file.take(Self::MAX_STAGING_BYTES + 1);
        let mut bytes = Vec::with_capacity(meta.len().min(64 * 1024) as usize);
        reader.read_to_end(&mut bytes)?;
        if bytes.len() as u64 > Self::MAX_STAGING_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Staging object exceeded limit of {} bytes during read", Self::MAX_STAGING_BYTES),
            ));
        }

        let actual_hash = sha256_hex(&bytes);
        if actual_hash != expected_hash {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Staging object corrupted: expected hash {}, found {}",
                    expected_hash, actual_hash
                ),
            ));
        }

        Ok(bytes)
    }

    /// Copies verified staging bytes to adjacent working temp file and fsyncs.
    pub fn materialize_working_temp(
        staging_path: &Path,
        working_temp_path: &Path,
        expected_hash: &str,
    ) -> io::Result<()> {
        let bytes = Self::read_staging(staging_path, expected_hash)?;

        if let Some(parent) = working_temp_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(working_temp_path)?;
        file.write_all(&bytes)?;
        file.sync_data()?;

        if let Some(parent) = working_temp_path.parent() {
            if let Ok(dir) = File::open(parent) {
                let _ = dir.sync_all();
            }
        }

        Ok(())
    }

    /// Atomically replaces working file with working temp file, fsyncing destination and parent dir.
    pub fn atomic_swap_working_file(
        working_temp_path: &Path,
        working_file_path: &Path,
    ) -> io::Result<()> {
        if !working_temp_path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Working temp file not found at {:?}", working_temp_path),
            ));
        }

        #[cfg(windows)]
        {
            // Windows has no atomic replace in std. Backup the destination first,
            // then remove + rename; if the rename fails, restore the backup so a
            // failure never leaves the working file missing or truncated.
            if working_file_path.exists() {
                let backup_path = Self::backup_path_for(working_file_path);
                // Capture real content before mutating placement (used for restore verification).
                let before_hash = fs::read(working_file_path).map(|b| sha256_hex(&b)).ok();
                if fs::copy(working_file_path, &backup_path).is_err() {
                    return Err(io::Error::new(
                        io::ErrorKind::Other,
                        format!("Failed to back up working file before swap: {:?}", working_file_path),
                    ));
                }
                if let Err(e) = fs::remove_file(working_file_path) {
                    let _ = fs::remove_file(&backup_path);
                    return Err(e);
                }
                // Test-only injected failure (cfg(test) only; compiled out in
                // ordinary and release builds — those contain exactly `fs::rename`).
                #[cfg(test)]
                let swap_attempt = if swap_fault_take(SwapFault::TempRenameFail) {
                    Err(io::Error::new(
                        io::ErrorKind::Other,
                        "injected temp→working rename failure (m3 fault injection)",
                    ))
                } else {
                    fs::rename(working_temp_path, working_file_path)
                };
                #[cfg(not(test))]
                let swap_attempt = fs::rename(working_temp_path, working_file_path);
                if let Err(swap_err) = swap_attempt {
                    // Restore destination from backup. Restoration is ALWAYS attempted
                    // and its outcome is reported, never swallowed.
                    // Test-only injected pre-restore corruption (cfg(test) only).
                    #[cfg(test)]
                    if swap_fault_take(SwapFault::RestoreCorrupt) {
                        match fs::read(&backup_path) {
                            Ok(mut bytes) => {
                                if let Some(last) = bytes.last_mut() {
                                    *last ^= 0xFF;
                                }
                                if let Err(e) = fs::write(&backup_path, bytes) {
                                    return Err(io::Error::new(
                                        e.kind(),
                                        format!("m3 fault injection: failed to corrupt backup before restore: {e}"),
                                    ));
                                }
                            }
                            Err(e) => {
                                return Err(io::Error::new(
                                    e.kind(),
                                    format!("m3 fault injection: failed to read backup for corruption: {e}"),
                                ));
                            }
                        }
                    }
                    // Test-only injected restoration failure (cfg(test) only;
                    // ordinary and release builds contain exactly `fs::rename`).
                    #[cfg(test)]
                    let restore_attempt = if swap_fault_take(SwapFault::RestoreFail) {
                        Err(io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            "injected backup→working restoration failure (m3 fault injection)",
                        ))
                    } else {
                        fs::rename(&backup_path, working_file_path)
                    };
                    #[cfg(not(test))]
                    let restore_attempt = fs::rename(&backup_path, working_file_path);
                    match restore_attempt {
                        Ok(()) => {
                            let restored = fs::read(working_file_path);
                            match (restored, before_hash) {
                                (Ok(bytes), Some(before)) => {
                                    let after = sha256_hex(&bytes);
                                    if after == before {
                                        // Restoration verified — operation blocked at the swap step only.
                                        return Err(io::Error::new(
                                            io::ErrorKind::Other,
                                            format!(
                                                "Working file publication blocked; operation was not performed. \
                                                 The working file was restored from backup. Swap error: {swap_err}"
                                            ),
                                        ));
                                    }
                                    return Err(io::Error::new(
                                        io::ErrorKind::InvalidData,
                                        format!(
                                            "Working file publication blocked; backup restoration integrity FAILURE at {:?}: \
                                             swapped temp could not be installed; restore completed but bytes differ from \
                                             the pre-swap hash. Swap error: {swap_err}; expected {before}, got {after}",
                                            working_file_path
                                        ),
                                    ));
                                }
                                (Ok(_), None) => {
                                    return Err(io::Error::new(
                                        io::ErrorKind::Other,
                                        format!(
                                            "Working file publication blocked; operation was not performed. \
                                             The working file was restored from backup but pre-swap hash was unavailable to verify. \
                                             Swap error: {swap_err}"
                                        ),
                                    ));
                                }
                                (Err(read_err), _) => {
                                    return Err(io::Error::new(
                                        read_err.kind(),
                                        format!(
                                            "Working file publication blocked; restoration verification failure: \
                                             swap error: {swap_err}; restore rename ok, but reading the restored file failed: {read_err}"
                                        ),
                                    ));
                                }
                            }
                        }
                        Err(restore_err) => {
                            // Both failures preserved. Backup retained for manual repair.
                            return Err(io::Error::new(
                                restore_err.kind(),
                                format!(
                                    "Working file publication FAILED and backup restoration FAILED: swap error: {swap_err}; \
                                     restore error: {restore_err}. Backup retained at '{:?}'; manual repair required.",
                                    backup_path
                                ),
                            ));
                        }
                    }
                }
                let _ = fs::remove_file(&backup_path);
            } else {
                fs::rename(working_temp_path, working_file_path)?;
            }
        }

        #[cfg(not(windows))]
        {
            fs::rename(working_temp_path, working_file_path)?;
        }

        // Fsync replaced file and parent directory
        if let Ok(file) = File::open(working_file_path) {
            let _ = file.sync_all();
        }
        if let Some(parent) = working_file_path.parent() {
            if let Ok(dir) = File::open(parent) {
                let _ = dir.sync_all();
            }
        }

        Ok(())
    }

    /// Sidecar backup path used by the Windows swap implementation.
    fn backup_path_for(path: &Path) -> PathBuf {
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("working.octavius");
        dir.join(format!(".{name}.swpbackup"))
    }

    /// Deletes staging directory for a terminal transaction.
    pub fn clean_staging(repo_root: &Path, txn_id: &str) {
        let dir = repo_root.join("tmp").join("txn").join(txn_id);
        if dir.exists() {
            let _ = fs::remove_dir_all(&dir);
        }
    }
}
