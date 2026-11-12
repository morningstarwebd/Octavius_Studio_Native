//! Effect subsystem three-way merges (Phase 3, Item 4).
//!
//! `applied_effects` is an identity-keyed, ORDERED stack; array order is the
//! application order. `effect_ids` is a derived projection of `applied_effects`
//! and is reconstructed after every merge (never merged independently).
//! `Project.effects` is a keyed map of opaque definition objects merged with
//! per-key presence semantics (independent additions both survive; the old
//! whole-map merge conflicted on ANY divergence, including disjoint adds).
//!
//! Identity rules: entries are merged by `AppliedEffect.id`. Duplicates within
//! one side are fail-closed conflicts (first occurrence kept deterministically).
//! Order rules (documented):
//!   - changed on at most one side -> that side's order wins;
//!   - identical orders on both sides -> no change;
//!   - base is a subsequence of both sides -> compatible insertions; ties at the
//!     same position resolve ours-first; every inserted entry is preserved;
//!   - incompatible reorders on both sides -> OrderConflict, ours order kept,
//!     every entry preserved.

use octavius_core::model::AppliedEffect;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};

use super::conflict::{ConflictKind, ConflictSide, MergeConflict};
use super::entity::merge_scalar;
use super::json_object::merge_json_object;

fn dedup(
    effects: &[AppliedEffect],
    clip_id: &str,
    side: ConflictSide,
    conflicts: &mut Vec<MergeConflict>,
) -> Vec<AppliedEffect> {
    let mut seen = HashSet::with_capacity(effects.len());
    let mut out = Vec::with_capacity(effects.len());
    for e in effects {
        if seen.insert(e.id.as_str()) {
            out.push(e.clone());
        } else {
            conflicts.push(MergeConflict::new(
                "clip.applied_effects",
                "clip",
                clip_id,
                ConflictKind::ScalarDivergence,
                side,
                1,
                format!("Duplicate effect id '{}' in stack; first occurrence kept", e.id),
            ));
        }
    }
    out
}

fn merge_effect_fields(
    clip_id: &str,
    base: Option<&AppliedEffect>,
    ours: &AppliedEffect,
    theirs: &AppliedEffect,
    conflicts: &mut Vec<MergeConflict>,
) -> AppliedEffect {
    let kind_path = format!("clip.applied_effects.{}.kind", ours.id);
    let kind = merge_scalar(
        &kind_path,
        "clip",
        clip_id,
        base.map(|b| &b.kind),
        &ours.kind,
        &theirs.kind,
        conflicts,
    );
    let enabled_path = format!("clip.applied_effects.{}.enabled", ours.id);
    let enabled = merge_scalar(
        &enabled_path,
        "clip",
        clip_id,
        base.map(|b| &b.enabled),
        &ours.enabled,
        &theirs.enabled,
        conflicts,
    );
    let params_prefix = format!("clip.applied_effects.{}.params", ours.id);
    let mut params = ours.params.clone();
    merge_json_object(
        &params_prefix,
        "clip",
        clip_id,
        base.map(|b| &b.params),
        &ours.params,
        &theirs.params,
        &mut params,
        conflicts,
    );
    AppliedEffect { id: ours.id.clone(), kind, params, enabled }
}

