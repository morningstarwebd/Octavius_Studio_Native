//! M-5 Batch A — acceptance witnesses for the journal/publication error contract
//! (2026-11-12). Crate-internal, compiled only under `#[cfg(test)]`.
//!
//! These witnesses pin the two "critical journal append failure" rules of the
//! M-5 Batch A remediation:
//!
//! A8 — a failure to journal `RefsPublished` AFTER a durable publication must
//!     not roll the publication back and must not silently succeed: the
//!     operation reports a marked failure, the branch head stays at the
//!     published target, the transaction is marked `RecoveryRequired`, and
//!     subsequent mutations are blocked.
//!
//! A9 — `resolve_post_publication_failure` with a failing `Committed` append must
//!     never report `Complete`: a `Committed` that did not reach disk is a lie,
//!     and the resolution must fall back to `RecoveryRequired`.

use super::*;
use crate::repository::RefsManifest;
use crate::transaction::{
    PostPublicationResolution, RecoveryEngine, RecoveryPolicy, RefsManifestSnapshot,
    StagingManager, TransactionEvent, TransactionEventKind, TransactionIntent, TransactionKind,
    TransactionManager, TransactionType, WorkingSnapshot,
};
use crate::transaction::RefsBeforeEvidence;
use octavius_core::fixtures::create_test_project;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn working_file(proj_dir: &Path, proj_id: &str) -> PathBuf {
    proj_dir.join(format!("{proj_id}.octavius"))
}

#[test]
fn m5_refs_published_breadcrumb_failure_does_not_roll_back_durable_publication() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-a8-breadcrumb-loss";

    let engine = crate::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");

    let p1 = create_test_project("m5-a8-v1");
    let v1 = engine
        .save_version(&p1, Some("v1".into()), None, None)
        .expect("save v1");
    let gen_after_v1 = RefsManifest::load(&engine.repo.root).unwrap().generation;
    let v1_head = engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .clone()
        .unwrap();

    // Arm the single-shot seam: the NEXT save's post-publication RefsPublished
    // breadcrumb append fails — but only for the repository root of this test.
    crate::transaction::refs_publication::test_faults::arm_refs_published_append_failure(&engine.repo.root);

    let mut p2 = p1.clone();
    p2.name = "m5-a8-v2".to_string();
    let result = engine.save_version(&p2, Some("v2".into()), None, None);

    let err = result.expect_err("the breadcrumb failure must surface as an operation error");
    let msg = err.to_string();
    assert!(
        msg.contains("RefsPublishedBreadcrumbLost"),
        "failure must be marked with the durable-publication breadcrumb marker, got: {msg}"
    );

    // The durable publication must NOT have been rolled back by the breadcrumb loss.
    let head_after = engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .clone()
        .expect("head after breadcrumb loss");
    assert_ne!(
        head_after, v1_head,
        "head must advance to the durably published v2 commit — a breadcrumb failure must never undo it"
    );
    assert_ne!(head_after, v1.commit_id);

    // The transaction must be marked RecoveryRequired and block further mutations.
    let blocked = TransactionManager::check_recovery_required(&engine.repo.root);
    assert!(
        blocked.is_err(),
        "a lost post-publication breadcrumb must block mutations until reconciled"
    );
    assert!(
        blocked.unwrap_err().to_string().contains("blocks state mutations"),
        "the blocking diagnostic must name the mutation block"
    );

    // Refs generation: exactly one advance — the publication that happened; no rollback, no double-bump.
    let manifest = RefsManifest::load(&engine.repo.root).unwrap();
    assert_eq!(manifest.generation, gen_after_v1 + 1, "generation must be exactly the v2 publication generation");
    assert_eq!(manifest.updated_by_txn.is_some(), true);
}

#[test]
fn m5_funnel_refuses_unverified_before_image() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-w4-before-image";

    let engine = crate::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let p1 = create_test_project("m5-w4-v1");
    engine.save_version(&p1, Some("v1".into()), None, None).unwrap();

    let manifest = RefsManifest::load(&engine.repo.root).unwrap();
    let evidence = RefsBeforeEvidence::from_manifest(&manifest).unwrap();

    // Case (a): the caller hands the funnel a modified before-image that no
    // longer matches its own evidence — the funnel must refuse before writing.
    let mut bogus = manifest.clone();
    bogus.generation = manifest.generation + 77;
    bogus.updated_by_txn = Some("intruder".to_string());
    let result = crate::transaction::refs_publication::publish_refs_transitions(
        &engine.repo,
        "tx-m5-w4-bogus",
        bogus,
        vec![],
        Some(&evidence),
        |_m| {},
    );
    let err = result.expect_err("an unverifiable before-image must be refused");
    assert!(
        err.to_string().contains("RefsBeforeImageMismatch"),
        "must refuse with the before-image diagnostic, got: {err}"
    );

    // Case (b): evidence matches the loaded image, but the on-disk manifest
    // moves underneath the caller before the save — the on-disk CAS refuses.
    let p2 = create_test_project("m5-w4-v2");
    engine.save_version(&p2, Some("v2".into()), None, None).unwrap();
    let result = crate::transaction::refs_publication::publish_refs_transitions(
        &engine.repo,
        "tx-m5-w4-drift",
        manifest,
        vec![],
        Some(&evidence),
        |_m| {},
    );
    let err = result.expect_err("a manifest that drifted before the save must be refused by CAS");
    assert!(
        err.to_string().contains("RefsManifestCasMismatch"),
        "must refuse with the on-disk CAS diagnostic, got: {err}"
    );

    // Neither refusal may bump the generation or write refs.
    let after = RefsManifest::load(&engine.repo.root).unwrap();
    assert_eq!(
        after.generation,
        evidence.before_generation + 1,
        "the refused publications must not consume the v2 generation bump"
    );
}

