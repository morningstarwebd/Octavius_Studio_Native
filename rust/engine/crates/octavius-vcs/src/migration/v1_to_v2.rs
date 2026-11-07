//! Repository v1 -> v2 Migration Runner conforming to §10.1, §10.3, §15.14, and Runbook F.

use super::recovery::{
    check_migration_crash_point, copy_dir_all, remove_active_marker, write_active_marker,
};
use crate::canonical::canonicalize_project;
use crate::objects::{CommitObject, CommitSummary, DiffSummary, SnapshotObject};
use crate::repository::refs_manifest::RefsManifest;
use crate::repository::{Repository, REPO_META_FILE};
use crate::transaction::lock::RepoLock;
use octavius_core::model::SequenceTimebase;
use octavius_format::atomic_write;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationReport {
    pub success: bool,
    pub original_schema_version: u32,
    pub target_schema_version: u32,
    pub migrated_commits: usize,
    pub migrated_snapshots: usize,
    pub migrated_branches: usize,
    pub migrated_milestones: usize,
    pub ambiguous_rates: Vec<String>,
    pub commit_id_map: HashMap<String, String>,
    pub backup_path: Option<PathBuf>,
}

pub fn migrate_v1_to_v2(repo: &mut Repository) -> io::Result<MigrationReport> {
    if repo.meta.repo_schema_version >= 2 {
        return Ok(MigrationReport {
            success: true,
            original_schema_version: repo.meta.repo_schema_version,
            target_schema_version: repo.meta.repo_schema_version,
            migrated_commits: 0,
            migrated_snapshots: 0,
            migrated_branches: 0,
            migrated_milestones: 0,
            ambiguous_rates: Vec::new(),
            commit_id_map: HashMap::new(),
            backup_path: None,
        });
    }

    let _lock = RepoLock::acquire(&repo.root, "migration_v1_to_v2")?;

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;

    let backup_dir = repo.project_dir.join(format!(".octavius-vcs.bak-{now_ms}"));

    // Write persistent active intent marker (§15.14)
    write_active_marker(&repo.root, &backup_dir, repo.meta.repo_schema_version, 2, now_ms)?;
    check_migration_crash_point("b1_before_backup");

    fs::create_dir_all(&backup_dir)?;
    check_migration_crash_point("b2_during_backup");

    copy_dir_all(&repo.root, &backup_dir)?;
    check_migration_crash_point("b3_after_backup");

    let mut report = MigrationReport {
        success: false,
        original_schema_version: repo.meta.repo_schema_version,
        target_schema_version: 2,
        migrated_commits: 0,
        migrated_snapshots: 0,
        migrated_branches: 0,
        migrated_milestones: 0,
        ambiguous_rates: Vec::new(),
        commit_id_map: HashMap::new(),
        backup_path: Some(backup_dir.clone()),
    };

    let result = (|| -> io::Result<()> {
        let commits_dir = repo.root.join("objects/commits");
        let mut old_commits: Vec<CommitObject> = Vec::new();
        if commits_dir.exists() {
            for entry in fs::read_dir(&commits_dir)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    for sub in fs::read_dir(entry.path())? {
                        let sub = sub?;
                        let p = sub.path();
                        if p.extension().map_or(false, |e| e == "json") {
                            if let Some(file_name) = p.file_stem().and_then(|s| s.to_str()) {
                                let parent_dir = entry.file_name().into_string().unwrap_or_default();
                                let commit_id = format!("{parent_dir}{file_name}");
                                if let Ok(mut c) = repo.read_commit(&commit_id) {
                                    if c.id.is_empty() {
                                        c.id = commit_id;
                                    }
                                    old_commits.push(c);
                                }
                            }
                        }
                    }
                }
            }
        }

        // Topological sort (parents before children)
        let mut ordered_commits = Vec::new();
        let mut processed = HashSet::new();
        while ordered_commits.len() < old_commits.len() {
            let mut made_progress = false;
            for c in &old_commits {
                if !processed.contains(&c.id) {
                    let parents_ready = c.parents.iter().all(|p| processed.contains(p) || !old_commits.iter().any(|oc| &oc.id == p));
                    if parents_ready {
                        processed.insert(c.id.clone());
                        ordered_commits.push(c.clone());
                        made_progress = true;
                    }
                }
            }
            if !made_progress {
                for c in &old_commits {
                    if !processed.contains(&c.id) {
                        processed.insert(c.id.clone());
                        ordered_commits.push(c.clone());
                    }
                }
                break;
            }
        }

        check_migration_crash_point("b6_during_id_mapping");

        for old_commit in ordered_commits {
            let old_snap = repo.read_snapshot(&old_commit.snapshot_id)?;
            let mut project = old_snap.decode_project()?;

            for seq in project.sequences.values_mut() {
                if seq.timebase.is_none() {
                    if let Ok(fr) = seq.timebase() {
                        seq.timebase = Some(SequenceTimebase {
                            num: fr.num as u32,
                            den: fr.den as u32,
                        });
                    } else {
                        report.ambiguous_rates.push(format!("{}: sequence '{}' fps {}", old_commit.id, seq.id, seq.fps));
                    }
                }
            }

            let (canonical_bytes, snap_hash) = canonicalize_project(&project)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

            let new_snap = SnapshotObject::new_v2(
                &canonical_bytes,
                &snap_hash,
                2,
                old_snap.compression,
            )?;
            repo.write_snapshot(&new_snap)?;
            report.migrated_snapshots += 1;
            check_migration_crash_point("b4_during_snapshots");

            let new_parents: Vec<String> = old_commit
                .parents
                .iter()
                .map(|p| report.commit_id_map.get(p).cloned().unwrap_or_else(|| p.clone()))
                .collect();

            let new_commit = CommitObject::create(
                new_parents,
                new_snap.content_sha256,
                old_commit.sequence_number,
                old_commit.created_at,
                old_commit.message,
                old_commit.author,
                2,
                old_commit.application_version,
                old_commit.branch_id.clone(),
            );

            repo.write_commit(&new_commit)?;
            repo.write_summary(&CommitSummary {
                commit_id: new_commit.id.clone(),
                created_at: new_commit.created_at,
                message: new_commit.message.clone(),
                sequence_number: new_commit.sequence_number,
                branch_id: new_commit.branch_id.clone(),
                parent_ids: new_commit.parents.clone(),
                diff_summary: DiffSummary::default(),
            })?;

            report.commit_id_map.insert(old_commit.id.clone(), new_commit.id.clone());
            report.migrated_commits += 1;
            check_migration_crash_point("b5_during_commits");
        }

        let mut manifest = RefsManifest::load(&repo.root)?;
        let old_gen = manifest.generation;
        manifest.generation += 1;

        for (_b_id, commit_slot) in manifest.branches.iter_mut() {
            if let Some(ref old_cid) = commit_slot {
                if let Some(new_cid) = report.commit_id_map.get(old_cid) {
                    *commit_slot = Some(new_cid.clone());
                    report.migrated_branches += 1;
                }
            }
        }

        for (_m_id, commit_target) in manifest.milestones.iter_mut() {
            if let Some(new_cid) = report.commit_id_map.get(commit_target) {
                *commit_target = new_cid.clone();
                report.migrated_milestones += 1;
            }
        }

        for (_s_id, s_ref) in manifest.safety.iter_mut() {
            if let Some(new_cid) = report.commit_id_map.get(&s_ref.commit) {
                s_ref.commit = new_cid.clone();
            }
        }

        if let Some(ref old_det) = manifest.head.detached_commit {
            if let Some(new_cid) = report.commit_id_map.get(old_det) {
                manifest.head.detached_commit = Some(new_cid.clone());
            }
        }

        check_migration_crash_point("b7_during_refs_rewrite");
        manifest.save(&repo.root, Some(old_gen))?;

        let reflogs_heads = repo.root.join("reflog/heads");
        if reflogs_heads.exists() {
            for entry in fs::read_dir(&reflogs_heads)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_file() {
                    let b_id = entry.file_name().to_string_lossy().to_string();
                    let logs = repo.read_reflog(&b_id)?;
                    let mut updated_logs = Vec::new();
                    for mut l in logs {
                        if let Some(ref o) = l.old_commit_id {
                            if let Some(n) = report.commit_id_map.get(o) {
                                l.old_commit_id = Some(n.clone());
                            }
                        }
                        if let Some(ref n_old) = l.new_commit_id {
                            if let Some(n) = report.commit_id_map.get(n_old) {
                                l.new_commit_id = Some(n.clone());
                            }
                        }
                        updated_logs.push(l);
                    }
                    fs::remove_file(&path)?;
                    for l in updated_logs {
                        repo.append_reflog(&b_id, &l)?;
                    }
                }
            }
        }
        check_migration_crash_point("b8_during_reflog_rewrite");

        let schema_mig_dir = repo.root.join("migrations/schema");
        fs::create_dir_all(&schema_mig_dir)?;
        let report_bytes = serde_json::to_vec_pretty(&report)?;
        atomic_write(&schema_mig_dir.join("v1_to_v2.json"), &report_bytes)?;
        check_migration_crash_point("b9_after_ledger");

        check_migration_crash_point("b10_before_schema_pub");
        repo.meta.repo_schema_version = 2;
        let meta_bytes = serde_json::to_vec_pretty(&repo.meta)?;
        atomic_write(&repo.root.join(REPO_META_FILE), &meta_bytes)?;
        check_migration_crash_point("b11_after_schema_pub");

        remove_active_marker(&repo.root)?;
        Ok(())
    })();

    match result {
        Ok(()) => {
            report.success = true;
            Ok(report)
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&repo.root);
            let _ = copy_dir_all(&backup_dir, &repo.root);
            let _ = remove_active_marker(&repo.root);
            Err(e)
        }
    }
}
