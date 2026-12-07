//! Crash recovery engine conforming to §10.8 Step 0 and Step 1.
//!
//! Reconstructs transaction state solely by folding event journals over intents.
//! Recovery is deterministic and idempotent.
//!
//! Compensation is a FIRST-CLASS, journaled, linked `CompensatingRollback`
//! transaction. Protocol:
//!   1. Original transaction `T` fails after (or during) publication.
//!   2. `T`'s compensation transaction `C` is journaled (`CompensatingRollback`,
//!      `compensates_txn_id = T.id`), appended `Pending` + `CompensationStarted`.
//!   3. Refs are absolutely restored from `T`'s immutable `refs_before` snapshot
//!      at the current generation + 1; the working file is restored from the
//!      BEFORE image staged at `T`'s begin (hash-verified swap).
//!   4. `C` appends `CompensationCompleted` + `Committed`; `T` appends `RolledBack`
//!      with `compensated_by_txn_id = C.id`.
//!
//! ANY interruption inside `C` is resumed by the same protocol: `C`'s journal is
//! authoritative for the restore steps; the refs restore is unconditional and
//! idempotent; the working-file restore re-verifies by hash. Re-running converges
//! deterministically to `RolledBack`.

use super::event::{TransactionEvent, TransactionEventKind};
use super::intent::TransactionIntent;
use super::manager::TransactionManager;
use super::staging::StagingManager;
use super::types::{
    PostPublicationResolution, RecoveryPolicy, RefsManifestSnapshot, TransactionKind,
    TransactionStatus,
};
use super::view::TransactionView;
use crate::canonical::sha256_hex;
use crate::repository::RefsManifest;
use std::fs;
use std::io;
use std::path::Path;

pub struct RecoveryEngine;

/// Reads and hashes the working file. A missing working file is not an error —
/// it hashes to "". Any OTHER read failure is a hard error: never guess at
/// pre-transaction bytes we cannot verify.
fn working_file_hash(working_file_path: &Path) -> io::Result<String> {
    if working_file_path.exists() {
        Ok(sha256_hex(&fs::read(working_file_path)?))
    } else {
        Ok(String::new())
    }
}

/// Returns the next journal seq for `txn_id`. A read failure is a hard error —
/// never a silent fallback (a wrong seq poisoned the monotonic-fold invariant
/// and wedged the journal). Callers must propagate or fail closed.
fn next_seq_for(repo_root: &Path, txn_id: &str) -> io::Result<u64> {
    let events = TransactionEvent::read_journal(repo_root, txn_id)?;
    Ok(events.last().map(|e| e.seq + 1).unwrap_or(2))
}

fn append_kind(
    repo_root: &Path,
    txn_id: &str,
    kind: TransactionEventKind,
    compensates_txn_id: Option<String>,
    compensated_by_txn_id: Option<String>,
    note: Option<String>,
) -> io::Result<()> {
    let seq = next_seq_for(repo_root, txn_id)?;
    TransactionEvent::append(
        repo_root,
        &TransactionEvent::new(seq, txn_id, kind, compensates_txn_id, compensated_by_txn_id, note),
    )
}

/// Looks up the linked compensation transaction for `orig_id`, if any.
/// Prefers the supplied view snapshot; when the snapshot is incomplete (callers
/// routinely pass only the original transaction), rescans the journal from disk
/// so crash-resume resumptions never fork a second compensation transaction.
fn linked_compensation<'a>(all_views: &'a [TransactionView], orig_id: &str) -> Option<&'a TransactionView> {
    all_views.iter().find(|v| {
        v.intent.kind == TransactionKind::CompensatingRollback
            && v.intent.compensates_txn_id.as_deref() == Some(orig_id)
    })
}

/// Disk-backed lookup: the view snapshot callers hold is often a single transaction.
/// Rescan the journal to find an existing compensating transaction rather than fork one.
fn linked_compensation_on_disk(
    all_views: &[TransactionView],
    repo_root: &Path,
    orig_id: &str,
) -> io::Result<Option<TransactionView>> {
    if let Some(found) = linked_compensation(all_views, orig_id) {
        return Ok(Some(found.clone()));
    }
    let inventory = TransactionManager::scan_inventory(repo_root)?;
    if let Some(found) = inventory.views.iter().find(|v| {
        v.intent.kind == TransactionKind::CompensatingRollback
            && v.intent.compensates_txn_id.as_deref() == Some(orig_id)
    }) {
        return Ok(Some(found.clone()));
    }
    // A corrupt entry whose readable intent claims to compensate this
    // transaction cannot be ignored: creating a second compensation would fork
    // the rollback. Unrelated corruption must not block this recovery.
    for corrupt in &inventory.corrupt {
        if let Some(intent) = &corrupt.intent {
            if intent.kind == TransactionKind::CompensatingRollback
                && intent.compensates_txn_id.as_deref() == Some(orig_id)
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Recovery blocked: the compensation transaction '{}' for '{orig_id}' has an \
                         unreadable journal ({}); repair it before resuming",
                        intent.id, corrupt.reason
                    ),
                ));
            }
        }
    }
    Ok(None)
}

