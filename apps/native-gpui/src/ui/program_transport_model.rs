//! Typed transport model for the Program monitor. React truth:
//! `scene/preview-transport.tsx:92-171,176-212` and
//! `engine/selectors/part_01.ts:179-214,388-407,458-468`. No rendering here.

use octavius_core::model::{Clip, ClipType, Project};

pub const DEFAULT_FPS: f64 = 30.0;
pub const FALLBACK_TOTAL_MS: f64 = 10_000.0;
pub const VOLUME_MIN: f64 = 0.0;
pub const VOLUME_MAX: f64 = 200.0;

/// `selectNaturalEndMs`: rounded max display.to, or 0 for an empty project.
pub fn natural_end_ms(project: &Project) -> f64 {
    let max = project
        .clips
        .values()
        .map(|clip| clip.display.to)
        .fold(0.0, f64::max);
    if max > 0.0 {
        max.round()
    } else {
        0.0
    }
}

/// `selectDuration`: max display.to, else the root sequence duration, else 10 s.
pub fn duration_ms(project: &Project) -> f64 {
    let max = project
        .clips
        .values()
        .map(|clip| clip.display.to)
        .fold(0.0, f64::max);
    if max > 0.0 {
        return max;
    }
    project
        .sequences
        .get(&project.root_sequence_id)
        .map(|sequence| sequence.duration)
        .filter(|value| *value > 0.0)
        .unwrap_or(FALLBACK_TOTAL_MS)
}

/// `totalMs = naturalEndMs > 0 ? naturalEndMs : duration > 0 ? duration : 10000`.
pub fn total_ms(project: &Project) -> f64 {
    let natural = natural_end_ms(project);
    if natural > 0.0 {
        natural
    } else {
        let duration = duration_ms(project);
        if duration > 0.0 {
            duration
        } else {
            FALLBACK_TOTAL_MS
        }
    }
}

pub fn safe_fps(project: &Project) -> f64 {
    let fps = project
        .sequences
        .get(&project.root_sequence_id)
        .map(|sequence| sequence.fps)
        .unwrap_or(DEFAULT_FPS);
    if fps > 0.0 {
        fps
    } else {
        DEFAULT_FPS
    }
}

/// React clamps the normalised pointer position before converting to ms.
pub fn seek_target_ms(normalised: f64, total_ms: f64) -> f64 {
    normalised.clamp(0.0, 1.0) * total_ms.max(0.0)
}

/// `stepFrame`: frame-snapped, not a raw +/- frame-duration offset.
pub fn step_target_ms(playhead_ms: f64, direction: i32, fps: f64) -> f64 {
    let safe_fps = if fps > 0.0 { fps } else { DEFAULT_FPS };
    let frame = ((playhead_ms / 1000.0) * safe_fps).round();
    let next = (frame + direction as f64).max(0.0);
    (next / safe_fps) * 1000.0
}

/// `selectAudibleVolumeTargets`: extraction-muted videos redirect to their
/// extracted audio companion so the slider does not read the video's 0.
pub fn audible_targets(project: &Project) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for id in &project.ui.selection {
        let Some(clip) = project.clips.get(id) else {
            continue;
        };
        if clip.clip_type == ClipType::Video {
            if let Some(group) = &clip.link_group_id {
                let companions: Vec<&Clip> = project
                    .clips
                    .values()
                    .filter(|candidate| {
                        candidate.id != clip.id
                            && candidate.link_group_id.as_ref() == Some(group)
                            && candidate.clip_type == ClipType::Audio
                            && candidate
                                .details
                                .get("audioSourceType")
                                .and_then(|value| value.as_str())
                                == Some("extracted")
                    })
                    .collect();
                if !companions.is_empty() {
                    for companion in companions {
                        if !result.contains(&companion.id) {
                            result.push(companion.id.clone());
                        }
                    }
                    continue;
                }
            }
        }
        if !result.contains(id) {
            result.push(id.clone());
        }
    }
    result
}

/// React displays 100 when no audible target is selected.
pub fn volume_value(project: &Project, targets: &[String]) -> f64 {
    let Some(first) = targets.first().and_then(|id| project.clips.get(id)) else {
        return 100.0;
    };
    first
        .details
        .get("volume")
        .and_then(|value| value.as_f64())
        .unwrap_or(100.0)
}

pub fn clamp_volume(value: f64) -> f64 {
    value.round().clamp(VOLUME_MIN, VOLUME_MAX)
}

