use ner_protocol::snapshot::ExportSnapshot;
use thiserror::Error;

#[derive(Error, Debug, Clone)]
pub enum ValidationError {
    #[error("Missing or invalid fps: {0}")]
    InvalidFps(String),

    #[error("Missing or invalid canvas dimensions: {0}x{1}")]
    InvalidDimensions(u32, u32),

    #[error("No clips in project")]
    NoClips,

    #[error("Duplicate clip ID: {0}")]
    DuplicateClipId(String),

    #[error("Keyframe references non-existent clip: {0}")]
    OrphanedKeyframe(String),

    #[error("Missing source for clip: {0}")]
    MissingSource(String),

    #[error("Clip type '{0}' (clip '{1}') cannot be rendered by the native export runtime and is in the export range; remove it or disable the clip — exporting would silently drop this content")]
    UnsupportedClipType(String, String),
}

#[derive(Debug, Clone)]
pub struct ValidationResult {
    pub structural_errors: Vec<ValidationError>,
    pub semantic_warnings: Vec<String>,
    pub valid: bool,
}

/// Clip types the native renderer cannot render and which must never be
/// silently dropped (Architectural Principle #6/#7 — non-goals).
const NON_RENDERABLE_CLIP_TYPES: &[&str] = &["motion-graphic", "illustration", "overlay"];

/// Clip types that are partially supported — warn but continue.
const PARTIAL_CLIP_TYPES: &[&str] = &["shape", "adjustment"];

pub fn validate_snapshot(snapshot: &ExportSnapshot) -> ValidationResult {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    if snapshot.fps <= 0.0 {
        errors.push(ValidationError::InvalidFps(format!("{}", snapshot.fps)));
    }

    if snapshot.width == 0 || snapshot.height == 0 {
        errors.push(ValidationError::InvalidDimensions(
            snapshot.width,
            snapshot.height,
        ));
    }

    if snapshot.clips.is_empty() {
        errors.push(ValidationError::NoClips);
    }

    let mut seen_ids = std::collections::HashSet::new();
    for clip in &snapshot.clips {
        if !seen_ids.insert(&clip.id) {
            errors.push(ValidationError::DuplicateClipId(clip.id.clone()));
        }
    }

    let clip_ids: std::collections::HashSet<&str> =
        snapshot.clips.iter().map(|c| c.id.as_str()).collect();
    for clip_id in snapshot.keyframes_by_clip.keys() {
        if !clip_ids.contains(clip_id.as_str()) {
            errors.push(ValidationError::OrphanedKeyframe(clip_id.clone()));
        }
    }

    // Export guard: never silently drop content the native runtime cannot render.
    for clip in &snapshot.clips {
        if NON_RENDERABLE_CLIP_TYPES.contains(&clip.clip_type.as_str()) {
            let hidden = is_clip_hidden(snapshot, &clip.id);
            let in_range = is_clip_in_export_range(snapshot, clip);
            if !hidden && in_range {
                errors.push(ValidationError::UnsupportedClipType(
                    clip.clip_type.clone(),
                    clip.id.clone(),
                ));
            } else if !hidden {
                warnings.push(format!(
                    "Clip '{}' has type '{}' outside the export range and was skipped",
                    clip.name, clip.clip_type
                ));
            }
            continue;
        }

        match clip.clip_type.as_str() {
            kind if PARTIAL_CLIP_TYPES.contains(&kind) => {
                warnings.push(format!(
                    "Clip '{}' has type '{}' which may have limited support",
                    clip.name, clip.clip_type
                ));
            }
            "video" | "image" if !clip.details.contains_key("src") => {
                warnings.push(format!("Clip '{}' is missing 'src' in details", clip.name));
            }
            _ => {}
        }
    }

    let valid = errors.is_empty();

    ValidationResult {
        structural_errors: errors,
        semantic_warnings: warnings,
        valid,
    }
}

/// True when the clip's track is hidden or the track itself is not exported.
fn is_clip_hidden(snapshot: &ExportSnapshot, clip_id: &str) -> bool {
    let clip = snapshot.clips.iter().find(|c| c.id == clip_id);
    let Some(clip) = clip else { return true };
    let track = snapshot.tracks.iter().find(|t| t.id == clip.track_id);
    match track {
        None => true,
        Some(t) => t.hidden || t.track_type == "motion-graphic",
    }
}

/// True when the clip's display range intersects the exported frame range.
fn is_clip_in_export_range(
    snapshot: &ExportSnapshot,
    clip: &ner_protocol::snapshot::ExportClip,
) -> bool {
    let export_start_ms = (snapshot.start_frame as f64 / snapshot.fps) * 1000.0;
    let export_end_ms = (snapshot.end_frame as f64 / snapshot.fps) * 1000.0;
    clip.display.to > export_start_ms && clip.display.from < export_end_ms
}
