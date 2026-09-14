//! Native timeline — the ONE authoritative coordinate, projection, and
//! input model for the editor timeline (M4).
//!
//! This module is deliberately free of any UI-framework types (no Slint, no
//! winit). `apps/desktop` renders the plain view-model structs produced here
//! and forwards raw logical-pixel pointer coordinates + key modifiers back
//! into [`Timeline::hit_test`] / [`TimelineInteraction`]. That keeps every
//! screen↔time↔frame↔track conversion in a single place (requirement STEP 3)
//! and makes the whole timeline unit-testable without a display.
//!
//! Coordinate model (all in logical px, DPI-independent — Slint hands us
//! logical px, and PerMonitorV2 is handled by the shell, so no per-DPI
//! branches leak into the math):
//!
//! ```text
//!   content_x(ms)   = ms * px_per_ms              (position in the lane's full width)
//!   screen_x(ms)    = content_x(ms) - scroll_x    (position within the visible lane)
//!   lane_time(px)   = (px + scroll_x) / px_per_ms (inverse — pointer → time)
//! ```
//!
//! `px_per_ms = BASE_PX_PER_MS * zoom`. `BASE_PX_PER_MS` is 0.1 (100 px/sec at
//! zoom 1), so a 5-second clip is 500 px wide at zoom 1.

use octavius_core::model::{Clip, ClipType, EditorProject, Track, TrackType};
use octavius_core::commands::{EditorCommand, TrimEdge};

/// Pixels-per-millisecond at zoom 1.0 (100 px per second).
pub const BASE_PX_PER_MS: f64 = 0.1;
/// Height of the time ruler strip.
pub const RULER_HEIGHT: f32 = 24.0;
/// Width of the fixed track-header column (name / mute / lock / hide).
pub const HEADER_WIDTH: f32 = 130.0;
/// Height of a video track lane.
pub const VIDEO_TRACK_HEIGHT: f32 = 68.0;
/// Height of an audio track lane.
pub const AUDIO_TRACK_HEIGHT: f32 = 44.0;
/// Vertical padding between stacked track lanes.
pub const TRACK_GAP: f32 = 2.0;
/// Half-width of the draggable edge zone on a clip, in logical px.
pub const TRIM_EDGE_PX: f32 = 8.0;
/// Snap threshold in logical px; converted to ms through `px_per_ms`.
pub const SNAP_PX: f32 = 8.0;

// ---------------------------------------------------------------------------
// Coordinate model
// ---------------------------------------------------------------------------

/// Authoritative timeline metrics. The single place that knows the px↔time and
/// y↔track mapping. Everything (ruler, clips, playhead, snapping, trim, drag)
/// uses these conversions — never a local re-derivation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineMetrics {
    pub zoom: f64,
    /// Horizontal scroll of the lane content, in logical px (>= 0).
    pub scroll_x: f64,
    /// Vertical scroll of the track stack, in logical px (>= 0). The ruler stays
    /// pinned at the top; track lanes scroll under it.
    pub scroll_y: f64,
    /// fps of the sequence (for frame quantization of time).
    pub fps: f64,
}

impl Default for TimelineMetrics {
    fn default() -> Self {
        Self { zoom: 1.0, scroll_x: 0.0, scroll_y: 0.0, fps: 30.0 }
    }
}

impl TimelineMetrics {
    pub fn px_per_ms(&self) -> f64 {
        BASE_PX_PER_MS * self.zoom
    }
    pub fn ms_to_content_x(&self, ms: f64) -> f64 {
        ms * self.px_per_ms()
    }
    pub fn ms_to_screen_x(&self, ms: f64) -> f64 {
        self.ms_to_content_x(ms) - self.scroll_x
    }
    pub fn screen_x_to_ms(&self, px: f64) -> f64 {
        (px + self.scroll_x) / self.px_per_ms()
    }
    pub fn frame_to_ms(&self, frame: i64) -> f64 {
        frame as f64 / self.fps * 1000.0
    }
    pub fn ms_to_frame(&self, ms: f64) -> i64 {
        (ms / 1000.0 * self.fps).round() as i64
    }
    /// Quantize ms to the nearest frame — used so edits snap to frame boundaries
    /// (frame-accurate timeline; STEP: "screenX↔time↔frame").
    pub fn snap_to_frame(&self, ms: f64) -> f64 {
        self.frame_to_ms(self.ms_to_frame(ms))
    }
    /// Width of a `ms`-long span in logical px.
    pub fn span_px(&self, ms: f64) -> f64 {
        ms * self.px_per_ms()
    }