impl RecoveryEngine {
    /// Recovers a single transaction `T` per §10.8 Step 0 and Step 1.
    pub fn recover_transaction(
        repo_root: &Path,
        working_file_path: &Path,
        view: &TransactionView,
        all_views: &[TransactionView],
    ) -> io::Result<TransactionStatus> {
        if view.status.is_terminal() {
            return Ok(view.status);
        }

        // Recovery never auto-resolves an operator-flagged state. Conflict and
        // RecoveryRequired block mutations until explicitly reconciled.
        if matches!(view.status, TransactionStatus::RecoveryRequired | TransactionStatus::Conflict) {
            return Ok(view.status);
        }

        // --- Step 0: linked compensation transaction exists (recovery-created) or
        //     this IS a CompensatingRollback transaction (resume it itself) ---
        if view.intent.kind == TransactionKind::CompensatingRollback {
            return Ok(Self::run_compensation(repo_root, working_file_path, view, all_views)?);
        }

        if let Some(comp) = linked_compensation_on_disk(all_views, repo_root, &view.intent.id)? {
            let comp_id = comp.intent.id.clone();
            match comp.status {
                TransactionStatus::Committed => {
                    // Compensation finished; close the original transaction.
                    append_kind(
                        repo_root,
                        &view.intent.id,
                        TransactionEventKind::RolledBack,
                        None,
                        Some(comp_id.clone()),
                        Some("Compensated by committed rollback transaction".to_string()),
                    )?;
                    StagingManager::clean_staging(repo_root, &view.intent.id);
                    return Ok(TransactionStatus::RolledBack);
                }
                TransactionStatus::Pending => {
                    Self::run_compensation(repo_root, working_file_path, &comp, all_views)?;
                    // Only a COMMITTED compensation closes the original as RolledBack.
                    let comp_after = TransactionManager::load_view(repo_root, &comp_id)?;
                    if comp_after.status == TransactionStatus::Committed
                        && !TransactionManager::load_view(repo_root, &view.intent.id)?
                            .status
                            .is_terminal()
                    {
                        append_kind(
                            repo_root,
                            &view.intent.id,
                            TransactionEventKind::RolledBack,
                            None,
                            Some(comp_id.clone()),
                            Some("Compensated by committed rollback transaction".to_string()),
                        )?;
                        StagingManager::clean_staging(repo_root, &view.intent.id);
                    }
                    let orig_after = TransactionManager::load_view(repo_root, &view.intent.id)?;
                    return Ok(orig_after.status);
                }
                TransactionStatus::Conflict | TransactionStatus::RecoveryRequired => {
                    // Both remain operator-blocked.
                    return Ok(comp.status);
                }
                TransactionStatus::RolledBack => {
                    // Compensation itself rolled back?? Convert to error: impossible state.
                    append_kind(
                        repo_root,
                        &view.intent.id,
                        TransactionEventKind::Conflict,
                        None,
                        None,
                        Some(format!(
                            "Recovery conflict: compensation '{comp_id}' reports RolledBack"
                        )),
                    )?;
                    return Ok(TransactionStatus::Conflict);
                }
            }
        }

        let manifest = RefsManifest::load(repo_root)?;
        let current_gen = manifest.generation;

        let working_hash = working_file_hash(working_file_path)?;

        let before_hash = &view.intent.before.working_project_hash;
        let target_hash = &view.intent.target_project_hash;
        let gen_before = view.intent.refs_generation_before;
        let gen_target = view.intent.refs_generation_target;

        // Evidence-based publication classification. Journal-read failures are
        // hard errors (open fails closed). Legacy evidence-free transactions
        // refuse automatic restoration — the only honest recovery for them is
        // rolling back in place when nothing was provably published; anything
        // else is RecoveryRequired, never a blind restore or a silent Commit.
        let before_evidence = crate::transaction::read_before_evidence(repo_root, &view.intent.id)?;
        let prepared = crate::transaction::read_prepared_payload(repo_root, &view.intent.id)?;
        let evidence_free = before_evidence.is_none() && prepared.is_none();
        let classification = crate::transaction::classify_refs_publication(
            before_evidence.as_ref(),
            prepared.as_ref(),
            &manifest,
        )?;

        // Case A: Working file == before && generation == gen_before — and,
        // when evidenced, refs provably unpublished. Legacy journals may take
        // the same path: nothing published, so rolling back in place is honest
        // and touches no refs.
        if (working_hash == *before_hash || before_hash.is_empty())
            && current_gen == gen_before
            && (classification == crate::transaction::RefsPublicationClassification::NotPublished
                || evidence_free)
        {
            let note = if before_evidence.is_some() {
                "Recovered in place to pre-transaction state".to_string()
            } else {
                "legacy journal: no publication observed (generation unchanged); rolled back in place".to_string()
            };
            append_kind(
                repo_root,
                &view.intent.id,
                TransactionEventKind::RolledBack,
                None,
                None,
                Some(note),
            )?;
            StagingManager::clean_staging(repo_root, &view.intent.id);
            return Ok(TransactionStatus::RolledBack);
        }

        // Case B: Working file == target && refs provably published as THIS
        // transaction's target image (whole-manifest canonical hash). A
        // generation match is never sufficient — an unrelated publisher can
        // land on the same generation.
        if !target_hash.is_empty()
            && working_hash == *target_hash
            && classification == crate::transaction::RefsPublicationClassification::Published
            && (current_gen == gen_target || current_gen == gen_before)
        {
            manifest.sync_projections(repo_root)?;
            append_kind(
                repo_root,
                &view.intent.id,
                TransactionEventKind::Committed,
                None,
                None,
                Some("Recovered forward to committed target state".to_string()),
            )?;
            StagingManager::clean_staging(repo_root, &view.intent.id);
            return Ok(TransactionStatus::Committed);
        }

        // Working file carries THIS transaction's target bytes but the refs
        // evidence does not prove publication of the corresponding refs image:
        // refuse to commit — an unrelated publication must never satisfy this
        // transaction's commit condition.
        if !target_hash.is_empty() && working_hash == *target_hash {
            let e = io::Error::new(
                io::ErrorKind::Other,
                format!(
                    "Recovery refused: working file matches the target image but the refs classification \
                     is not Published (working bytes coincided, or the manifest drifted). Refusing to \
                     report this transaction as committed; the repository is marked RecoveryRequired."
                ),
            );
            append_kind(
                repo_root,
                &view.intent.id,
                TransactionEventKind::RecoveryRequired,
                None,
                None,
                Some(format!("Recovery refused ({e})")),
            )?;
            return Ok(TransactionStatus::RecoveryRequired);
        }

        // Reference-only publication (no working-file content): if refs are
        // provably published as this transaction's target image and the working
        // file is untouched, the publication IS the deliverable — commit it.
        if target_hash.is_empty()
            && classification == crate::transaction::RefsPublicationClassification::Published
            && (working_hash == *before_hash || before_hash.is_empty())
        {
            manifest.sync_projections(repo_root)?;
            append_kind(
                repo_root,
                &view.intent.id,
                TransactionEventKind::Committed,
                None,
                None,
                Some("Recovered forward to committed reference-only publication".to_string()),
            )?;
            StagingManager::clean_staging(repo_root, &view.intent.id);
            return Ok(TransactionStatus::Committed);
        }

        // Case C: Generation == gen_target but working file is still before
        // (crash between the refs publication and the working-file swap).
        // Only reachable when the refs image provably is THIS transaction's
        // publication — generation parity alone is never sufficient.
        if current_gen == gen_target
            && classification == crate::transaction::RefsPublicationClassification::Published
            && (working_hash == *before_hash || before_hash.is_empty())
        {
            if view.intent.recovery_policy == RecoveryPolicy::CompleteTarget
                && !target_hash.is_empty()
            {
                let staging_path = StagingManager::staging_file_path(repo_root, &view.intent.id);
                if staging_path.exists() {
                    let staging_bytes = fs::read(&staging_path)?;
                    if sha256_hex(&staging_bytes) == *target_hash {
                        if let Ok(loaded) = octavius_format::decode(&staging_bytes) {
                            if crate::relationships::validate_project_relationships(&loaded.project).is_ok() {
                                let temp_path = StagingManager::working_temp_path(working_file_path, &view.intent.id);
                                StagingManager::materialize_working_temp(&staging_path, &temp_path, target_hash)?;
                                StagingManager::atomic_swap_working_file(&temp_path, working_file_path)?;
                                manifest.sync_projections(repo_root)?;

                                append_kind(
                                    repo_root,
                                    &view.intent.id,
                                    TransactionEventKind::Committed,
                                    None,
                                    None,
                                    Some("Completed target installation from verified staging".to_string()),
                                )?;
                                StagingManager::clean_staging(repo_root, &view.intent.id);
                                return Ok(TransactionStatus::Committed);
                            }
                        }
                    }
                }

                // Staging invalid or validation failed -> Conflict
                append_kind(
                    repo_root,
                    &view.intent.id,
                    TransactionEventKind::Conflict,
                    None,
                    None,
                    Some("Recovery conflict: target staging missing or invalid".to_string()),
                )?;
                return Ok(TransactionStatus::Conflict);
            } else {
                // Recovery policy is Rollback -> journaled CompensatingRollback
                return Self::recover_via_compensation(repo_root, working_file_path, view, all_views);
            }
        }

        // Evidence-free transactions in an unexplained refs state are refused
        // with RecoveryRequired (the refusal contract for evidence-free legacy
        // journals). Evidenced transactions land here only for states their
        // publication cannot explain — that is Conflict.
        if evidence_free {
            append_kind(
                repo_root,
                &view.intent.id,
                TransactionEventKind::RecoveryRequired,
                None,
                None,
                Some(
                    "RecoveryRequired: no evidence chain journaled for this transaction; \
                     refusing to adjudicate an unexplainable refs state"
                        .to_string(),
                ),
            )?;
            return Ok(TransactionStatus::RecoveryRequired);
        }

        // Evidenced, still unexplainable: Conflict. Recovery never auto-resolves
        // an ambiguous state.
        append_kind(
            repo_root,
            &view.intent.id,
            TransactionEventKind::Conflict,
            None,
            None,
            Some(format!(
                "Recovery conflict: generation {} not explained by transaction (before={}, target={})",
                current_gen, gen_before, gen_target
            )),
        )?;
        Ok(TransactionStatus::Conflict)
    }

