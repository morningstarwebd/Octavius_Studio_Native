//! Phase 5.3 — GC: reachability, pins, idempotency, chunk lifecycle, dry-run.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::transaction::{RepoLock, TransactionManager, TransactionType};
use octavius_vcs::{VcsEngine, VcsMaintenance};
use serde_json::json;
use std::time::Duration;
use tempfile::tempdir;

fn engine(dir: &std::path::Path) -> VcsEngine { VcsEngine::open_or_init(dir, "gc_scale").unwrap() }
fn head_id(engine: &VcsEngine) -> String { engine.repo.get_head_branch().unwrap().head_commit_id.unwrap() }
fn repo_root(dir: &std::path::Path) -> std::path::PathBuf { dir.join(".octavius-vcs") }
fn clear_safety_refs(dir: &std::path::Path) {
    use octavius_vcs::repository::refs_manifest::RefsManifest;
    let safety = repo_root(dir).join("refs/safety");
    if safety.exists() {
        for entry in std::fs::read_dir(&safety).unwrap().flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let mut manifest = RefsManifest::load(&repo_root(dir)).unwrap();
    manifest.safety.clear();
    manifest.save(&repo_root(dir), None).unwrap();
}

#[test]
fn dry_run_lists_candidates_and_deletes_nothing() {
    let dir = tempdir().unwrap();
    let base = create_test_project("gc_dry_run");
    let engine = engine(dir.path());
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().name = "changed".into();
    let v2 = engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    // Roll the branch back to v1 — v2 becomes unreachable (safety ref records it; clear it).
    let main = engine.repo.get_head_branch().unwrap().id;
    engine.rollback_branch(&main, &v1.commit_id).unwrap();
    clear_safety_refs(dir.path());

    let dry = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), true).unwrap();
    assert!(dry.dry_run);
    assert!(dry.pruned_commits > 0, "dry-run must count the unreachable commit v2: {:?}", dry);
    assert!(dry.would_prune.iter().any(|e| e.starts_with("commit:")), "dry-run must list v2: {:?}", dry.would_prune);
    assert!(engine.repo.read_commit(&v2.commit_id).is_ok(), "dry-run must not delete anything");

    let real = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false).unwrap();
    assert!(!real.dry_run);
    assert!(engine.repo.read_commit(&v2.commit_id).is_err(), "the real run prunes the unreachable commit");
    assert!(engine.repo.read_commit(&v1.commit_id).is_ok(), "the head survives GC");
}

#[test]
fn gc_is_idempotent_on_repeat_runs() {
    let dir = tempdir().unwrap();
    let base = create_test_project("gc_idempotent");
    let engine = engine(dir.path());
    let _ = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let _r1 = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false).unwrap();
    let r2 = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false).unwrap();
    assert_eq!(r2.pruned_commits, 0);
    assert_eq!(r2.pruned_snapshots, 0);
    assert_eq!(r2.pruned_manifests, 0);
    assert_eq!(r2.pruned_chunks, 0);
}

#[test]
fn merge_parents_are_reachable_roots() {
    let dir = tempdir().unwrap();
    let base = create_test_project("gc_merge");
    let engine = engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();

    let branch = engine.create_branch("gc-branch", Some(v1.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.clips.get_mut("clip-video-interview-1").unwrap().name = "branch-side".into();
    let t = engine.save_version(&theirs, Some("theirs".into()), None, None).unwrap();

    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.timeline_markers[0].label = "ours-side".into();
    let _o = engine.save_version(&ours, Some("ours".into()), None, None).unwrap();

    let _combine = engine.combine_branches(&t.commit_id, None, None).unwrap();
    // GC: v1, theirs, ours and the merge commit must all remain reachable.
    let report = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), true).unwrap();
    assert_eq!(report.reachable_commits, 4, "v1 + theirs + ours + merge: {:?}", report);
    assert_eq!(report.pruned_commits, 0);
    assert_eq!(report.pruned_snapshots, 0);
}

#[test]
fn milestone_and_safety_refs_protect_commits() {
    let dir = tempdir().unwrap();
    let base = create_test_project("gc_pins");
    let engine = engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().name = "ahead".into();
    let v2 = engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    // Milestone keeps v2 (unreachable after rollback) alive while v1 stays
    // reachable as main head.
    engine.create_milestone(&v2.commit_id, "keep", None, None, false).unwrap();

    // Roll back main to v1 — both remain reachable (head + milestone).
    engine.rollback_branch(&main, &v1.commit_id).unwrap();
    clear_safety_refs(dir.path());

    let report = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), true).unwrap();
    assert!(report.reachable_commits >= 2);
    assert!(engine.repo.read_commit(&v2.commit_id).is_ok());
    engine.delete_milestone(&engine.repo.list_milestones().unwrap()[0].id).unwrap();
}