    /// Vertical layout of the track lanes, top-to-bottom in `order`. Returns
    /// (track, lane_top_y, lane_height) for each visible track. Hidden tracks
    /// are omitted. This is the single y↔track authority.
    pub fn track_layout<'a>(&self, project: &'a EditorProject) -> Vec<(&'a Track, f32, f32)> {
        let mut rows: Vec<&Track> = project.tracks.iter().collect();
        rows.sort_by_key(|t| t.order);
        let mut y = RULER_HEIGHT;
        let mut out = Vec::with_capacity(rows.len());
        for t in rows {
            if t.hidden {
                continue;
            }
            let h = track_lane_height(t);
            out.push((t, y, h));
            y += h + TRACK_GAP;
        }
        out
    }

    /// Total content height needed for all visible tracks (for the scroll region).
    pub fn content_height(&self, project: &EditorProject) -> f32 {
        let mut h = RULER_HEIGHT;
        for t in project.tracks.iter().filter(|t| !t.hidden) {
            h += track_lane_height(t) + TRACK_GAP;
        }
        h.max(RULER_HEIGHT + TRACK_GAP)
    }

    /// Total content width for the current project duration plus a tail pad,
    /// in logical px (drives the horizontal scroll extent).
    pub fn content_width(&self, project: &EditorProject) -> f64 {
        let dur = project.natural_end_ms().max(1000.0);
        self.ms_to_content_x(dur) + 200.0
    }

    /// Resolve a pointer y (viewport px, ruler-pinned top) to the track under
    /// it. Adds `scroll_y` to convert viewport → absolute layout space.
    pub fn y_to_track<'a>(&self, project: &'a EditorProject, y: f32) -> Option<&'a Track> {
        if y < RULER_HEIGHT {
            return None;
        }
        let abs = (y as f64 + self.scroll_y) as f32;
        let layout = self.track_layout(project);
        for (t, top, h) in layout {
            if abs >= top && abs < top + h {
                return Some(t);
            }
        }
        None
    }

    /// Track index (0-based, in layout order) under a viewport y.
    pub fn y_to_track_index(&self, project: &EditorProject, y: f32) -> Option<usize> {
        if y < RULER_HEIGHT {
            return None;
        }
        let abs = (y as f64 + self.scroll_y) as f32;
        let layout = self.track_layout(project);
        for (i, (_t, top, h)) in layout.iter().enumerate() {
            if abs >= *top && abs < *top + *h {
                return Some(i);
            }
        }
        None
    }
}

pub fn track_lane_height(t: &Track) -> f32 {
    match t.track_type {
        TrackType::Audio => AUDIO_TRACK_HEIGHT,
        _ => VIDEO_TRACK_HEIGHT,
    }
}

