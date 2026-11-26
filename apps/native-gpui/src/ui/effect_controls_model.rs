//! Typed model for React's Effect Controls inspector.
//! Ground truth: `effect-controls-inner.tsx`, `sections/*.tsx`,
//! `mask-editor.tsx:191-281`, and `tools/react_capture.mjs:55-74` (S001_base).
//! One owner per property; no rendering here.

use octavius_core::model::Clip;

pub const EFFECT_CONTROLS_TABS: [&str; 4] = ["Effect Controls", "Text", "Subtitle", "Recording"];

// Section titles as rendered (StudioSection uppercases the `title` prop).
pub const SECTION_MOTION: &str = "MOTION";
pub const SECTION_OPACITY: &str = "OPACITY";
pub const SECTION_ADJUSTMENTS: &str = "ADJUSTMENTS";
pub const SECTION_AUDIO: &str = "AUDIO";
pub const SECTION_CROP: &str = "CROP";
pub const SECTION_APPLIED: &str = "APPLIED EFFECTS";
pub const SECTION_CLIP_INFO: &str = "CLIP INFO";
pub const SECTION_COLOR: &str = "COLOR"; // colormatte clips only
pub const SECTION_TIME_REMAPPING: &str = "TIME REMAPPING";

// Time Interpolation (React `time-opacity-section.tsx`, FilmCraft
// `TimeInterpolation::ALL`): wire values, labels and order are the donor's.
pub const ROW_TIME_INTERPOLATION: &str = "Time Interpolation";
pub const TIME_INTERPOLATION_FRAME_SAMPLING: &str = "frameSampling";
pub const TIME_INTERPOLATION_FRAME_BLENDING: &str = "frameBlending";
pub const TIME_INTERPOLATION_OPTICAL_FLOW: &str = "opticalFlow";
pub const TIME_INTERPOLATION_DEFAULT: &str = TIME_INTERPOLATION_FRAME_SAMPLING;
/// FilmCraft deliberately renders Optical Flow as Frame Blending (no motion
/// estimation); the native renderer reproduces that exact behaviour.
pub const TIME_INTERPOLATION_OPTIONS: [(&str, &str); 3] = [
    (TIME_INTERPOLATION_FRAME_SAMPLING, "Frame Sampling"),
    (TIME_INTERPOLATION_FRAME_BLENDING, "Frame Blending"),
    (TIME_INTERPOLATION_OPTICAL_FLOW, "Optical Flow"),
];

pub fn is_known_time_interpolation(value: &str) -> bool {
    TIME_INTERPOLATION_OPTIONS
        .iter()
        .any(|(wire, _)| *wire == value)
}

/// Exact section order for a non-audio clip in the deployed build.
/// COLOR is absent (it only renders for `colormatte`), CLIP INFO is last.
pub const SECTION_ORDER: [&str; 7] = [
    SECTION_MOTION,
    SECTION_OPACITY,
    SECTION_ADJUSTMENTS,
    SECTION_AUDIO,
    SECTION_CROP,
    SECTION_APPLIED,
    SECTION_CLIP_INFO,
];

// Motion rows (motion-section.tsx:45-143).
pub const ROW_POSITION_X: &str = "Position X";
pub const ROW_POSITION_Y: &str = "Position Y";
pub const ROW_SCALE: &str = "Scale";
pub const ROW_ROTATION: &str = "Rotation";
pub const ROW_ANCHOR_X: &str = "Anchor X";
pub const ROW_ANCHOR_Y: &str = "Anchor Y";

// Opacity / mask rows (time-opacity-section.tsx:35-76, mask-editor.tsx:191-281).
pub const ROW_OPACITY: &str = "Opacity";
pub const ROW_MASK: &str = "Mask";
pub const ROW_BLEND_MODE: &str = "Blend Mode";
pub const BLEND_MODE_DEFAULT: &str = "Normal";
pub const MASKS_PREFIX: &str = "Masks (";
pub const MASKS_EMPTY_HELPER: &str = "No masks. Use the buttons above, or draw one on the preview.";

// Other sections.
pub const ROW_VOLUME: &str = "Volume";
pub const ROW_BLUR: &str = "Blur";
pub const ROW_BRIGHTNESS: &str = "Brightness";
pub const ROW_CONTRAST: &str = "Contrast";
pub const ROW_SATURATION: &str = "Saturation";
pub const ROW_LEFT: &str = "Left";
pub const ROW_RIGHT: &str = "Right";
pub const ROW_TOP: &str = "Top";
pub const ROW_BOTTOM: &str = "Bottom";
pub const BYPASS_LABEL: &str = "BYPASS";
pub const NO_EFFECTS_LABEL: &str = "No effects applied";

// Clip info rows (clip-info-section.tsx:15-39), default CLOSED.
pub const INFO_TYPE: &str = "Type";
pub const INFO_DURATION: &str = "Duration";
pub const INFO_TIMELINE_IN: &str = "Timeline In";
pub const INFO_TIMELINE_OUT: &str = "Timeline Out";

