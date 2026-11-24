//! Typed model for the React Subtitle/Edit panel.
//! Ground truth: subtitle-edit-panel.tsx:495-568 and tools/react_capture.mjs:72.
//! One owner per property; no rendering here.

use octavius_core::model::{Clip, ClipType};
use serde_json::Value;

pub const SUB_TABS: [&str; 3] = ["Edit", "Animations", "Presets"];
pub const SECTION_ORDER: [&str; 8] = [
    "Text", "Transform", "Layout", "Format", "Colors", "Background", "Spacing", "Effects",
];
pub const CAPTION_PREVIEW_LABEL: &str = "Caption Preview";
pub const TEXT_BOX_LABEL: &str = "Text Box";
pub const MODE_LABEL: &str = "Mode";
pub const MODE_STRAIGHT: &str = "Straight";
pub const MODE_BREAK: &str = "Break";
pub const STYLE_GLYPHS: [&str; 4] = ["B", "I", "U", "S"];
pub const DECOR_GLYPHS: [&str; 2] = ["U", "S"];
pub const ALIGN_GLYPHS: [&str; 3] = ["☰", "≡", "☷"];
pub const CASE_LABEL: &str = "As Typed";
pub const COLOR_ROWS: [&str; 2] = ["Fill", "Gradient"];
pub const EFFECT_ROWS: [&str; 3] = ["Text Shadow", "Glow", "Stroke"];

#[derive(Clone, Debug, PartialEq)]
pub struct SubtitlePanelDto {
    pub name: String,
    pub type_label: String,
    pub text: String,
    pub char_count: usize,
    pub font_family: String,
    pub font_weight: String,
    pub font_face: String,
    pub font_size: f64,
    pub mode_straight: bool,
}

fn str_field(details: &Value, key: &str, default: &str) -> String {
    details
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or(default)
        .to_string()
}

fn num_field(details: &Value, key: &str, default: f64) -> f64 {
    details.get(key).and_then(Value::as_f64).unwrap_or(default)
}

fn face_for_weight(weight: &str) -> &'static str {
    match weight {
        "100" => "Thin",
        "200" => "Extra Light",
        "300" => "Light",
        "400" | "normal" => "Regular",
        "500" => "Medium",
        "600" => "Semibold",
        "700" => "Bold",
        "800" => "Extrabold",
        "900" => "Black",
        _ => "Regular",
    }
}

impl SubtitlePanelDto {
    pub fn from_details(name: String, clip_type: ClipType, details: &Value) -> Self {
        let text = str_field(details, "text", "Welcome to Octavius Studio the video editor");
        let font_weight = str_field(details, "fontWeight", "400");
        let mode = str_field(details, "wordLayoutMode", MODE_STRAIGHT);
        Self {
            name,
            type_label: format!("{clip_type:?}").to_uppercase(),
            char_count: text.chars().count(),
            text,
            font_family: str_field(details, "fontFamily", "Inter"),
            font_face: face_for_weight(&font_weight).to_string(),
            font_weight,
            font_size: num_field(details, "fontSize", 48.0),
            mode_straight: mode != MODE_BREAK,
        }
    }

    pub fn from_clip(clip: Option<&Clip>) -> Self {
        match clip {
            None => Self::from_details(
                "Caption 1".to_string(),
                ClipType::Caption,
                &Value::Null,
            ),
            Some(clip) => {
                let name = if clip.name.is_empty() {
                    "Caption 1".to_string()
                } else {
                    clip.name.clone()
                };
                Self::from_details(name, clip.clip_type.clone(), &clip.details)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_match_react_caption_capture() {
        // No fontSize/fontFamily/text keys: the React defaults themselves are
        // the invariant under test. Supplying them would make this guard vacuous.
        let details = json!({"src": "caption://demo", "color": "#ffffff"});
        let dto = SubtitlePanelDto::from_details("Caption 1".into(), ClipType::Caption, &details);
        assert_eq!(dto.name, "Caption 1");
        assert_eq!(dto.type_label, "CAPTION");
        assert_eq!(dto.text, "Welcome to Octavius Studio the video editor");
        assert_eq!(dto.char_count, 43);
        assert_eq!(dto.font_family, "Inter");
        assert_eq!(dto.font_weight, "400");
        assert_eq!(dto.font_face, "Regular");
        assert_eq!(dto.font_size, 48.0);
        assert!(dto.mode_straight);
    }

    #[test]
    fn details_override_defaults() {
        let details = json!({"text":"ABC","fontSize":120,"fontWeight":"700","wordLayoutMode":"Break"});
        let dto = SubtitlePanelDto::from_details("C".into(), ClipType::Caption, &details);
        assert_eq!(dto.char_count, 3);
        assert_eq!(dto.font_size, 120.0);
        assert_eq!(dto.font_face, "Bold");
        assert!(!dto.mode_straight);
    }

    #[test]
    fn structure_counts_are_exact() {
        assert_eq!(SUB_TABS, ["Edit", "Animations", "Presets"]);
        assert_eq!(SECTION_ORDER.len(), 8);
        assert_eq!(SECTION_ORDER[0], "Text");
        assert_eq!(SECTION_ORDER[7], "Effects");
        assert_eq!(COLOR_ROWS, ["Fill", "Gradient"]);
        assert_eq!(EFFECT_ROWS, ["Text Shadow", "Glow", "Stroke"]);
    }
}