// ---------------------------------------------------------------------------
// View model (consumed by the Slint timeline)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct TrackRowView {
    pub id: String,
    pub name: String,
    pub kind: String,          // "video" | "audio" | "text" | ...
    pub top: f32,
    pub height: f32,
    pub muted: bool,
    pub hidden: bool,
    pub locked: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ClipRectView {
    pub id: String,
    pub track_id: String,
    pub kind: String,
    pub x: f32,          // screen px within lane
    pub width: f32,      // screen px
    pub top: f32,        // screen px
    pub height: f32,
    pub label: String,
    pub selected: bool,
    pub linked: bool,
    pub has_effects: bool,
    pub has_keyframes: bool,
    pub transition_in: bool,
    pub transition_out: bool,
    pub is_proxy: bool,
    pub color: String,
    pub duration_s: f32,
    pub source_name: String,
    pub has_media: bool,
    pub has_waveform: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RulerTickView {
    pub x: f32,
    pub label: String,
    pub major: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SnapGuideView {
    pub x: f32,
}

/// A transient drag overlay so the UI can show a moving clip/trim edge without
/// committing to the reducer on every mouse-move.
#[derive(Debug, Clone, Default)]
pub struct DragPreview {
    pub active: bool,
    pub x: f32,
    pub width: f32,
    pub top: f32,
    pub height: f32,
}

/// The full projected frame the Slint timeline renders for one repaint.
#[derive(Debug, Clone, Default)]
pub struct TimelineView {
    pub tracks: Vec<TrackRowView>,
    pub clips: Vec<ClipRectView>,
    pub ticks: Vec<RulerTickView>,
    pub guides: Vec<SnapGuideView>,
    pub playhead_x: f32,
    pub content_width: f64,
    pub content_height: f32,
    pub duration_ms: f64,
    pub scroll_x: f64,
    pub px_per_second: f64,
}

fn clip_kind_str(c: &Clip) -> String {
    match c.clip_type {
        ClipType::Video => "video",
        ClipType::Audio => "audio",
        ClipType::Image => "image",
        ClipType::Text => "text",
        ClipType::Caption => "caption",
        ClipType::MotionGraphic => "motion-graphic",
        ClipType::Shape => "shape",
        ClipType::Overlay => "overlay",
        ClipType::Adjustment => "adjustment",
        ClipType::Colormatte => "colormatte",
        ClipType::Unknown => "unknown",
    }
    .to_string()
}

fn clip_label(c: &Clip) -> String {
    if let Some(l) = &c.label {
        if !l.is_empty() {
            return l.clone();
        }
    }
    if let Some(v) = c.details.get("name").and_then(|v| v.as_str()) {
        if !v.is_empty() {
            return v.to_string();
        }
    }
    if let Some(v) = c.details.get("fileName").and_then(|v| v.as_str()) {
        if !v.is_empty() {
            return v.to_string();
        }
    }
    if let Some(v) = c.details.get("text").and_then(|v| v.as_str()) {
        if !v.is_empty() {
            return v.chars().take(24).collect();
        }
    }
    c.id.chars().take(6).collect()
}

/// Per-clip-type tint so clips are visually distinguishable in the lane.
fn clip_color(kind: &ClipType) -> &'static str {
    match kind {
        ClipType::Video => "#3a5a8c",
        ClipType::Audio => "#2f6b4f",
        ClipType::Image => "#6b5a86",
        ClipType::Text | ClipType::Caption => "#8a6d3b",
        ClipType::Colormatte => "#5a6b7a",
        ClipType::Shape | ClipType::Overlay => "#4a5568",
        ClipType::Adjustment => "#7a5a5a",
        ClipType::MotionGraphic => "#5a3a6b",
        ClipType::Unknown => "#404040",
    }
}

/// Project the authoritative project state + metrics + optional transient drag
/// offset into renderable view-models. Selection and any in-progress drag are
/// reflected here; the reducer is not touched by this function.
pub fn project_view(
    project: &EditorProject,
    metrics: &TimelineMetrics,
    drag: Option<&Drag>,
) -> TimelineView {
    let selected = &project.ui.selected_clip_ids;
    let layout = metrics.track_layout(project);
    let scroll_y = metrics.scroll_y as f32;

    let tracks = layout
        .iter()
        .map(|(t, top, h)| TrackRowView {
            id: t.id.clone(),
            name: t.name.clone(),
            kind: match t.track_type {
                TrackType::Video => "video".into(),
                TrackType::Audio => "audio".into(),
                TrackType::Text => "text".into(),
                TrackType::Caption => "caption".into(),
                TrackType::Overlay => "overlay".into(),
            },
            top: *top - scroll_y,
            height: *h,
            muted: t.muted,
            hidden: t.hidden,
            locked: t.locked,
            selected: project.ui.selected_track_id.as_deref() == Some(t.id.as_str()),
        })
        .collect();

    // map track_id -> (top, height)
    let lane: std::collections::HashMap<&str, (f32, f32)> =
        layout.iter().map(|(t, top, h)| (t.id.as_str(), (*top, *h))).collect();

    let mut clips = Vec::with_capacity(project.clips.len());
    for c in &project.clips {
        let Some(&(top, h)) = lane.get(c.track_id.as_str()) else { continue };
        // Transient drag offset (ms / track) applied purely for preview.
        let (off_ms, off_track_top) = match drag {
            Some(d) if d.affects(&c.id) => {
                let new_top = d.preview_track_top(project, metrics, &lane, top);
                (d.delta_ms(), new_top.unwrap_or(top))
            }
            _ => (0.0, top),
        };
        let from = c.display.from + off_ms;
        let to = c.display.to + off_ms;
        let x = metrics.ms_to_screen_x(from) as f32;
        let width = (metrics.span_px((to - from).max(0.0)).max(2.0)) as f32;
        let transition_in = project
            .transitions
            .iter()
            .any(|tr| tr.incoming_clip_id.as_deref() == Some(c.id.as_str()));
        let transition_out = project
            .transitions
            .iter()
            .any(|tr| tr.outgoing_clip_id == c.id.as_str());
        clips.push(ClipRectView {
            id: c.id.clone(),
            track_id: c.track_id.clone(),
            kind: clip_kind_str(c),
            x,
            width,
            top: off_track_top - scroll_y,
            height: h,
            label: clip_label(c),
            selected: selected.contains(&c.id),
            linked: c.link_group_id.is_some(),
            has_effects: !c.applied_effects.is_empty(),
            has_keyframes: project.keyframes_by_clip.contains_key(&c.id),
            transition_in,
            transition_out,
            is_proxy: c.metadata.get("proxy").and_then(|v| v.as_bool()).unwrap_or(false),
            color: clip_color(&c.clip_type).to_string(),
            duration_s: (c.display.duration() / 1000.0) as f32,
            source_name: c
                .details
                .get("fileName")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            has_media: c.details.contains_key("path") || c.details.contains_key("src"),
            has_waveform: matches!(c.clip_type, ClipType::Audio | ClipType::Video),
        });
    }

    let ticks = ruler_ticks(project, metrics);

    TimelineView {
        tracks,
        clips,
        ticks,
        guides: drag.map(|d| d.snap_guides(metrics)).unwrap_or_default(),
        playhead_x: metrics.ms_to_screen_x(project.ui.playhead_ms) as f32,
        content_width: metrics.content_width(project),
        content_height: metrics.content_height(project),
        duration_ms: project.natural_end_ms(),
        scroll_x: metrics.scroll_x,
        px_per_second: metrics.px_per_ms() * 1000.0,
    }
}

/// Produce time-ruler ticks at a zoom-appropriate interval (1s / 5s / 10s /
/// 30s / 1m …), keeping ~80+ px between majors so labels never collide at any
/// DPI/zoom. Minor ticks subdivide majors.
pub fn ruler_ticks(project: &EditorProject, metrics: &TimelineMetrics) -> Vec<RulerTickView> {
    let pps = metrics.px_per_ms() * 1000.0; // px per second
    // Choose a major interval (seconds) so majors are >= 90px apart.
    let candidates = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0];
    let mut major_s = *candidates.last().unwrap();
    for c in candidates {
        if c * pps >= 90.0 {
            major_s = c;
            break;
        }
    }
    let minor_s = major_s / (if major_s >= 60.0 { 6.0 } else if major_s >= 10.0 { 5.0 } else { 4.0 });
    let dur = project.natural_end_ms().max(1000.0) + 2000.0;
    let mut ticks = Vec::new();
    let mut t = 0.0_f64;
    let step = minor_s * 1000.0;
    let content_w = metrics.content_width(project);
    while t <= dur {
        let x = metrics.ms_to_screen_x(t);
        if x >= -2.0 {
            let is_major = (t / (major_s * 1000.0)).round() * major_s * 1000.0 == t;
            ticks.push(RulerTickView {
                x: x as f32,
                label: if is_major {
                    format_time(t / 1000.0)
                } else {
                    String::new()
                },
                major: is_major,
            });
        }
        if x > content_w {
            break;
        }
        t += step;
    }
    ticks
}

