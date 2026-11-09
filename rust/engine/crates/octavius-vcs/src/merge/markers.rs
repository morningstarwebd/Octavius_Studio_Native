//! Typed three-way merge for `Project.timeline_markers` (Phase 3, Item 13).
//!
//! Membership presence keyed on `id`; per-field presence merge with typed
//! conflicts at `timeline_marker.<field>`; delete-vs-modify keeps the
//! modifier (entity-level `ModifiedDeleted` conflict, contested marker omitted
//! — publication blocked). Output order is deterministic: markers sorted by
//! `(time_ms, id)` (canonical timeline order — f64 timebase, NOT rational).

use octavius_core::model::TimelineMarker;
use std::collections::HashMap;

use super::conflict::MergeConflict;
use super::entity::merge_scalar;
use super::presence::{self, MembershipMergeResult};

pub fn merge_timeline_markers(
    base: &[TimelineMarker],
    ours: &[TimelineMarker],
    theirs: &[TimelineMarker],
    conflicts: &mut Vec<MergeConflict>,
) -> Vec<TimelineMarker> {
    let map = |v: &[TimelineMarker]| -> HashMap<String, TimelineMarker> {
        v.iter().map(|m| (m.id.clone(), m.clone())).collect()
    };
    let b = map(base);
    let o = map(ours);
    let t = map(theirs);

    let MembershipMergeResult { entities, conflicts: mem_conflicts, .. } = presence::merge_membership(
        &b, &o, &t, "timeline_marker",
        |a: &TimelineMarker, b: &TimelineMarker| a == b,
        merge_marker_fields,
    );
    conflicts.extend(mem_conflicts);

    let mut vec: Vec<TimelineMarker> = entities.into_values().collect();
    vec.sort_by(|a, b| {
        a.time_ms
            .partial_cmp(&b.time_ms)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.id.cmp(&b.id))
    });
    vec
}

fn merge_marker_fields(
    id: &str,
    b_opt: Option<&TimelineMarker>,
    o: &TimelineMarker,
    t: &TimelineMarker,
) -> (TimelineMarker, Vec<MergeConflict>) {
    let mut sub_conflicts = Vec::new();
    let mut m = o.clone();

    macro_rules! field {
        ($path:expr, $name:ident) => {
            m.$name = merge_scalar($path, "timeline_marker", id, b_opt.map(|x| &x.$name), &o.$name, &t.$name, &mut sub_conflicts);
        };
    }
    field!("timeline_marker.label", label);
    field!("timeline_marker.time_ms", time_ms);
    field!("timeline_marker.end_time_ms", end_time_ms);
    field!("timeline_marker.color", color);
    field!("timeline_marker.type", marker_type);
    field!("timeline_marker.clip_id", clip_id);
    field!("timeline_marker.notes", notes);

    (m, sub_conflicts)
}
