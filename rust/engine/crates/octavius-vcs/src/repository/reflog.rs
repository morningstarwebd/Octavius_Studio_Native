//! Reflog audit trail persistence conforming to §10.1, §10.6, and Metadata Security Contract.

use crate::objects::ReflogEntry;
use super::Repository;
use std::fs::{self, OpenOptions};
use std::io::{self, BufReader, Read, Write};
use std::path::Path;

pub const MAX_REFLOG_BYTES: u64 = 16 * 1024 * 1024; // 16 MiB
pub const MAX_REFLOG_ENTRIES: usize = 50_000;
pub const MAX_REFLOG_LINE_BYTES: usize = 64 * 1024; // 64 KiB

fn validate_ref_name(name: &str) -> io::Result<()> {
    if name.is_empty() || name.contains("..") || name.contains('/') || name.contains('\\') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Path traversal or invalid characters in ref name '{name}'"),
        ));
    }
    Ok(())
}

fn read_reflog_file(repo_root: &Path, reflog_path: &Path) -> io::Result<Vec<ReflogEntry>> {
    if !reflog_path.exists() {
        return Ok(Vec::new());
    }

    let (file, _) = crate::repository::secure_path::open_secure_file(
        repo_root,
        reflog_path,
        MAX_REFLOG_BYTES,
    )?;
    let mut reader = BufReader::new(file.take(MAX_REFLOG_BYTES + 1));
    let mut entries = Vec::new();
    let mut idx = 0;

    while let Some(line) = crate::repository::secure_path::read_bounded_line(&mut reader, MAX_REFLOG_LINE_BYTES)? {
        idx += 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let entry: ReflogEntry = serde_json::from_str(trimmed).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Corrupted reflog entry at line {idx}: {e}"),
            )
        })?;
        if entries.len() >= MAX_REFLOG_ENTRIES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Reflog entry count exceeds maximum limit of {MAX_REFLOG_ENTRIES}"),
            ));
        }
        entries.push(entry);
    }
    Ok(entries)
}

pub fn append_reflog(repo_root: &Path, branch_id: &str, entry: &ReflogEntry) -> io::Result<()> {
    validate_ref_name(branch_id)?;
    let reflog_path = repo_root.join(format!("reflog/heads/{branch_id}"));
    crate::repository::secure_path::verify_secure_path(repo_root, &reflog_path)?;
    if let Some(parent) = reflog_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let line = serde_json::to_string(entry)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&reflog_path)?;
    writeln!(file, "{line}")?;
    file.sync_all()?;
    Ok(())
}

pub fn read_reflog(repo_root: &Path, branch_id: &str) -> io::Result<Vec<ReflogEntry>> {
    validate_ref_name(branch_id)?;
    let reflog_path = repo_root.join(format!("reflog/heads/{branch_id}"));
    read_reflog_file(repo_root, &reflog_path)
}

pub fn append_head_reflog(repo_root: &Path, entry: &ReflogEntry) -> io::Result<()> {
    let reflog_path = repo_root.join("reflog/HEAD");
    crate::repository::secure_path::verify_secure_path(repo_root, &reflog_path)?;
    if let Some(parent) = reflog_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let line = serde_json::to_string(entry)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&reflog_path)?;
    writeln!(file, "{line}")?;
    file.sync_all()?;
    Ok(())
}

pub fn read_head_reflog(repo_root: &Path) -> io::Result<Vec<ReflogEntry>> {
    let reflog_path = repo_root.join("reflog/HEAD");
    read_reflog_file(repo_root, &reflog_path)
}

pub fn append_safety_reflog(repo_root: &Path, safety_id: &str, entry: &ReflogEntry) -> io::Result<()> {
    validate_ref_name(safety_id)?;
    let reflog_path = repo_root.join(format!("reflog/safety/{safety_id}"));
    crate::repository::secure_path::verify_secure_path(repo_root, &reflog_path)?;
    if let Some(parent) = reflog_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let line = serde_json::to_string(entry)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&reflog_path)?;
    writeln!(file, "{line}")?;
    file.sync_all()?;
    Ok(())
}

pub fn read_safety_reflog(repo_root: &Path, safety_id: &str) -> io::Result<Vec<ReflogEntry>> {
    validate_ref_name(safety_id)?;
    let reflog_path = repo_root.join(format!("reflog/safety/{safety_id}"));
    read_reflog_file(repo_root, &reflog_path)
}

impl Repository {
    pub fn append_reflog(&self, branch_id: &str, entry: &ReflogEntry) -> io::Result<()> {
        append_reflog(&self.root, branch_id, entry)
    }

    pub fn read_reflog(&self, branch_id: &str) -> io::Result<Vec<ReflogEntry>> {
        read_reflog(&self.root, branch_id)
    }

    pub fn append_head_reflog(&self, entry: &ReflogEntry) -> io::Result<()> {
        append_head_reflog(&self.root, entry)
    }

    pub fn read_head_reflog(&self) -> io::Result<Vec<ReflogEntry>> {
        read_head_reflog(&self.root)
    }

    pub fn append_safety_reflog(&self, safety_id: &str, entry: &ReflogEntry) -> io::Result<()> {
        append_safety_reflog(&self.root, safety_id, entry)
    }

    pub fn read_safety_reflog(&self, safety_id: &str) -> io::Result<Vec<ReflogEntry>> {
        read_safety_reflog(&self.root, safety_id)
    }
}
