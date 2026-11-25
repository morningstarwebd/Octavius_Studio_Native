//! Typed source model for the Source monitor. React truth:
//! `source-control-panel.tsx:39,121-126,628-629,724-734,810-817` and
//! `lib/format/time.ts:39-49`. No rendering or dispatch here.

use octavius_app::timeline_ops::drop::{DropIntent, DropOutcome};
use octavius_core::model::{Clip, ClipType, Project};
use serde_json::Value;

pub const TITLE_EMPTY: &str = "Source: No clip selected";
pub const EMPTY_HINT: &str = "Select a media asset to open in Source";
pub const TIMECODE_EMPTY: &str = "--:--:--:--";
pub const FRAME_EMPTY: &str = "Frame -- / --";
pub const DEFAULT_FPS: f64 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertKind {
    Full,
    Audio,
    Video,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Error,
    Info,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub tone: Tone,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceMonitorDto {
    pub clip_id: String,
    pub asset_id: String,
    pub name: String,
    pub src: String,
    pub file_type: String,
    /// Full media duration; `commit_external_drop` clamps in/out to this.
    pub full_duration_ms: f64,
    pub source_in_ms: f64,
    pub source_out_ms: f64,
    pub fps: f64,
    pub width: f64,
    pub height: f64,
    /// Source-absolute marks (component-local, as in React).
    pub mark_in_ms: Option<f64>,
    pub mark_out_ms: Option<f64>,
    pub current_ms: f64,
}

fn file_type(clip: &Clip) -> Option<&'static str> {
    match clip.clip_type {
        ClipType::Video => Some("video"),
        ClipType::Image => Some("image"),
        ClipType::Audio => Some("audio"),
        ClipType::Adjustment => Some("adjustment"),
        ClipType::ColorMatte => Some("colormatte"),
        _ => None,
    }
}

fn clip_source_time(clip: &Clip, global_ms: f64) -> f64 {
    let source = clip.trim.from + (global_ms - clip.display.from);
    source.clamp(clip.trim.from, clip.trim.to)
}

/// Full source duration, not the trimmed window length. `drop.rs:396-402` uses
/// this to clamp In/Out; passing the window length silently truncates the clip.
fn full_duration(clip: &Clip) -> f64 {
    let from_details = clip
        .details
        .get("duration")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value > 0.0);
    from_details
        .or_else(|| clip.source_duration.filter(|value| value.is_finite() && *value > 0.0))
        .unwrap_or(clip.trim.to.max(0.0))
}

/// `formatFrameTimecode` from `lib/format/time.ts:39-49`, verbatim field logic.
pub fn format_frame_timecode(frame: i64, fps: f64) -> String {
    let fps = fps.max(1.0).round() as i64;
    let frame = frame.max(0);
    let seconds = frame / fps;
    format!(
        "{:02}:{:02}:{:02}:{:02}",
        seconds / 3600,
        (seconds % 3600) / 60,
        seconds % 60,
        frame % fps
    )
}

/// Native source binding: one selected engine clip with a non-blob `details.src`.
/// Marks are component-local source times, never global timeline marks.
pub fn from_project(
    project: &Project,
    mark_in: Option<f64>,
    mark_out: Option<f64>,
) -> Option<SourceMonitorDto> {
    if project.ui.selection.len() != 1 {
        return None;
    }
    let clip = project.clips.get(&project.ui.selection[0])?;
    let kind = file_type(clip)?;
    let src = clip.details.get("src").and_then(Value::as_str)?;
    if src.is_empty() || src.starts_with("blob:") {
        return None;
    }
    let sequence_fps = project
        .sequences
        .get(&project.root_sequence_id)
        .map(|sequence| sequence.fps)
        .unwrap_or(DEFAULT_FPS);
    let fps = clip.source_fps.filter(|value| *value > 0.0).unwrap_or(sequence_fps);
    let duration = clip.trim.to - clip.trim.from;
    let duration = if duration > 0.0 {
        duration
    } else {
        clip.display.to - clip.display.from
    };
    if duration <= 0.0 {
        return None;
    }
    Some(SourceMonitorDto {
        clip_id: clip.id.clone(),
        asset_id: clip.asset_id.clone().unwrap_or_else(|| clip.id.clone()),
        name: clip.name.clone(),
        src: src.to_string(),
        file_type: kind.to_string(),
        full_duration_ms: full_duration(clip).max(clip.trim.to),
        source_in_ms: clip.trim.from,
        source_out_ms: clip.trim.from + duration,
        fps,
        width: clip.details.get("width").and_then(Value::as_f64).unwrap_or(1920.0),
        height: clip.details.get("height").and_then(Value::as_f64).unwrap_or(1080.0),
        // Marks are stale when a different clip is selected; the panel keys
        // them by clip id, but clamp here as a second line of defence.
        mark_in_ms: mark_in.map(|value| value.clamp(clip.trim.from, clip.trim.to)),
        mark_out_ms: mark_out.map(|value| value.clamp(clip.trim.from, clip.trim.to)),
        current_ms: clip_source_time(clip, project.ui.playhead_time),
    })
}

