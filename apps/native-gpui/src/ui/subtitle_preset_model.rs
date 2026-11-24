//! Constants and tests for the Subtitle/Presets gallery.
//! Ground truth: `preset-gallery-panel.tsx:47,276-305` and
//! `data/caption-templates.ts` (first four entries visible in S007).
//! No rendering here.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaptionPresetDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub color: u32,
}

pub const CAPTION_PRESETS: &[CaptionPresetDef] = &[
    CaptionPresetDef { id: "kalakar-glow", name: "Kalakar Glow", category: "neon", color: 0xC8FF00 },
    CaptionPresetDef { id: "kalakar", name: "Kalakar", category: "neon", color: 0xC8FF00 },
    CaptionPresetDef { id: "deep-glow", name: "Deep Glow", category: "neon", color: 0xFF00FF },
    CaptionPresetDef { id: "kalakar-word", name: "Kalakar Word", category: "neon", color: 0xFFFFFF },
    CaptionPresetDef { id: "kalakar-shadow", name: "Kalakar Shadow", category: "bold", color: 0xFE9C03 },
    CaptionPresetDef { id: "hormozi-style", name: "Hormozi Style", category: "bold", color: 0x97DE25 },
    CaptionPresetDef { id: "double-trouble", name: "Double Trouble", category: "bold", color: 0xFFFFFF },
    CaptionPresetDef { id: "devin-jatho", name: "Devin Jatho", category: "bold", color: 0xFFE600 },
    CaptionPresetDef { id: "black-punch", name: "Black Punch", category: "bold", color: 0xFFFFFF },
    CaptionPresetDef { id: "tabahi", name: "Tabahi", category: "bold", color: 0xFF3B30 },
    CaptionPresetDef { id: "seedha-saadha", name: "Seedha Saadha", category: "bold", color: 0x34C759 },
    CaptionPresetDef { id: "ziada", name: "Ziada", category: "bold", color: 0xAF52DE },
    CaptionPresetDef { id: "mota", name: "Mota", category: "bold", color: 0xFF9500 },
    CaptionPresetDef { id: "ali-abdaal", name: "Ali Abdaal", category: "bold", color: 0x5856D6 },
    CaptionPresetDef { id: "clean-motion", name: "Clean Motion", category: "minimal", color: 0xFFFFFF },
    CaptionPresetDef { id: "clean-glow-style", name: "Clean Glow Style", category: "minimal", color: 0x00FFFF },
    CaptionPresetDef { id: "kalakar-clean", name: "Kalakar Clean", category: "minimal", color: 0xFFFFFF },
    CaptionPresetDef { id: "search-bar", name: "Search Bar", category: "minimal", color: 0xFFFFFF },
    CaptionPresetDef { id: "dull", name: "Dull", category: "minimal", color: 0x8E8E93 },
    CaptionPresetDef { id: "bubble-style", name: "Bubble Style", category: "minimal", color: 0x30D158 },
    CaptionPresetDef { id: "editing-skool", name: "Editing Skool", category: "viral", color: 0xFFD60A },
    CaptionPresetDef { id: "mr-beast-style-1", name: "Mr Beast Style 1", category: "viral", color: 0x00E5FF },
    CaptionPresetDef { id: "mr-beast-style-2", name: "Mr Beast Style 2", category: "viral", color: 0xFF2D55 },
    CaptionPresetDef { id: "highlighted-word", name: "Highlighted Word", category: "viral", color: 0xFFD700 },
    CaptionPresetDef { id: "top-up", name: "Top Up", category: "viral", color: 0x64D2FF },
    CaptionPresetDef { id: "zero-gravity", name: "Zero Gravity", category: "viral", color: 0xBF5AF2 },
    CaptionPresetDef { id: "delhi", name: "Delhi", category: "viral", color: 0xFF453A },
    CaptionPresetDef { id: "iman-gadzhi", name: "Iman Gadzhi", category: "cinematic", color: 0xE5A93C },
    CaptionPresetDef { id: "pixelated-word", name: "Pixelated Word", category: "creator", color: 0x5E5CE6 },
    CaptionPresetDef { id: "liquid-glass", name: "Liquid Glass", category: "glass", color: 0x70D7FF },
];

pub const PREVIEW_HEIGHT_PX: f32 = 120.0;
pub const PREVIEW_TEXT: &str = "YOUR TEXT HERE";
pub const PREVIEW_BG_HEX: u32 = 0x0E0E12;
pub const FOOTER_PAD_X_PX: f32 = 10.0;
pub const FOOTER_PAD_Y_PX: f32 = 8.0;
pub const FOOTER_NAME_PX: f32 = 9.0;
pub const FOOTER_CATEGORY_PX: f32 = 8.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_four_presets_match_react_s007() {
        assert_eq!(CAPTION_PRESETS.len(), 30);
        assert_eq!(CAPTION_PRESETS[0].name, "Kalakar Glow");
        assert_eq!(CAPTION_PRESETS[0].category, "neon");
        assert_eq!(CAPTION_PRESETS[1].name, "Kalakar");
        assert_eq!(CAPTION_PRESETS[2].name, "Deep Glow");
        assert_eq!(CAPTION_PRESETS[3].name, "Kalakar Word");
        assert_eq!(CAPTION_PRESETS[0].id, "kalakar-glow");
    }

    #[test]
    fn card_geometry_matches_react_inline_styles() {
        assert_eq!(PREVIEW_HEIGHT_PX, 120.0);
        assert_eq!(PREVIEW_TEXT, "YOUR TEXT HERE");
        assert_eq!(PREVIEW_BG_HEX, 0x0E0E12);
        assert_eq!(FOOTER_PAD_X_PX, 10.0);
        assert_eq!(FOOTER_PAD_Y_PX, 8.0);
        assert_eq!(FOOTER_NAME_PX, 9.0);
        assert_eq!(FOOTER_CATEGORY_PX, 8.0);
    }
}