    /// Creates a first-class CompensatingRollback transaction linked to `orig_id`
    /// when one does not exist yet, then resumes it. Returns the ORIGINAL
    /// transaction's status, resolved via the linked compensation (RolledBack on
    /// success). Idempotent: safe to call at any time, including crash-resume.
    pub fn recover_via_compensation(
        repo_root: &Path,
        working_file_path: &Path,
        orig: &TransactionView,
        all_views: &[TransactionView],
    ) -> io::Result<TransactionStatus> {
        // 1. Ensure a compensation transaction exists and is journaled. The
        // caller-held view snapshot may be a single transaction; rescan the disk
        // journal so a crash-resume never forks a second compensating transaction.
        let comp = match linked_compensation_on_disk(all_views, repo_root, &orig.intent.id)? {
            Some(existing) => existing.clone(),
            None => {
                let comp_id = uuid::Uuid::new_v4().to_string();
                let current = RefsManifest::load(repo_root)?;
                let comp_intent_id = comp_id.clone();
                let comp_intent = TransactionIntent {
                    id: comp_intent_id.clone(),
                    operation: orig.intent.operation,
                    before: orig.intent.target.clone(),
                    target: orig.intent.before.clone(),
                    target_project_staging_ref: StagingManager::staging_ref(&comp_intent_id),
                    target_project_hash: String::new(), // refs-only compensation; no artificial hashes
                    working_temp_ref: None,
                    refs_generation_before: current.generation,
                    refs_generation_target: current.generation + 1,
                    refs_before: RefsManifestSnapshot::from_manifest(&current),
                    refs_target: orig.intent.refs_before.clone(),
                    kind: TransactionKind::CompensatingRollback,
                    compensates_txn_id: Some(orig.intent.id.clone()),
                    recovery_policy: RecoveryPolicy::Rollback,
                    metadata: serde_json::json!({"compensates": orig.intent.id}),
                    created_at_ms: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as i64,
                };
                comp_intent.write_once(repo_root)?;
                append_kind(
                    repo_root,
                    &comp_intent.id,
                    TransactionEventKind::Pending,
                    Some(orig.intent.id.clone()),
                    None,
                    None,
                )?;
                // Begin-time before-image evidence for the compensator itself
                // (journaled; the compensator publishes refs atomically under
                // the same protocol). Shares the exact encoder begin and migration use.
                let comp_evidence = crate::transaction::RefsBeforeEvidence::from_manifest(&current)?;
                crate::transaction::RefsBeforeEvidence::journal(repo_root, &comp_intent.id, &comp_evidence)?;
                TransactionManager::load_view(repo_root, &comp_intent.id)?
            }
        };

        // 2. Resume/execute the compensation.
        Self::run_compensation(repo_root, working_file_path, &comp, all_views)?;

        // 3. Close the original transaction with the compensation link — but only
        //    when the compensation actually restored the before-image (comp terminal
        //    Committed). Any other comp outcome leaves the original untouched.
        let comp_after = TransactionManager::load_view(repo_root, &comp.intent.id)?;
        if comp_after.status == TransactionStatus::Committed
            && !TransactionManager::load_view(repo_root, &orig.intent.id)?
                .status
                .is_terminal()
        {
            append_kind(
                repo_root,
                &orig.intent.id,
                TransactionEventKind::RolledBack,
                None,
                Some(comp.intent.id.clone()),
                Some("Compensated by committed rollback transaction".to_string()),
            )?;
            StagingManager::clean_staging(repo_root, &orig.intent.id);
        }
        let orig_after = TransactionManager::load_view(repo_root, &orig.intent.id)?;
        Ok(orig_after.status)
    }