impl SourceMonitorDto {
    pub fn title(&self) -> String {
        format!("Source: {}", self.name)
    }

    /// Frames are 0-based from the media start, not from the trimmed In point.
    fn relative(&self, ms: f64) -> f64 {
        (ms - self.source_in_ms).max(0.0)
    }

    pub fn total_frames(&self) -> i64 {
        ((self.source_out_ms - self.source_in_ms) / 1000.0 * self.fps).floor() as i64
    }

    fn frame(&self, ms: f64) -> i64 {
        ((self.relative(ms) / 1000.0 * self.fps + 1e-7).floor() as i64).clamp(0, self.total_frames())
    }

    /// Counter follows the playhead but never runs past In/Out. Marks can be
    /// inverted (React still renders), so normalise the bounds: `f64::clamp`
    /// panics when min > max.
    pub fn frame_count(&self) -> String {
        let lo = self.mark_in_ms.unwrap_or(self.source_in_ms);
        let hi = self.mark_out_ms.unwrap_or(self.source_out_ms);
        let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
        let current = self.current_ms.clamp(lo, hi);
        format!("Frame {} / {}", self.frame(current), self.total_frames())
    }

    /// Returns (In, Current, Out) in React's left/centre/right display order.
    pub fn timecodes(&self) -> (String, String, String) {
        (
            format_frame_timecode(self.frame(self.mark_in_ms.unwrap_or(self.source_in_ms)), self.fps),
            format_frame_timecode(self.frame(self.current_ms), self.fps),
            format_frame_timecode(self.frame(self.mark_out_ms.unwrap_or(self.source_out_ms)), self.fps),
        )
    }

    pub fn frame_step_ms(&self) -> f64 {
        1000.0 / self.fps
    }

    /// React disables the audio button for image/adjustment/colormatte and the
    /// video button for non-video sources (`source-control-panel.tsx:882,896`).
    pub fn can_insert(&self, kind: InsertKind) -> bool {
        matches!(kind, InsertKind::Full)
            || (kind == InsertKind::Audio && matches!(self.file_type.as_str(), "video" | "audio"))
            || (kind == InsertKind::Video && self.file_type == "video")
    }

    /// React `insertToTimeline` guards plus the typed `DropIntent` (the native
    /// half of `placeMediaDrop`, chosen in P01).
    pub fn drop_intent(&self, kind: InsertKind) -> Result<DropIntent, Notice> {
        let out = self.mark_out_ms.unwrap_or(self.source_out_ms);
        let source_in = self.mark_in_ms.unwrap_or(self.source_in_ms);
        if (self.mark_in_ms.is_some() || self.mark_out_ms.is_some()) && out <= source_in {
            return Err(Notice {
                tone: Tone::Error,
                message: "Source Out must be after Source In.".to_string(),
            });
        }
        if !self.can_insert(kind) {
            return Err(Notice {
                tone: Tone::Error,
                message: "Only video sources can be extracted as another media type.".to_string(),
            });
        }
        let file_type = match kind {
            InsertKind::Full => self.file_type.as_str(),
            InsertKind::Audio => "audio",
            InsertKind::Video => "video",
        };
        Ok(DropIntent {
            asset_id: self.asset_id.clone(),
            name: self.name.clone(),
            file_type: file_type.to_string(),
            src: self.src.clone(),
            // Full source duration, never the requested window length.
            duration_ms: self.full_duration_ms,
            source_in_ms: Some(source_in),
            source_out_ms: Some(out),
            width: self.width,
            height: self.height,
            fps: self.fps,
            drop_time_ms: None,
            target_track_id: None,
            color: None,
        })
    }
}

pub fn failure_notice(outcome: &DropOutcome) -> Notice {
    Notice {
        tone: Tone::Error,
        message: outcome
            .error
            .clone()
            .unwrap_or_else(|| "Could not add source to timeline".to_string()),
    }
}