fn format_time(s: f64) -> String {
    let s = s.max(0.0);
    let h = (s / 3600.0) as u32;
    let m = ((s % 3600.0) / 60.0) as u32;
    let sec = (s % 60.0) as u32;
    if h > 0 {
        format!("{h:02}:{m:02}:{sec:02}")
    } else {
        format!("{m:02}:{sec:02}")
    }
}

// ---------------------------------------------------------------------------
// Hit testing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipEdge {
    Start,
    End,
    Body,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    /// Clip lane empty area (deselect / marquee origin).
    Empty,
    Ruler,
    TrackHeader { track_id: String },
    TrackLane { track_id: String },
    Clip { clip_id: String, edge: ClipEdge },
    Playhead,
}

impl TimelineMetrics {
    /// Resolve a pointer position to a timeline hit. Coordinates are **lane
    /// relative**: `lane_x` is measured from the left edge of the horizontally
    /// scrollable lane viewport (so `lane_x == clip.x` directly; 0 = start of
    /// the scrollable content region), and `y` from the top of the timeline
    /// widget (0..RULER_HEIGHT is the ruler). The fixed track-header column is a
    /// separate Slint region with its own per-button TouchAreas, so hits there
    /// never come through this function (negative `lane_x` ⇒ Empty).
    pub fn hit_test(&self, project: &EditorProject, lane_x: f32, y: f32, _modifiers: Modifiers) -> Hit {
        if lane_x < 0.0 {
            return Hit::Empty;
        }
        if y < RULER_HEIGHT {
            let ph_x = self.ms_to_screen_x(project.ui.playhead_ms);
            if (lane_x as f64 - ph_x).abs() <= 4.0 {
                return Hit::Playhead;
            }
            return Hit::Ruler;
        }
        let Some(track) = self.y_to_track(project, y) else {
            return Hit::Empty;
        };
        let ms = self.screen_x_to_ms(lane_x as f64);
        // Find topmost clip on this track containing ms.
        let mut hit_clip: Option<&Clip> = None;
        for c in project.clips.iter().filter(|c| c.track_id == track.id) {
            if c.display.from <= ms && ms < c.display.to {
                hit_clip = Some(c);
                break;
            }
        }
        if let Some(c) = hit_clip {
            let edge = clip_edge_at(self, c, lane_x);
            return Hit::Clip { clip_id: c.id.clone(), edge };
        }
        Hit::TrackLane { track_id: track.id.clone() }
    }
}

fn clip_edge_at(metrics: &TimelineMetrics, c: &Clip, lane_x: f32) -> ClipEdge {
    let start_x = metrics.ms_to_screen_x(c.display.from) as f32;
    let end_x = metrics.ms_to_screen_x(c.display.to) as f32;
    if (lane_x - start_x).abs() <= TRIM_EDGE_PX {
        ClipEdge::Start
    } else if (lane_x - end_x).abs() <= TRIM_EDGE_PX {
        ClipEdge::End
    } else {
        ClipEdge::Body
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
}

// ---------------------------------------------------------------------------
// Snapping
// ---------------------------------------------------------------------------

/// Candidate snap times (ms) for a move/trim operation: every clip edge, the
/// playhead, in/out marks, 0, and (at reasonable zoom) whole-second boundaries.
pub fn snap_candidates(project: &EditorProject, metrics: &TimelineMetrics) -> Vec<f64> {
    let mut c: Vec<f64> = Vec::new();
    for clip in &project.clips {
        c.push(clip.display.from);
        c.push(clip.display.to);
    }
    c.push(project.ui.playhead_ms);
    if let Some(m) = project.ui.mark_in { c.push(m); }
    if let Some(m) = project.ui.mark_out { c.push(m); }
    c.push(0.0);
    // Whole seconds when zoomed out enough that they're spaced.
    let pps = metrics.px_per_ms() * 1000.0;
    if pps >= 60.0 {
        let dur = project.natural_end_ms().max(0.0);
        let mut s = 0.0;
        while s <= dur {
            c.push(s);
            s += 1000.0;
        }
    }
    c.sort_by(|a, b| a.partial_cmp(b).unwrap());
    c.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    c
}

/// Result of snapping a proposed time.
#[derive(Debug, Clone, Copy)]
pub struct SnapResult {
    pub ms: f64,
    pub snapped: bool,
    pub snap_ms: Option<f64>,
}

pub fn apply_snap(
    desired_ms: f64,
    metrics: &TimelineMetrics,
    candidates: &[f64],
    enabled: bool,
) -> SnapResult {
    // Always frame-quantize.
    let framed = metrics.snap_to_frame(desired_ms);
    if !enabled {
        return SnapResult { ms: framed, snapped: false, snap_ms: None };
    }
    let threshold = SNAP_PX as f64 / metrics.px_per_ms();
    let mut best: Option<(f64, f64)> = None; // (candidate, distance)
    for &cand in candidates {
        let d = (framed - cand).abs();
        if d <= threshold && (best.is_none() || d < best.unwrap().1) {
            best = Some((cand, d));
        }
    }
    match best {
        Some((cand, _)) => SnapResult { ms: cand, snapped: true, snap_ms: Some(cand) },
        None => SnapResult { ms: framed, snapped: false, snap_ms: None },
    }
}

// ---------------------------------------------------------------------------
// Interaction state machine (drag / trim / select / razor / scrub)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragMode {
    /// Marquee / empty-lane selection (reserved; single-click select is used).
    Marquee,
    /// Move clip body across time (and optionally track).
    Move,
    /// Trim start edge (ripple when shift).
    TrimStart { ripple: bool },
    /// Trim end edge (ripple when shift).
    TrimEnd { ripple: bool },
    /// Roll trim (adjacent cut).
    Roll,
    /// Slip (alt + body drag horizontally changes source window only).
    Slip,
    /// Slide (ctrl + body drag: neighbors compensate).
    Slide,
    /// Rate-stretch by dragging end while holding a modifier on an audio clip.
    RateStretch,
    /// Scrubbing the playhead on the ruler.
    Scrub,
}

