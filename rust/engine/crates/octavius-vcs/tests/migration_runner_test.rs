//! Repository v1 -> v2 Migration Runner integration tests (§10.1, §10.3, §15.14, Runbook F, Task 4.5).

use octavius_core::fixtures::create_test_project;
use octavius_core::model::SequenceTimebase;
use octavius_vcs::canonical::sha256_hex;
use octavius_vcs::repository::refs_manifest::RefsManifest;
use octavius_vcs::repository::REPO_META_FILE;
use octavius_vcs::VcsEngine;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_v1_to_v2_migration_upgrades_repository_fully() {
    let dir = tempdir().unwrap();
    let mut engine = VcsEngine::open_or_init(dir.path(), "proj_mig_v1").unwrap();
    assert_eq!(engine.repo.meta.repo_schema_version, 1);

    // Create commit 1
    let mut p1 = create_test_project("proj_mig_v1");
    let root_seq = p1.root_sequence_id.clone();
    p1.sequences.get_mut(&root_seq).unwrap().fps = 23.976;
    p1.sequences.get_mut(&root_seq).unwrap().timebase = None; // Legacy sequence lacking timebase
    let save1 = engine.save_version(&p1, Some("V1 Initial".into()), None, None).unwrap();

    // Create branch and commit 2
    let branch = engine.create_branch("feature-mig", Some(save1.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();

    let mut p2 = p1.clone();
    p2.sequences.get_mut(&root_seq).unwrap().fps = 30.0;
    p2.sequences.get_mut(&root_seq).unwrap().timebase = None;
    let save2 = engine.save_version(&p2, Some("V1 Feature".into()), None, None).unwrap();

    // Create milestone
    let milestone = engine
        .create_milestone(&save1.commit_id, "v1-baseline", Some("Before v2 upgrade".into()), None, false)
        .unwrap();

    // Run Migration Runner
    let report = engine.migrate_v1_to_v2().unwrap();
    assert!(report.success);
    assert_eq!(report.original_schema_version, 1);
    assert_eq!(report.target_schema_version, 2);
    assert_eq!(report.migrated_commits, 2);
    assert!(report.migrated_snapshots >= 2);
    assert!(report.migrated_branches >= 1);
    assert_eq!(report.migrated_milestones, 1);

    // Verify repository metadata updated on disk
    let repo_meta_bytes = fs::read(engine.repo.root.join(REPO_META_FILE)).unwrap();
    let repo_meta: serde_json::Value = serde_json::from_slice(&repo_meta_bytes).unwrap();
    assert_eq!(repo_meta["repo_schema_version"], 2);

    // Verify migration ledger file exists on disk
    let ledger_path = engine.repo.root.join("migrations/schema/v1_to_v2.json");
    assert!(ledger_path.is_file(), "Migration ledger must be recorded");

    // Verify commits now have v2 content-addressed storage
    for (_old_id, new_id) in &report.commit_id_map {
        let commit_path = engine.repo.commit_path(new_id);
        assert!(commit_path.is_file());
        let commit_file_bytes = fs::read(&commit_path).unwrap();
        assert_eq!(sha256_hex(&commit_file_bytes), *new_id);
    }

    // Verify RefsManifest was rewritten
    let manifest = RefsManifest::load(&engine.repo.root).unwrap();
    let new_head_branch_commit = manifest.branches.get(&branch.id).unwrap().clone().unwrap();
    assert_eq!(new_head_branch_commit, report.commit_id_map[&save2.commit_id]);

    let new_milestone_target = manifest.milestones.get(&milestone.id).unwrap();
    assert_eq!(new_milestone_target, &report.commit_id_map[&save1.commit_id]);

    // Verify timebase was derived and hydrated
    let head_commit = engine.repo.read_commit(&new_head_branch_commit).unwrap();
    let snapshot = engine.repo.read_snapshot(&head_commit.snapshot_id).unwrap();
    let hydrated_project = snapshot.decode_project().unwrap();
    let hydrated_seq = hydrated_project.sequences.get(&root_seq).unwrap();
    assert_eq!(hydrated_seq.timebase, Some(SequenceTimebase { num: 30, den: 1 }));

    // Verify repository integrity verification passes
    let health = engine.verify_integrity().unwrap();
    assert!(health.is_healthy);
    assert_eq!(health.corrupt_commits.len(), 0);
    assert_eq!(health.corrupt_snapshots.len(), 0);
    assert_eq!(health.dangling_references.len(), 0);
}

#[test]
fn test_v1_to_v2_migration_is_idempotent() {
    let dir = tempdir().unwrap();
    let mut engine = VcsEngine::open_or_init(dir.path(), "proj_mig_idempotent").unwrap();
    let report1 = engine.migrate_v1_to_v2().unwrap();
    assert!(report1.success);

    // Re-running on already migrated repo is a no-op
    let report2 = engine.migrate_v1_to_v2().unwrap();
    assert!(report2.success);
    assert_eq!(report2.migrated_commits, 0);
    assert_eq!(report2.migrated_snapshots, 0);
}

#[test]
fn test_v1_to_v2_derives_exact_timebase_and_flags_ambiguous() {
    let dir = tempdir().unwrap();
    let mut engine = VcsEngine::open_or_init(dir.path(), "proj_mig_ambig").unwrap();
    let mut p = create_test_project("proj_mig_ambig");
    let root_seq = p.root_sequence_id.clone();
    p.sequences.get_mut(&root_seq).unwrap().fps = 17.5; // Ambiguous non-preset fps
    p.sequences.get_mut(&root_seq).unwrap().timebase = None;
    let _ = engine.save_version(&p, Some("Ambiguous rate commit".into()), None, None).unwrap();

    let report = engine.migrate_v1_to_v2().unwrap();
    assert!(report.success);
    assert_eq!(report.ambiguous_rates.len(), 1);
    assert!(report.ambiguous_rates[0].contains("17.5"));
}
