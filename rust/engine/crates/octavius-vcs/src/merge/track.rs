//! Track field merge: every persisted `Track` property merged explicitly.
//!
//! RS-5 closed the last fields that silently took "ours" (`format`, `solo`,
//! the track effect rack); the rest were already merged one by one.

use octavius_core::model::Track;

use super::conflict::MergeConflict;
use super::effects::merge_effect_stack;
use super::entity::merge_scalar;

pub fn merge_track_fields(
    base: Option<&Track>,
    ours: &Track,
    theirs: &Track,
) -> (Track, Vec<MergeConflict>) {
    let mut conflicts = Vec::new();
    let mut merged = ours.clone();

    merged.name = merge_scalar(
        "track.name",
        "track",
        &ours.id,
        base.map(|b| &b.name),
        &ours.name,
        &theirs.name,
        &mut conflicts,
    );
    merged.order = merge_scalar(
        "track.order",
        "track",
        &ours.id,
        base.map(|b| &b.order),
        &ours.order,
        &theirs.order,
        &mut conflicts,
    );
    merged.locked = merge_scalar(
        "track.locked",
        "track",
        &ours.id,
        base.map(|b| &b.locked),
        &ours.locked,
        &theirs.locked,
        &mut conflicts,
    );
    merged.muted = merge_scalar(
        "track.muted",
        "track",
        &ours.id,
        base.map(|b| &b.muted),
        &ours.muted,
        &theirs.muted,
        &mut conflicts,
    );
    merged.hidden = merge_scalar(
        "track.hidden",
        "track",
        &ours.id,
        base.map(|b| &b.hidden),
        &ours.hidden,
        &theirs.hidden,
        &mut conflicts,
    );
    merged.paired_track_id = merge_scalar(
        "track.paired_track_id",
        "track",
        &ours.id,
        base.map(|b| &b.paired_track_id),
        &ours.paired_track_id,
        &theirs.paired_track_id,
        &mut conflicts,
    );
    merged.track_type = merge_scalar(
        "track.track_type",
        "track",
        &ours.id,
        base.map(|b| &b.track_type),
        &ours.track_type,
        &theirs.track_type,
        &mut conflicts,
    );
    merged.group = merge_scalar(
        "track.group",
        "track",
        &ours.id,
        base.map(|b| &b.group),
        &ours.group,
        &theirs.group,
        &mut conflicts,
    );
    merged.format = merge_scalar(
        "track.format",
        "track",
        &ours.id,
        base.map(|b| &b.format),
        &ours.format,
        &theirs.format,
        &mut conflicts,
    );
    merged.solo = merge_scalar(
        "track.solo",
        "track",
        &ours.id,
        base.map(|b| &b.solo),
        &ours.solo,
        &theirs.solo,
        &mut conflicts,
    );
    merged.applied_effects = merge_effect_stack(
        &ours.id,
        base.map(|b| b.applied_effects.as_slice()),
        &ours.applied_effects,
        &theirs.applied_effects,
        &mut conflicts,
    );

    (merged, conflicts)
}