#[derive(Debug, Clone)]
pub struct Drag {
    pub mode: DragMode,
    pub clip_id: String,
    pub origin_track_id: String,
    pub anchor_ms: f64,          // pointer time at mousedown
    pub origin_from_ms: f64,     // clip.display.from at mousedown
    pub origin_to_ms: f64,       // clip.display.to at mousedown
    pub origin_trim_from: f64,   // clip.trim.from at mousedown
    pub current_from_ms: f64,    // live (snapped) from for preview
    pub current_to_ms: f64,      // live (snapped) to for preview
    pub target_track_id: String, // may change during Move
    pub snap_on: bool,
    pub linked_ids: Vec<String>, // clips that move together (link group)
    pub last_snap_ms: Option<f64>,
}

impl Drag {
    pub fn affects(&self, clip_id: &str) -> bool {
        self.clip_id == clip_id || self.linked_ids.iter().any(|id| id == clip_id)
    }
    /// Transient horizontal offset (ms) applied to the dragged clip for preview.
    pub fn delta_ms(&self) -> f64 {
        match self.mode {
            DragMode::TrimStart { .. } | DragMode::Roll => self.current_from_ms - self.origin_from_ms,
            DragMode::TrimEnd { .. } | DragMode::RateStretch => 0.0,
            _ => self.current_from_ms - self.origin_from_ms,
        }
    }
    /// Compute live from/to edges given a desired pointer time.
    pub fn preview(&mut self, desired_pointer_ms: f64, metrics: &TimelineMetrics, candidates: &[f64]) {
        let raw_from = self.origin_from_ms + (desired_pointer_ms - self.anchor_ms);
        match self.mode {
            DragMode::Move | DragMode::Slide | DragMode::Marquee => {
                let snapped = apply_snap(raw_from, metrics, candidates, self.snap_on);
                let d = snapped.ms - self.origin_from_ms;
                self.current_from_ms = self.origin_from_ms + d;
                self.current_to_ms = self.origin_to_ms + d;
                self.last_snap_ms = snapped.snap_ms;
            }
            DragMode::Slip => {
                // Slip keeps timeline position; delta is a source-window shift.
                self.last_snap_ms = None;
                self.current_from_ms = self.origin_from_ms;
                self.current_to_ms = self.origin_to_ms;
                // (slip delta is carried implicitly via anchor; see commands())
                self.current_from_ms = self.origin_from_ms + (desired_pointer_ms - self.anchor_ms);
            }
            DragMode::TrimStart { .. } | DragMode::Roll => {
                let snapped = apply_snap(raw_from, metrics, candidates, self.snap_on);
                let ms = snapped.ms.max(0.0).min(self.origin_to_ms - metrics.frame_to_ms(1).abs());
                self.current_from_ms = ms;
                self.current_to_ms = self.origin_to_ms;
                self.last_snap_ms = snapped.snap_ms;
            }
            DragMode::TrimEnd { .. } | DragMode::RateStretch => {
                let raw_to = self.origin_to_ms + (desired_pointer_ms - self.anchor_ms);
                let snapped = apply_snap(raw_to, metrics, candidates, self.snap_on);
                let ms = snapped.ms.max(self.origin_from_ms + metrics.frame_to_ms(1).abs());
                self.current_from_ms = self.origin_from_ms;
                self.current_to_ms = ms;
                self.last_snap_ms = snapped.snap_ms;
            }
            DragMode::Scrub => {
                let snapped = apply_snap(desired_pointer_ms, metrics, candidates, self.snap_on);
                self.current_from_ms = snapped.ms;
                self.current_to_ms = snapped.ms;
                self.last_snap_ms = snapped.snap_ms;
            }
        }
    }
    pub fn snap_guides(&self, metrics: &TimelineMetrics) -> Vec<SnapGuideView> {
        self.last_snap_ms
            .into_iter()
            .map(|ms| SnapGuideView { x: metrics.ms_to_screen_x(ms) as f32 })
            .collect()
    }
    /// Live track top for Move drag (which track the clip hovers over).
    fn preview_track_top(
        &self,
        _project: &EditorProject,
        _metrics: &TimelineMetrics,
        lane: &std::collections::HashMap<&str, (f32, f32)>,
        fallback: f32,
    ) -> Option<f32> {
        if !matches!(self.mode, DragMode::Move) {
            return None;
        }
        if self.target_track_id == self.origin_track_id {
            return None;
        }
        lane.get(self.target_track_id.as_str()).map(|(top, _)| *top).or(Some(fallback))
    }

