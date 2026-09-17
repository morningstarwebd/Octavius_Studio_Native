//! Canonical ripple-delete planner/applier, ported from the frozen TS
//! `src/features/editor/engine/ripple-delete/*` behavior.
//!
//! This is intentionally pure document state → plan → state. It does not
//! dispatch UI commands, emit browser events, or mutate the golden source.
//! The reducer consumes it only after a plan is valid and has semantic work.

use crate::commands::RippleScope;
use crate::model::{
    transition_interval_ms, Clip, Project, TimeRange, Track, Transition, TransitionAlignment,
    TransitionPlacement, UiState,
};
use serde_json::{Map, Value};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const MIN_CLIP_MS: f64 = 100.0;

#[derive(Debug, Clone, PartialEq)]
pub struct RippleOperation {
    pub regions: Vec<TimeRange>,
    pub scope: RippleScope,
    pub preserve_linked_sync: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScopeResolution {
    pub explicit_track_ids: Vec<String>,
    pub implicit_linked_track_ids: Vec<String>,
    pub blocked_track_ids: Vec<String>,
    pub effective_track_ids: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RippleBlock {
    pub kind: String,
    pub track_id: Option<String>,
    pub clip_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RippleWarning {
    pub kind: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RippleUpdate {
    pub new_display: TimeRange,
    pub new_trim: TimeRange,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarkerDelta {
    pub marker_id: String,
    pub new_time_ms: f64,
    pub new_end_time_ms: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipVersion {
    pub from: f64,
    pub to: f64,
    pub track_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RippleSummary {
    pub removed_ms: f64,
    pub affected_tracks: usize,
    pub clips_removed: usize,
    pub clips_split: usize,
    pub clips_trimmed: usize,
    pub clips_moved: usize,
    pub empty_range: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RipplePlan {
    pub regions: Vec<TimeRange>,
    pub scope: ScopeResolution,
    pub deletes: Vec<String>,
    pub updates: BTreeMap<String, RippleUpdate>,
    pub creates: Vec<Clip>,
    pub split_new_ids_by_original: BTreeMap<String, Vec<String>>,
    pub moves: BTreeMap<String, f64>,
    pub transition_removed_ids: Vec<String>,
    pub transition_updated: BTreeMap<String, Transition>,
    pub playhead_to: f64,
    pub selection_to: Vec<String>,
    pub marker_deltas: Vec<MarkerDelta>,
    pub blocked: Vec<RippleBlock>,
    pub warnings: Vec<RippleWarning>,
    pub summary: RippleSummary,
    pub baseline: BTreeMap<String, ClipVersion>,
    pub region_key: String,
    pub valid: bool,
    pub validation_errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RippleImpactPolicy {
    pub duration_threshold_ms: f64,
    pub clip_count_threshold: usize,
    pub track_count_threshold: usize,
    pub confirm_on_protected_conflict: bool,
}

pub const DEFAULT_RIPPLE_IMPACT_POLICY: RippleImpactPolicy = RippleImpactPolicy {
    duration_threshold_ms: 10_000.0,
    clip_count_threshold: 20,
    track_count_threshold: 4,
    confirm_on_protected_conflict: true,
};

pub fn should_confirm_ripple_delete(plan: &RipplePlan, policy: &RippleImpactPolicy) -> bool {
    if !plan.valid {
        return true;
    }
    if !plan.blocked.is_empty() && policy.confirm_on_protected_conflict {
        return true;
    }
    if !plan.warnings.is_empty() && !plan.blocked.is_empty() {
        return true;
    }
    if plan.summary.removed_ms >= policy.duration_threshold_ms {
        return true;
    }
    let total_clips = plan.summary.clips_removed
        + plan.summary.clips_split
        + plan.summary.clips_trimmed
        + plan.summary.clips_moved;
    if total_clips >= policy.clip_count_threshold {
        return true;
    }
    plan.summary.affected_tracks >= policy.track_count_threshold
}

#[allow(unused_assignments)]
pub fn plan_ripple_delete(project: &Project, operation: &RippleOperation) -> RipplePlan {
    let fps = project
        .sequences
        .get(&project.root_sequence_id)
        .map(|s| s.fps)
        .unwrap_or(30.0);
    let regions = normalize_intervals(&operation.regions, fps);
    let scope = resolve_scope(project, &operation.scope, operation.preserve_linked_sync);
    let mut blocked = Vec::new();
    let warnings = scope
        .warnings
        .iter()
        .map(|message| RippleWarning {
            kind: "scope".into(),
            message: message.clone(),
        })
        .collect();

    if regions.is_empty() {
        return empty_plan(&regions, scope, blocked, warnings, project);
    }

    for tid in &scope.blocked_track_ids {
        let Some(track) = project.tracks.get(tid) else {
            continue;
        };
        for clip in clips_for_track(project, tid) {
            if regions
                .iter()
                .any(|r| clip.display.from < r.to && clip.display.to > r.from)
            {
                blocked.push(RippleBlock {
                    kind: "protected-track".into(),
                    track_id: Some(tid.clone()),
                    clip_id: Some(clip.id.clone()),
                    message: format!(
                        "Clip {} on locked track {} intersects deletion and will not be modified.",
                        clip.name, track.name
                    ),
                });
            }
        }
    }

    let mut deletes = Vec::new();
    let mut updates: BTreeMap<String, RippleUpdate> = BTreeMap::new();
    let mut creates = Vec::new();
    let mut split_new_ids_by_original: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut moves: BTreeMap<String, f64> = BTreeMap::new();
    let mut affected_track_ids: BTreeSet<String> = BTreeSet::new();
    let mut empty_range = true;

    for tid in &scope.effective_track_ids {
        if !project.tracks.contains_key(tid) {
            continue;
        }
        for clip in clips_for_track(project, tid) {
            let retained = get_retained_segments(clip.display.from, clip.display.to, &regions);
            let cid = clip.id.clone();

            if retained.is_empty() {
                deletes.push(cid);
                affected_track_ids.insert(tid.clone());
                empty_range = false;
                continue;
            }

            if retained.len() == 1 {
                let seg = retained[0];
                if seg.from == clip.display.from && seg.to == clip.display.to {
                    let disp = displacement_at(clip.display.from, &regions);
                    if disp > 0.0 {
                        moves.insert(cid, (clip.display.from - disp).max(0.0));
                        affected_track_ids.insert(tid.clone());
                    }
                    continue;
                }

                let disp = displacement_at(seg.from, &regions);
                let new_display = TimeRange {
                    from: (seg.from - disp).max(0.0),
                    to: (seg.to - disp).max(0.0),
                };
                if new_display.to <= new_display.from {
                    deletes.push(cid);
                    affected_track_ids.insert(tid.clone());
                    empty_range = false;
                    continue;
                }
                let rate = ripple_playback_rate(clip);
                let new_trim = TimeRange {
                    from: clip.trim.from + (seg.from - clip.display.from) * rate,
                    to: clip.trim.from + (seg.to - clip.display.from) * rate,
                };
                updates.insert(
                    cid,
                    RippleUpdate {
                        new_display,
                        new_trim,
                    },
                );
                affected_track_ids.insert(tid.clone());
                empty_range = false;
                continue;
            }

            let rate = ripple_playback_rate(clip);
            let t_from = clip.trim.from;
            let mut new_ids = Vec::new();
            for seg in &retained {
                let disp = displacement_at(seg.from, &regions);
                let new_display = TimeRange {
                    from: (seg.from - disp).max(0.0),
                    to: (seg.to - disp).max(0.0),
                };
                if new_display.to <= new_display.from {
                    continue;
                }
                let new_trim = TimeRange {
                    from: t_from + (seg.from - clip.display.from) * rate,
                    to: t_from + (seg.to - clip.display.from) * rate,
                };
                let new_id = nanoid();
                new_ids.push(new_id.clone());
                let suffix = if new_ids.len() == 1 {
                    clip.name.clone()
                } else {
                    format!("{} ({})", clip.name, new_ids.len())
                };
                creates.push(Clip {
                    id: new_id,
                    display: new_display,
                    trim: new_trim,
                    name: suffix,
                    ..clip.clone()
                });
            }

            if new_ids.is_empty() {
                deletes.push(cid);
            } else if new_ids.len() == 1 {
                let seg = retained[0];
                let disp = displacement_at(seg.from, &regions);
                updates.insert(
                    cid,
                    RippleUpdate {
                        new_display: TimeRange {
                            from: (seg.from - disp).max(0.0),
                            to: (seg.to - disp).max(0.0),
                        },
                        new_trim: TimeRange {
                            from: t_from + (seg.from - clip.display.from) * rate,
                            to: t_from + (seg.to - clip.display.from) * rate,
                        },
                    },
                );
                creates.pop();
            } else {
                deletes.push(cid.clone());
                split_new_ids_by_original.insert(cid, new_ids);
            }
            affected_track_ids.insert(tid.clone());
            empty_range = false;
        }
    }

    empty_range = deletes.is_empty() && updates.is_empty() && creates.is_empty();

    let mut updated_clips_for_transitions: HashMap<String, Clip> = HashMap::new();
    for (cid, update) in &updates {
        let Some(original) = project.clips.get(cid) else {
            continue;
        };
        updated_clips_for_transitions.insert(
            cid.clone(),
            Clip {
                display: update.new_display,
                trim: update.new_trim,
                ..original.clone()
            },
        );
    }
    for (cid, new_from) in &moves {
        let Some(original) = project.clips.get(cid) else {
            continue;
        };
        let duration = original.display.to - original.display.from;
        updated_clips_for_transitions.insert(
            cid.clone(),
            Clip {
                display: TimeRange {
                    from: *new_from,
                    to: *new_from + duration,
                },
                ..original.clone()
            },
        );
    }

    let deleted_set: HashSet<String> = deletes.iter().cloned().collect();
    let new_clips_map: HashMap<String, Clip> =
        creates.iter().map(|c| (c.id.clone(), c.clone())).collect();
    let transition_plan = plan_transitions(
        &project.transitions,
        &project.clips,
        &updated_clips_for_transitions,
        &deleted_set,
        &new_clips_map,
        &regions,
    );

    let playhead_to = compute_playhead_to(project.ui.playhead_time, &regions);
    let selection_to = compute_selection_to_from_plan(
        &project.ui.selection,
        &deleted_set,
        &split_new_ids_by_original,
        project,
    );
    let marker_deltas = compute_marker_deltas(&project.timeline_markers, &regions);
    let region_key = region_key(&regions);
    let mut baseline: BTreeMap<String, ClipVersion> = BTreeMap::new();
    for cid in deletes
        .iter()
        .chain(updates.keys())
        .chain(moves.keys())
        .chain(split_new_ids_by_original.keys())
    {
        if let Some(clip) = project.clips.get(cid) {
            baseline.insert(
                cid.clone(),
                ClipVersion {
                    from: clip.display.from,
                    to: clip.display.to,
                    track_id: clip.track_id.clone(),
                },
            );
        }
    }

    let mut validation_errors = Vec::new();
    for r in &regions {
        if r.from < 0.0 || r.to <= r.from {
            validation_errors.push(format!("Invalid interval {}-{}", r.from, r.to));
        }
    }
    for (cid, update) in &updates {
        if update.new_display.from < 0.0 || update.new_display.to <= update.new_display.from {
            validation_errors.push(format!("Clip {cid} would have invalid display"));
        }
    }
    for clip in &creates {
        if clip.display.from < 0.0 || clip.display.to <= clip.display.from {
            validation_errors.push(format!("New clip {} invalid display", clip.id));
        }
    }
    for (cid, new_from) in &moves {
        if *new_from < 0.0 {
            validation_errors.push(format!("Clip {cid} would move to negative position"));
        }
    }
    for block in &blocked {
        let Some(clip_id) = &block.clip_id else {
            continue;
        };
        if deleted_set.contains(clip_id)
            || updates.contains_key(clip_id)
            || moves.contains_key(clip_id)
        {
            validation_errors.push(format!("Blocked clip {clip_id} would be modified"));
        }
        if split_new_ids_by_original.contains_key(clip_id) {
            validation_errors.push(format!("Blocked clip {clip_id} would be split"));
        }
    }

    let removed_ms = total_removed_duration(&regions);
    let clips_removed = deleted_set.len();
    let clips_split = split_new_ids_by_original.len();
    let clips_trimmed = updates.len();
    let clips_moved = moves.len();
    let affected_tracks = affected_track_ids.len();
    let summary = RippleSummary {
        removed_ms,
        affected_tracks,
        clips_removed,
        clips_split,
        clips_trimmed,
        clips_moved,
        empty_range,
    };
    RipplePlan {
        regions,
        scope,
        deletes,
        updates,
        creates,
        split_new_ids_by_original,
        moves,
        transition_removed_ids: transition_plan.0,
        transition_updated: transition_plan.1,
        playhead_to,
        selection_to,
        marker_deltas,
        blocked,
        warnings,
        summary,
        baseline,
        region_key,
        valid: validation_errors.is_empty(),
        validation_errors,
    }
}

pub fn apply_ripple_delete(project: &mut Project, operation: RippleOperation) -> bool {
    let plan = plan_ripple_delete(project, &operation);
    if !plan.valid || !ripple_plan_has_change(&plan, project) {
        return false;
    }
    match apply_ripple_delete_plan(project, &plan) {
        Some(next) => {
            *project = next;
            true
        }
        None => false,
    }
}

pub fn apply_ripple_delete_plan(state: &Project, plan: &RipplePlan) -> Option<Project> {
    if !plan.valid {
        return Some(state.clone());
    }
    for (cid, baseline) in &plan.baseline {
        let Some(current) = state.clips.get(cid) else {
            return Some(state.clone());
        };
        if current.display.from != baseline.from
            || current.display.to != baseline.to
            || current.track_id != baseline.track_id
        {
            return Some(state.clone());
        }
    }

    let has_work = !plan.deletes.is_empty()
        || !plan.updates.is_empty()
        || !plan.creates.is_empty()
        || !plan.moves.is_empty()
        || !plan.transition_removed_ids.is_empty()
        || !plan.transition_updated.is_empty()
        || !plan.marker_deltas.is_empty()
        || plan.playhead_to != state.ui.playhead_time
        || plan.selection_to != state.ui.selection;
    if !has_work && plan.regions.is_empty() {
        return Some(state.clone());
    }

    let mut new_clips = state.clips.clone();
    let mut new_tracks = state.tracks.clone();
    let deleted_set: HashSet<String> = plan.deletes.iter().cloned().collect();

    for cid in &plan.deletes {
        new_clips.remove(cid);
    }
    for (cid, update) in &plan.updates {
        let Some(original) = new_clips.get(cid).cloned() else {
            continue;
        };
        new_clips.insert(
            cid.clone(),
            Clip {
                display: update.new_display,
                trim: update.new_trim,
                ..original
            },
        );
    }
    for (cid, new_from) in &plan.moves {
        let Some(original) = new_clips.get(cid).cloned() else {
            continue;
        };
        let duration = original.display.to - original.display.from;
        new_clips.insert(
            cid.clone(),
            Clip {
                display: TimeRange {
                    from: *new_from,
                    to: *new_from + duration,
                },
                ..original
            },
        );
    }

    let mut split_link_map = BTreeMap::new();
    for (orig_id, new_ids) in &plan.split_new_ids_by_original {
        let link_group_id = state
            .clips
            .get(orig_id)
            .and_then(|c| c.link_group_id.clone());
        split_link_map.insert(orig_id.clone(), (link_group_id, new_ids.clone()));
    }
    let relink_map = re_link_split_groups(&split_link_map);
    for created in &plan.creates {
        let mut final_clip = created.clone();
        if let Some(link_group_id) = relink_map.get(&created.id) {
            final_clip.link_group_id = link_group_id.clone();
        }
        new_clips.insert(final_clip.id.clone(), final_clip);
    }

    let mut track_ids_to_rebuild: BTreeSet<String> =
        plan.scope.effective_track_ids.iter().cloned().collect();
    for cid in plan
        .deletes
        .iter()
        .chain(plan.updates.keys())
        .chain(plan.moves.keys())
        .chain(plan.split_new_ids_by_original.keys())
    {
        if let Some(tid) = state.clips.get(cid).map(|c| c.track_id.clone()) {
            if !tid.is_empty() {
                track_ids_to_rebuild.insert(tid);
            }
        }
    }
    for created in &plan.creates {
        if !created.track_id.is_empty() {
            track_ids_to_rebuild.insert(created.track_id.clone());
        }
    }

    for tid in track_ids_to_rebuild {
        let Some(track) = new_tracks.get(&tid).cloned() else {
            continue;
        };
        let old_ids = track.clip_ids.clone();
        let mut new_ids: Vec<String> = if old_ids.is_empty() {
            new_clips
                .values()
                .filter(|c| c.track_id == tid)
                .map(|c| c.id.clone())
                .collect()
        } else {
            old_ids
                .into_iter()
                .filter(|id| !deleted_set.contains(id))
                .collect()
        };
        for created in &plan.creates {
            if created.track_id == tid && !new_ids.contains(&created.id) {
                new_ids.push(created.id.clone());
            }
        }
        for cid in plan.updates.keys().chain(plan.moves.keys()) {
            let is_relevant = state
                .clips
                .get(cid)
                .is_some_and(|c| c.track_id == tid && !deleted_set.contains(cid));
            if is_relevant && !new_ids.contains(cid) {
                new_ids.push(cid.clone());
            }
        }
        new_ids.sort_by(|a, b| {
            new_clips
                .get(a)
                .map(|c| c.display.from)
                .unwrap_or(f64::MAX)
                .partial_cmp(&new_clips.get(b).map(|c| c.display.from).unwrap_or(f64::MAX))
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.cmp(b))
        });
        new_ids.dedup();
        new_tracks.insert(
            tid,
            Track {
                clip_ids: new_ids,
                ..track
            },
        );
    }

    let mut new_keyframes = state.keyframes_by_clip.clone();
    for cid in &plan.deletes {
        new_keyframes.remove(cid);
    }
    for (cid, update) in &plan.updates {
        let Some(original) = state.clips.get(cid) else {
            continue;
        };
        let Some(source_tracks) = state
            .keyframes_by_clip
            .get(cid)
            .and_then(Value::as_object)
            .filter(|m| !m.is_empty())
            .cloned()
        else {
            continue;
        };
        let rate = ripple_playback_rate(original);
        let offset = (update.new_trim.from - original.trim.from) / rate;
        let duration = update.new_display.to - update.new_display.from;
        let filtered = partition_keyframe_tracks(&source_tracks, offset, duration);
        if filtered.is_empty() {
            new_keyframes.remove(cid);
        } else {
            new_keyframes.insert(cid.clone(), Value::Object(filtered));
        }
    }
    let mut new_to_original = HashMap::new();
    for (orig, ids) in &plan.split_new_ids_by_original {
        for id in ids {
            new_to_original.insert(id.clone(), orig.clone());
        }
    }
    for created in &plan.creates {
        let Some(orig_id) = new_to_original.get(&created.id) else {
            continue;
        };
        let Some(original) = state.clips.get(orig_id) else {
            continue;
        };
        let Some(source_tracks) = state
            .keyframes_by_clip
            .get(orig_id)
            .and_then(Value::as_object)
            .filter(|m| !m.is_empty())
            .cloned()
        else {
            continue;
        };
        let rate = ripple_playback_rate(original);
        let offset = (created.trim.from - original.trim.from) / rate;
        let duration = created.display.to - created.display.from;
        let filtered = partition_keyframe_tracks(&source_tracks, offset, duration);
        if !filtered.is_empty() {
            new_keyframes.insert(created.id.clone(), Value::Object(filtered));
        }
    }

    let mut new_transitions = state.transitions.clone();
    for id in &plan.transition_removed_ids {
        new_transitions.remove(id);
    }
    for (id, transition) in &plan.transition_updated {
        new_transitions.insert(id.clone(), transition.clone());
    }

    let mut new_markers = state.timeline_markers.clone();
    for delta in &plan.marker_deltas {
        if let Some(marker) = new_markers.iter_mut().find(|m| m.id == delta.marker_id) {
            marker.time_ms = delta.new_time_ms;
            marker.end_time_ms = delta.new_end_time_ms;
        }
    }

    let new_playhead = clamp_playhead_to_content(state, &new_clips, plan.playhead_to);
    let ui = UiState {
        playhead_time: new_playhead,
        selection: plan.selection_to.clone(),
        ..state.ui.clone()
    };

    Some(Project {
        clips: new_clips,
        tracks: new_tracks,
        transitions: new_transitions,
        keyframes_by_clip: new_keyframes,
        timeline_markers: new_markers,
        ui,
        ..state.clone()
    })
}

pub fn ripple_plan_has_change(plan: &RipplePlan, project: &Project) -> bool {
    !plan.deletes.is_empty()
        || !plan.updates.is_empty()
        || !plan.creates.is_empty()
        || !plan.moves.is_empty()
        || !plan.transition_removed_ids.is_empty()
        || !plan.transition_updated.is_empty()
        || !plan.marker_deltas.is_empty()
        || plan.playhead_to != project.ui.playhead_time
        || plan.selection_to != project.ui.selection
}

fn empty_plan(
    regions: &[TimeRange],
    scope: ScopeResolution,
    blocked: Vec<RippleBlock>,
    warnings: Vec<RippleWarning>,
    state: &Project,
) -> RipplePlan {
    RipplePlan {
        regions: regions.to_vec(),
        scope,
        deletes: Vec::new(),
        updates: BTreeMap::new(),
        creates: Vec::new(),
        split_new_ids_by_original: BTreeMap::new(),
        moves: BTreeMap::new(),
        transition_removed_ids: Vec::new(),
        transition_updated: BTreeMap::new(),
        playhead_to: state.ui.playhead_time,
        selection_to: state.ui.selection.clone(),
        marker_deltas: Vec::new(),
        blocked,
        warnings,
        summary: RippleSummary {
            removed_ms: total_removed_duration(regions),
            affected_tracks: 0,
            clips_removed: 0,
            clips_split: 0,
            clips_trimmed: 0,
            clips_moved: 0,
            empty_range: true,
        },
        baseline: BTreeMap::new(),
        region_key: region_key(regions),
        valid: true,
        validation_errors: Vec::new(),
    }
}

fn normalize_intervals(regions: &[TimeRange], fps: f64) -> Vec<TimeRange> {
    let mut valid: Vec<TimeRange> = Vec::new();
    for r in regions {
        if !r.from.is_finite() || !r.to.is_finite() {
            continue;
        }
        let mut from = r.from;
        let mut to = r.to;
        if from > to {
            std::mem::swap(&mut from, &mut to);
        }
        if from >= to {
            continue;
        }
        valid.push(TimeRange { from, to });
    }
    if valid.is_empty() {
        return valid;
    }

    if fps.is_finite() && fps > 0.0 {
        let frame = 1000.0 / fps;
        valid = valid
            .into_iter()
            .filter_map(|r| {
                let from = js_round(r.from / frame) * frame;
                let to = js_round(r.to / frame) * frame;
                if from >= to {
                    return None;
                }
                Some(TimeRange { from, to })
            })
            .collect();
    }
    if valid.is_empty() {
        return valid;
    }

    valid.sort_by(compare_intervals);
    let mut merged = vec![valid[0]];
    for curr in valid.into_iter().skip(1) {
        let last = merged.last_mut().expect("merged is non-empty");
        if curr.from <= last.to {
            last.to = last.to.max(curr.to);
        } else {
            merged.push(curr);
        }
    }
    merged
}

fn compare_intervals(a: &TimeRange, b: &TimeRange) -> Ordering {
    a.from
        .partial_cmp(&b.from)
        .unwrap_or(Ordering::Equal)
        .then_with(|| a.to.partial_cmp(&b.to).unwrap_or(Ordering::Equal))
}

fn js_round(value: f64) -> f64 {
    if value.is_nan() || value.is_infinite() {
        return value;
    }
    (value + 0.5).floor()
}

fn total_removed_duration(intervals: &[TimeRange]) -> f64 {
    intervals.iter().map(|r| r.to - r.from).sum()
}

fn displacement_at(pos: f64, intervals: &[TimeRange]) -> f64 {
    intervals
        .iter()
        .take_while(|r| r.to <= pos)
        .map(|r| r.to - r.from)
        .sum()
}

fn find_containing_interval(pos: f64, intervals: &[TimeRange]) -> Option<TimeRange> {
    intervals
        .iter()
        .find(|r| pos >= r.from && pos < r.to)
        .copied()
}

fn get_retained_segments(clip_from: f64, clip_to: f64, intervals: &[TimeRange]) -> Vec<TimeRange> {
    if intervals.is_empty() {
        return vec![TimeRange {
            from: clip_from,
            to: clip_to,
        }];
    }
    let mut result = Vec::new();
    let mut cursor = clip_from;
    for r in intervals {
        if r.to <= cursor {
            continue;
        }
        if r.from >= clip_to {
            break;
        }
        if cursor < r.from {
            result.push(TimeRange {
                from: cursor,
                to: r.from.min(clip_to),
            });
        }
        cursor = cursor.max(r.to);
        if cursor >= clip_to {
            break;
        }
    }
    if cursor < clip_to {
        result.push(TimeRange {
            from: cursor,
            to: clip_to,
        });
    }
    result
}

fn resolve_scope(
    project: &Project,
    scope: &RippleScope,
    preserve_linked_sync: bool,
) -> ScopeResolution {
    let tracks = sorted_tracks(project);
    let mut explicit_track_ids = Vec::new();
    let mut blocked_track_ids = Vec::new();
    let mut warnings = Vec::new();

    match scope {
        RippleScope::AllUnlocked => {
            for track in tracks {
                if track.locked {
                    blocked_track_ids.push(track.id.clone());
                } else {
                    explicit_track_ids.push(track.id.clone());
                }
            }
        }
        RippleScope::SelectedTracks { trackIds } => {
            let mut requested: Vec<String> = Vec::new();
            for tid in trackIds {
                if !requested.contains(tid) {
                    requested.push(tid.clone());
                }
            }
            for tid in requested {
                match project.tracks.get(&tid) {
                    None => warnings.push(format!("Track {tid} not found — ignored.")),
                    Some(track) if track.locked => {
                        if !blocked_track_ids.contains(&tid) {
                            blocked_track_ids.push(tid.clone());
                        }
                        warnings.push(format!(
                            "Track {} is locked and will not be modified.",
                            track.name
                        ));
                    }
                    Some(_) => explicit_track_ids.push(tid),
                }
            }
        }
    }

    let mut implicit_linked_track_ids = Vec::new();
    if preserve_linked_sync {
        let explicit_set: HashSet<String> = explicit_track_ids.iter().cloned().collect();
        let mut implicit_set: HashSet<String> = HashSet::new();
        for tid in explicit_track_ids.clone() {
            let Some(track) = project.tracks.get(&tid) else {
                continue;
            };
            for cid in &track.clip_ids {
                let Some(clip) = project.clips.get(cid) else {
                    continue;
                };
                if clip.link_group_id.is_none() {
                    continue;
                }
                for lid in get_linked_clip_ids(project, cid) {
                    if lid == *cid {
                        continue;
                    }
                    let Some(linked) = project.clips.get(&lid) else {
                        continue;
                    };
                    let linked_tid = linked.track_id.clone();
                    if explicit_set.contains(&linked_tid) || implicit_set.contains(&linked_tid) {
                        continue;
                    }
                    let Some(linked_track) = project.tracks.get(&linked_tid) else {
                        continue;
                    };
                    if linked_track.locked {
                        if !blocked_track_ids.contains(&linked_tid) {
                            blocked_track_ids.push(linked_tid.clone());
                            warnings.push(format!(
                                "Linked track {} is locked and cannot follow ripple — linked sync will be broken for clips on {}.",
                                linked_track.name, linked_track.name
                            ));
                        }
                        continue;
                    }
                    implicit_set.insert(linked_tid);
                }
            }
        }
        implicit_linked_track_ids = sort_track_ids(project, implicit_set);
        if !implicit_linked_track_ids.is_empty() {
            let names = implicit_linked_track_ids
                .iter()
                .map(|id| {
                    project
                        .tracks
                        .get(id)
                        .map(|t| t.name.clone())
                        .unwrap_or_else(|| id.clone())
                })
                .collect::<Vec<_>>()
                .join(", ");
            warnings.push(format!(
                "Linked tracks {names} will also be modified to preserve A/V sync."
            ));
        }
    }

    let effective_track_ids = explicit_track_ids
        .iter()
        .chain(implicit_linked_track_ids.iter())
        .cloned()
        .collect();
    ScopeResolution {
        explicit_track_ids,
        implicit_linked_track_ids,
        blocked_track_ids,
        effective_track_ids,
        warnings,
    }
}

fn sorted_tracks(project: &Project) -> Vec<&Track> {
    let mut tracks: Vec<&Track> = project.tracks.values().collect();
    tracks.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
    tracks
}

fn sort_track_ids(project: &Project, ids: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut result: Vec<String> = ids.into_iter().collect();
    result.sort_by(|a, b| {
        let oa = project.tracks.get(a).map(|t| t.order);
        let ob = project.tracks.get(b).map(|t| t.order);
        oa.cmp(&ob).then_with(|| a.cmp(b))
    });
    result
}

fn get_linked_clip_ids(project: &Project, clip_id: &str) -> Vec<String> {
    let Some(clip) = project.clips.get(clip_id) else {
        return vec![clip_id.to_string()];
    };
    let Some(group) = &clip.link_group_id else {
        return vec![clip.id.clone()];
    };
    let mut ids: Vec<String> = project
        .clips
        .values()
        .filter(|c| c.link_group_id.as_deref() == Some(group.as_str()))
        .map(|c| c.id.clone())
        .collect();
    ids.sort();
    ids
}

fn clips_for_track<'a>(project: &'a Project, track_id: &str) -> Vec<&'a Clip> {
    let mut clips: Vec<&Clip> = project
        .clips
        .values()
        .filter(|c| c.track_id == track_id)
        .collect();
    clips.sort_by(|a, b| {
        a.display
            .from
            .partial_cmp(&b.display.from)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });
    clips
}

fn plan_transitions(
    transitions: &HashMap<String, Transition>,
    clips: &HashMap<String, Clip>,
    updated_clips: &HashMap<String, Clip>,
    deleted_clip_ids: &HashSet<String>,
    new_clips_map: &HashMap<String, Clip>,
    intervals: &[TimeRange],
) -> (Vec<String>, BTreeMap<String, Transition>) {
    let _ = new_clips_map;
    let mut entries: Vec<&Transition> = transitions.values().collect();
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    let mut removed_ids = Vec::new();
    let mut updated = BTreeMap::new();

    let post_clip = |id: &str| -> Option<Clip> {
        if deleted_clip_ids.contains(id) {
            return None;
        }
        if let Some(clip) = updated_clips.get(id) {
            return Some(clip.clone());
        }
        clips.get(id).cloned()
    };

    for tr in entries {
        if deleted_clip_ids.contains(&tr.outgoing_clip_id)
            || tr
                .incoming_clip_id
                .as_ref()
                .is_some_and(|id| deleted_clip_ids.contains(id))
        {
            removed_ids.push(tr.id.clone());
            continue;
        }

        let Some(outgoing_original) = clips.get(&tr.outgoing_clip_id) else {
            removed_ids.push(tr.id.clone());
            continue;
        };
        let incoming_original = tr.incoming_clip_id.as_ref().and_then(|id| clips.get(id));
        let (start, end) = transition_interval_ms(
            tr.placement,
            tr.alignment,
            tr.duration_ms,
            outgoing_original,
            incoming_original,
        );
        if intervals.iter().any(|r| start >= r.from && end <= r.to) {
            removed_ids.push(tr.id.clone());
            continue;
        }

        let outgoing_post = post_clip(&tr.outgoing_clip_id);
        let incoming_post = tr.incoming_clip_id.as_ref().and_then(|id| post_clip(id));
        let outgoing_is_split_original = deleted_clip_ids.contains(&tr.outgoing_clip_id)
            && !updated_clips.contains_key(&tr.outgoing_clip_id);
        let incoming_is_split_original = tr
            .incoming_clip_id
            .as_ref()
            .is_some_and(|id| deleted_clip_ids.contains(id) && !updated_clips.contains_key(id));
        if outgoing_is_split_original || incoming_is_split_original {
            removed_ids.push(tr.id.clone());
            continue;
        }

        let involves_modified = updated_clips.contains_key(&tr.outgoing_clip_id)
            || tr
                .incoming_clip_id
                .as_ref()
                .is_some_and(|id| updated_clips.contains_key(id));
        if !involves_modified {
            continue;
        }
        let Some(outgoing_post) = outgoing_post else {
            removed_ids.push(tr.id.clone());
            continue;
        };
        let left = compute_available_outgoing_handle(&outgoing_post);
        let right = incoming_post
            .as_ref()
            .map(compute_available_incoming_handle)
            .unwrap_or(0.0);
        let clip_duration = outgoing_post.display.to - outgoing_post.display.from;
        let clamped = clamp_transition_duration(
            tr.duration_ms,
            tr.placement,
            tr.alignment,
            left,
            right,
            clip_duration,
        );
        if clamped < MIN_CLIP_MS {
            removed_ids.push(tr.id.clone());
        } else if clamped < tr.duration_ms {
            updated.insert(
                tr.id.clone(),
                Transition {
                    duration_ms: clamped,
                    ..tr.clone()
                },
            );
        }
    }
    (removed_ids, updated)
}

fn compute_available_outgoing_handle(clip: &Clip) -> f64 {
    let rate = transition_playback_rate(clip);
    let source_visible_end = clip.trim.from + (clip.display.to - clip.display.from) * rate;
    ((clip.trim.to - source_visible_end) / rate).max(0.0)
}

fn compute_available_incoming_handle(clip: &Clip) -> f64 {
    let rate = transition_playback_rate(clip);
    (clip.trim.from / rate).max(0.0)
}

fn transition_playback_rate(clip: &Clip) -> f64 {
    let raw = clip.details.get("playbackRate").and_then(Value::as_f64);
    let rate = match raw {
        Some(v) if v != 0.0 && !v.is_nan() => v,
        _ => 1.0,
    };
    rate.max(0.0625)
}

fn ripple_playback_rate(clip: &Clip) -> f64 {
    let raw = clip.details.get("playbackRate").and_then(Value::as_f64);
    match raw {
        Some(v) if v.is_finite() && v > 0.0 => v.max(0.1).min(4.0),
        _ => 1.0,
    }
}

fn effective_transition_sources(
    placement: TransitionPlacement,
    alignment: TransitionAlignment,
    left: f64,
    right: f64,
    clip_duration: f64,
) -> (f64, f64) {
    if matches!(
        placement,
        TransitionPlacement::In | TransitionPlacement::Out
    ) {
        return (clip_duration, clip_duration);
    }
    match alignment {
        TransitionAlignment::Center => (
            if left > 0.0 { left } else { clip_duration },
            if right > 0.0 { right } else { clip_duration },
        ),
        TransitionAlignment::Start => (f64::INFINITY, right),
        TransitionAlignment::End => (left, f64::INFINITY),
    }
}

fn clamp_transition_duration(
    requested: f64,
    placement: TransitionPlacement,
    alignment: TransitionAlignment,
    left: f64,
    right: f64,
    clip_duration: f64,
) -> f64 {
    if matches!(
        placement,
        TransitionPlacement::In | TransitionPlacement::Out
    ) {
        if clip_duration <= 0.0 {
            return 0.0;
        }
        return requested.min(clip_duration).max(0.0);
    }
    let (left, right) =
        effective_transition_sources(placement, alignment, left, right, clip_duration);
    match alignment {
        TransitionAlignment::Center => requested.min(2.0 * left.min(right)).max(0.0),
        TransitionAlignment::Start => requested.min(right).max(0.0),
        TransitionAlignment::End => requested.min(left).max(0.0),
    }
}

fn compute_playhead_to(playhead_time: f64, intervals: &[TimeRange]) -> f64 {
    if intervals.is_empty() {
        return playhead_time;
    }
    if let Some(inside) = find_containing_interval(playhead_time, intervals) {
        let disp = displacement_at(inside.from, intervals);
        return (inside.from - disp).max(0.0);
    }
    (playhead_time - displacement_at(playhead_time, intervals)).max(0.0)
}

fn compute_selection_to_from_plan(
    selection: &[String],
    deletes: &HashSet<String>,
    split_new_ids_by_original: &BTreeMap<String, Vec<String>>,
    project: &Project,
) -> Vec<String> {
    if selection.is_empty() {
        return Vec::new();
    }
    let mut result = Vec::new();
    for id in selection {
        if deletes.contains(id) {
            if let Some(ids) = split_new_ids_by_original.get(id) {
                result.extend(ids.iter().cloned());
            }
        } else if !deletes.contains(id) && project.clips.contains_key(id) {
            result.push(id.clone());
        }
    }
    result
}

fn compute_marker_deltas(
    markers: &[crate::model::TimelineMarker],
    intervals: &[TimeRange],
) -> Vec<MarkerDelta> {
    let mut deltas = Vec::new();
    for marker in markers {
        let new_time = if let Some(inside) = find_containing_interval(marker.time_ms, intervals) {
            let disp = displacement_at(inside.from, intervals);
            (inside.from - disp).max(0.0)
        } else {
            (marker.time_ms - displacement_at(marker.time_ms, intervals)).max(0.0)
        };
        let mut new_end = None;
        if let Some(end) = marker.end_time_ms {
            new_end = Some(
                if let Some(inside) = find_containing_interval(end, intervals) {
                    let disp = displacement_at(inside.from, intervals);
                    (inside.from - disp).max(new_time)
                } else {
                    (end - displacement_at(end, intervals)).max(new_time)
                },
            );
            if new_end.is_some_and(|v| v <= new_time) {
                new_end = None;
            }
        }
        if new_time != marker.time_ms || new_end != marker.end_time_ms {
            deltas.push(MarkerDelta {
                marker_id: marker.id.clone(),
                new_time_ms: new_time,
                new_end_time_ms: new_end,
            });
        }
    }
    deltas
}

fn region_key(regions: &[TimeRange]) -> String {
    regions
        .iter()
        .map(|r| format!("{}-{}", r.from, r.to))
        .collect::<Vec<_>>()
        .join(",")
}

fn re_link_split_groups(
    original_to_new: &BTreeMap<String, (Option<String>, Vec<String>)>,
) -> BTreeMap<String, Option<String>> {
    let mut groups: HashMap<String, Vec<String>> = HashMap::new();
    let mut unlinked = Vec::new();
    for (orig, (link_group_id, _)) in original_to_new {
        match link_group_id {
            Some(group) => groups.entry(group.clone()).or_default().push(orig.clone()),
            None => unlinked.push(orig.clone()),
        }
    }

    let mut result = BTreeMap::new();
    for orig in unlinked {
        let (_, new_ids) = &original_to_new[&orig];
        for id in new_ids {
            result.insert(id.clone(), None);
        }
    }

    let mut sorted_groups: Vec<(&String, &Vec<String>)> = groups.iter().collect();
    sorted_groups.sort_by(|a, b| a.0.cmp(b.0));
    for (_group_id, orig_ids) in sorted_groups {
        let counts: Vec<usize> = orig_ids
            .iter()
            .map(|id| original_to_new[id].1.len())
            .collect();
        let first_count = counts[0];
        let all_same = counts.iter().all(|c| *c == first_count);
        if !all_same || first_count <= 1 {
            for orig in orig_ids {
                let (_, new_ids) = &original_to_new[orig];
                for id in new_ids {
                    result.insert(id.clone(), None);
                }
            }
            continue;
        }
        for idx in 0..first_count {
            let group = nanoid();
            for orig in orig_ids {
                let new_id = &original_to_new[orig].1[idx];
                result.insert(new_id.clone(), Some(group.clone()));
            }
        }
    }
    result
}

fn partition_keyframe_tracks(
    source: &Map<String, Value>,
    offset: f64,
    duration: f64,
) -> Map<String, Value> {
    let mut result = Map::new();
    for (property, track) in source {
        let Some(track_obj) = track.as_object() else {
            continue;
        };
        let Some(keyframes) = track_obj.get("keyframes").and_then(Value::as_array) else {
            continue;
        };
        let mut kept = Vec::new();
        for kf in keyframes {
            let Some(raw_time) = kf.get("time").and_then(Value::as_f64) else {
                continue;
            };
            if raw_time >= offset && raw_time < offset + duration + 0.001 {
                if let Some(obj) = kf.as_object() {
                    let mut shifted = obj.clone();
                    shifted.insert("time".into(), Value::from(raw_time - offset));
                    kept.push(Value::Object(shifted));
                }
            }
        }
        if kept.is_empty() {
            continue;
        }
        let mut next_track = track_obj.clone();
        next_track.insert("keyframes".into(), Value::Array(kept));
        result.insert(property.clone(), Value::Object(next_track));
    }
    result
}

fn clamp_playhead_to_content(state: &Project, clips: &HashMap<String, Clip>, time_ms: f64) -> f64 {
    let sequence_duration = state
        .sequences
        .get(&state.root_sequence_id)
        .map(|s| s.duration)
        .unwrap_or(10_000.0);
    let natural_end = clips.values().map(|c| c.display.to).fold(0.0, f64::max);
    if clips.is_empty() || natural_end == 0.0 {
        return time_ms.max(0.0);
    }
    time_ms.max(0.0).min(sequence_duration.min(natural_end))
}

fn nanoid() -> String {
    uuid::Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(21)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::ripple_delete;
    use crate::history::History;
    use crate::model::{
        create_empty_project, ActiveTool, ClipType, CropSize, MarkerColor, TrackGroup, TrackType,
        TransitionEasing, TransitionHandles,
    };
    use crate::reducer::reduce;

    fn track(id: &str, name: &str, order: i32, locked: bool) -> Track {
        let group = if name.starts_with('A') {
            TrackGroup::Audio
        } else if name.starts_with('S') {
            TrackGroup::Subtitle
        } else if name.starts_with('T') {
            TrackGroup::Text
        } else {
            TrackGroup::Video
        };
        let track_type = match group {
            TrackGroup::Audio => TrackType::Audio,
            TrackGroup::Subtitle => TrackType::Caption,
            TrackGroup::Text => TrackType::Text,
            TrackGroup::Video => TrackType::Video,
        };
        Track {
            id: id.into(),
            track_type,
            group,
            name: name.into(),
            order,
            locked,
            muted: false,
            hidden: false,
            clip_ids: Vec::new(),
            paired_track_id: None,
        }
    }

    fn test_clip(
        id: &str,
        track_id: &str,
        from: f64,
        to: f64,
        link_group_id: Option<&str>,
    ) -> Clip {
        Clip {
            id: id.into(),
            clip_type: ClipType::Video,
            track_id: track_id.into(),
            asset_id: None,
            name: id.into(),
            display: TimeRange { from, to },
            trim: TimeRange {
                from: 0.0,
                to: to - from,
            },
            transform: Default::default(),
            details: serde_json::json!({}),
            applied_effects: vec![],
            effect_ids: vec![],
            keyframe_ids: vec![],
            metadata: None,
            link_group_id: link_group_id.map(str::to_string),
            is_rotoscope_subject: false,
            rotoscope_source_track_id: None,
            rotoscope_matte_set_id: None,
            rotoscope_matte_version: None,
            rotoscope_matte_quality: None,
            label: None,
            is_merged: false,
            merged_clip_data: None,
            source_fps: None,
            source_duration: Some(60.0),
            insertion_in: None,
            insertion_out: None,
        }
    }

    fn project_with(tracks: Vec<Track>, clips: Vec<Clip>) -> Project {
        let mut project = create_empty_project("ripple");
        let sequence_id = project.root_sequence_id.clone();
        project.tracks.clear();
        project.clips.clear();
        project.timeline_markers.clear();
        project.keyframes_by_clip.clear();
        project.ui.selection.clear();
        project.ui.playhead_time = 0.0;
        project.ui.active_tool = ActiveTool::RippleEdit;
        project.ui.crop_size = CropSize::default();
        project.ui.workspace = "edit".into();
        if let Some(seq) = project.sequences.get_mut(&sequence_id) {
            seq.track_ids = tracks.iter().map(|t| t.id.clone()).collect();
            seq.fps = 30.0;
            seq.duration = 120_000.0;
        }
        for t in tracks {
            project.tracks.insert(t.id.clone(), t);
        }
        for c in clips {
            let tid = c.track_id.clone();
            if let Some(t) = project.tracks.get_mut(&tid) {
                t.clip_ids.push(c.id.clone());
            }
            project.clips.insert(c.id.clone(), c);
        }
        project
    }

    fn assert_near(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 0.001, "{actual} ≈ {expected}");
    }

    fn sorted_track_clips(project: &Project, track_id: &str) -> Vec<Clip> {
        clips_for_track(project, track_id)
            .into_iter()
            .cloned()
            .collect()
    }

    #[test]
    fn intervals_match_ts_normalization_and_retained_segments() {
        let merged = normalize_intervals(
            &[
                TimeRange {
                    from: 20.0,
                    to: 30.0,
                },
                TimeRange {
                    from: 5.0,
                    to: 10.0,
                },
                TimeRange {
                    from: 8.0,
                    to: 15.0,
                },
            ],
            0.0,
        );
        assert_eq!(
            merged,
            vec![
                TimeRange {
                    from: 5.0,
                    to: 15.0
                },
                TimeRange {
                    from: 20.0,
                    to: 30.0
                }
            ]
        );
        assert_eq!(
            normalize_intervals(
                &[
                    TimeRange {
                        from: 5.0,
                        to: 10.0
                    },
                    TimeRange {
                        from: 10.0,
                        to: 20.0
                    }
                ],
                0.0
            ),
            vec![TimeRange {
                from: 5.0,
                to: 20.0
            }]
        );
        assert_eq!(
            get_retained_segments(
                0.0,
                10.0,
                &[TimeRange {
                    from: 10.0,
                    to: 20.0
                }]
            ),
            vec![TimeRange {
                from: 0.0,
                to: 10.0
            }]
        );
        let intervals = normalize_intervals(
            &[
                TimeRange {
                    from: 5.0,
                    to: 10.0,
                },
                TimeRange {
                    from: 20.0,
                    to: 30.0,
                },
            ],
            0.0,
        );
        assert_eq!(displacement_at(4.0, &intervals), 0.0);
        assert_eq!(displacement_at(12.0, &intervals), 5.0);
        assert_eq!(displacement_at(25.0, &intervals), 5.0);
        assert_eq!(displacement_at(40.0, &intervals), 15.0);
    }

    #[test]
    fn normal_ripple_deletes_clip_and_shifts_later_clips() {
        let mut project = project_with(
            vec![track("t1", "V1", 0, false)],
            vec![
                test_clip("a", "t1", 0.0, 10_000.0, None),
                test_clip("b", "t1", 10_000.0, 20_000.0, None),
                test_clip("c", "t1", 20_000.0, 30_000.0, None),
            ],
        );
        assert!(reduce(
            &mut project,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        assert!(!project.clips.contains_key("b"));
        assert_eq!(project.clips["a"].display.from, 0.0);
        assert_eq!(
            project.clips["c"].display,
            TimeRange {
                from: 10_000.0,
                to: 20_000.0
            }
        );
    }

    #[test]
    fn partial_overlaps_trim_or_move_with_playback_rate_compensation() {
        let mut project = project_with(
            vec![track("t1", "V1", 0, false)],
            vec![
                test_clip("right", "t1", 5_000.0, 15_000.0, None),
                test_clip("left", "t1", 15_000.0, 25_000.0, None),
                test_clip("spans", "t1", 0.0, 30_000.0, None),
            ],
        );
        assert!(reduce(
            &mut project,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        assert_eq!(
            project.clips["right"].display,
            TimeRange {
                from: 5_000.0,
                to: 10_000.0
            }
        );
        assert_eq!(project.clips["right"].trim.to, 5_000.0);
        assert_eq!(
            project.clips["left"].display,
            TimeRange {
                from: 10_000.0,
                to: 15_000.0
            }
        );
        assert_eq!(project.clips["left"].trim.from, 5_000.0);
        let spans = sorted_track_clips(&project, "t1")
            .into_iter()
            .filter(|c| c.name.starts_with("spans"))
            .collect::<Vec<_>>();
        assert_eq!(spans.len(), 2);
    }

    #[test]
    fn edge_gaps_and_overlap_context_menu_bug_are_handled() {
        let mut gap = project_with(
            vec![track("t1", "V1", 0, false)],
            vec![
                test_clip("a", "t1", 0.0, 5_000.0, None),
                test_clip("b", "t1", 20_000.0, 30_000.0, None),
            ],
        );
        assert!(reduce(
            &mut gap,
            ripple_delete(
                vec![TimeRange {
                    from: 5_000.0,
                    to: 20_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        assert_eq!(
            gap.clips["b"].display,
            TimeRange {
                from: 5_000.0,
                to: 15_000.0
            }
        );

        let mut overlap = project_with(
            vec![track("t1", "V1", 0, false)],
            vec![
                test_clip("del", "t1", 10_000.0, 20_000.0, None),
                test_clip("overlap", "t1", 15_000.0, 25_000.0, None),
            ],
        );
        assert!(reduce(
            &mut overlap,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        assert!(!overlap.clips.contains_key("del"));
        assert_eq!(
            overlap.clips["overlap"].display,
            TimeRange {
                from: 10_000.0,
                to: 15_000.0
            }
        );
    }

    #[test]
    fn multi_track_selected_and_locked_scopes_match_ts() {
        let mut all = project_with(
            vec![
                track("v1", "V1", 0, false),
                track("a1", "A1", 1, false),
                track("s1", "S1", 2, false),
            ],
            vec![
                test_clip("vc", "v1", 10_000.0, 20_000.0, None),
                {
                    let mut c = test_clip("ac", "a1", 10_000.0, 20_000.0, None);
                    c.clip_type = ClipType::Audio;
                    c
                },
                {
                    let mut c = test_clip("cc", "s1", 10_000.0, 20_000.0, None);
                    c.clip_type = ClipType::Caption;
                    c
                },
                test_clip("later", "v1", 20_000.0, 30_000.0, None),
            ],
        );
        assert!(reduce(
            &mut all,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        assert!(all
            .clips
            .values()
            .all(|c| !["vc", "ac", "cc"].contains(&c.id.as_str())));
        assert_eq!(all.clips["later"].display.from, 10_000.0);

        let mut selected = project_with(
            vec![track("v1", "V1", 0, false), track("a1", "A1", 1, false)],
            vec![
                test_clip("vc", "v1", 10_000.0, 20_000.0, None),
                test_clip("ac", "a1", 5_000.0, 25_000.0, None),
            ],
        );
        assert!(reduce(
            &mut selected,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::SelectedTracks {
                    trackIds: vec!["v1".into()]
                },
                false,
            )
        ));
        assert!(!selected.clips.contains_key("vc"));
        assert_eq!(selected.clips["ac"].display.from, 5_000.0);

        let mut locked = project_with(
            vec![track("v1", "V1", 0, false), track("a1", "A1", 1, true)],
            vec![
                test_clip("vc", "v1", 10_000.0, 20_000.0, None),
                test_clip("ac", "a1", 10_000.0, 20_000.0, None),
                test_clip("laterV", "v1", 20_000.0, 30_000.0, None),
                test_clip("laterA", "a1", 20_000.0, 30_000.0, None),
            ],
        );
        assert!(reduce(
            &mut locked,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        assert!(!locked.clips.contains_key("vc"));
        assert!(locked.clips.contains_key("ac"));
        assert_eq!(locked.clips["laterV"].display.from, 10_000.0);
        assert_eq!(locked.clips["laterA"].display.from, 20_000.0);
    }

    #[test]
    fn linked_audio_video_pairs_split_relink_and_follow_locked_scope_rules() {
        let mut paired = project_with(
            vec![track("v1", "V1", 0, false), track("a1", "A1", 1, false)],
            vec![
                test_clip("v", "v1", 0.0, 30_000.0, Some("link1")),
                test_clip("a", "a1", 0.0, 30_000.0, Some("link1")),
            ],
        );
        assert!(reduce(
            &mut paired,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        let v = sorted_track_clips(&paired, "v1");
        let a = sorted_track_clips(&paired, "a1");
        assert_eq!(v.len(), 2);
        assert_eq!(a.len(), 2);
        assert_eq!(v[0].display.to, 10_000.0);
        assert_eq!(v[1].display.from, 10_000.0);
        assert_eq!(a[0].display.to, 10_000.0);
        assert_eq!(a[1].display.from, 10_000.0);
        assert_eq!(v[0].link_group_id, a[0].link_group_id);
        assert_eq!(v[1].link_group_id, a[1].link_group_id);
        assert_ne!(v[0].link_group_id, v[1].link_group_id);

        let mut implicit = project_with(
            vec![track("v1", "V1", 0, false), track("a1", "A1", 1, false)],
            vec![
                test_clip("v", "v1", 10_000.0, 20_000.0, Some("g2")),
                test_clip("a", "a1", 10_000.0, 20_000.0, Some("g2")),
            ],
        );
        assert!(reduce(
            &mut implicit,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::SelectedTracks {
                    trackIds: vec!["v1".into()]
                },
                true,
            )
        ));
        assert!(!implicit.clips.contains_key("v"));
        assert!(!implicit.clips.contains_key("a"));

        let mut locked_partner = project_with(
            vec![track("v1", "V1", 0, false), track("a1", "A1", 1, true)],
            vec![
                test_clip("v", "v1", 10_000.0, 20_000.0, Some("g3")),
                test_clip("a", "a1", 10_000.0, 20_000.0, Some("g3")),
            ],
        );
        assert!(reduce(
            &mut locked_partner,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::SelectedTracks {
                    trackIds: vec!["v1".into()]
                },
                true,
            )
        ));
        assert!(!locked_partner.clips.contains_key("v"));
        assert!(locked_partner.clips.contains_key("a"));
    }

    #[test]
    fn playhead_selection_markers_and_transitions_follow_plan() {
        let mut project = project_with(
            vec![track("t1", "V1", 0, false)],
            vec![
                test_clip("a", "t1", 0.0, 10_000.0, None),
                test_clip("b", "t1", 20_000.0, 30_000.0, None),
                test_clip("spans", "t1", 0.0, 30_000.0, None),
            ],
        );
        project.ui.playhead_time = 25_000.0;
        project.ui.selection = vec!["a".into(), "spans".into()];
        project.timeline_markers.push(crate::model::TimelineMarker {
            id: "m1".into(),
            time_ms: 25_000.0,
            end_time_ms: Some(27_000.0),
            label: "M".into(),
            color: MarkerColor::Color1,
            marker_type: "marker".into(),
            clip_id: None,
            notes: None,
        });
        assert!(reduce(
            &mut project,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        assert_eq!(project.ui.playhead_time, 15_000.0);
        assert_eq!(project.timeline_markers[0].time_ms, 15_000.0);
        assert_eq!(project.timeline_markers[0].end_time_ms, Some(17_000.0));
        assert!(project.ui.selection.contains(&"a".into()));
        assert_eq!(project.ui.selection.len(), 3);

        let mut inside = project_with(
            vec![track("t1", "V1", 0, false)],
            vec![test_clip("a", "t1", 0.0, 30_000.0, None)],
        );
        inside.ui.playhead_time = 15_000.0;
        assert!(reduce(
            &mut inside,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        assert_eq!(inside.ui.playhead_time, 10_000.0);
    }

    #[test]
    fn transition_touching_deleted_region_is_removed() {
        let mut project = project_with(
            vec![track("t1", "V1", 0, false)],
            vec![
                test_clip("a", "t1", 0.0, 10_000.0, None),
                test_clip("b", "t1", 10_000.0, 20_000.0, None),
                test_clip("c", "t1", 20_000.0, 30_000.0, None),
            ],
        );
        project.transitions.insert(
            "tr".into(),
            Transition {
                id: "tr".into(),
                kind: "fade".into(),
                outgoing_clip_id: "a".into(),
                incoming_clip_id: Some("b".into()),
                placement: TransitionPlacement::Between,
                duration_ms: 2_000.0,
                alignment: TransitionAlignment::Center,
                easing: TransitionEasing::Linear,
                params: Default::default(),
                reverse: false,
                handles: TransitionHandles::default(),
            },
        );
        assert!(reduce(
            &mut project,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        assert!(project.clips.contains_key("a"));
        assert!(!project.clips.contains_key("b"));
        assert!(!project.transitions.contains_key("tr"));
    }

    #[test]
    fn ripple_delete_is_undoable_and_redo_restores_result() {
        let mut project = project_with(
            vec![track("t1", "V1", 0, false)],
            vec![
                test_clip("a", "t1", 10_000.0, 20_000.0, None),
                test_clip("b", "t1", 20_000.0, 30_000.0, None),
            ],
        );
        let before: BTreeSet<String> = project.clips.keys().cloned().collect();
        let cmd = ripple_delete(
            vec![TimeRange {
                from: 10_000.0,
                to: 20_000.0,
            }],
            RippleScope::AllUnlocked,
            true,
        );
        let mut history = History::new();
        history.push_cmd(&cmd, &project);
        assert!(reduce(&mut project, cmd));
        assert!(!project.clips.contains_key("a"));
        assert!(history.undo(&mut project));
        assert_eq!(
            project.clips.keys().cloned().collect::<BTreeSet<_>>(),
            before
        );
        assert!(history.redo(&mut project));
        assert!(!project.clips.contains_key("a"));
    }

    #[test]
    fn playback_rate_is_used_when_partitioning_ripple_trim() {
        let mut clip = test_clip("a", "t1", 0.0, 5_000.0, None);
        clip.trim = TimeRange {
            from: 0.0,
            to: 10_000.0,
        };
        clip.details = serde_json::json!({ "playbackRate": 2 });
        let mut project = project_with(vec![track("t1", "V1", 0, false)], vec![clip]);
        assert!(reduce(
            &mut project,
            ripple_delete(
                vec![TimeRange {
                    from: 2_000.0,
                    to: 4_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        let clips = sorted_track_clips(&project, "t1");
        assert_eq!(clips.len(), 2);
        assert_near(clips[0].display.from, 0.0);
        assert_near(clips[0].display.to, 2_000.0);
        assert_near(clips[1].display.from, 2_000.0);
        assert_near(clips[1].display.to, 3_000.0);
        assert!((clips[0].trim.to - 4_000.0).abs() < 0.001);
        assert!((clips[1].trim.from - 8_000.0).abs() < 0.001);
        assert_eq!(clips[1].trim.to, 10_000.0);
    }

    #[test]
    fn command_wire_shape_matches_ts_payload() {
        let value = serde_json::to_value(ripple_delete(
            vec![TimeRange {
                from: 5.0,
                to: 10.0,
            }],
            RippleScope::SelectedTracks {
                trackIds: vec!["v1".into()],
            },
            false,
        ))
        .unwrap();
        assert_eq!(value["type"], "RIPPLE_DELETE");
        assert_eq!(value["payload"]["regions"][0]["from"], 5.0);
        assert_eq!(value["payload"]["scope"]["mode"], "selected-tracks");
        assert_eq!(value["payload"]["scope"]["trackIds"][0], "v1");
        assert_eq!(value["payload"]["preserveLinkedSync"], false);
    }

    #[test]
    fn confirmation_policy_matches_ts_thresholds() {
        let project = project_with(
            vec![track("t1", "V1", 0, false)],
            vec![test_clip("a", "t1", 0.0, 30_000.0, None)],
        );
        let plan = plan_ripple_delete(
            &project,
            &RippleOperation {
                regions: vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0,
                }],
                scope: RippleScope::AllUnlocked,
                preserve_linked_sync: true,
            },
        );
        assert!(plan.valid);
        assert!(should_confirm_ripple_delete(
            &plan,
            &DEFAULT_RIPPLE_IMPACT_POLICY
        ));

        let project = project_with(
            vec![track("t1", "V1", 0, false)],
            vec![test_clip("a", "t1", 0.0, 5_000.0, None)],
        );
        let plan = plan_ripple_delete(
            &project,
            &RippleOperation {
                regions: vec![TimeRange {
                    from: 1_000.0,
                    to: 2_000.0,
                }],
                scope: RippleScope::AllUnlocked,
                preserve_linked_sync: true,
            },
        );
        assert!(plan.valid);
        assert!(!should_confirm_ripple_delete(
            &plan,
            &DEFAULT_RIPPLE_IMPACT_POLICY
        ));
    }

    #[test]
    fn keyframe_segments_follow_ripple_partitions() {
        let mut project = project_with(
            vec![track("t1", "V1", 0, false)],
            vec![test_clip("a", "t1", 0.0, 30_000.0, None)],
        );
        project.keyframes_by_clip.insert(
            "a".into(),
            serde_json::json!({
                "opacity": {
                    "property": "opacity",
                    "defaultValue": 1,
                    "keyframes": [
                        {"id":"k0","time":0,"value":0,"interpolation":"linear"},
                        {"id":"k1","time":15000,"value":0.5,"interpolation":"linear"},
                        {"id":"k2","time":25000,"value":1,"interpolation":"linear"}
                    ]
                }
            }),
        );
        assert!(reduce(
            &mut project,
            ripple_delete(
                vec![TimeRange {
                    from: 10_000.0,
                    to: 20_000.0
                }],
                RippleScope::AllUnlocked,
                true,
            )
        ));
        let clips = sorted_track_clips(&project, "t1");
        let first = clips.iter().find(|c| c.display.from == 0.0).unwrap();
        let second = clips.iter().find(|c| c.display.from == 10_000.0).unwrap();
        assert_eq!(
            project.keyframes_by_clip[&first.id]["opacity"]["keyframes"][0]["time"],
            0.0
        );
        assert_eq!(
            project.keyframes_by_clip[&second.id]["opacity"]["keyframes"][0]["time"],
            5_000.0
        );
    }
}