/// Three-way merge of a clip's ordered effect stack (`AppliedEffect` list).
pub fn merge_effect_stack(
    clip_id: &str,
    base: Option<&[AppliedEffect]>,
    ours: &[AppliedEffect],
    theirs: &[AppliedEffect],
    conflicts: &mut Vec<MergeConflict>,
) -> Vec<AppliedEffect> {
    let o = dedup(ours, clip_id, ConflictSide::Ours, conflicts);
    let t = dedup(theirs, clip_id, ConflictSide::Theirs, conflicts);
    let b = base.map(|b| dedup(b, clip_id, ConflictSide::Both, conflicts));

    fn to_map(v: &[AppliedEffect]) -> HashMap<&str, &AppliedEffect> {
        v.iter().map(|e| (e.id.as_str(), e)).collect()
    }
    fn seq_of(v: &[AppliedEffect], merged: &HashMap<String, AppliedEffect>) -> Vec<String> {
        v.iter().filter(|e| merged.contains_key(&e.id)).map(|e| e.id.clone()).collect()
    }
    let (o_map, t_map) = (to_map(&o), to_map(&t));
    let b_map = b.as_ref().map(|b| to_map(b));

    let mut ids = BTreeSet::new();
    ids.extend(o_map.keys().copied());
    ids.extend(t_map.keys().copied());
    if let Some(bm) = &b_map { ids.extend(bm.keys().copied()); }

    // Phase 1: presence-aware per-id merge (entry content).
    let mut merged: HashMap<String, AppliedEffect> = HashMap::new();
    for id in ids {
        let (be, oe, te) = (b_map.as_ref().and_then(|m| m.get(id)), o_map.get(&id), t_map.get(&id));
        match (be, oe, te) {
            (None, Some(oe), None) => { merged.insert(id.to_string(), (*oe).clone()); }
            (None, None, Some(te)) => { merged.insert(id.to_string(), (*te).clone()); }
            (None, Some(oe), Some(te)) => {
                merged.insert(id.to_string(), merge_effect_fields(clip_id, None, oe, te, conflicts));
            }
            (Some(_), None, None) => {} // deleted on both sides
            (Some(be), None, Some(te)) => {
                if *be == *te {
                    // clean delete by ours
                } else {
                    conflicts.push(MergeConflict::new(
                        "clip.applied_effects", "clip", clip_id, ConflictKind::ModifiedDeleted,
                        ConflictSide::Ours, 1,
                        format!("Effect '{}' was deleted in ours but modified in theirs; modifier kept", id),
                    ));
                    merged.insert(id.to_string(), (*te).clone());
                }
            }
            (Some(be), Some(oe), None) => {
                if *be == *oe {
                    // clean delete by theirs
                } else {
                    conflicts.push(MergeConflict::new(
                        "clip.applied_effects", "clip", clip_id, ConflictKind::ModifiedDeleted,
                        ConflictSide::Theirs, 1,
                        format!("Effect '{}' was modified in ours but deleted in theirs; modifier kept", id),
                    ));
                    merged.insert(id.to_string(), (*oe).clone());
                }
            }
            (Some(be), Some(oe), Some(te)) => {
                merged.insert(id.to_string(), merge_effect_fields(clip_id, Some(be), oe, te, conflicts));
            }
            (None, None, None) => {}
        }
    }

    // Phase 2: stack order reconstruction.
    let (b_seq, o_seq, t_seq) = (
        b.as_ref().map(|b| seq_of(b, &merged)),
        seq_of(&o, &merged),
        seq_of(&t, &merged),
    );
    let base_seq = b_seq.clone().unwrap_or_default();
    let o_added: Vec<&String> = o_seq.iter().filter(|id| b_seq.as_ref().map(|s| !s.contains(id)).unwrap_or(true)).collect();
    let t_added: Vec<&String> = t_seq.iter().filter(|id| b_seq.as_ref().map(|s| !s.contains(id)).unwrap_or(true)).collect();
    let o_seq_bk = o_seq.clone();
    let t_seq_bk = t_seq.clone();
    let subseq = |sub: &[String], full: &[String]| {
        let mut it = full.iter();
        sub.iter().all(|s| it.any(|f| f == s))
    };

    let order: Vec<String> = if o_seq == base_seq && t_seq == base_seq {
        let mut v = base_seq.clone(); v.extend(o_added.iter().map(|s| (*s).clone())); v.extend(t_added.iter().map(|s| (*s).clone())); v
    } else if o_seq == base_seq {
        let mut v = t_seq.clone(); v.extend(o_added.iter().map(|s| (*s).clone())); v
    } else if t_seq == base_seq {
        let mut v = o_seq.clone(); v.extend(t_added.iter().map(|s| (*s).clone())); v
    } else if o_seq == t_seq {
        o_seq
    } else if b_seq.is_some() && subseq(&base_seq, &o_seq) && subseq(&base_seq, &t_seq) {
        // Compatible insertions on both branches: start from ours, splice
        // theirs-inserted entries before their following shared neighbor.
        let mut v = o_seq.clone();
        for id in &t_added {
            if v.contains(id) {
                continue; // inserted by both branches at different positions; ours placement kept
            }
            let t_pos = t_seq.iter().position(|i| i == *id).unwrap_or(t_seq.len() - 1);
            let anchor = t_seq[t_pos + 1..].iter().find(|i| merged.contains_key(*i) && v.contains(i));
            match anchor {
                Some(a) => v.insert(v.iter().position(|i| i == a).unwrap(), (*id).clone()),
                None => v.push((*id).clone()),
            }
        }
        v
    } else {
        conflicts.push(MergeConflict::new(
            "clip.applied_effects.order", "clip", clip_id, ConflictKind::OrderConflict,
            ConflictSide::Both, 1,
            "Effect stack reordered on both branches in incompatible ways; ours order kept",
        ));
        let mut v = o_seq.clone();
        let extra: Vec<String> = t_seq.iter().filter(|id| !v.contains(id)).cloned().collect();
        v.extend(extra);
        v
    };

    // Guarantee coverage: every surviving merged entry must appear exactly once
    // in the order, even if a sequence source dropped it (delete-vs-modify
    // survivors). Deterministic: backfill follows ours then theirs order.
    let mut order = order;
    for id in o_seq_bk.iter().chain(t_seq_bk.iter()) {
        if !order.contains(id) && merged.contains_key(id) {
            order.push(id.clone());
        }
    }

    order
        .into_iter()
        .filter_map(|id| merged.remove(&id))
        .collect()
}

/// Three-way merge of a keyed string map of opaque definition objects
/// (Project.effects). Independent adds survive; per-key presence semantics.
pub fn merge_effects_map(
    base: &HashMap<String, Value>,
    ours: &HashMap<String, Value>,
    theirs: &HashMap<String, Value>,
    project_id: &str,
    conflicts: &mut Vec<MergeConflict>,
) -> HashMap<String, Value> {
    super::json_object::merge_keyed_map("project.effects", project_id, base, ours, theirs, conflicts)
}