    /// Emit the command(s) that commit this drag to the reducer (called on
    /// mouse-up). Returns an empty vec for a no-op / pure scrub (scrub commits
    /// playhead separately). Never mutates state directly.
    pub fn commit(&self, project: &EditorProject, _metrics: &TimelineMetrics) -> Vec<EditorCommand> {
        match self.mode {
            DragMode::Move => {
                let mut cmds = vec![EditorCommand::MoveClip {
                    clip_id: self.clip_id.clone(),
                    to_track_id: self.target_track_id.clone(),
                    to_from_ms: self.current_from_ms,
                }];
                for id in &self.linked_ids {
                    if id == &self.clip_id { continue; }
                    if let Some(c) = project.clips.iter().find(|c| &c.id == id) {
                        let d = self.current_from_ms - self.origin_from_ms;
                        cmds.push(EditorCommand::MoveClip {
                            clip_id: id.clone(),
                            to_track_id: c.track_id.clone(),
                            to_from_ms: c.display.from + d,
                        });
                    }
                }
                cmds
            }
            DragMode::TrimStart { ripple } => {
                if ripple {
                    vec![EditorCommand::RippleTrimClip {
                        clip_id: self.clip_id.clone(), edge: TrimEdge::Start, to_ms: self.current_from_ms,
                    }]
                } else {
                    vec![EditorCommand::TrimClip {
                        clip_id: self.clip_id.clone(), edge: TrimEdge::Start, to_ms: self.current_from_ms,
                    }]
                }
            }
            DragMode::TrimEnd { ripple } => {
                if ripple {
                    vec![EditorCommand::RippleTrimClip {
                        clip_id: self.clip_id.clone(), edge: TrimEdge::End, to_ms: self.current_to_ms,
                    }]
                } else {
                    vec![EditorCommand::TrimClip {
                        clip_id: self.clip_id.clone(), edge: TrimEdge::End, to_ms: self.current_to_ms,
                    }]
                }
            }
            DragMode::Roll => {
                // Need the right neighbor on the same track.
                let right = find_adjacent(project, &self.clip_id, self.origin_track_id.as_str()).1;
                match right {
                    Some(rid) => vec![EditorCommand::RollTrim {
                        left_clip_id: self.clip_id.clone(),
                        right_clip_id: rid,
                        to_ms: self.current_from_ms,
                    }],
                    None => vec![],
                }
            }
            DragMode::Slip => {
                let delta = self.current_from_ms - self.origin_from_ms;
                if delta.abs() < 1e-6 { vec![] } else {
                    vec![EditorCommand::SlipClip { clip_id: self.clip_id.clone(), delta_ms: delta }]
                }
            }
            DragMode::Slide => {
                vec![EditorCommand::SlideClip {
                    clip_id: self.clip_id.clone(), to_from_ms: self.current_from_ms,
                }]
            }
            DragMode::RateStretch => {
                let new_dur = (self.current_to_ms - self.origin_from_ms).max(1.0);
                vec![EditorCommand::RateStretchClip {
                    clip_id: self.clip_id.clone(), new_duration_ms: new_dur,
                }]
            }
            DragMode::Scrub | DragMode::Marquee => vec![EditorCommand::SetPlayhead {
                ms: self.current_from_ms.clamp(0.0, project.natural_end_ms()),
            }],
        }
    }
}

/// The immediate-mode timeline interaction controller. Owns the current drag
/// (if any) and translates pointer events into either transient preview state
/// or, on release, real [`EditorCommand`]s. Slint holds one of these.
pub struct Timeline {
    pub metrics: TimelineMetrics,
    pub snap_enabled: bool,
    pub drag: Option<Drag>,
    pub tool: String, // "select" | "razor" | "trim" | "slip"
}

impl Default for Timeline {
    fn default() -> Self {
        Self { metrics: TimelineMetrics::default(), snap_enabled: true, drag: None, tool: "select".into() }
    }
}

impl Timeline {
    pub fn new(fps: f64) -> Self {
        Self {
            metrics: TimelineMetrics { zoom: 1.0, scroll_x: 0.0, scroll_y: 0.0, fps },
            ..Default::default()
        }
    }

    pub fn view(&self, project: &EditorProject) -> TimelineView {
        project_view(project, &self.metrics, self.drag.as_ref())
    }