#[derive(Clone, Debug, PartialEq)]
pub struct PropertyRowDto {
    pub label: &'static str,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub unit: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EffectControlsDto {
    pub name: String,
    pub type_label: String,
    pub is_audio: bool,
    pub is_colormatte: bool,
    pub motion: Vec<PropertyRowDto>,
    pub opacity: f64,
    pub mask_count: usize,
    pub blend_mode: String,
    pub time_interpolation: String,
    pub adjustments: Vec<PropertyRowDto>,
    pub volume: f64,
    pub crop: Vec<PropertyRowDto>,
    pub effect_labels: Vec<String>,
    pub info: Vec<(String, String)>,
}

fn num_field(details: &serde_json::Value, key: &str, default: f64) -> f64 {
    details.get(key).and_then(serde_json::Value::as_f64).unwrap_or(default)
}

fn str_field(details: &serde_json::Value, key: &str, default: &str) -> String {
    details
        .get(key)
        .and_then(serde_json::Value::as_str)
        .unwrap_or(default)
        .to_string()
}

/// Human-readable effect name. React looks the `kind` up in the video/audio
/// effect catalogues; these are the three kinds in the S001_base fixture.
fn effect_label(kind: &str) -> String {
    match kind {
        "lumetri-color" => "Lumetri Color".to_string(),
        "gaussian-blur" => "Gaussian Blur".to_string(),
        "crop" => "Crop".to_string(),
        other => other.to_string(),
    }
}

