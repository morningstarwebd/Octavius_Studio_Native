//! Cryptographic and referential integrity verification (§10.1, §10.6).

use crate::repository::Repository;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IntegrityReport {
    pub is_healthy: bool,
    pub total_commits: usize,
    pub corrupt_commits: Vec<String>,
    pub total_snapshots: usize,
    pub corrupt_snapshots: Vec<String>,
    pub dangling_references: Vec<String>,
}

pub fn verify_integrity(repo: &Repository) -> io::Result<IntegrityReport> {
    let mut report = IntegrityReport {
        is_healthy: true,
        ..Default::default()
    };

    // 1. Verify Commits
    let commits_dir = repo.root.join("objects").join("commits");
    let mut known_commits = HashSet::new();
    if commits_dir.exists() {
        for entry in fs::read_dir(&commits_dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                for sub_entry in fs::read_dir(entry.path())? {
                    let sub_entry = sub_entry?;
                    let path = sub_entry.path();
                    if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                        let parent_dir =
                            entry.file_name().into_string().unwrap_or_default();
                        let commit_id = format!("{parent_dir}{file_name}");
                        report.total_commits += 1;
                        known_commits.insert(commit_id.clone());

                        match repo.read_commit(&commit_id) {
                            Ok(commit) => {
                                if commit.id != commit_id {
                                    report.corrupt_commits.push(commit_id);
                                    report.is_healthy = false;
                                }
                            }
                            Err(_) => {
                                report.corrupt_commits.push(commit_id);
                                report.is_healthy = false;
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Verify Snapshots
    let snapshots_dir = repo.root.join("objects").join("snapshots");
    if snapshots_dir.exists() {
        for entry in fs::read_dir(&snapshots_dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                for sub_entry in fs::read_dir(entry.path())? {
                    let sub_entry = sub_entry?;
                    let path = sub_entry.path();
                    if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                        let parent_dir =
                            entry.file_name().into_string().unwrap_or_default();
                        let snapshot_id = format!("{parent_dir}{file_name}");
                        report.total_snapshots += 1;

                        match repo.read_snapshot(&snapshot_id) {
                            Ok(snapshot) => {
                                if snapshot.verify_checksum(&snapshot_id).is_err() {
                                    report.corrupt_snapshots.push(snapshot_id);
                                    report.is_healthy = false;
                                }
                            }
                            Err(_) => {
                                report.corrupt_snapshots.push(snapshot_id);
                                report.is_healthy = false;
                            }
                        }
                    }
                }
            }
        }
    }

    // 2b. Verify chunked snapshot manifests + chunks (Phase 5.1)
    let manifests_dir = repo.root.join("objects").join("snapshot-manifests");
    if manifests_dir.exists() {
        for entry in fs::read_dir(&manifests_dir)? {
            let entry = entry?;
            let path = entry.path();
            if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                let snapshot_id = file_name.to_string();
                report.total_snapshots += 1;

                match repo.read_snapshot(&snapshot_id) {
                    Ok(snapshot) => {
                        if snapshot.verify_checksum(&snapshot_id).is_err() {
                            report.corrupt_snapshots.push(snapshot_id);
                            report.is_healthy = false;
                        }
                    }
                    Err(_) => {
                        report.corrupt_snapshots.push(snapshot_id);
                        report.is_healthy = false;
                    }
                }
            }
        }
    }

    // 3. Verify Branch References
    for branch in repo.list_branches()? {
        if let Some(head) = branch.head_commit_id {
            if !known_commits.contains(&head) {
                report.dangling_references.push(format!(
                    "Branch '{}' points to missing commit '{head}'",
                    branch.name
                ));
                report.is_healthy = false;
            }
        }
    }

    // 4. Verify Milestones
    for ms in repo.list_milestones()? {
        if !known_commits.contains(&ms.commit_id) {
            report.dangling_references.push(format!(
                "Milestone '{}' points to missing commit '{}'",
                ms.name, ms.commit_id
            ));
            report.is_healthy = false;
        }
    }

    Ok(report)
}