#[test]
fn m5_compensation_projection_sync_loss_fails_closed() {
    use crate::transaction::refs_publication::{refs_transition_id, RefsBeforeEvidence};

    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-w9-comp-projection";

    let engine = crate::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let p1 = create_test_project("m5-w9-v1");
    engine.save_version(&p1, Some("v1".into()), None, None).unwrap();
    let v1_head = engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .clone()
        .unwrap();
    let repo_root = engine.repo.root.clone();

    // The fixture provides the working file, as the desktop shell would have.
    let working_path = working_file(proj_dir, proj_id);
    let working_bytes = octavius_format::encode_project_file(&p1).unwrap();
    std::fs::write(&working_path, &working_bytes).unwrap();

    // The working file content as it stands AFTER setup — the evidence uses the live bytes.
    let before_bytes = fs::read(&working_path).unwrap();
    let before_hash = crate::canonical::sha256_hex(&before_bytes);

    // Seed a failed publication by hand (crash mid-publication with complete evidence).
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let initial_gen = manifest.generation;
    let before_evidence = RefsBeforeEvidence::from_manifest(&manifest).expect("evidence");
    let target_gen = initial_gen + 1;

    let target_bytes = octavius_format::encode_project_file(&create_test_project("m5-w9-target")).unwrap();
    let target_hash = crate::canonical::sha256_hex(&target_bytes);
    let _ = StagingManager::write_staging(&repo_root, "tx-m5-w9-orig", &target_bytes, &target_hash).unwrap();

    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let intent = TransactionIntent {
        id: "tx-m5-w9-orig".to_string(),
        operation: TransactionType::SaveVersion,
        before: crate::transaction::WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: before_hash.clone(),
            dirty: false,
            journal_seq: 0,
        },
        target: crate::transaction::WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref("tx-m5-w9-orig"),
        target_project_hash: target_hash.clone(),
        working_temp_ref: None,
        refs_generation_before: initial_gen,
        refs_generation_target: target_gen,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: crate::transaction::TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: crate::transaction::RecoveryPolicy::Rollback,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(1, "tx-m5-w9-orig", TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();
    RefsBeforeEvidence::journal(&repo_root, "tx-m5-w9-orig", &before_evidence).expect("evidence journal");

    let mut bumped = manifest.clone();
    bumped.generation = target_gen;
    bumped.updated_by_txn = Some("tx-m5-w9-orig".to_string());
    let target_manifest_hash = bumped.canonical_hash().unwrap();
    let seq = {
        let events = TransactionEvent::read_journal(&repo_root, "tx-m5-w9-orig").unwrap();
        events.last().map(|e| e.seq + 1).unwrap_or(2)
    };
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(seq, "tx-m5-w9-orig", TransactionEventKind::RefsTransitionPrepared, None, None, None)
            .with_payload(serde_json::json!({
                "target_manifest_hash": target_manifest_hash,
                "target_generation": target_gen,
                "target_updated_by_txn": "tx-m5-w9-orig",
                "transitions": [{
                    "transition_id": refs_transition_id(),
                    "transition_index": 0,
                    "op": "save_version",
                    "ref": {"scope": "whole_manifest"},
                    "before": manifest.to_value(),
                    "after": bumped.to_value(),
                }],
            })),
    )
    .unwrap();
    bumped.save(&repo_root, Some(initial_gen)).unwrap();

    drop(engine);

    // Arm the projection-sync seam for exactly this repository. The compensation
    // restore, which runs at open, rewrites projections AFTER the manifest is
    // durably replaced — that step must fail closed, leaving refs untouched.
    crate::repository::refs_manifest::arm_projection_sync_failure(&repo_root);

    let reopened = crate::VcsEngine::open_or_init(proj_dir, proj_id);
    assert!(
        reopened.is_err(),
        "a compensation whose projection rewrite fails must not open cleanly"
    );

    let manifest_after = RefsManifest::load(&repo_root).unwrap();
    assert_eq!(
        manifest_after.generation, target_gen + 1,
        "the failed compensation lands the durable restore at a monotonic generation, projections stale"
    );
    assert_eq!(
        manifest_after.branches.get("main").cloned().flatten(),
        Some(v1_head),
        "after the failed compensation the before-image refs are still in place"
    );
}

#[test]
fn m5_projection_sync_failure_does_not_roll_back_durable_publication() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-a10-projection-sync";

    let engine = crate::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");

    let p1 = create_test_project("m5-a10-v1");
    engine
        .save_version(&p1, Some("v1".into()), None, None)
        .expect("save v1");
    let v1_head = engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .clone()
        .unwrap();
    let gen_after_v1 = RefsManifest::load(&engine.repo.root).unwrap().generation;

    // Arm the seam: the next save's refs projection rewrite fails AFTER the
    // manifest has been durably published — but only for this test's repository.
    crate::repository::refs_manifest::arm_projection_sync_failure(&engine.repo.root);

    let mut p2 = p1.clone();
    p2.name = "m5-a10-v2".to_string();
    let result = engine.save_version(&p2, Some("v2".into()), None, None);

    let err = result.expect_err("the projection-sync failure must surface as an operation error");
    let msg = err.to_string();
    assert!(
        msg.contains("RefsProjectionSyncLost"),
        "the failure must carry the projection-sync marker, got: {msg}"
    );

    // The durable publication must NOT have been rolled back.
    let head_after = engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .clone()
        .expect("head after projection-sync loss");
    assert_ne!(head_after, v1_head, "head must advance — the durable publication is the committed state");

    let manifest = RefsManifest::load(&engine.repo.root).unwrap();
    assert_eq!(manifest.generation, gen_after_v1 + 1);
    let blocked = TransactionManager::check_recovery_required(&engine.repo.root);
    assert!(
        blocked.is_err(),
        "a projection-sync loss must block mutations until reconciled"
    );
    assert!(
        blocked.unwrap_err().to_string().contains("blocks state mutations"),
        "the blocking diagnostic must name the mutation block"
    );
}

