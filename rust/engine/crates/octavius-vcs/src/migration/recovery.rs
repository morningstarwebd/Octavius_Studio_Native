//! Migration active marker, crash injection, and idempotent recovery conforming to §10.1, §15.14, and Runbook F.

use crate::repository::refs_manifest::RefsManifest;
use crate::repository::{RepoMetadata, REPO_META_FILE, VCS_DIR};
use crate::transaction::lock::RepoLock;
use octavius_format::atomic_write;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const MIGRATION_ACTIVE_FILE: &str = "migration.active";
pub const CRASH_ENV_VAR: &str = "OCTAVIUS_MIGRATION_CRASH_POINT";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationActiveMarker {
    pub active: bool,
    pub started_at: i64,
    pub backup_path: PathBuf,
    pub source_version: u32,
    pub target_version: u32,
}

impl MigrationActiveMarker {
    pub const MAX_MARKER_BYTES: u64 = 1024 * 1024; // 1 MiB

    pub fn marker_path(repo_root: &Path) -> PathBuf {
        repo_root.join(MIGRATION_ACTIVE_FILE)
    }

    pub fn load(repo_root: &Path) -> io::Result<Option<Self>> {
        let marker_path = Self::marker_path(repo_root);
        if !marker_path.exists() {
            return Ok(None);
        }

        let bytes = crate::repository::secure_path::read_bounded_bytes(
            repo_root,
            &marker_path,
            Self::MAX_MARKER_BYTES,
        )?;
        let marker: Self = serde_json::from_slice(&bytes).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Corrupt migration active marker: {e}"),
            )
        })?;
        Ok(Some(marker))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationRecoveryOutcome {
    NoInterruptedMigration,
    RestoredSourceVersion(u32),
    CompletedTargetVersion(u32),
}

pub fn check_migration_crash_point(point: &str) {
    if let Ok(target) = std::env::var(CRASH_ENV_VAR) {
        if target == point {
            std::process::exit(99);
        }
    }
}

pub fn copy_dir_all(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    if let Some(parent) = dst.parent() {
        octavius_format::atomic::sync_dir(parent);
    }
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == "lock" || name == MIGRATION_ACTIVE_FILE {
            continue;
        }
        let ty = entry.file_type()?;
        let dest_path = dst.join(name);
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dest_path)?;
        } else {
            fs::copy(entry.path(), &dest_path)?;
            if let Ok(f) = fs::File::open(&dest_path) {
                let _ = f.sync_all();
            }
        }
    }
    octavius_format::atomic::sync_dir(dst);
    Ok(())
}

pub fn write_active_marker(
    repo_root: &Path,
    backup_path: &Path,
    source_ver: u32,
    target_ver: u32,
    now_ms: i64,
) -> io::Result<()> {
    let marker = MigrationActiveMarker {
        active: true,
        started_at: now_ms,
        backup_path: backup_path.to_path_buf(),
        source_version: source_ver,
        target_version: target_ver,
    };
    let bytes = serde_json::to_vec_pretty(&marker)?;
    atomic_write(&repo_root.join(MIGRATION_ACTIVE_FILE), &bytes)
}

pub fn remove_active_marker(repo_root: &Path) -> io::Result<()> {
    let path = repo_root.join(MIGRATION_ACTIVE_FILE);
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn has_active_migration(repo_root: &Path) -> bool {
    repo_root.join(MIGRATION_ACTIVE_FILE).exists()
}

pub fn recover_interrupted_migration(project_dir: &Path) -> io::Result<MigrationRecoveryOutcome> {
    let root = project_dir.join(VCS_DIR);
    if !has_active_migration(&root) {
        return Ok(MigrationRecoveryOutcome::NoInterruptedMigration);
    }

    let _lock = RepoLock::acquire(&root, "recover_migration")?;

    let marker = match MigrationActiveMarker::load(&root)? {
        Some(m) => m,
        None => return Ok(MigrationRecoveryOutcome::NoInterruptedMigration),
    };

    let meta_path = root.join(REPO_META_FILE);
    let current_meta: Option<RepoMetadata> = if meta_path.exists() {
        fs::read(&meta_path).ok().and_then(|b| serde_json::from_slice(&b).ok())
    } else {
        None
    };

    if let Some(ref meta) = current_meta {
        if meta.repo_schema_version >= marker.target_version {
            // Boundary 11: Schema was published, check manifest validity
            if RefsManifest::load(&root).is_ok() {
                remove_active_marker(&root)?;
                return Ok(MigrationRecoveryOutcome::CompletedTargetVersion(marker.target_version));
            }
        }
    }

    // Boundaries 1-10: Incomplete migration, restore from backup if valid
    if marker.backup_path.exists() && marker.backup_path.join(REPO_META_FILE).exists() {
        // Clean out partially written state in root while preserving lock
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            let name = entry.file_name();
            if name != "lock" {
                let p = entry.path();
                if p.is_dir() {
                    let _ = fs::remove_dir_all(&p);
                } else {
                    let _ = fs::remove_file(&p);
                }
            }
        }

        // Restore completely from backup
        copy_dir_all(&marker.backup_path, &root)?;
        remove_active_marker(&root)?;
        Ok(MigrationRecoveryOutcome::RestoredSourceVersion(marker.source_version))
    } else {
        // Backup was not completed (b1 or early b2) -> original repo wasn't mutated
        remove_active_marker(&root)?;
        if marker.backup_path.exists() {
            let _ = fs::remove_dir_all(&marker.backup_path);
        }
        Ok(MigrationRecoveryOutcome::RestoredSourceVersion(marker.source_version))
    }
}