    /// Executes (or resumes) the compensation protocol for view `comp`.
    ///
    /// Idempotency contract: refs restoration is an ABSOLUTE restore from the
    /// ORIGINAL transaction's immutable `refs_before` at `current.generation + 1`;
    /// the working file is restored from the BEFORE image staged at the original
    /// transaction's begin (or from the caller's verified copy) and re-verified by
    /// hash. Re-running is always safe.
    fn run_compensation(
        repo_root: &Path,
        working_file_path: &Path,
        comp: &TransactionView,
        all_views: &[TransactionView],
    ) -> io::Result<TransactionStatus> {
        if comp.status.is_terminal() {
            return Ok(comp.status);
        }
        if matches!(comp.status, TransactionStatus::RecoveryRequired | TransactionStatus::Conflict) {
            return Ok(comp.status);
        }

        let comp_id = comp.intent.id.clone();
        let orig_id = match comp.intent.compensates_txn_id.clone() {
            Some(id) => id,
            None => {
                append_kind(
                    repo_root,
                    &comp_id,
                    TransactionEventKind::Conflict,
                    None,
                    None,
                    Some("Compensation transaction without compensates link".to_string()),
                )?;
                return Ok(TransactionStatus::Conflict);
            }
        };
        let orig = match all_views.iter().find(|v| v.intent.id == orig_id) {
            Some(v) => v.clone(),
            None => match TransactionManager::load_view(repo_root, &orig_id) {
                Ok(v) => v,
                Err(e) => {
                    append_kind(
                        repo_root,
                        &comp_id,
                        TransactionEventKind::Conflict,
                        None,
                        None,
                        Some(format!("Original transaction '{orig_id}' unreadable: {e}")),
                    )?;
                    return Ok(TransactionStatus::Conflict);
                }
            },
        };
        let before_hash = &orig.intent.before.working_project_hash;

        // 1. Mark compensation started (idempotent breadcrumb).
        if !comp.compensation_started {
            append_kind(
                repo_root,
                &comp_id,
                TransactionEventKind::CompensationStarted,
                Some(orig_id.clone()),
                None,
                None,
            )?;
        }

        // 2. Evidence-gated, funneled compensation of the refs publication.
        //    The compensation transaction publishes refs as a first-class
        //    publication: its own before-image is verified, its own prepared
        //    evidence is journaled before the write, and both classifications
        //    are consulted. A crash during compensation resumes deterministically:
        //    on resume, the compensation classifies its own publication and
        //    either finishes or refuses — it never overwrites an unrelated
        //    manifest and never wedges.
        let current = RefsManifest::load(repo_root)?;
        let orig_before_evidence = crate::transaction::read_before_evidence(repo_root, &orig_id)?;
        let orig_prepared = crate::transaction::read_prepared_payload(repo_root, &orig_id)?;
        let orig_classification = crate::transaction::classify_refs_publication(
            orig_before_evidence.as_ref(),
            orig_prepared.as_ref(),
            &current,
        )?;

        // Reseal the compensation's before-image evidence if it is missing: a
        // crash or IO error between the `Pending` append and the evidence append
        // leaves a resumable transaction that cannot be classified from nothing.
        // Re-journal evidence from the CURRENT manifest — sound only while no
        // publication has landed since compensation was created.
        let mut comp_evidence = crate::transaction::read_before_evidence(repo_root, &comp_id)?;
        let comp_prepared_seen = crate::transaction::read_prepared_payload(repo_root, &comp_id)?.is_some();
        if comp_evidence.is_none() && !comp_prepared_seen && comp.intent.refs_generation_before == current.generation {
            let fresh = crate::transaction::RefsBeforeEvidence::from_manifest(&current)?;
            crate::transaction::RefsBeforeEvidence::journal(repo_root, &comp_id, &fresh)?;
            comp_evidence = Some(fresh);
        }
        let comp_prepared = crate::transaction::read_prepared_payload(repo_root, &comp_id)?;
        let comp_classification = crate::transaction::classify_refs_publication(
            comp_evidence.as_ref(),
            comp_prepared.as_ref(),
            &current,
        )?;

        match orig_classification {
            crate::transaction::RefsPublicationClassification::Published => {
                if comp_classification != crate::transaction::RefsPublicationClassification::Published {
                    if comp_classification == crate::transaction::RefsPublicationClassification::NotPublished {
                        // Funnel the restore: before-image is the CURRENT manifest, target is the
                        // original transaction's before-image, applied via the shared publication path.
                        let target_image_value = orig
                            .intent
                            .refs_before
                            .to_manifest(current.generation + 1, Some(comp_id.clone()))
                            .to_value();
                        let transitions = vec![crate::transaction::RefsTransition {
                            transition_id: crate::transaction::refs_transition_id(),
                            transition_index: 0,
                            op: "compensate_rollback".to_string(),
                            r#ref: serde_json::json!({"scope": "whole_manifest"}),
                            before: current.to_value(),
                            after: target_image_value,
                        }];
                        crate::transaction::refs_publication::publish_refs_transitions_path(
                            repo_root,
                            &comp_id,
                            current.clone(),
                            transitions,
                            comp_evidence.as_ref(),
                            |m| {
                                *m = orig
                                    .intent
                                    .refs_before
                                    .to_manifest(m.generation + 1, Some(comp_id.clone()))
                            },
                        )?;
                        // Verify the restored image by reload and reclassification.
                        let restored = RefsManifest::load(repo_root)?;
                        let after_classification = crate::transaction::classify_refs_publication(
                            crate::transaction::read_before_evidence(repo_root, &comp_id)?.as_ref(),
                            crate::transaction::read_prepared_payload(repo_root, &comp_id)?.as_ref(),
                            &restored,
                        )?;
                        if after_classification != crate::transaction::RefsPublicationClassification::Published {
                            append_kind(
                                repo_root,
                                &comp_id,
                                TransactionEventKind::RecoveryRequired,
                                Some(orig_id.clone()),
                                None,
                                Some(
                                    "CompensationRefused: restored manifest was not the compensation target image (post-publication verification failed)"
                                        .to_string(),
                                ),
                            )?;
                            return Err(io::Error::new(
                                io::ErrorKind::Other,
                                "CompensationRefused: restored manifest failed post-publication verification",
                            ));
                        }
                    } else {
                        // Compensation evidence inconsistent (crash mid-compensation left an
                        // unexplainable state, or the journal was tampered with): refuse.
                        let e = io::Error::new(
                            io::ErrorKind::Other,
                            "CompensationRefused: the compensation's refs state is neither the exact \
                             before image nor the proven target; refusing to overwrite it. \
                             The repository remains RecoveryRequired.",
                        );
                        append_kind(
                            repo_root,
                            &comp_id,
                            TransactionEventKind::RecoveryRequired,
                            Some(orig_id.clone()),
                            None,
                            Some(format!("CompensationRefused: {e}")),
                        )?;
                        return Err(e);
                    }
                }
            }
            crate::transaction::RefsPublicationClassification::NotPublished => {
                // Refs were never published by the failed transaction — nothing to restore.
                // If the compensation itself reports Inconsistent, its evidence cannot be
                // trusted and the repository must not silently converge either.
                if comp_classification == crate::transaction::RefsPublicationClassification::Inconsistent {
                    let e = io::Error::new(
                        io::ErrorKind::Other,
                        "CompensationRefused: the compensation's own refs state is unexplainable; refusing to converge. The repository remains RecoveryRequired.",
                    );
                    append_kind(
                        repo_root,
                        &comp_id,
                        TransactionEventKind::RecoveryRequired,
                        Some(orig_id.clone()),
                        None,
                        Some(format!("CompensationRefused: {e}")),
                    )?;
                    return Err(e);
                }
            }
            crate::transaction::RefsPublicationClassification::Inconsistent => {
                if comp_classification == crate::transaction::RefsPublicationClassification::Published {
                    // The compensation itself already reinstated the before-image durably.
                    // The original transaction's commit outcome is unachievable by evidence
                    // — but the rollback that matters is complete: the failed operation's
                    // effects were undone by the (proven) compensating publication.
                    // Converge: proceed to close the original as RolledBack.
                    // Re-sync derived projections in case compensation crashed after
                    // publishing refs.json (e.g., RefsProjectionSyncLost) before closing.
                    current.sync_projections(repo_root)?;
                } else {
                    let e = io::Error::new(
                        io::ErrorKind::Other,
                        "CompensationRefused: current refs state is neither the exact target-image \
                         nor the exact before-image of the failed transaction; refusing to overwrite \
                         it. The repository remains RecoveryRequired.",
                    );
                    append_kind(
                        repo_root,
                        &comp_id,
                        TransactionEventKind::RecoveryRequired,
                        Some(orig_id.clone()),
                        None,
                        Some(format!("CompensationRefused: {e}")),
                    )?;
                    return Err(e);
                }
            }
        }

        // 3. Working file restore (skip when hashes already match).
        if working_file_hash(working_file_path)? != *before_hash {
            if before_hash.is_empty() {
                // No BEFORE image existed: working file absent or irrelevant — leave it.
            } else {
                let before_staged = StagingManager::before_staging_file_path(repo_root, &orig_id);
                if !before_staged.exists() {
                    append_kind(
                        repo_root,
                        &comp_id,
                        TransactionEventKind::Conflict,
                        Some(orig_id.clone()),
                        None,
                        Some("Recovery conflict: before-image staging missing and working file diverged".to_string()),
                    )?;
                    return Ok(TransactionStatus::Conflict);
                }
                let temp_path = StagingManager::working_temp_path(working_file_path, &orig_id);
                StagingManager::materialize_working_temp(&before_staged, &temp_path, before_hash)?;
                StagingManager::atomic_swap_working_file(&temp_path, working_file_path)?;
                let on_disk = working_file_hash(working_file_path)?;
                if &on_disk != before_hash {
                    append_kind(
                        repo_root,
                        &comp_id,
                        TransactionEventKind::Conflict,
                        Some(orig_id.clone()),
                        None,
                        Some("Recovery conflict: working file restore verification failed".to_string()),
                    )?;
                    return Ok(TransactionStatus::Conflict);
                }
            }
        }

        // 4. Compensation completed + compensation committed.
        if !comp.compensation_completed {
            append_kind(
                repo_root,
                &comp_id,
                TransactionEventKind::CompensationCompleted,
                Some(orig_id.clone()),
                None,
                Some("Compensation restored the pre-operation refs and working state".to_string()),
            )?;
        }
        append_kind(
            repo_root,
            &comp_id,
            TransactionEventKind::Committed,
            Some(orig_id.clone()),
            None,
            Some("Compensating rollback committed at monotonic generation".to_string()),
        )?;
        StagingManager::clean_staging(repo_root, &comp_id);
        Ok(TransactionStatus::Committed)
    }