#[test]
fn m5_resolve_post_publication_failure_never_reports_complete_when_committed_append_fails() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-a9-committed-append";
    let _engine = crate::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = proj_dir.join(".octavius-vcs");

    // Seed a working file.
    let p = create_test_project("m5-a9");
    let target_bytes = octavius_format::encode_project_file(&p).expect("encode");
    let target_hash = crate::canonical::sha256_hex(&target_bytes);
    let _ = fs::write(working_file(proj_dir, proj_id), &target_bytes);

    // Hand-craft a post-publication state: staging present and hash-valid; intent
    // with target hash; step >= 9 retry resolves in-process.
    let staging = StagingManager::write_staging(&repo_root, "tx-m5-a9", &target_bytes, &target_hash)
        .expect("staging");
    assert!(staging.exists());

    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let intent = TransactionIntent {
        id: "tx-m5-a9".to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref("tx-m5-a9"),
        target_project_hash: target_hash.clone(),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(1, "tx-m5-a9", TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();

    let view = TransactionManager::load_view(&repo_root, "tx-m5-a9").expect("view");
    // Arm the portable single-shot seam so read_journal succeeds while the
    // subsequent Committed append fails deterministically.
    crate::transaction::event::test_faults::arm_append_failure(
        &repo_root,
        TransactionEventKind::Committed,
    );

    let working_file_path = working_file(proj_dir, proj_id);
    let resolution = RecoveryEngine::resolve_post_publication_failure(
        &repo_root,
        &working_file_path,
        &view,
        10, // step >= 9 (post-publication retry)
    );
    assert!(
        matches!(resolution, PostPublicationResolution::RecoveryRequired { .. }),
        "a failing Committed append must resolve to RecoveryRequired, never Complete; got {resolution:?}"
    );
    let events = TransactionEvent::read_journal(&repo_root, "tx-m5-a9").expect("journal readable");
    assert!(
        events
            .iter()
            .any(|e| e.kind == TransactionEventKind::RecoveryRequired),
        "fallback must record RecoveryRequired in the journal, got: {events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|e| e.kind == TransactionEventKind::Committed),
        "Committed must not be present when its append failed"
    );
}


#[test]
fn m5_b1_resolve_post_publication_read_journal_failure_never_fabricates_seq() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-b1-resolve";
    let _engine = crate::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = proj_dir.join(".octavius-vcs");

    let p = create_test_project("m5-b1-v1");
    let target_bytes = octavius_format::encode_project_file(&p).expect("encode");
    let target_hash = crate::canonical::sha256_hex(&target_bytes);
    StagingManager::write_staging(&repo_root, "tx-m5-b1", &target_bytes, &target_hash)
        .expect("staging");

    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let intent = TransactionIntent {
        id: "tx-m5-b1".to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref("tx-m5-b1"),
        target_project_hash: target_hash,
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(1, "tx-m5-b1", TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();
    let view = TransactionManager::load_view(&repo_root, "tx-m5-b1").expect("view");

    crate::transaction::event::test_faults::arm_read_journal_failure(&repo_root);
    let working_file_path = working_file(proj_dir, proj_id);
    let resolution = RecoveryEngine::resolve_post_publication_failure(
        &repo_root,
        &working_file_path,
        &view,
        10,
    );
    assert!(
        matches!(resolution, PostPublicationResolution::RecoveryRequired { .. }),
        "unreadable journal must never report Complete, got: {resolution:?}"
    );
    let events = TransactionEvent::read_journal(&repo_root, "tx-m5-b1").expect("journal readable");
    assert_eq!(
        events.len(),
        1,
        "must not fabricate seq 2 when read_journal fails; got: {events:?}"
    );
}

#[test]
fn m5_b1_migration_recovery_read_journal_failure_never_fabricates_seq() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-b1-mig";
    let engine = crate::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = &engine.repo.root;

    let backup_dir = proj_dir.join(".octavius-vcs.bak-1");
    fs::create_dir_all(&backup_dir).unwrap();
    crate::migration::recovery::write_active_marker(repo_root, &backup_dir, 1, 2, 1000).unwrap();

    // Missing RefsBeforeEvidence makes restore unsafe -> refusal path calls
    // refuse_migration_with_recovery_required("migration_v1_to_v2", ...).
    let manifest = RefsManifest::load(repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let intent = TransactionIntent {
        id: "migration_v1_to_v2".to_string(),
        operation: TransactionType::MigrationRewrite,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: String::new(),
        target_project_hash: String::new(),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(repo_root).unwrap();
    TransactionEvent::append(
        repo_root,
        &TransactionEvent::new(
            1,
            "migration_v1_to_v2",
            TransactionEventKind::Pending,
            None,
            None,
            None,
        ),
    )
    .unwrap();

    crate::transaction::event::test_faults::arm_read_journal_failure(repo_root);
    let err = crate::migration::recovery::refuse_migration_with_recovery_required(
        repo_root,
        "migration_v1_to_v2",
        "RecoveryRequired: migration recovery refused to wipe the repository".to_string(),
    );
    let msg = err.to_string();
    assert!(
        msg.contains("RecoveryRequired:")
            && msg.contains("migration recovery refusal journal read failed:"),
        "error must preserve both primary refusal and read_journal failure; got: {msg}"
    );
    let events =
        TransactionEvent::read_journal(repo_root, "migration_v1_to_v2").expect("journal intact");
    assert_eq!(
        events.len(),
        1,
        "must not fabricate seq 2 when read_journal failed; got: {events:?}"
    );
}

#[test]
fn m5_b2_and_bf2_save_version_committed_read_or_append_failure_marks_refs_published_commit_lost() {
    // Part A: TransactionManager::commit read_journal failure (B-F2)
    {
        let dir = tempdir().unwrap();
        let proj_dir = dir.path();
        let engine = crate::VcsEngine::open_or_init(proj_dir, "m5-bf2-read").expect("engine");
        let p1 = create_test_project("bf2-v1");
        let _v1 = engine
            .save_version(&p1, Some("v1".into()), None, None)
            .expect("v1");
        let feat = engine
            .create_branch("feat-bf2", None, None)
            .expect("branch");
        let gen_before = RefsManifest::load(&engine.repo.root).unwrap().generation;

        let tx = TransactionManager::begin(
            &engine.repo,
            TransactionType::SwitchBranch,
            serde_json::json!({}),
            None,
        )
        .expect("begin");
        let before_ev = crate::transaction::read_before_evidence(&engine.repo.root, &tx.tx_id)
            .unwrap()
            .unwrap();
        engine
            .repo
            .publish_head_branch(&feat.id, &tx.tx_id, &before_ev)
            .unwrap();

        crate::transaction::event::test_faults::arm_read_journal_failure(&engine.repo.root);
        let commit_err = TransactionManager::commit(
            &engine.repo,
            tx.clone(),
            Some(feat.id.clone()),
            None,
            None,
        )
        .expect_err("read_journal failure inside commit must fail");
        let err = crate::operations::compensation_error(&engine.repo, tx, commit_err);
        let msg = err.to_string();
        assert!(
            msg.contains("RefsPublishedCommitLost"),
            "commit read_journal failure must report RefsPublishedCommitLost; got: {msg}"
        );
        assert_eq!(
            RefsManifest::load(&engine.repo.root).unwrap().head.branch.as_deref(),
            Some(feat.id.as_str()),
            "durable publication must NOT be rolled back"
        );
        assert_eq!(
            RefsManifest::load(&engine.repo.root).unwrap().generation,
            gen_before + 1
        );
        assert!(
            TransactionManager::check_recovery_required(&engine.repo.root).is_err(),
            "RecoveryRequired must block mutations after commit read_journal failure"
        );
    }

    // Part B: TransactionManager::commit Committed append failure -> RecoveryRequired + block
    {
        let dir = tempdir().unwrap();
        let proj_dir = dir.path();
        let engine = crate::VcsEngine::open_or_init(proj_dir, "m5-b2-append").expect("engine");
        let p1 = create_test_project("b2-v1");
        let v1 = engine
            .save_version(&p1, Some("v1".into()), None, None)
            .expect("v1");
        let gen_v1 = RefsManifest::load(&engine.repo.root).unwrap().generation;

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::Committed,
        );
        let mut p2 = p1.clone();
        p2.name = "b2-v2".to_string();
        let err = engine
            .save_version(&p2, Some("v2".into()), None, None)
            .expect_err("Committed append failure must surface");
        let msg = err.to_string();
        assert!(
            msg.contains("RefsPublishedCommitLost"),
            "Committed append failure must report RefsPublishedCommitLost; got: {msg}"
        );
        assert_ne!(
            engine
                .repo
                .get_head_branch()
                .unwrap()
                .head_commit_id
                .unwrap(),
            v1.commit_id,
            "durable publication must remain live"
        );
        assert_eq!(
            RefsManifest::load(&engine.repo.root).unwrap().generation,
            gen_v1 + 1
        );
        assert!(
            TransactionManager::check_recovery_required(&engine.repo.root).is_err(),
            "RecoveryRequired must block further mutations"
        );
        assert!(
            engine
                .save_version(&p2, Some("v3".into()), None, None)
                .is_err(),
            "subsequent save_version must be blocked while RecoveryRequired"
        );
    }
}

#[test]
fn m5_bf3_compensation_and_conflict_and_migration_preserve_recovery_required_append_errors() {
    // 1) save_version: Committed append fails AND RecoveryRequired append fails
    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "bf3-save").expect("engine");
        let p1 = create_test_project("bf3-v1");
        engine.save_version(&p1, None, None, None).expect("v1");

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::Committed,
        );
        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::RecoveryRequired,
        );
        let mut p2 = p1.clone();
        p2.name = "bf3-v2".to_string();
        let err = engine
            .save_version(&p2, None, None, None)
            .expect_err("dual failure must surface");
        let msg = err.to_string();
        assert!(
            msg.contains("RefsPublishedCommitLost") && msg.contains("RecoveryRequired journal"),
            "compensation_error must preserve both primary error and RecoveryRequired append failure; got: {msg}"
        );
    }

    // 2) abandon_conflict refusal: RecoveryRequired append failure is surfaced (not eprintln-swallowed)
    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "bf3-conflict").expect("engine");
        let p1 = create_test_project("bf3-c1");
        engine.save_version(&p1, None, None, None).expect("v1");
        let manifest = RefsManifest::load(&engine.repo.root).unwrap();
        let snap = RefsManifestSnapshot::from_manifest(&manifest);

        // Missing RefsBeforeEvidence -> abandon_conflict refuses to wipe.
        let txn_id = "tx-bf3-abandon";
        let intent = TransactionIntent {
            id: txn_id.to_string(),
            operation: TransactionType::SaveVersion,
            before: WorkingSnapshot::default(),
            target: WorkingSnapshot::default(),
            target_project_staging_ref: StagingManager::staging_ref(txn_id),
            target_project_hash: "deadbeef".to_string(),
            working_temp_ref: None,
            refs_generation_before: manifest.generation,
            refs_generation_target: manifest.generation + 1,
            refs_before: snap.clone(),
            refs_target: snap,
            kind: TransactionKind::Forward,
            compensates_txn_id: None,
            recovery_policy: RecoveryPolicy::CompleteTarget,
            metadata: serde_json::json!({}),
            created_at_ms: 1000,
        };
        intent.write_once(&engine.repo.root).unwrap();
        TransactionEvent::append(
            &engine.repo.root,
            &TransactionEvent::new(1, txn_id, TransactionEventKind::Pending, None, None, None),
        )
        .unwrap();
        TransactionEvent::append(
            &engine.repo.root,
            &TransactionEvent::new(
                2,
                txn_id,
                TransactionEventKind::Conflict,
                None,
                None,
                Some("test".to_string()),
            ),
        )
        .unwrap();

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::RecoveryRequired,
        );
        let err = crate::transaction::ConflictResolver::abandon_conflict(&engine.repo, txn_id)
            .expect_err("abandon_conflict refusal must fail");
        let msg = err.to_string();
        assert!(
            msg.contains("RecoveryRequired:")
                && msg.contains("additionally, journal append for RecoveryRequired failed:"),
            "abandon_conflict must surface RecoveryRequired append failure; got: {msg}"
        );
    }

    // 3) migration recovery refusal: RecoveryRequired append failure is surfaced
    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "bf3-mig").expect("engine");
        let backup_dir = dir.path().join(".octavius-vcs.bak-2");
        fs::create_dir_all(&backup_dir).unwrap();
        crate::migration::recovery::write_active_marker(&engine.repo.root, &backup_dir, 1, 2, 1000).unwrap();

        let manifest = RefsManifest::load(&engine.repo.root).unwrap();
        let snap = RefsManifestSnapshot::from_manifest(&manifest);
        let intent = TransactionIntent {
            id: "migration_v1_to_v2".to_string(),
            operation: TransactionType::MigrationRewrite,
            before: WorkingSnapshot::default(),
            target: WorkingSnapshot::default(),
            target_project_staging_ref: String::new(),
            target_project_hash: String::new(),
            working_temp_ref: None,
            refs_generation_before: manifest.generation,
            refs_generation_target: manifest.generation + 1,
            refs_before: snap.clone(),
            refs_target: snap,
            kind: TransactionKind::Forward,
            compensates_txn_id: None,
            recovery_policy: RecoveryPolicy::Rollback,
            metadata: serde_json::json!({}),
            created_at_ms: 1000,
        };
        intent.write_once(&engine.repo.root).unwrap();
        TransactionEvent::append(
            &engine.repo.root,
            &TransactionEvent::new(
                1,
                "migration_v1_to_v2",
                TransactionEventKind::Pending,
                None,
                None,
                None,
            ),
        )
        .unwrap();
        let before_ev = RefsBeforeEvidence::from_manifest(&manifest).unwrap();
        RefsBeforeEvidence::journal(&engine.repo.root, "migration_v1_to_v2", &before_ev).unwrap();
        let mut bumped = manifest.clone();
        bumped.generation = manifest.generation + 1;
        bumped.updated_by_txn = Some("migration_v1_to_v2".to_string());
        bumped
            .save_verified(&engine.repo.root, manifest.generation, &before_ev.before_manifest_hash)
            .unwrap();

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::RecoveryRequired,
        );
        let err = crate::migration::recover_interrupted_migration(dir.path())
            .expect_err("migration refusal must fail");
        let msg = err.to_string();
        assert!(
            msg.contains("RecoveryRequired:")
                && msg.contains("additionally, journal append for RecoveryRequired failed:"),
            "migration refusal must surface RecoveryRequired append failure; got: {msg}"
        );
    }
}