/// React's Radix slider sets an absolute 0-200 value from the pointer ratio;
/// it does not wrap. The pre-P08 +20 stepper is replaced by segmented clicks.
pub fn volume_from_ratio(ratio: f64) -> f64 {
    clamp_volume(ratio.clamp(0.0, 1.0) * VOLUME_MAX)
}

/// React updates its remembered nonzero volume on every render from engine
/// truth (`preview-transport.tsx:190-191`), not when the slider is clicked.
pub fn remembered_volume(current: f64, previous: f64) -> f64 {
    if current > 0.0 {
        current
    } else {
        previous
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn duration_resolution_follows_react_precedence() {
        let mut project = octavius_core::fixtures::create_test_project("P08 Transport");
        assert!(natural_end_ms(&project) > 0.0, "fixture carries timeline clips");
        assert_eq!(total_ms(&project), natural_end_ms(&project));
        project.clips.clear();
        project.sequences.get_mut(&project.root_sequence_id).unwrap().duration = 5_000.0;
        assert_eq!(natural_end_ms(&project), 0.0);
        assert_eq!(total_ms(&project), 5_000.0);
        project.sequences.get_mut(&project.root_sequence_id).unwrap().duration = 0.0;
        assert_eq!(total_ms(&project), FALLBACK_TOTAL_MS);
    }

    #[test]
    fn fps_falls_back_when_sequence_is_invalid() {
        let mut project = octavius_core::fixtures::create_test_project("P08 Fps");
        let id = project.root_sequence_id.clone();
        project.sequences.get_mut(&id).unwrap().fps = 0.0;
        assert_eq!(safe_fps(&project), DEFAULT_FPS);
        project.sequences.get_mut(&id).unwrap().fps = 25.0;
        assert_eq!(safe_fps(&project), 25.0);
    }

    #[test]
    fn seek_and_step_are_frame_exact() {
        assert_eq!(seek_target_ms(-1.0, 10_000.0), 0.0);
        assert_eq!(seek_target_ms(0.25, 10_000.0), 2_500.0);
        assert_eq!(seek_target_ms(4.0, 10_000.0), 10_000.0);
        // 1000ms at 30fps is frame 30; stepping back lands on frame 29.
        assert!((step_target_ms(1_000.0, -1, 30.0) - 29_000.0 / 30.0).abs() < 1e-6);
        // At 1500ms the correct frame is round(1.5 * 30) = 45, so stepping back
        // lands on 44/30s. Rounding seconds first would yield frame 59 instead.
        assert!((step_target_ms(1_500.0, -1, 30.0) - 44_000.0 / 30.0).abs() < 1e-6);
        assert_eq!(step_target_ms(0.0, -1, 30.0), 0.0);
        assert!((step_target_ms(0.0, 1, 25.0) - 40.0).abs() < 1e-6);
    }

    #[test]
    fn extraction_muted_video_redirects_to_audio_companion() {
        let mut project = octavius_core::fixtures::create_test_project("P08 Volume Targets");
        let video = "clip-video-interview-1".to_string();
        let companion = "clip-audio-companion".to_string();
        project.ui.selection = vec![video.clone()];
        project.clips.get_mut(&video).unwrap().link_group_id = Some("linked-1".to_string());
        let mut audio = project.clips.get("clip-video-interview-1").unwrap().clone();
        audio.id = companion.clone();
        audio.clip_type = ClipType::Audio;
        audio.link_group_id = Some("linked-1".to_string());
        audio.details = json!({ "audioSourceType": "extracted", "volume": 0.0 });
        project.clips.insert(companion.clone(), audio);
        let targets = audible_targets(&project);
        assert_eq!(targets, vec![companion.clone()]);
        assert_eq!(volume_value(&project, &targets), 0.0);
        project.ui.selection.clear();
        assert_eq!(volume_value(&project, &audible_targets(&project)), 100.0);
    }

    #[test]
    fn volume_is_absolute_from_pointer_ratio() {
        assert_eq!(clamp_volume(-5.0), 0.0);
        assert_eq!(clamp_volume(250.0), 200.0);
        assert_eq!(clamp_volume(80.4), 80.0);
        assert_eq!(volume_from_ratio(0.0), 0.0);
        assert_eq!(volume_from_ratio(0.5), 100.0);
        assert_eq!(volume_from_ratio(1.0), 200.0);
        assert_eq!(volume_from_ratio(4.0), 200.0);
    }

    #[test]
    fn remembered_volume_tracks_engine_state() {
        assert_eq!(remembered_volume(35.0, 100.0), 35.0);
        assert_eq!(remembered_volume(0.0, 35.0), 35.0);
        assert_eq!(remembered_volume(150.0, 35.0), 150.0);
    }
}
