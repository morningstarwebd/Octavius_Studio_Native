use super::state::region_key;
use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::types::*;
use crate::model::{Project, TimeRange};

pub fn empty_plan(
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

pub fn normalize_intervals(regions: &[TimeRange], fps: f64) -> Vec<TimeRange> {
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

pub fn compare_intervals(a: &TimeRange, b: &TimeRange) -> Ordering {
    a.from
        .partial_cmp(&b.from)
        .unwrap_or(Ordering::Equal)
        .then_with(|| a.to.partial_cmp(&b.to).unwrap_or(Ordering::Equal))
}

pub fn js_round(value: f64) -> f64 {
    if value.is_nan() || value.is_infinite() {
        return value;
    }
    (value + 0.5).floor()
}

pub fn total_removed_duration(intervals: &[TimeRange]) -> f64 {
    intervals.iter().map(|r| r.to - r.from).sum()
}

pub fn displacement_at(pos: f64, intervals: &[TimeRange]) -> f64 {
    intervals
        .iter()
        .take_while(|r| r.to <= pos)
        .map(|r| r.to - r.from)
        .sum()
}

pub fn find_containing_interval(pos: f64, intervals: &[TimeRange]) -> Option<TimeRange> {
    intervals
        .iter()
        .find(|r| pos >= r.from && pos < r.to)
        .copied()
}

pub fn get_retained_segments(
    clip_from: f64,
    clip_to: f64,
    intervals: &[TimeRange],
) -> Vec<TimeRange> {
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
