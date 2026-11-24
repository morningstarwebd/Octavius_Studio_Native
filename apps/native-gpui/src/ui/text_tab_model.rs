//! Typed model for the React Text properties panel.
//! Owner of the DTO and the verbatim strings/counts derived from
//! text-properties-panel.tsx and text-section.tsx. No rendering here.

use octavius_core::model::{Clip, ClipType};
use serde_json::Value;

/// Exact section order from text-properties-panel.tsx:155-195.
pub const SECTION_ORDER: [&str; 8] = [
    "Edit", "Presets", "Format", "Colors", "Effects", "Background", "Transform", "Animations",
];
/// Typography preset chips (text-section.tsx TYPOGRAPHY_PRESETS, grouped).
pub const TITLE_CHIPS: [&str; 3] = ["Heading", "Subtitle", "Body"];
pub const IMPACT_CHIPS: [&str; 1] = ["Elegant"];
pub const TREATMENT_CHIPS: [&str; 5] = [
    "Bold White", "UPPERCASE", "Glow Border", "Yellow Highlight", "Red Border",
];
pub const EFFECTS_ROWS: [&str; 3] = ["Text Shadow", "Glow", "Stroke"];
pub const COLOURS_ROWS: [&str; 2] = ["Fill", "Gradient"];
pub const STYLE_GLYPHS: [&str; 4] = ["B", "I", "U", "S"];
/// Lucide align icons approximated with text glyphs (GPUI 0.2.2 has no Lucide set).
pub const ALIGN_GLYPHS: [&str; 4] = ["☰", "≡", "☷", "≣"];
pub const CASE_LABEL: &str = "As Typed";
pub const EMPTY_MESSAGE: &str = "Select a text or caption clip";
pub const CAPTION_MESSAGE: &str = "Subtitle / caption layers are edited in the Subtitle tab.";

/// Typed view of the React Text panel. One owner per property.
#[derive(Clone, Debug, PartialEq)]
pub struct TextPanelDto {
    pub name: String,
    pub type_label: String,
    pub text: String,
    pub char_count: usize,
    pub font_family: String,
    pub font_weight: String,
    pub font_face: String,
    pub font_size: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TextPanelState {
    Empty,
    Caption { name: String },
    Text(TextPanelDto),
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

impl TextPanelDto {
    /// Pure derivation from the open `details` record. React defaults are the
    /// fallback values in text-section.tsx:90-94 and the panel header.
    pub fn from_details(name: String, clip_type: ClipType, details: &Value) -> TextPanelState {
        if clip_type == ClipType::Caption {
            return TextPanelState::Caption { name };
        }
        let text = str_field(details, "text", "Heading and some body");
        let font_weight = str_field(details, "fontWeight", "400");
        let font_size = num_field(details, "fontSize", 120.0);
        TextPanelState::Text(Self {
            name,
            type_label: format!("{clip_type:?}").to_uppercase(),
            char_count: text.chars().count(),
            text,
            font_family: str_field(details, "fontFamily", "Inter Variable"),
            font_face: face_for_weight(&font_weight).to_string(),
            font_weight,
            font_size,
        })
    }

    pub fn from_clip(clip: Option<&Clip>) -> TextPanelState {
        match clip {
            None => TextPanelState::Empty,
            Some(clip) => {
                let name = if clip.name.is_empty() {
                    "Text".to_string()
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
    fn defaults_match_react_text_clip() {
        let state = TextPanelDto::from_details(
            "test-video.mp4".into(),
            ClipType::Video,
            &json!({}),
        );
        match state {
            TextPanelState::Text(dto) => {
                assert_eq!(dto.name, "test-video.mp4");
                assert_eq!(dto.type_label, "VIDEO");
                assert_eq!(dto.text, "Heading and some body");
                assert_eq!(dto.char_count, 21);
                assert_eq!(dto.font_family, "Inter Variable");
                assert_eq!(dto.font_weight, "400");
                assert_eq!(dto.font_face, "Regular");
                assert_eq!(dto.font_size, 120.0);
            }
            other => panic!("expected Text state"),
        }
    }

    #[test]
    fn details_override_defaults() {
        let details = json!({
            "text": "ABC",
            "fontSize": 48,
            "fontWeight": "700",
            "fontFamily": "Georgia"
        });
        match TextPanelDto::from_details("T".into(), ClipType::Text, &details) {
            TextPanelState::Text(dto) => {
                assert_eq!(dto.char_count, 3);
                assert_eq!(dto.font_size, 48.0);
                assert_eq!(dto.font_face, "Bold");
                assert_eq!(dto.font_family, "Georgia");
            }
            other => panic!("expected Text state"),
        }
    }

    #[test]
    fn empty_and_caption_branches_are_exact() {
        assert_eq!(TextPanelDto::from_clip(None), TextPanelState::Empty);
        let caption = TextPanelDto::from_details("Cap".into(), ClipType::Caption, &json!({}));
        assert_eq!(caption, TextPanelState::Caption { name: "Cap".into() });
    }

    #[test]
    fn section_order_and_chip_counts_are_exact() {
        assert_eq!(SECTION_ORDER.len(), 8);
        assert_eq!(SECTION_ORDER[0], "Edit");
        assert_eq!(SECTION_ORDER[7], "Animations");
        assert_eq!(TITLE_CHIPS.len() + IMPACT_CHIPS.len() + TREATMENT_CHIPS.len(), 9);
        assert_eq!(EFFECTS_ROWS[0], "Text Shadow");
        assert_eq!(EFFECTS_ROWS[2], "Stroke");
        assert_eq!(COLOURS_ROWS, ["Fill", "Gradient"]);
    }
}