#[test]
fn m5_bf1_bypassed_operations_route_commit_failure_through_refs_published_commit_lost() {
    // Helper asserting Commit append failure neither rolls back durable refs nor skips RecoveryRequired.
    fn assert_commit_loss_preserved(repo_root: &Path, err: std::io::Error) {
        let msg = err.to_string();
        assert!(
            msg.contains("RefsPublishedCommitLost"),
            "expected RefsPublishedCommitLost marker, got: {msg}"
        );
        assert!(
            TransactionManager::check_recovery_required(repo_root).is_err(),
            "RecoveryRequired must be active after RefsPublishedCommitLost (err={msg}; views={:?})",
            TransactionManager::scan_all_views(repo_root)
        );
    }

    // 1. switch_branch
    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "bf1-switch").expect("engine");
        let p1 = create_test_project("bf1-sw-1");
        let v1 = engine.save_version(&p1, None, None, None).unwrap();
        let feat = engine
            .create_branch("feat", Some(v1.commit_id.clone()), None)
            .unwrap();

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::Committed,
        );
        let err = engine.switch_branch(&feat.id).expect_err("switch must fail");
        assert_commit_loss_preserved(&engine.repo.root, err);
        assert_eq!(
            RefsManifest::load(&engine.repo.root).unwrap().head.branch.as_deref(),
            Some(feat.id.as_str()),
            "switch_branch durable refs publication must NOT be rolled back"
        );
    }

    // 2. rollback_branch
    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "bf1-rb").expect("engine");
        let p1 = create_test_project("bf1-rb-1");
        let v1 = engine.save_version(&p1, None, None, None).unwrap();
        let mut p2 = p1.clone();
        p2.name = "bf1-rb-2".to_string();
        engine.save_version(&p2, None, None, None).unwrap();
        let head_branch = engine.repo.get_head_branch().unwrap().id;

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::Committed,
        );
        let err = engine
            .rollback_branch(&head_branch, &v1.commit_id)
            .expect_err("rollback_branch must fail");
        assert_commit_loss_preserved(&engine.repo.root, err);
        assert_eq!(
            engine.repo.get_head_branch().unwrap().head_commit_id.as_deref(),
            Some(v1.commit_id.as_str()),
            "rollback_branch durable refs publication must NOT be rolled back"
        );
    }

    // 3. repository::create_branch
    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "bf1-cb").expect("engine");
        let p1 = create_test_project("bf1-cb-1");
        let v1 = engine.save_version(&p1, None, None, None).unwrap();

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::Committed,
        );
        let err = engine
            .create_branch("feat-cb", Some(v1.commit_id.clone()), None)
            .expect_err("create_branch must fail");
        assert_commit_loss_preserved(&engine.repo.root, err);
        let manifest = RefsManifest::load(&engine.repo.root).unwrap();
        assert!(
            manifest.branch_meta.values().any(|b| b.name == "feat-cb"),
            "create_branch durable refs publication must remain intact"
        );
    }

    // 4. create_milestone_guarded
    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "bf1-cm").expect("engine");
        let p1 = create_test_project("bf1-cm-1");
        let v1 = engine.save_version(&p1, None, None, None).unwrap();

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::Committed,
        );
        let err = engine
            .create_milestone(&v1.commit_id, "M1", None, None, false)
            .expect_err("create_milestone must fail");
        assert_commit_loss_preserved(&engine.repo.root, err);
        assert!(
            engine
                .repo
                .list_milestones()
                .unwrap()
                .iter()
                .any(|m| m.name == "M1"),
            "milestone must remain published"
        );
    }

    // 5. update_milestone
    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "bf1-um").expect("engine");
        let p1 = create_test_project("bf1-um-1");
        let v1 = engine.save_version(&p1, None, None, None).unwrap();
        let m = engine
            .create_milestone(&v1.commit_id, "M-orig", None, None, false)
            .unwrap();

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::Committed,
        );
        let err = engine
            .update_milestone(&m.id, Some("M-updated"), None, None)
            .expect_err("update_milestone must fail");
        assert_commit_loss_preserved(&engine.repo.root, err);
        assert!(
            engine
                .repo
                .list_milestones()
                .unwrap()
                .iter()
                .any(|mr| mr.id == m.id && mr.name == "M-updated"),
            "updated milestone must remain published"
        );
    }

    // 6. delete_milestone
    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "bf1-dm").expect("engine");
        let p1 = create_test_project("bf1-dm-1");
        let v1 = engine.save_version(&p1, None, None, None).unwrap();
        let m = engine
            .create_milestone(&v1.commit_id, "M-del", None, None, false)
            .unwrap();

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::Committed,
        );
        let err = engine
            .delete_milestone(&m.id)
            .expect_err("delete_milestone must fail");
        assert_commit_loss_preserved(&engine.repo.root, err);
        assert!(
            !engine
                .repo
                .list_milestones()
                .unwrap()
                .iter()
                .any(|mr| mr.id == m.id),
            "deleted milestone must stay removed"
        );
    }

    // 7. create_safety_ref & delete_safety_ref
    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "bf1-cs").expect("engine");
        let p1 = create_test_project("bf1-cs-1");
        let v1 = engine.save_version(&p1, None, None, None).unwrap();

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::Committed,
        );
        let err = engine
            .repo
            .create_safety_ref("pin-1", &v1.commit_id, "test", None)
            .expect_err("create_safety_ref must fail");
        assert_commit_loss_preserved(&engine.repo.root, err);
        assert!(
            engine
                .repo
                .list_safety_refs()
                .unwrap()
                .iter()
                .any(|(name, _)| name == "pin-1"),
            "safety ref must remain published"
        );
    }

    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "bf1-ds").expect("engine");
        let p1 = create_test_project("bf1-ds-1");
        let v1 = engine.save_version(&p1, None, None, None).unwrap();
        engine
            .repo
            .create_safety_ref("pin-del", &v1.commit_id, "test", None)
            .unwrap();

        crate::transaction::event::test_faults::arm_append_failure(
            &engine.repo.root,
            TransactionEventKind::Committed,
        );
        let err = engine
            .repo
            .delete_safety_ref("pin-del")
            .expect_err("delete_safety_ref must fail");
        assert_commit_loss_preserved(&engine.repo.root, err);
        assert!(
            !engine
                .repo
                .list_safety_refs()
                .unwrap()
                .iter()
                .any(|(name, _)| name == "pin-del"),
            "safety ref deletion must remain published"
        );
    }
}