    /// Handles same-process post-publication failures per §10.8.
    pub fn resolve_post_publication_failure(
        repo_root: &Path,
        working_file_path: &Path,
        view: &TransactionView,
        failed_step: u32,
    ) -> PostPublicationResolution {
        if failed_step >= 9 {
            // Target working file was durably installed or attempted
            // Preferred resolution: Complete
            let staging_path = StagingManager::staging_file_path(repo_root, &view.intent.id);
            let temp_path = StagingManager::working_temp_path(working_file_path, &view.intent.id);
            if StagingManager::materialize_working_temp(&staging_path, &temp_path, &view.intent.target_project_hash).is_ok()
                && StagingManager::atomic_swap_working_file(&temp_path, working_file_path).is_ok()
            {
                let Some(next_seq) = (match next_seq_for(repo_root, &view.intent.id) {
                    Ok(s) => Some(s),
                    Err(seq_err) => {
                        eprintln!(
                            "octavius-vcs: journal read for Committed accounting failed for transaction '{}': {seq_err}. \
                             The repository may not be self-describing as blocked; reconcile manually before any mutation or GC.",
                            view.intent.id
                        );
                        None
                    }
                }) else {
                    return PostPublicationResolution::RecoveryRequired { txn_id: view.intent.id.clone() };
                };
                let event = TransactionEvent::new(
                    next_seq,
                    &view.intent.id,
                    TransactionEventKind::Committed,
                    None,
                    None,
                    Some("Completed in same-process retry".to_string()),
                );
                return match TransactionEvent::append(repo_root, &event) {
                    Ok(()) => {
                        StagingManager::clean_staging(repo_root, &view.intent.id);
                        PostPublicationResolution::Complete
                    }
                    // Committed was not durable — never report Complete.
                    Err(append_err) => {
                        match next_seq_for(repo_root, &view.intent.id) {
                            Ok(seq) => {
                                match TransactionEvent::append(
                                    repo_root,
                                    &TransactionEvent::new(
                                        seq,
                                        &view.intent.id,
                                        TransactionEventKind::RecoveryRequired,
                                        None,
                                        None,
                                        Some(format!(
                                            "Post-publication failure at step {failed_step}: could not journal Committed \
                                             after same-process retry: {append_err}; reconcile manually before mutations or GC"
                                        )),
                                    ),
                                ) {
                                    Ok(()) => {}
                                    Err(rr_err) => {
                                        eprintln!(
                                            "octavius-vcs: journal append for RecoveryRequired failed for transaction '{}': {rr_err}. \
                                             The repository may not be self-describing as blocked; reconcile manually before any mutation or GC.",
                                            view.intent.id
                                        );
                                    }
                                }
                            }
                            Err(seq_err) => {
                                eprintln!(
                                    "octavius-vcs: journal read for RecoveryRequired accounting failed for transaction '{}': {seq_err}. \
                                     The repository may not be self-describing as blocked; reconcile manually before any mutation or GC. \
                                     (Committed append failed earlier: {append_err})",
                                    view.intent.id
                                );
                            }
                        }
                        PostPublicationResolution::RecoveryRequired { txn_id: view.intent.id.clone() }
                    }
                };
            }

            // Retry failed -> RecoveryRequired
            let Some(next_seq) = (match next_seq_for(repo_root, &view.intent.id) {
                Ok(s) => Some(s),
                Err(seq_err) => {
                    eprintln!(
                        "octavius-vcs: journal read for RecoveryRequired accounting failed for transaction '{}': {seq_err}. \
                         The repository may not be self-describing as blocked; reconcile manually before any mutation or GC.",
                        view.intent.id
                    );
                    None
                }
            }) else {
                return PostPublicationResolution::RecoveryRequired { txn_id: view.intent.id.clone() };
            };
            let event = TransactionEvent::new(
                next_seq,
                &view.intent.id,
                TransactionEventKind::RecoveryRequired,
                None,
                None,
                Some(format!("Post-publication failure at step {}: recovery required", failed_step)),
            );
            match TransactionEvent::append(repo_root, &event) {
                Ok(()) => PostPublicationResolution::RecoveryRequired { txn_id: view.intent.id.clone() },
                Err(append_err) => {
                    eprintln!(
                        "octavius-vcs: journal append for RecoveryRequired failed for transaction '{}': {append_err}. \
                         The repository may not be self-describing as blocked; reconcile manually before any mutation or GC.",
                        view.intent.id
                    );
                    PostPublicationResolution::RecoveryRequired { txn_id: view.intent.id.clone() }
                }
            }
        } else {
            // Step 8 succeeded but step 9 failed -> compensate if possible.
            // Only a genuinely committed compensation counts as Compensate;
            // anything else (refused, conflicted, or silently finished) is
            // RecoveryRequired and never Compensate.
            return match Self::recover_via_compensation(repo_root, working_file_path, view, &[view.clone()]) {
                Ok(TransactionStatus::RolledBack) => PostPublicationResolution::Compensate,
                _ => PostPublicationResolution::RecoveryRequired { txn_id: view.intent.id.clone() },
            };
        }
    }
}


