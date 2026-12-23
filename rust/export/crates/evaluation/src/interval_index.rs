//! Revision-keyed interval index over a project's clips (OAMR Phase 3 / 3A).
//!
//! The full-scan evaluator is the behavioural reference. This index only
//! narrows WHICH clips are handed to [`crate::clip_eval::evaluate_clip`];
//! every candidate is still evaluated by the same function, so composition,
//! keyframes, effects, speed, reverse playback and VFR behaviour cannot change
//! through the index. It returns a SUPERSET of the clips that can possibly
//! produce output:
//!
//! - display intervals `[from, to)` (the evaluator's own in-display test),
//! - transition presentation windows `[start, end]` (clips pulled in outside
//!   their display range),
//! - audio clips, which the evaluator always returns for the mixer.
//!
//! Candidates come back in project order so the evaluator's stable z-sort
//! tie-breaking is unchanged.
//!
//! Complexity: construction `O(N log N)`; one query visits the segment-tree
//! nodes whose stored max end can still overlap the timestamp, i.e.
//! `O(log N + K)` for K returned candidates.

use std::collections::HashMap;

use ner_snapshot::{Clip, ClipType, ProjectState, TransitionPlacement};

/// Exact, collision-free signature of every input the index depends on.
///
/// Equality is structural (`PartialEq` over owned values), never a hash:
/// no collision can make two different timelines compare equal. `f64`s are
/// compared by BIT PATTERN, which is deliberately conservative (`-0.0` and
/// `0.0` are numerically equal but differ here and force a rebuild).
///
/// Fields: per clip in project order (identity, display start/end, trim
/// start/end, audio classification); per transition in project order
/// (resolved outgoing/incoming clip position, duration, alignment,
/// placement); and per track in project order (identity, type, order,
/// hidden/muted/solo). These are exactly the values `build` and the
/// evaluator's window generation read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct IndexSignature {
    clips: Vec<ClipSig>,
    transitions: Vec<TransitionSig>,
    tracks: Vec<TrackSig>,
}

#[derive(Debug, PartialEq, Eq)]
struct ClipSig {
    id: String,
    from: u64,
    to: u64,
    trim_from: u64,
    trim_to: u64,
    is_audio: bool,
}

#[derive(Debug, PartialEq, Eq)]
struct TransitionSig {
    outgoing: Option<usize>,
    incoming: Option<usize>,
    duration: u64,
    alignment: String,
    placement: u8,
}

#[derive(Debug, PartialEq, Eq)]
struct TrackSig {
    id: String,
    track_type: String,
    order: u32,
    hidden: bool,
    muted: bool,
    solo: bool,
}

fn placement_discriminant(p: TransitionPlacement) -> u8 {
    match p {
        TransitionPlacement::In => 0,
        TransitionPlacement::Out => 1,
        TransitionPlacement::Between => 2,
    }
}

impl IndexSignature {
    /// Capture the signature of one project state. `O(N)` in clips +
    /// transitions + tracks.
    pub(crate) fn of(project: &ProjectState) -> Self {
        let position: HashMap<&str, usize> = project
            .clips
            .iter()
            .enumerate()
            .map(|(i, c)| (c.id.as_str(), i))
            .collect();
        Self {
            clips: project
                .clips
                .iter()
                .map(|c| ClipSig {
                    id: c.id.clone(),
                    from: c.display.from.to_bits(),
                    to: c.display.to.to_bits(),
                    trim_from: c.trim.from.to_bits(),
                    trim_to: c.trim.to.to_bits(),
                    is_audio: c.clip_type == ClipType::Audio,
                })
                .collect(),
            transitions: project
                .transitions
                .iter()
                .map(|t| TransitionSig {
                    outgoing: position.get(t.outgoing_clip_id.as_str()).copied(),
                    incoming: t
                        .incoming_clip_id
                        .as_ref()
                        .and_then(|id| position.get(id.as_str()).copied()),
                    duration: t.duration_ms.to_bits(),
                    alignment: t.alignment.clone(),
                    placement: placement_discriminant(t.placement),
                })
                .collect(),
            tracks: project
                .tracks
                .iter()
                .map(|t| TrackSig {
                    id: t.id.clone(),
                    track_type: t.track_type.clone(),
                    order: t.order,
                    hidden: t.hidden,
                    muted: t.muted,
                    solo: t.solo,
                })
                .collect(),
        }
    }
}