    /// Handle pointer press. `lane_x`/`y` are lane-relative (see hit_test).
    /// Returns an optional command for immediate actions (selection, razor
    /// split) and starts a drag if one begins.
    pub fn press(
        &mut self,
        project: &EditorProject,
        lane_x: f32,
        y: f32,
        mods: Modifiers,
    ) -> InteractionEvent {
        let hit = self.metrics.hit_test(project, lane_x, y, mods);
        match hit {
            Hit::Clip { clip_id, edge } => {
                let Some(clip) = project.clips.iter().find(|c| c.id == clip_id) else {
                    return InteractionEvent::Noop;
                };
                let track_id = clip.track_id.clone();
                // Razor tool: split at pointer time.
                if self.tool == "razor" {
                    let ms = self.metrics.snap_to_frame(self.metrics.screen_x_to_ms(lane_x as f64));
                    return InteractionEvent::Command(EditorCommand::SplitClip { clip_id, at_ms: ms });
                }
                // Selection (with link expansion + shift multi-select).
                let sel = resolve_selection(project, &clip_id, mods);
                // Choose a drag mode from edge + modifiers + tool.
                let mode = choose_drag_mode(edge, mods, &self.tool, project, &clip_id, &track_id);
                let linked_ids = linked_for(project, &clip_id);
                self.drag = Some(Drag {
                    mode: mode.unwrap_or(DragMode::Move),
                    clip_id: clip_id.clone(),
                    origin_track_id: track_id.clone(),
                    anchor_ms: self.metrics.screen_x_to_ms(lane_x as f64),
                    origin_from_ms: clip.display.from,
                    origin_to_ms: clip.display.to,
                    origin_trim_from: clip.trim.from,
                    current_from_ms: clip.display.from,
                    current_to_ms: clip.display.to,
                    target_track_id: track_id,
                    snap_on: self.snap_enabled && !mods.alt,
                    linked_ids,
                    last_snap_ms: None,
                });
                InteractionEvent::Command(EditorCommand::SetSelection { clip_ids: sel })
            }
            Hit::Ruler | Hit::Playhead => {
                let ms = self.metrics.snap_to_frame(self.metrics.screen_x_to_ms(lane_x.max(0.0) as f64));
                self.drag = Some(Drag {
                    mode: DragMode::Scrub,
                    clip_id: String::new(),
                    origin_track_id: String::new(),
                    anchor_ms: ms,
                    origin_from_ms: ms,
                    origin_to_ms: ms,
                    origin_trim_from: 0.0,
                    current_from_ms: ms,
                    current_to_ms: ms,
                    target_track_id: String::new(),
                    snap_on: false,
                    linked_ids: vec![],
                    last_snap_ms: None,
                });
                InteractionEvent::Command(EditorCommand::SetPlayhead { ms })
            }
            Hit::TrackHeader { track_id } => {
                InteractionEvent::Command(EditorCommand::SetSelection { clip_ids: vec![] })
                    .with_track_select(track_id)
            }
            Hit::TrackLane { .. } | Hit::Empty => {
                self.drag = None;
                InteractionEvent::Command(EditorCommand::SetSelection { clip_ids: vec![] })
            }
        }
    }

    /// Handle pointer move while a drag is active. Returns a transient
    /// (no-history) playhead command for scrub, otherwise nothing (the view is
    /// re-projected from `self.drag`).
    pub fn move_drag(
        &mut self,
        project: &EditorProject,
        lane_x: f32,
        y: f32,
    ) -> InteractionEvent {
        let Some(drag) = self.drag.as_mut() else { return InteractionEvent::Noop };
        let pointer_ms = self.metrics.screen_x_to_ms(lane_x.max(0.0) as f64);
        let candidates = if drag.snap_on {
            snap_candidates(project, &self.metrics)
        } else {
            Vec::new()
        };
        drag.preview(pointer_ms, &self.metrics, &candidates);
        // Track change during Move.
        if matches!(drag.mode, DragMode::Move) {
            if let Some(t) = self.metrics.y_to_track(project, y) {
                if !t.locked {
                    drag.target_track_id = t.id.clone();
                }
            }
        }
        if drag.mode == DragMode::Scrub {
            return InteractionEvent::Command(EditorCommand::SetPlayhead {
                ms: drag.current_from_ms.clamp(0.0, project.natural_end_ms()),
            });
        }
        InteractionEvent::Transient
    }

    /// Handle pointer release: commit the drag to one or more commands.
    pub fn release(&mut self, project: &EditorProject) -> Vec<EditorCommand> {
        let Some(drag) = self.drag.take() else { return Vec::new() };
        // A zero-movement click on body (Move) is just a selection (already
        // issued on press) — don't emit a redundant move.
        if matches!(drag.mode, DragMode::Move)
            && (drag.current_from_ms - drag.origin_from_ms).abs() < 1e-6
            && drag.target_track_id == drag.origin_track_id
        {
            return Vec::new();
        }
        drag.commit(project, &self.metrics)
    }

    /// Cancel an in-progress drag (e.g. Escape) without committing.
    pub fn cancel(&mut self) {
        self.drag = None;
    }