impl EffectControlsDto {
    pub fn from_clip(clip: &Clip) -> Self {
        let details = &clip.details;
        let t = &clip.transform;
        let is_audio = matches!(clip.clip_type, octavius_core::model::ClipType::Audio);
        let is_colormatte = matches!(clip.clip_type, octavius_core::model::ClipType::ColorMatte);

        // Motion uses transform values; the S001_base fixture has scale 0.85
        // and anchors 0.5, giving 85 / 50 / 50 in the panel.
        let motion = vec![
            PropertyRowDto { label: ROW_POSITION_X, value: t.x, min: -4000.0, max: 4000.0, unit: "px" },
            PropertyRowDto { label: ROW_POSITION_Y, value: t.y, min: -4000.0, max: 4000.0, unit: "px" },
            PropertyRowDto { label: ROW_SCALE, value: t.scale_x * 100.0, min: 1.0, max: 500.0, unit: "%" },
            PropertyRowDto { label: ROW_ROTATION, value: t.rotate, min: -360.0, max: 360.0, unit: "°" },
            PropertyRowDto { label: ROW_ANCHOR_X, value: t.anchor_x * 100.0, min: 0.0, max: 100.0, unit: "%" },
            PropertyRowDto { label: ROW_ANCHOR_Y, value: t.anchor_y * 100.0, min: 0.0, max: 100.0, unit: "%" },
        ];

        let opacity = (t.opacity * 100.0).clamp(0.0, 100.0);
        let mask_count = details
            .get("masks")
            .and_then(|m| m.get("masks"))
            .and_then(serde_json::Value::as_array)
            .map(|a| a.len())
            .unwrap_or(0);
        let blend_mode = str_field(details, "blendMode", BLEND_MODE_DEFAULT);
        // Unknown wire values fail closed to the donor default instead of
        // presenting a mode the renderer would never honour.
        let stored_interpolation = str_field(details, "timeInterpolation", TIME_INTERPOLATION_DEFAULT);
        let time_interpolation = if is_known_time_interpolation(&stored_interpolation) {
            stored_interpolation
        } else {
            TIME_INTERPOLATION_DEFAULT.to_string()
        };

        let adjustments = vec![
            PropertyRowDto { label: ROW_BLUR, value: num_field(details, "blur", 0.0), min: 0.0, max: 100.0, unit: "" },
            PropertyRowDto { label: ROW_BRIGHTNESS, value: num_field(details, "brightness", 100.0), min: 0.0, max: 200.0, unit: "%" },
            PropertyRowDto { label: ROW_CONTRAST, value: num_field(details, "contrast", 100.0), min: 0.0, max: 200.0, unit: "%" },
            PropertyRowDto { label: ROW_SATURATION, value: num_field(details, "saturation", 100.0), min: 0.0, max: 200.0, unit: "%" },
        ];

        let volume = num_field(details, "volume", 100.0).clamp(0.0, 200.0);

        let crop = vec![
            PropertyRowDto { label: ROW_LEFT, value: num_field(details, "cropLeft", 0.0), min: 0.0, max: 100.0, unit: "%" },
            PropertyRowDto { label: ROW_RIGHT, value: num_field(details, "cropRight", 0.0), min: 0.0, max: 100.0, unit: "%" },
            PropertyRowDto { label: ROW_TOP, value: num_field(details, "cropTop", 0.0), min: 0.0, max: 100.0, unit: "%" },
            PropertyRowDto { label: ROW_BOTTOM, value: num_field(details, "cropBottom", 0.0), min: 0.0, max: 100.0, unit: "%" },
        ];

        let effect_labels = clip.applied_effects.iter().map(|fx| effect_label(&fx.kind)).collect();

        let type_label = format!("{:?}", clip.clip_type).to_uppercase();
        let info = vec![
            (INFO_TYPE.to_string(), format!("{:?}", clip.clip_type).to_lowercase()),
            (INFO_DURATION.to_string(), format!("{:.2}s", clip.duration_ms() / 1000.0)),
            (INFO_TIMELINE_IN.to_string(), format!("{:.2}s", clip.display.from / 1000.0)),
            (INFO_TIMELINE_OUT.to_string(), format!("{:.2}s", clip.display.to / 1000.0)),
        ];

        Self {
            name: if clip.name.is_empty() { "Clip".to_string() } else { clip.name.clone() },
            type_label,
            is_audio,
            is_colormatte,
            motion,
            opacity,
            mask_count,
            blend_mode,
            time_interpolation,
            adjustments,
            volume,
            crop,
            effect_labels,
            info,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn base_clip() -> Clip {
        // Deserialize so optional Clip fields get their serde defaults without
        // enumerating all 27 of them in the fixture.
        serde_json::from_value(json!({
            "id": "v1",
            "type": "video",
            "trackId": "vt",
            "name": "test-video.mp4",
            "display": { "from": 0, "to": 6000 },
            "trim": { "from": 0, "to": 6000 },
            "transform": {
                "x": 0, "y": 0, "scaleX": 0.85, "scaleY": 0.85, "rotate": 0,
                "opacity": 1, "flipX": false, "flipY": false, "anchorX": 0.5, "anchorY": 0.5
            },
            "details": { "src": "http://x/test-video.mp4" },
            "appliedEffects": [
                { "id": "f1", "kind": "lumetri-color", "params": {}, "enabled": true },
                { "id": "f2", "kind": "gaussian-blur", "params": {}, "enabled": true },
                { "id": "f3", "kind": "crop", "params": {}, "enabled": true }
            ]
        }))
        .expect("base clip fixture must deserialize")
    }

    #[test]
    fn section_order_has_no_color_for_video() {
        assert_eq!(SECTION_ORDER.len(), 7);
        assert_eq!(SECTION_ORDER[0], SECTION_MOTION);
        assert_eq!(SECTION_ORDER[5], SECTION_APPLIED);
        assert_eq!(SECTION_ORDER[6], SECTION_CLIP_INFO);
        assert!(!SECTION_ORDER.contains(&SECTION_COLOR));
        assert_eq!(SECTION_TIME_REMAPPING, "TIME REMAPPING");
    }

    #[test]
    fn motion_rows_match_react_s001_base() {
        let dto = EffectControlsDto::from_clip(&base_clip());
        assert_eq!(dto.name, "test-video.mp4");
        assert_eq!(dto.type_label, "VIDEO");
        assert_eq!(dto.motion.len(), 6);
        // Literal strings are the invariant: comparing dto.label to the
        // same constant it was built from would be a vacuous guard.
        assert_eq!(dto.motion[0].label, "Position X");
        assert_eq!(dto.motion[4].label, "Anchor X");
        assert_eq!(dto.motion[5].label, "Anchor Y");
        assert_eq!(dto.motion[2].value, 85.0); // Scale
        assert_eq!(dto.motion[4].value, 50.0); // Anchor X
        assert_eq!(dto.motion[5].value, 50.0); // Anchor Y
        assert_eq!(dto.opacity, 100.0);
        assert_eq!(dto.mask_count, 0);
        assert_eq!(dto.blend_mode, BLEND_MODE_DEFAULT);
    }

    #[test]
    fn applied_effects_and_clip_info_match_react() {
        let dto = EffectControlsDto::from_clip(&base_clip());
        assert_eq!(dto.effect_labels, vec!["Lumetri Color", "Gaussian Blur", "Crop"]);
        assert_eq!(dto.info[0], (INFO_TYPE.to_string(), "video".to_string()));
        assert_eq!(dto.info[1], (INFO_DURATION.to_string(), "6.00s".to_string()));
        assert_eq!(dto.info[2], (INFO_TIMELINE_IN.to_string(), "0.00s".to_string()));
        assert_eq!(dto.info[3], (INFO_TIMELINE_OUT.to_string(), "6.00s".to_string()));
        assert!(!dto.is_audio);
        assert!(!dto.is_colormatte);
    }

    #[test]
    fn time_interpolation_defaults_and_rejects_unknown_wire_values() {
        let dto = EffectControlsDto::from_clip(&base_clip());
        assert_eq!(dto.time_interpolation, "frameSampling");
        let mut clip = base_clip();
        clip.details = json!({ "timeInterpolation": "opticalFlow" });
        assert_eq!(
            EffectControlsDto::from_clip(&clip).time_interpolation,
            "opticalFlow"
        );
        clip.details = json!({ "timeInterpolation": "motionCompensated" });
        assert_eq!(
            EffectControlsDto::from_clip(&clip).time_interpolation,
            "frameSampling"
        );
        assert_eq!(
            TIME_INTERPOLATION_OPTIONS.map(|(wire, _)| wire),
            ["frameSampling", "frameBlending", "opticalFlow"]
        );
    }
}