struct ClipSpan {
    start: f64,
    end: f64,
    clip: u32,
}

struct TransitionSpan {
    start: f64,
    /// The evaluator's window test is `time >= start && time <= end`.
    end_inclusive: f64,
    clips: Vec<u32>,
}

/// Immutable index for one project state. Cheap to share (`Arc`) between the
/// engine and its cache snapshot.
pub struct TimelineIntervalIndex {
    /// Every clip's display interval, sorted by start.
    spans: Vec<ClipSpan>,
    /// Iterative max-end segment tree over `spans`.
    max_end: Vec<f64>,
    base: usize,
    /// Clips the evaluator always returns regardless of time (audio).
    always: Vec<u32>,
    /// Transition presentation windows, sorted by start.
    windows: Vec<TransitionSpan>,
    window_max_end: Vec<f64>,
    window_base: usize,
}

fn build_max_tree(values: &[f64]) -> (Vec<f64>, usize) {
    let base = values.len().next_power_of_two().max(1);
    let mut tree = vec![f64::NEG_INFINITY; base * 2];
    for (i, &v) in values.iter().enumerate() {
        tree[base + i] = v;
    }
    for i in (1..base).rev() {
        tree[i] = tree[2 * i].max(tree[2 * i + 1]);
    }
    (tree, base)
}

