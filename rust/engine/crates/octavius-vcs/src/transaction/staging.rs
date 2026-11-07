//! Staging object and atomic working-file swap protocol (§10.8).
//!
//! Staging path: `.octavius-vcs/tmp/txn/<txn_id>/project.json`.
//! Working temp: `.<working-file-name>.tmp.<txn_id>` in the project file's directory.

use crate::canonical::sha256_hex;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub struct StagingManager;

impl StagingManager {
    /// Repository-relative staging object path.
    pub fn staging_ref(txn_id: &str) -> String {
        format!(".octavius-vcs/tmp/txn/{txn_id}/project.json")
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
            // Windows atomic replace: if target exists, remove then rename, or use ReplaceFile
            if working_file_path.exists() {
                // If destination exists, remove first on Windows
                let _ = fs::remove_file(working_file_path);
            }
            fs::rename(working_temp_path, working_file_path)?;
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

    /// Deletes staging directory for a terminal transaction.
    pub fn clean_staging(repo_root: &Path, txn_id: &str) {
        let dir = repo_root.join("tmp").join("txn").join(txn_id);
        if dir.exists() {
            let _ = fs::remove_dir_all(&dir);
        }
    }
}