    // ---- zoom / scroll (keep a reasonable time under the cursor) ----
    pub fn zoom_to(&mut self, project: &EditorProject, factor: f64, anchor_lane_x: f32) {
        let anchor_ms = self.metrics.screen_x_to_ms(anchor_lane_x as f64);
        self.metrics.zoom = (self.metrics.zoom * factor).clamp(0.02, 40.0);
        // keep anchor_ms at the same lane_x after zoom
        self.metrics.scroll_x = (self.metrics.ms_to_content_x(anchor_ms) - anchor_lane_x as f64).max(0.0);
        let _ = project;
    }
    pub fn set_zoom(&mut self, zoom: f64) {
        self.metrics.zoom = zoom.clamp(0.02, 40.0);
    }
    pub fn set_scroll(&mut self, scroll_x: f64) {
        self.metrics.scroll_x = scroll_x.max(0.0);
    }
    pub fn set_fps(&mut self, fps: f64) {
        if fps > 0.0 { self.metrics.fps = fps; }
    }
    /// Pan the viewport by screen px (dx right, dy down). Clamped to content.
    pub fn pan(&mut self, project: &EditorProject, dx: f64, dy: f64, viewport_w: f64, viewport_h: f64) {
        let cw = self.metrics.content_width(project);
        let ch = self.metrics.content_height(project) as f64;
        self.metrics.scroll_x = (self.metrics.scroll_x - dx).clamp(0.0, (cw - viewport_w).max(0.0));
        self.metrics.scroll_y = (self.metrics.scroll_y - dy).clamp(0.0, (ch - viewport_h).max(0.0));
    }
    /// Scroll horizontally keeping a given lane time anchored (for zoom).
    pub fn center_on_ms(&mut self, project: &EditorProject, ms: f64, viewport_w: f64) {
        let _ = project;
        let target = (self.metrics.ms_to_content_x(ms) - viewport_w / 2.0).max(0.0);
        self.metrics.scroll_x = target;
    }
}

/// Outcome of a pointer-press/move, consumed by the Slint layer.
#[derive(Debug, Clone)]
pub enum InteractionEvent {
    Noop,
    Transient,
    Command(EditorCommand),
    CommandAndTrack(EditorCommand, String),
}

impl InteractionEvent {
    fn with_track_select(self, track_id: String) -> Self {
        match self {
            InteractionEvent::Command(c) => InteractionEvent::CommandAndTrack(c, track_id),
            other => other,
        }
    }
}

// ---------------------------------------------------------------------------
// Selection / link / adjacency helpers (mirror tested editor semantics)
// ---------------------------------------------------------------------------

/// Expand a clicked clip id to its whole link group.
pub fn linked_for(project: &EditorProject, clip_id: &str) -> Vec<String> {
    let Some(c) = project.clips.iter().find(|c| c.id == clip_id) else { return vec![] };
    match &c.link_group_id {
        Some(gid) => project
            .clips
            .iter()
            .filter(|c| c.link_group_id.as_deref() == Some(gid.as_str()))
            .map(|c| c.id.clone())
            .collect(),
        None => vec![clip_id.to_string()],
    }
}

/// Resolve the new selection for a clicked clip given modifiers.
///  - click: replace selection with (clip + its link group)
///  - shift-click: add (clip + link group) to current selection
pub fn resolve_selection(project: &EditorProject, clip_id: &str, mods: Modifiers) -> Vec<String> {
    let group = linked_for(project, clip_id);
    if mods.shift {
        let mut sel = project.ui.selected_clip_ids.clone();
        for g in group {
            if !sel.contains(&g) { sel.push(g); }
        }
        sel
    } else {
        group
    }
}

fn choose_drag_mode(
    edge: ClipEdge,
    mods: Modifiers,
    tool: &str,
    project: &EditorProject,
    clip_id: &str,
    track_id: &str,
) -> Option<DragMode> {
    match edge {
        ClipEdge::Body => {
            if mods.alt {
                Some(DragMode::Slip)
            } else if mods.control {
                Some(DragMode::Slide)
            } else {
                Some(DragMode::Move)
            }
        }
        ClipEdge::Start => {
            if mods.shift {
                Some(DragMode::TrimStart { ripple: true })
            } else if mods.alt && has_adjacent_left(project, clip_id, track_id) {
                Some(DragMode::Roll)
            } else {
                Some(DragMode::TrimStart { ripple: false })
            }
        }
        ClipEdge::End => {
            if mods.shift {
                Some(DragMode::TrimEnd { ripple: true })
            } else if mods.alt && matches!(tool, "trim") {
                Some(DragMode::Roll)
            } else if is_audio(project, clip_id) {
                Some(DragMode::RateStretch)
            } else {
                Some(DragMode::TrimEnd { ripple: false })
            }
        }
    }
}

fn is_audio(project: &EditorProject, clip_id: &str) -> bool {
    project.clips.iter().any(|c| c.id == clip_id && c.clip_type == ClipType::Audio)
}

/// Find (left, right) adjacent clips on the same track by display.from ordering.
pub fn find_adjacent(
    project: &EditorProject,
    clip_id: &str,
    track_id: &str,
) -> (Option<String>, Option<String>) {
    let mut lane: Vec<&Clip> = project
        .clips
        .iter()
        .filter(|c| c.track_id == track_id)
        .collect();
    lane.sort_by(|a, b| a.display.from.partial_cmp(&b.display.from).unwrap());
    let pos = lane.iter().position(|c| c.id == clip_id);
    match pos {
        Some(i) => (
            if i > 0 { Some(lane[i - 1].id.clone()) } else { None },
            if i + 1 < lane.len() { Some(lane[i + 1].id.clone()) } else { None },
        ),
        None => (None, None),
    }
}

fn has_adjacent_left(project: &EditorProject, clip_id: &str, track_id: &str) -> bool {
    find_adjacent(project, clip_id, track_id).0.is_some()
}