fn sort_by_start<T>(items: &mut [T], start: impl Fn(&T) -> f64) {
    items.sort_by(|a, b| {
        start(a)
            .partial_cmp(&start(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

impl TimelineIntervalIndex {
    /// Build the index for one project state. `O(N log N)`.
    pub fn build(project: &ProjectState) -> Self {
        let id_to_index: HashMap<&str, u32> = project
            .clips
            .iter()
            .enumerate()
            .map(|(i, c)| (c.id.as_str(), i as u32))
            .collect();

        let mut spans: Vec<ClipSpan> = project
            .clips
            .iter()
            .enumerate()
            .map(|(i, c)| ClipSpan {
                start: c.display.from,
                end: c.display.to,
                clip: i as u32,
            })
            .collect();
        sort_by_start(&mut spans, |s| s.start);

        let always: Vec<u32> = project
            .clips
            .iter()
            .enumerate()
            .filter(|(_, c)| c.clip_type == ClipType::Audio)
            .map(|(i, _)| i as u32)
            .collect();

        let mut windows: Vec<TransitionSpan> = Vec::new();
        for t in &project.transitions {
            // Same dust/zero guard as the evaluator.
            if t.duration_ms < crate::transition_eval::MIN_TRANSITION_DURATION_MS {
                continue;
            }
            let Some(&out_idx) = id_to_index.get(t.outgoing_clip_id.as_str()) else {
                continue;
            };
            let outgoing = &project.clips[out_idx as usize];
            let incoming = t
                .incoming_clip_id
                .as_ref()
                .and_then(|id| id_to_index.get(id.as_str()))
                .map(|&i| &project.clips[i as usize]);
            let overlap =
                crate::transition_eval::compute_transition_overlap(t, Some(outgoing), incoming);
            let pw = &overlap.presentation_window;
            if pw.end < pw.start {
                continue;
            }
            let mut clips = vec![out_idx];
            if let Some(incoming) = incoming {
                if let Some(&i) = id_to_index.get(incoming.id.as_str()) {
                    clips.push(i);
                }
            }
            windows.push(TransitionSpan {
                start: pw.start,
                end_inclusive: pw.end,
                clips,
            });
        }
        sort_by_start(&mut windows, |w| w.start);

        let ends: Vec<f64> = spans.iter().map(|s| s.end).collect();
        let (max_end, base) = build_max_tree(&ends);
        let window_ends: Vec<f64> = windows.iter().map(|w| w.end_inclusive).collect();
        let (window_max_end, window_base) = build_max_tree(&window_ends);

        Self {
            spans,
            max_end,
            base,
            always,
            windows,
            window_max_end,
            window_base,
        }
    }

    /// Number of indexed clips.
    pub fn clip_count(&self) -> usize {
        self.spans.len()
    }

    /// Approximate heap retained by the index itself (metadata only: spans,
    /// trees, windows and their clip lists). Frames are never retained.
    pub fn retained_bytes(&self) -> usize {
        let spans = self.spans.len() * std::mem::size_of::<ClipSpan>();
        let trees = (self.max_end.len() + self.window_max_end.len()) * std::mem::size_of::<f64>();
        let always = self.always.len() * std::mem::size_of::<u32>();
        let windows = self.windows.len() * std::mem::size_of::<TransitionSpan>()
            + self
                .windows
                .iter()
                .map(|w| w.clips.capacity() * std::mem::size_of::<u32>())
                .sum::<usize>();
        spans + trees + always + windows
    }

    /// Clip indices that may produce output at `time_ms`, in project order.
    pub fn active_candidates(&self, time_ms: f64) -> Vec<u32> {
        let mut visits = 0usize;
        self.active_candidates_counting(time_ms, &mut visits)
    }

    /// [`Self::active_candidates`] that also reports how many segment-tree
    /// nodes were examined. Used by the complexity tests; the counter is a
    /// plain local (no atomics, no shared state).
    pub fn active_candidates_counting(&self, time_ms: f64, visits: &mut usize) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        self.collect_display(time_ms, &mut out, visits);
        self.collect_windows(time_ms, &mut out, visits);
        out.extend_from_slice(&self.always);
        out.sort_unstable();
        out.dedup();
        out
    }

    fn collect_display(&self, t: f64, out: &mut Vec<u32>, visits: &mut usize) {
        let limit = self.spans.partition_point(|s| s.start <= t);
        if limit == 0 {
            return;
        }
        let mut stack = vec![(1usize, 0usize, self.base)];
        while let Some((node, l, r)) = stack.pop() {
            *visits += 1;
            // `l >= limit` excludes every span whose start is after `t`;
            // `max_end <= t` excludes a subtree with no span ending after
            // `t` (half-open: end > t is required).
            if l >= limit || self.max_end[node] <= t {
                continue;
            }
            if r - l == 1 {
                let span = &self.spans[l];
                if span.end > t {
                    out.push(span.clip);
                }
                continue;
            }
            let mid = (l + r) / 2;
            stack.push((node * 2, l, mid));
            stack.push((node * 2 + 1, mid, r));
        }
    }

    fn collect_windows(&self, t: f64, out: &mut Vec<u32>, visits: &mut usize) {
        let limit = self.windows.partition_point(|w| w.start <= t);
        if limit == 0 {
            return;
        }
        let mut stack = vec![(1usize, 0usize, self.window_base)];
        while let Some((node, l, r)) = stack.pop() {
            *visits += 1;
            // Inclusive end: a window ending exactly at `t` still contains it.
            if l >= limit || self.window_max_end[node] < t {
                continue;
            }
            if r - l == 1 {
                let window = &self.windows[l];
                if window.end_inclusive >= t {
                    out.extend_from_slice(&window.clips);
                }
                continue;
            }
            let mid = (l + r) / 2;
            stack.push((node * 2, l, mid));
            stack.push((node * 2 + 1, mid, r));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::FrameContext;
    use crate::{EvaluatedFrame, EvaluationEngine};
    use ner_protocol::snapshot::{Background, GlobalGrading, TimeRange, Transform};
    use ner_snapshot::{Track, Transition, TransitionPlacement};

    fn clip(id: &str, from: f64, to: f64, clip_type: ClipType) -> Clip {
        let track_id = if clip_type == ClipType::Audio {
            "track-a".to_string()
        } else {
            "track-1".to_string()
        };
        Clip {
            id: id.to_string(),
            name: id.to_string(),
            clip_type,
            track_id,
            display: TimeRange { from, to },
            trim: TimeRange {
                from: 0.0,
                to: to - from,
            },
            transform: Transform::default(),
            details: HashMap::new(),
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        }
    }

    fn transition(outgoing: &str, incoming: &str, duration_ms: f64) -> Transition {
        Transition {
            id: format!("t-{outgoing}-{incoming}"),
            kind: "ocx-cross-dissolve".to_string(),
            outgoing_clip_id: outgoing.to_string(),
            incoming_clip_id: Some(incoming.to_string()),
            duration_ms,
            easing: "linear".to_string(),
            params: HashMap::new(),
            resolved_controls: HashMap::new(),
            alignment: "center".to_string(),
            placement: TransitionPlacement::Between,
            reverse: false,
        }
    }

    fn project(clips: Vec<Clip>, transitions: Vec<Transition>) -> ProjectState {
        ProjectState {
            width: 1920,
            height: 1080,
            fps: 30.0,
            duration_ms: 10_000.0,
            total_frames: 300,
            background: Background {
                bg_type: "color".into(),
                value: "#000000".into(),
            },
            tracks: vec![
                Track {
                    id: "track-1".to_string(),
                    track_type: "video".to_string(),
                    order: 0,
                    muted: false,
                    hidden: false,
                    clip_ids: vec![],
                    solo: false,
                    effects: vec![],
                },
                Track {
                    id: "track-a".to_string(),
                    track_type: "audio".to_string(),
                    order: 1,
                    muted: false,
                    hidden: false,
                    clip_ids: vec![],
                    solo: false,
                    effects: vec![],
                },
            ],
            clips,
            transitions,
            keyframe_tracks: HashMap::new(),
            fonts: vec![],
            global_grading: GlobalGrading {
                enabled: false,
                params: HashMap::new(),
            },
        }
    }

    fn ctx(project: &ProjectState, frame_index: u64, time_ms: f64) -> FrameContext {
        FrameContext {
            frame_index,
            time_ms,
            fps: project.fps,
            width: project.width,
            height: project.height,
            cancellation: Default::default(),
            measurer: None,
        }
    }

    /// Everything a differential comparison needs, without requiring the
    /// evaluated types to implement `PartialEq`.
    fn summarize(frame: &EvaluatedFrame) -> Vec<(
        String,
        i32,
        bool,
        f64,
        Option<[u8; 4]>,
        usize,
        Option<String>,
    )> {
        frame
            .clips
            .iter()
            .map(|c| {
                (
                    c.clip_id.clone(),
                    c.z_index,
                    c.visible,
                    c.transition_opacity,
                    c.colormatte_color,
                    c.effects.len(),
                    c.transition_kind.clone(),
                )
            })
            .collect()
    }

    /// The differential contract: the indexed path must equal the full-scan
    /// reference for every timestamp, frame index and project revision.
    fn assert_indexed_matches_reference(project: &ProjectState, times: &[f64]) {
        let engine = EvaluationEngine::new();
        for (i, &t) in times.iter().enumerate() {
            let context = ctx(project, i as u64, t);
            let reference = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                engine.evaluate(project, &context)
            }));
            let indexed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                engine.evaluate_indexed(project, &context, 7)
            }));
            match (reference, indexed) {
                (Ok(reference), Ok(indexed)) => assert_eq!(
                    summarize(&reference),
                    summarize(&indexed),
                    "indexed != reference at t={t} frame={i}"
                ),
                (Err(_), Err(_)) => {}
                (reference, indexed) => panic!(
                    "divergent outcome at t={t}: reference_ok={} indexed_ok={}",
                    reference.is_ok(),
                    indexed.is_ok()
                ),
            }
        }
    }

    fn frame_times(project: &ProjectState) -> Vec<f64> {
        let mut times: Vec<f64> = Vec::new();
        let mut t = -200.0;
        while t <= project.duration_ms + 200.0 {
            times.push(t);
            t += 25.0;
        }
        times
    }

    #[test]
    fn empty_timeline_matches_reference() {
        let project = project(vec![], vec![]);
        assert!(TimelineIntervalIndex::build(&project)
            .active_candidates(0.0)
            .is_empty());
        assert_indexed_matches_reference(&project, &frame_times(&project));
    }

    #[test]
    fn single_clip_matches_reference() {
        let project = project(vec![clip("v1", 0.0, 1000.0, ClipType::Video)], vec![]);
        assert_indexed_matches_reference(&project, &frame_times(&project));
    }

    #[test]
    fn adjacent_clips_share_a_boundary() {
        // [0, 1000) and [1000, 2000): at exactly 1000 only the second is
        // active (the evaluator's half-open test).
        let project = project(
            vec![
                clip("v1", 0.0, 1000.0, ClipType::Video),
                clip("v2", 1000.0, 2000.0, ClipType::Video),
            ],
            vec![],
        );
        let index = TimelineIntervalIndex::build(&project);
        assert_eq!(index.active_candidates(999.9), vec![0]);
        assert_eq!(index.active_candidates(1000.0), vec![1]);
        assert_indexed_matches_reference(&project, &[0.0, 999.9, 1000.0, 1500.0, 2000.0]);
    }

    #[test]
    fn overlapping_clips_and_multiple_tracks() {
        let mut second = clip("v2", 500.0, 1500.0, ClipType::Video);
        second.track_id = "track-2".to_string();
        let project = project(
            vec![
                clip("v1", 0.0, 1200.0, ClipType::Video),
                second,
                clip("v3", 400.0, 600.0, ClipType::Video),
            ],
            vec![],
        );
        assert_indexed_matches_reference(&project, &frame_times(&project));
    }

    #[test]
    fn negative_offset_clip() {
        let project = project(vec![clip("v1", -500.0, 500.0, ClipType::Video)], vec![]);
        let index = TimelineIntervalIndex::build(&project);
        assert_eq!(index.active_candidates(-100.0), vec![0]);
        assert_eq!(index.active_candidates(-600.0), Vec::<u32>::new());
        assert_indexed_matches_reference(&project, &[-600.0, -500.0, -1.0, 0.0, 499.9, 500.0]);
    }

    #[test]
    fn audio_clips_are_always_returned() {
        // The evaluator returns audio clips for every frame so the mixer
        // sees them; the index must keep them as always-candidates.
        let project = project(
            vec![
                clip("a1", 2000.0, 3000.0, ClipType::Audio),
                clip("v1", 0.0, 100.0, ClipType::Video),
            ],
            vec![],
        );
        let index = TimelineIntervalIndex::build(&project);
        assert!(index.active_candidates(0.0).contains(&0));
        assert!(index.active_candidates(9000.0).contains(&0));
        assert_indexed_matches_reference(&project, &[0.0, 50.0, 2500.0, 9000.0]);
    }

    #[test]
    fn transition_window_pulls_incoming_before_its_display_start() {
        // Incoming starts at 1000 but a centered transition opens its
        // presentation window earlier; the evaluator renders it there.
        let project = project(
            vec![
                clip("out", 0.0, 1000.0, ClipType::Video),
                clip("in", 1000.0, 2000.0, ClipType::Video),
            ],
            vec![transition("out", "in", 600.0)],
        );
        let index = TimelineIntervalIndex::build(&project);
        let window_start = index
            .windows
            .iter()
            .map(|w| w.start)
            .fold(f64::INFINITY, f64::min);
        assert!(window_start < 1000.0, "window must start before the incoming clip");
        assert!(index.active_candidates(window_start).contains(&1));
        assert_indexed_matches_reference(&project, &frame_times(&project));
    }

    #[test]
    fn zero_duration_and_dust_transition_clips() {
        let project = project(
            vec![
                clip("zero", 500.0, 500.0, ClipType::Video),
                clip("v1", 0.0, 1000.0, ClipType::Video),
            ],
            vec![transition("v1", "zero", 0.2)],
        );
        assert_indexed_matches_reference(&project, &[0.0, 499.0, 500.0, 501.0, 999.0]);
    }

    #[test]
    fn rational_frame_rate_project() {
        let mut project = project(
            vec![
                clip("v1", 0.0, 1001.0, ClipType::Video),
                clip("v2", 1001.0, 2002.0, ClipType::Video),
            ],
            vec![],
        );
        project.fps = 24000.0 / 1001.0;
        assert_indexed_matches_reference(&project, &frame_times(&project));
    }

    #[test]
    fn effect_and_keyframe_boundary_matches_reference() {
        let mut c = clip("v1", 0.0, 1000.0, ClipType::Video);
        c.effects.push(ner_protocol::snapshot::Effect {
            id: "fx1".to_string(),
            kind: "brightness".to_string(),
            params: HashMap::new(),
            enabled: true,
        });
        let project = project(vec![c], vec![]);
        assert_indexed_matches_reference(&project, &[0.0, 33.3, 999.9, 1000.0]);
    }

    #[test]
    fn revision_change_rebuilds_and_never_reuses_a_stale_index() {
        let engine = EvaluationEngine::new();
        let a = project(vec![clip("a", 0.0, 1000.0, ClipType::Video)], vec![]);
        let b = project(vec![clip("b", 500.0, 1500.0, ClipType::Video)], vec![]);
        let context = ctx(&a, 0, 750.0);
        let first = engine.evaluate_indexed(&a, &context, 1);
        assert_eq!(first.clips.len(), 1);
        assert_eq!(first.clips[0].clip_id, "a");
        // New revision, different state: must not reuse revision 1's index.
        let second = engine.evaluate_indexed(&b, &context, 2);
        assert_eq!(second.clips.len(), 1);
        assert_eq!(second.clips[0].clip_id, "b");
        // Same revision but a different state (caller bug): the structural
        // guard rebuilds instead of serving a stale index.
        let third = engine.evaluate_indexed(&b, &ctx(&b, 0, 100.0), 1);
        assert!(third.clips.is_empty());
    }

    /// Both engine paths on ONE engine, so index-cache state is shared.
    fn assert_paths_agree(
        engine: &EvaluationEngine,
        project: &ProjectState,
        frame_index: u64,
        t: f64,
        revision: u64,
    ) {
        let context = ctx(project, frame_index, t);
        let reference = engine.evaluate(project, &context);
        let indexed = engine.evaluate_indexed(project, &context, revision);
        assert_eq!(summarize(&reference), summarize(&indexed), "t={t}");
    }

    #[test]
    fn same_revision_changed_clip_span_rebuilds() {
        let engine = EvaluationEngine::new();
        let a = project(vec![clip("v1", 0.0, 1000.0, ClipType::Video)], vec![]);
        let b = project(vec![clip("v1", 500.0, 1500.0, ClipType::Video)], vec![]);
        assert_paths_agree(&engine, &a, 0, 750.0, 5);
        assert_eq!(engine.index_build_count(), 1);
        assert_paths_agree(&engine, &a, 1, 800.0, 5);
        assert_eq!(engine.index_build_count(), 1, "same revision+state reuses");
        assert_paths_agree(&engine, &b, 2, 250.0, 5);
        assert_eq!(
            engine.index_build_count(),
            2,
            "changed interval data under the same revision must rebuild"
        );
    }

    #[test]
    fn same_revision_changed_track_data_rebuilds() {
        let engine = EvaluationEngine::new();
        let a = project(vec![clip("v1", 0.0, 1000.0, ClipType::Video)], vec![]);
        let mut b = a.clone();
        b.tracks[0].hidden = true;
        b.tracks.swap(0, 1);
        assert_paths_agree(&engine, &a, 0, 500.0, 9);
        let before = engine.index_build_count();
        assert_paths_agree(&engine, &b, 1, 500.0, 9);
        assert_eq!(
            engine.index_build_count(),
            before + 1,
            "track membership/order change under the same revision rebuilds"
        );
    }

    #[test]
    fn same_revision_changed_audio_classification_rebuilds() {
        let engine = EvaluationEngine::new();
        let video = project(vec![clip("c1", 0.0, 1000.0, ClipType::Video)], vec![]);
        let audio = project(vec![clip("c1", 0.0, 1000.0, ClipType::Audio)], vec![]);
        assert_paths_agree(&engine, &video, 0, 5000.0, 3);
        let before = engine.index_build_count();
        assert_paths_agree(&engine, &audio, 1, 5000.0, 3);
        assert_eq!(engine.index_build_count(), before + 1);
    }

    #[test]
    fn same_revision_changed_transition_timing_rebuilds() {
        let engine = EvaluationEngine::new();
        let clips = vec![
            clip("out", 0.0, 1000.0, ClipType::Video),
            clip("in", 1000.0, 2000.0, ClipType::Video),
        ];
        let a = project(clips.clone(), vec![transition("out", "in", 600.0)]);
        let b = project(clips, vec![transition("out", "in", 1000.0)]);
        assert_paths_agree(&engine, &a, 0, 800.0, 4);
        let before = engine.index_build_count();
        assert_paths_agree(&engine, &b, 1, 800.0, 4);
        assert_eq!(
            engine.index_build_count(),
            before + 1,
            "transition timing change under the same revision rebuilds"
        );
    }

    #[test]
    fn same_revision_changed_clip_identity_rebuilds() {
        let engine = EvaluationEngine::new();
        let a = project(vec![clip("v1", 0.0, 1000.0, ClipType::Video)], vec![]);
        let b = project(vec![clip("v9", 0.0, 1000.0, ClipType::Video)], vec![]);
        assert_paths_agree(&engine, &a, 0, 500.0, 2);
        let before = engine.index_build_count();
        assert_paths_agree(&engine, &b, 1, 500.0, 2);
        assert_eq!(engine.index_build_count(), before + 1);
    }

    #[test]
    fn different_revision_identical_state_rebuilds_conservatively() {
        let engine = EvaluationEngine::new();
        let a = project(vec![clip("v1", 0.0, 1000.0, ClipType::Video)], vec![]);
        assert_paths_agree(&engine, &a, 0, 500.0, 1);
        assert_paths_agree(&engine, &a, 1, 600.0, 2);
        assert_eq!(
            engine.index_build_count(),
            2,
            "a new revision rebuilds even when the state is unchanged"
        );
    }

    /// The indexed path preserves the cancellable contract exactly: a
    /// cancelled engine yields `None` from both entry points (the export
    /// callers keep their `expect` on the uncancelled form, unchanged).
    #[test]
    fn indexed_path_preserves_cancellation_semantics() {
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let engine = EvaluationEngine::new().with_cancel_flag(std::sync::Arc::clone(&cancel));
        let project = project(vec![clip("v1", 0.0, 1000.0, ClipType::Video)], vec![]);
        let context = ctx(&project, 0, 500.0);
        assert!(engine.evaluate_cancellable(&project, &context).is_none());
        assert!(engine
            .evaluate_indexed_cancellable(&project, &context, 1)
            .is_none());
        // And an uncancelled engine returns a frame from both.
        let engine = EvaluationEngine::new();
        assert!(engine.evaluate_cancellable(&project, &context).is_some());
        assert!(engine
            .evaluate_indexed_cancellable(&project, &context, 1)
            .is_some());
    }

    /// Debug/CI verifier policy (3B.1): a cache entry without a structural
    /// signature is never served, even under a matching revision.
    #[test]
    fn a_signature_less_cache_entry_is_never_served_in_debug() {
        let engine = EvaluationEngine::new();
        let a = project(vec![clip("v1", 0.0, 1000.0, ClipType::Video)], vec![]);
        assert_paths_agree(&engine, &a, 0, 500.0, 1);
        assert_eq!(engine.index_build_count(), 1);
        {
            let mut guard = engine.index_cache.lock().unwrap();
            if let Some(cached) = guard.as_mut() {
                cached.signature = None;
            }
        }
        assert_paths_agree(&engine, &a, 1, 500.0, 1);
        assert_eq!(
            engine.index_build_count(),
            2,
            "a signature-less entry must be rebuilt, never served"
        );
    }

    /// Undo/redo restores an EARLIER state under a NEWER revision: the index
    /// must follow the restored state, never the revision history.
    #[test]
    fn undo_redo_like_restoration_agrees() {
        let engine = EvaluationEngine::new();
        let a = project(vec![clip("v1", 0.0, 1000.0, ClipType::Video)], vec![]);
        let b = project(vec![clip("v2", 500.0, 1500.0, ClipType::Video)], vec![]);
        assert_paths_agree(&engine, &a, 0, 750.0, 10);
        assert_paths_agree(&engine, &b, 1, 750.0, 11);
        assert_paths_agree(&engine, &a, 2, 750.0, 12);
        assert_eq!(engine.index_build_count(), 3);
    }

    #[test]
    fn concurrent_evaluation_of_different_snapshots_agrees() {
        let engine = std::sync::Arc::new(EvaluationEngine::new());
        let a = std::sync::Arc::new(project(
            vec![clip("a", 0.0, 1000.0, ClipType::Video)],
            vec![],
        ));
        let b = std::sync::Arc::new(project(
            vec![
                clip("b", 200.0, 900.0, ClipType::Video),
                clip("ba", 0.0, 400.0, ClipType::Audio),
            ],
            vec![],
        ));
        let mut handles = Vec::new();
        for (project, revision) in [(a, 1u64), (b, 2u64)] {
            let engine = std::sync::Arc::clone(&engine);
            handles.push(std::thread::spawn(move || {
                for i in 0..50u64 {
                    let t = (i % 10) as f64 * 100.0;
                    let context = ctx(&project, i, t);
                    let reference = engine.evaluate(&project, &context);
                    let indexed = engine.evaluate_indexed(&project, &context, revision);
                    assert_eq!(
                        summarize(&reference),
                        summarize(&indexed),
                        "rev={revision} t={t}"
                    );
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
    }

    #[test]
    fn every_transition_placement_agrees() {
        for placement in [
            TransitionPlacement::Between,
            TransitionPlacement::In,
            TransitionPlacement::Out,
        ] {
            for kind in ["ocx-cross-dissolve", "ocx-push", "ocx-wipe", "fade"] {
                let mut t = transition("out", "in", 700.0);
                t.placement = placement;
                t.kind = kind.to_string();
                let project = project(
                    vec![
                        clip("out", 0.0, 1000.0, ClipType::Video),
                        clip("in", 1000.0, 2000.0, ClipType::Video),
                    ],
                    vec![t],
                );
                let engine = EvaluationEngine::new();
                for (i, time) in [0.0, 300.0, 650.0, 999.0, 1000.0, 1300.0, 1700.0]
                    .into_iter()
                    .enumerate()
                {
                    let context = ctx(&project, i as u64, time);
                    let reference = engine.evaluate(&project, &context);
                    let indexed = engine.evaluate_indexed(&project, &context, 1);
                    assert_eq!(
                        summarize(&reference),
                        summarize(&indexed),
                        "placement={placement:?} kind={kind} t={time}"
                    );
                }
            }
        }
    }

    /// Complexity audit: with 10,000 clips that start AFTER the query time and
    /// one long interval covering it, the max-end pruning must not degrade to
    /// a scan. A linear scan would examine 10,001 spans.
    #[test]
    fn node_visits_stay_sublinear_for_a_lone_long_interval() {
        let mut clips = vec![clip("long", 0.0, 1_000_000.0, ClipType::Video)];
        for i in 0..10_000 {
            clips.push(clip(
                &format!("s{i}"),
                10_000.0 + i as f64,
                10_001.0 + i as f64,
                ClipType::Video,
            ));
        }
        let project = project(clips, vec![]);
        let index = TimelineIntervalIndex::build(&project);
        let mut visits = 0usize;
        let candidates = index.active_candidates_counting(500.0, &mut visits);
        assert_eq!(candidates, vec![0]);
        assert!(
            visits < 60,
            "expected O(log N + K) visits, got {visits} for 10,001 spans (linear would be 10,001+)"
        );
    }

    /// Complexity audit: many active intervals are all returned, and visits
    /// stay proportional to the returned count rather than the span count.
    #[test]
    fn node_visits_track_returned_intervals() {
        let mut clips = Vec::new();
        for i in 0..100 {
            clips.push(clip(
                &format!("a{i}"),
                i as f64,
                50_000.0 + i as f64,
                ClipType::Video,
            ));
        }
        for i in 0..10_000 {
            clips.push(clip(
                &format!("s{i}"),
                60_000.0 + i as f64,
                60_001.0 + i as f64,
                ClipType::Video,
            ));
        }
        let project = project(clips, vec![]);
        let index = TimelineIntervalIndex::build(&project);
        let mut visits = 0usize;
        let candidates = index.active_candidates_counting(1_000.0, &mut visits);
        assert_eq!(candidates.len(), 100);
        assert!(
            visits < 100 * 20 + 60,
            "visits must track K, not N (got {visits})"
        );
    }

    #[test]
    fn index_memory_is_metadata_only() {
        let project = project(
            (0..100)
                .map(|i| clip(&format!("v{i}"), i as f64 * 100.0, i as f64 * 100.0 + 500.0, ClipType::Video))
                .collect(),
            vec![],
        );
        let index = TimelineIntervalIndex::build(&project);
        assert_eq!(index.clip_count(), 100);
        // No frame data is retained: the index holds a few dozen bytes per
        // clip at most.
        assert!(
            index.retained_bytes() < 100 * 128,
            "index retains metadata only, got {}",
            index.retained_bytes()
        );
    }
}