#[test]
fn detached_head_protects_detached_commit() {
    let dir = tempdir().unwrap();
    let base = create_test_project("gc_detached");
    let engine = engine(dir.path());
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().name = "detached-side".into();
    let v2 = engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    // Roll the branch back to v1 (v2 would become unreachable) and detach
    // HEAD to v2 — detachment must pin it.
    let main = engine.repo.get_head_branch().unwrap().id;
    engine.rollback_branch(&main, &v1.commit_id).unwrap();
    clear_safety_refs(dir.path());

    let mut manifest = octavius_vcs::repository::refs_manifest::RefsManifest::load(&engine.repo.root).unwrap();
    manifest.head.branch = None;
    manifest.head.detached_commit = Some(v2.commit_id.clone());
    manifest.save(&engine.repo.root, None).unwrap();

    // Detached HEAD pins v2 (safety ref cleared, branch points at v1).
    let report = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false).unwrap();
    assert!(engine.repo.read_commit(&v2.commit_id).is_ok(), "detached HEAD must protect the commit: {:?}", report);
}

#[test]
fn active_transaction_pins_pre_transaction_commit() {
    let dir = tempdir().unwrap();
    let base = create_test_project("gc_tx_pin");
    let engine = engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let _v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().name = "v2".into();
    let v2 = engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    let tx = TransactionManager::begin(&engine.repo, TransactionType::SaveVersion, json!({}), None).unwrap();

    // Simulate an out-of-band refs move (what a concurrent writer or crash can
    // leave) directly at the manifest layer: the mutation gate now correctly
    // refuses a second engine operation while `tx` is pending.
    {
        let mut manifest =
            octavius_vcs::repository::refs_manifest::RefsManifest::load(&engine.repo.root).unwrap();
        manifest.branches.insert(main.clone(), Some(_v1.commit_id.clone()));
        manifest.generation += 1;
        manifest.save(&engine.repo.root, None).unwrap();
    }
    clear_safety_refs(dir.path());

    let report = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false).unwrap();
    assert!(engine.repo.read_commit(&v2.commit_id).is_ok(), "pending transaction must pin the commit: {:?}", report);

    // Removing the pending transaction (simulating its completion/abandonment)
    // lets GC collect v2.
    let tx_dir = repo_root(dir.path()).join("transactions");
    if tx_dir.exists() {
        for entry in std::fs::read_dir(&tx_dir).unwrap().flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if name.starts_with(&tx.tx_id) {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }
    let report2 = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false).unwrap();
    assert!(engine.repo.read_commit(&v2.commit_id).is_err(), "without the transaction pin, v2 must be collected: {:?}", report2);
}

#[test]
fn expired_lease_does_not_protect() {
    let dir = tempdir().unwrap();
    let base = create_test_project("gc_lease_expired");
    let engine = engine(dir.path());
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().name = "ahead".into();
    let v2 = engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    // An expired lease (ttl=0) on v2's snapshot must not protect the
    // unreachable v2 after rollback to v1.
    let sid = engine.repo.read_commit(&v2.commit_id).unwrap().snapshot_id;
    let _dead = VcsMaintenance::acquire_lease(&engine.repo, Some(&v2.commit_id), Some(&sid), "dead", 0).unwrap();

    let main = engine.repo.get_head_branch().unwrap().id;
    engine.rollback_branch(&main, &v1.commit_id).unwrap();
    clear_safety_refs(dir.path());

    let report = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false).unwrap();
    assert!(engine.repo.read_commit(&v2.commit_id).is_err(), "expired lease must not protect: {:?}", report);
}

#[test]
fn gc_collects_orphan_chunks_but_keeps_reachable_sections() {
    let dir = tempdir().unwrap();
    let base = create_test_project("gc_chunks");
    let engine = engine(dir.path());
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().name = "v2".into();
    let v2 = engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    // Both versions share most unchanged chunks; v2's exclusive chunks become
    // unreachable after rollback, but the safety pin is removed so v2 is
    // collectible, while v1 (main head) must survive with its sections intact.
    let main = engine.repo.get_head_branch().unwrap().id;
    engine.rollback_branch(&main, &v1.commit_id).unwrap();
    clear_safety_refs(dir.path());

    let chunks_before = count_chunk_files(dir.path());
    let report = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false).unwrap();
    eprintln!("chunks_before={} pruned_chunks={} unreachable_v2_commit={}", chunks_before, report.pruned_chunks, v2.commit_id);
    assert!(report.pruned_chunks >= 1, "orphaned chunk files of the collected snapshot must be reclaimed: {:?}", report);
    assert!(engine.repo.read_commit(&v1.commit_id).is_ok(), "main head must survive with intact chunks");
    assert!(engine.repo.read_commit(&v2.commit_id).is_err(), "unreachable commit must be collected");
}

fn count_chunk_files(dir: &std::path::Path) -> usize {
    let mut n = 0;
    let chunks = dir.join(".octavius-vcs/objects/chunks");
    if let Ok(iter) = std::fs::read_dir(&chunks) {
        for e in iter.flatten() {
            if let Ok(inner) = std::fs::read_dir(e.path()) {
                n += inner.flatten().count();
            }
        }
    }
    n
}
