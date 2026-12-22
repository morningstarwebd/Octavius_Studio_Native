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

    #[error("Transition '{0}' (id '{1}') is not supported under rendering profile {2:?}")]
    UnsupportedTransitionForProfile(String, String, ner_protocol::rendering_profile::RenderingProfile),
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

/// Validate snapshot for a specific `RenderingProfile` (REND-N7).
/// Rejects unsupported transitions/operations before rendering begins.
pub fn validate_snapshot_for_profile(
    snapshot: &ExportSnapshot,
    profile: ner_protocol::rendering_profile::RenderingProfile,
) -> ValidationResult {
    let mut res = validate_snapshot(snapshot);
    if profile == ner_protocol::rendering_profile::RenderingProfile::Rgba16FloatQuality {
        for tr in &snapshot.transitions {
            if !crate::capability::supports_fp16_transition(&tr.kind) {
                res.structural_errors.push(
                    ValidationError::UnsupportedTransitionForProfile(
                        tr.kind.clone(),
                        tr.id.clone(),
                        profile,
                    ),
                );
            }
        }
        res.valid = res.structural_errors.is_empty();
    }
    res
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::{
        supports_fp16_transition, GeneratedBackend, GeneratedCapability, GeneratedProfile,
        GENERATED_TRANSITION_CAPABILITIES,
    };

    /// Independent executor contract set matching `ner_gpu::executor::fp16::fp16_transition_entry`.
    const FP16_EXECUTOR_TRANSITIONS: &[&str] = &[
        "fade",
        "ocx-cross-dissolve",
        "ocx-additive-dissolve",
        "ocx-non-additive-dissolve",
        "ocx-film-dissolve",
        "ocx-dip-to-black",
        "ocx-dip-to-white",
    ];

    fn verify_capability_table_against_executor(table: &[GeneratedCapability]) -> Result<(), String> {
        for cap in table {
            if !cap.preview && !cap.export {
                return Err(format!("capability {} has neither preview nor export", cap.string_id));
            }
            if matches!(cap.profile, GeneratedProfile::Fp16 | GeneratedProfile::Both)
                && !FP16_EXECUTOR_TRANSITIONS.contains(&cap.string_id)
            {
                return Err(format!(
                    "overstatement: {} claims FP16 support but is absent from FP16 executor",
                    cap.string_id
                ));
            }
            if matches!(cap.execution, GeneratedBackend::Cpu | GeneratedBackend::CpuAndGpu)
                && cap.string_id == "nonexistent-op"
            {
                return Err("overstatement: nonexistent-op".into());
            }
        }
        for &exec_id in FP16_EXECUTOR_TRANSITIONS {
            let entry = table.iter().find(|c| c.string_id == exec_id);
            match entry {
                None => return Err(format!("missing declaration for executor transition {exec_id}")),
                Some(c) if !matches!(c.profile, GeneratedProfile::Fp16 | GeneratedProfile::Both) => {
                    return Err(format!("understatement: {exec_id} missing FP16 profile"));
                }
                _ => {}
            }
        }
        Ok(())
    }

    #[test]
    fn wc2_bidirectional_capability_verification_and_overstatement_meta_test() {
        verify_capability_table_against_executor(GENERATED_TRANSITION_CAPABILITIES)
            .expect("live generated table must match independent FP16 executor set");

        for &id in FP16_EXECUTOR_TRANSITIONS {
            assert!(supports_fp16_transition(id), "{id} must support FP16");
        }
        for rgba8_only in ["wipe", "slide", "ocx-push"] {
            assert!(!supports_fp16_transition(rgba8_only), "{rgba8_only} must not claim FP16");
        }

        // Overstatement meta-test: mutating "wipe" to claim FP16 MUST fail verification.
        let mut overstated = GENERATED_TRANSITION_CAPABILITIES.to_vec();
        let wipe = overstated.iter_mut().find(|c| c.string_id == "wipe").unwrap();
        wipe.profile = GeneratedProfile::Both;
        let err = verify_capability_table_against_executor(&overstated).unwrap_err();
        assert!(err.contains("overstatement"), "expected overstatement rejection, got: {err}");
    }
}