#[test]
fn m5_bf4_ambiguous_corrupt_compensation_fails_closed_instead_of_forking() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-bf4-scan";
    let engine = crate::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = &engine.repo.root;

    let p1 = create_test_project("bf4-v1");
    engine.save_version(&p1, None, None, None).unwrap();
    let manifest = RefsManifest::load(repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);

    let orig_id = "tx-bf4-orig";
    let intent = TransactionIntent {
        id: orig_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(orig_id),
        target_project_hash: "missing".to_string(),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(repo_root).unwrap();
    TransactionEvent::append(
        repo_root,
        &TransactionEvent::new(1, orig_id, TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();
    let orig_view = TransactionManager::load_view(repo_root, orig_id).expect("orig view");

    // Add a malformed sibling transaction on disk whose readable intent claims
    // to be a compensation for the original. Its journal is unreadable, so
    // recovery cannot prove it is safe to ignore: it must fail closed instead
    // of forking a second compensation. (Unrelated corruption is tolerated and
    // covered by the transaction lifecycle isolation test.)
    let bad_intent = TransactionIntent {
        id: "tx-bf4-corrupt".to_string(),
        kind: TransactionKind::CompensatingRollback,
        compensates_txn_id: Some(orig_id.to_string()),
        ..intent.clone()
    };
    bad_intent.write_once(repo_root).unwrap();
    let bad_journal = repo_root.join("transactions").join("tx-bf4-corrupt.events.jsonl");
    fs::write(&bad_journal, "{not-valid-json\n").unwrap();

    let err = RecoveryEngine::recover_transaction(
        repo_root,
        &working_file(proj_dir, proj_id),
        &orig_view,
        &[],
    )
    .expect_err("corrupt sibling journal must fail closed instead of forking compensation");
    assert!(
        err.kind() == std::io::ErrorKind::InvalidData || err.kind() == std::io::ErrorKind::Other,
        "unexpected error kind: {err:?}"
    );
    let comp_intents: Vec<_> = fs::read_dir(repo_root.join("transactions"))
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with("comp-"))
        .collect();
    assert!(
        comp_intents.is_empty(),
        "must not fork any compensating transaction when scan_all_views fails; found: {comp_intents:?}"
    );
}

#[test]
fn m5_bf5_run_compensation_resume_syncs_projections_and_resolve_conflict_acquires_lock() {
    // Part A: run_compensation resume when already Published rebuilds missing refs/heads projections.
    {
        let dir = tempdir().unwrap();
        let proj_dir = dir.path();
        let proj_id = "m5-bf5-proj";
        let engine = crate::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
        let repo_root = &engine.repo.root;

        let p1 = create_test_project("bf5-v1");
        let v1 = engine.save_version(&p1, None, None, None).unwrap();
        let wf_path = working_file(proj_dir, proj_id);
        let wf_bytes = crate::canonical::canonicalize_project(&p1).unwrap().0;
        fs::write(&wf_path, &wf_bytes).unwrap();
        let wf_hash = crate::canonical::sha256_hex(&wf_bytes);

        let before_manifest = RefsManifest::load(repo_root).unwrap();
        let comp_manifest = before_manifest.clone();

        // Simulate original tx + already-published compensation tx whose projections
        // were removed before CompensationCompleted.
        let orig_id = "tx-bf5-orig";
        let comp_id = format!("comp-{orig_id}");
        let orig_snap = RefsManifestSnapshot::from_manifest(&before_manifest);
        let orig_intent = TransactionIntent {
            id: orig_id.to_string(),
            operation: TransactionType::SaveVersion,
            before: WorkingSnapshot {
                active_branch: Some("main".to_string()),
                head_commit: Some(v1.commit_id.clone()),
                working_project_hash: wf_hash.clone(),
                dirty: false,
                journal_seq: 1,
            },
            target: WorkingSnapshot::default(),
            target_project_staging_ref: StagingManager::staging_ref(orig_id),
            target_project_hash: "missing".to_string(),
            working_temp_ref: None,
            refs_generation_before: before_manifest.generation,
            refs_generation_target: before_manifest.generation + 1,
            refs_before: orig_snap.clone(),
            refs_target: orig_snap,
            kind: TransactionKind::Forward,
            compensates_txn_id: None,
            recovery_policy: RecoveryPolicy::Rollback,
            metadata: serde_json::json!({}),
            created_at_ms: 1000,
        };
        orig_intent.write_once(repo_root).unwrap();
        TransactionEvent::append(
            repo_root,
            &TransactionEvent::new(1, orig_id, TransactionEventKind::Pending, None, None, None),
        )
        .unwrap();

        let comp_intent = TransactionIntent {
            id: comp_id.clone(),
            operation: TransactionType::SaveVersion,
            before: WorkingSnapshot::default(),
            target: WorkingSnapshot {
                active_branch: Some("main".to_string()),
                head_commit: Some(v1.commit_id.clone()),
                working_project_hash: wf_hash.clone(),
                dirty: false,
                journal_seq: 1,
            },
            target_project_staging_ref: String::new(),
            target_project_hash: wf_hash,
            working_temp_ref: None,
            refs_generation_before: comp_manifest.generation,
            refs_generation_target: comp_manifest.generation + 1,
            refs_before: RefsManifestSnapshot::from_manifest(&comp_manifest),
            refs_target: RefsManifestSnapshot::from_manifest(&comp_manifest),
            kind: TransactionKind::CompensatingRollback,
            compensates_txn_id: Some(orig_id.to_string()),
            recovery_policy: RecoveryPolicy::CompleteTarget,
            metadata: serde_json::json!({}),
            created_at_ms: 1001,
        };
        comp_intent.write_once(repo_root).unwrap();
        TransactionEvent::append(
            repo_root,
            &TransactionEvent::new(1, &comp_id, TransactionEventKind::Pending, Some(orig_id.to_string()), None, None),
        )
        .unwrap();
        let before_ev = RefsBeforeEvidence::from_manifest(&before_manifest).unwrap();
        RefsBeforeEvidence::journal(repo_root, &comp_id, &before_ev).unwrap();

        let mut published_manifest = comp_manifest.clone();
        published_manifest.generation = comp_manifest.generation + 1;
        published_manifest.updated_by_txn = Some(comp_id.clone());
        let target_hash = published_manifest.canonical_hash().unwrap();
        let seq = TransactionEvent::read_journal(repo_root, &comp_id)
            .unwrap()
            .last()
            .unwrap()
            .seq
            + 1;
        TransactionEvent::append(
            repo_root,
            &TransactionEvent::new(seq, &comp_id, TransactionEventKind::RefsTransitionPrepared, None, None, None)
                .with_payload(serde_json::json!({
                    "target_manifest_hash": target_hash,
                    "target_generation": published_manifest.generation,
                    "target_updated_by_txn": comp_id,
                    "transitions": [],
                })),
        )
        .unwrap();
        let comp_hash = comp_manifest.canonical_hash().unwrap();
        published_manifest
            .save_verified(repo_root, comp_manifest.generation, &comp_hash)
            .unwrap();

        // Remove refs/heads projection before resuming compensation.
        let heads_dir = repo_root.join("refs").join("heads");
        if heads_dir.exists() {
            fs::remove_dir_all(&heads_dir).unwrap();
        }
        let all_views = TransactionManager::scan_all_views(repo_root).unwrap();
        let orig_view = all_views.iter().find(|v| v.intent.id == orig_id).unwrap();
        let status = RecoveryEngine::recover_transaction(repo_root, &wf_path, orig_view, &all_views)
            .expect("resume compensation succeeds");
        assert_eq!(status, crate::transaction::TransactionStatus::RolledBack);
        assert!(
            heads_dir.join("main").exists(),
            "run_compensation Published-resume path must sync refs/heads projections"
        );
    }

    // Part B: ConflictResolver::resolve_conflict acquires RepoLock
    {
        let dir = tempdir().unwrap();
        let engine = crate::VcsEngine::open_or_init(dir.path(), "m5-bf5-lock").expect("engine");
        let p1 = create_test_project("bf5-lock-1");
        engine.save_version(&p1, None, None, None).unwrap();

        let _held = crate::transaction::RepoLock::acquire(&engine.repo.root, "external_holder")
            .expect("acquire external lock");
        let err = crate::transaction::ConflictResolver::resolve_conflict(
            &engine.repo,
            "any-conflict-tx",
            &p1,
        )
        .expect_err("resolve_conflict must respect RepoLock");
        assert_eq!(err.kind(), std::io::ErrorKind::WouldBlock);
        assert!(
            err.to_string().contains("RepositoryLocked"),
            "expected RepositoryLocked error, got: {err}"
        );
    }
}

#[test]
fn m5_cf4_concurrent_refs_manifest_publication_cas_contention_allows_single_winner() {
    let dir = tempdir().unwrap();
    let engine = crate::VcsEngine::open_or_init(dir.path(), "m5-cf4-cas").expect("engine");
    let p1 = create_test_project("cf4-v1");
    let v1 = engine.save_version(&p1, None, None, None).unwrap();
    let repo_root = engine.repo.root.clone();

    let initial = RefsManifest::load(&repo_root).unwrap();
    let g0 = initial.generation;

    // Journal RefsBeforeEvidence for two distinct transactions that observed the same manifest.
    for (idx, branch_id) in ["branch_a", "branch_b"].iter().enumerate() {
        let tx_id = format!("tx-cf4-{idx}");
        let mut target = initial.clone();
        target.generation = g0 + 1;
        target.updated_by_txn = Some(tx_id.clone());
        target
            .branches
            .insert((*branch_id).to_string(), Some(v1.commit_id.clone()));
        let intent = TransactionIntent {
            id: tx_id.clone(),
            operation: TransactionType::CreateBranch,
            before: WorkingSnapshot::default(),
            target: WorkingSnapshot::default(),
            target_project_staging_ref: String::new(),
            target_project_hash: String::new(),
            working_temp_ref: None,
            refs_generation_before: g0,
            refs_generation_target: g0 + 1,
            refs_before: RefsManifestSnapshot::from_manifest(&initial),
            refs_target: RefsManifestSnapshot::from_manifest(&target),
            kind: TransactionKind::Forward,
            compensates_txn_id: None,
            recovery_policy: RecoveryPolicy::Rollback,
            metadata: serde_json::json!({}),
            created_at_ms: 1000,
        };
        intent.write_once(&repo_root).unwrap();
        TransactionEvent::append(
            &repo_root,
            &TransactionEvent::new(1, &tx_id, TransactionEventKind::Pending, None, None, None),
        )
        .unwrap();
        let ev = crate::transaction::RefsBeforeEvidence::from_manifest(&initial).unwrap();
        crate::transaction::RefsBeforeEvidence::journal(&repo_root, &tx_id, &ev).unwrap();
    }

    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let mut handles = Vec::new();
    for (idx, branch_id) in ["branch_a", "branch_b"].iter().enumerate() {
        let root = repo_root.clone();
        let before = initial.clone();
        let commit_id = v1.commit_id.clone();
        let bar = std::sync::Arc::clone(&barrier);
        let b_id = (*branch_id).to_string();
        handles.push(std::thread::spawn(move || {
            let tx_id = format!("tx-cf4-{idx}");
            let mut after = before.clone();
            after.branches.insert(b_id.clone(), Some(commit_id.clone()));
            let ev = crate::transaction::RefsBeforeEvidence::from_manifest(&before).unwrap();
            let tr = crate::transaction::RefsTransition {
                transition_id: crate::transaction::refs_publication::refs_transition_id(),
                transition_index: 0,
                op: "create_branch".to_string(),
                r#ref: serde_json::json!({"branch_id": b_id}),
                before: serde_json::Value::Null,
                after: serde_json::json!({"commit": commit_id}),
            };
            bar.wait();
            crate::transaction::refs_publication::publish_refs_transitions_path(
                &root,
                &tx_id,
                before,
                vec![tr],
                Some(&ev),
                move |m| {
                    m.branches.insert(b_id.clone(), Some(commit_id.clone()));
                },
            )
            .map(|()| idx)
        }));
    }

    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let winners: Vec<usize> = results.iter().filter_map(|r| r.as_ref().ok().copied()).collect();
    let losers: Vec<&std::io::Error> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    assert_eq!(winners.len(), 1, "exactly one thread must win CAS: {results:?}");
    assert_eq!(losers.len(), 1, "exactly one thread must lose CAS: {results:?}");
    let loser_msg = losers[0].to_string();
    assert!(
        loser_msg.contains("RefsBeforeImageMismatch")
            || loser_msg.contains("RefsManifestCasMismatch")
            || loser_msg.contains("CAS generation mismatch"),
        "loser must fail via generation/before-image CAS check, got: {loser_msg}"
    );
    let final_manifest = RefsManifest::load(&repo_root).unwrap();
    assert_eq!(final_manifest.generation, g0 + 1);
    let winner_branch = if winners[0] == 0 { "branch_a" } else { "branch_b" };
    let loser_branch = if winners[0] == 0 { "branch_b" } else { "branch_a" };
    assert!(final_manifest.branches.contains_key(winner_branch));
    assert!(
        !final_manifest.branches.contains_key(loser_branch),
        "loser mutation must never overwrite winner"
    );
}

#[test]
fn m5_note_stage_best_effort_allows_intact_journal_and_fails_closed_on_torn_journal() {
    use crate::operations::note_stage_best_effort;
    use crate::transaction::PublicationStage;

    let dir = tempdir().unwrap();
    let engine = crate::VcsEngine::open_or_init(dir.path(), "m5-note-stage").expect("engine");
    let repo_root = &engine.repo.root;
    let p1 = create_test_project("note-stage-1");
    engine.save_version(&p1, None, None, None).unwrap();

    let manifest = RefsManifest::load(repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let tx_id = "tx-note-stage";
    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: "h".to_string(),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(repo_root).unwrap();
    TransactionEvent::append(
        repo_root,
        &TransactionEvent::new(1, tx_id, TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();

    // 1) Intact journal + failing best-effort append -> Ok(()) under best-effort policy
    for (stage, ev_kind) in [
        (PublicationStage::RefsPublished, TransactionEventKind::RefsPublished),
        (PublicationStage::WorkingFileSwapped, TransactionEventKind::WorkingFileSwapped),
        (PublicationStage::Verified, TransactionEventKind::Verified),
    ] {
        crate::transaction::event::test_faults::arm_append_failure(repo_root, ev_kind);
        note_stage_best_effort(&engine.repo, tx_id, stage)
            .expect("intact journal must continue under best-effort policy");
    }

    // 2) Torn journal + failing best-effort append -> Err(InvalidData) fail-closed
    let journal_path = TransactionEvent::journal_file_path(repo_root, tx_id);
    let mut f = fs::OpenOptions::new().append(true).open(&journal_path).unwrap();
    use std::io::Write;
    writeln!(f, "{{\"seq\":99").unwrap();
    drop(f);

    for (stage, ev_kind) in [
        (PublicationStage::RefsPublished, TransactionEventKind::RefsPublished),
        (PublicationStage::WorkingFileSwapped, TransactionEventKind::WorkingFileSwapped),
        (PublicationStage::Verified, TransactionEventKind::Verified),
    ] {
        crate::transaction::event::test_faults::arm_append_failure(repo_root, ev_kind);
        let err = note_stage_best_effort(&engine.repo, tx_id, stage)
            .expect_err("torn journal must fail closed even on best-effort stage");
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("journal integrity failure"));
    }
}


#[test]
fn m5_cf4_concurrent_refs_manifest_save_cas_contention_allows_single_winner() {
    let dir = tempdir().unwrap();
    let engine = crate::VcsEngine::open_or_init(dir.path(), "m5-cf4-save-cas").expect("engine");
    let p1 = create_test_project("cf4-save-v1");
    let v1 = engine.save_version(&p1, None, None, None).unwrap();
    let repo_root = engine.repo.root.clone();

    let initial = RefsManifest::load(&repo_root).unwrap();
    let g0 = initial.generation;

    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let mut handles = Vec::new();
    for (idx, branch_id) in ["save_branch_a", "save_branch_b"].iter().enumerate() {
        let root = repo_root.clone();
        let mut next = initial.clone();
        next.generation = g0 + 1;
        next.updated_by_txn = Some(format!("tx-cf4-save-{idx}"));
        next.branches
            .insert((*branch_id).to_string(), Some(v1.commit_id.clone()));
        let bar = std::sync::Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            bar.wait();
            next.save(&root, Some(g0)).map(|()| idx)
        }));
    }

    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let winners: Vec<usize> = results.iter().filter_map(|r| r.as_ref().ok().copied()).collect();
    let losers: Vec<&std::io::Error> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    assert_eq!(winners.len(), 1, "exactly one RefsManifest::save thread must win CAS: {results:?}");
    assert_eq!(losers.len(), 1, "exactly one RefsManifest::save thread must lose CAS: {results:?}");
    assert!(
        losers[0].to_string().contains("RefsManifestCasMismatch"),
        "loser must fail with RefsManifestCasMismatch, got: {}",
        losers[0]
    );
    let final_manifest = RefsManifest::load(&repo_root).unwrap();
    assert_eq!(final_manifest.generation, g0 + 1);
    let winner_branch = if winners[0] == 0 { "save_branch_a" } else { "save_branch_b" };
    let loser_branch = if winners[0] == 0 { "save_branch_b" } else { "save_branch_a" };
    assert!(final_manifest.branches.contains_key(winner_branch));
    assert!(!final_manifest.branches.contains_key(loser_branch));
}
