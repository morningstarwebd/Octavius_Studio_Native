//! Toolbar contracts — TS-EXACT port of editing/media/timeline toolbars.
//!
//! TS sources (N1):
//! - `editing-toolbar.tsx`: 8 tools (select V, trackSelect A, rippleEdit B,
//!   razor C, pen P, rectangle R, hand H, text T); rail w-11 (44px),
//!   bg #0E0E12, buttons w-8 h-8; C re-press splits at playhead; T adds text;
//!   Delete/Backspace deletes; cursor + `data-tool` on body.
//! - `timeline-toolbar.tsx`: 9 local tools (select V, cut C, rippleEdit B,
//!   trackSelect A, slip Y, pen P, rectangle R, hand H, text T) + delete
//!   button (disabled when selection empty). Local state, NOT engine tools.
//! - `media-toolbar.tsx`: ToolButton 32×32 + volume 0–200% (unity tick 50%),
//!   double-click mute toggle, slider portal z-10010 anchored to button,
//!   waveform meter toggle, videos/images/audios dropdowns, snapshot noop.

use serde::{Deserialize, Serialize};

/// Engine tool ids (editing-toolbar `EditorTool` = UiState activeTool).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineTool {
    pub id: &'static str,
    pub label: &'static str,
    pub shortcut: &'static str,
}

pub const ENGINE_TOOLS: [EngineTool; 8] = [
    EngineTool {
        id: "select",
        label: "Selection Tool",
        shortcut: "V",
    },
    EngineTool {
        id: "trackSelect",
        label: "Track Select Forward",
        shortcut: "A",
    },
    EngineTool {
        id: "rippleEdit",
        label: "Ripple Edit Tool",
        shortcut: "B",
    },
    EngineTool {
        id: "razor",
        label: "Razor Tool",
        shortcut: "C",
    },
    EngineTool {
        id: "pen",
        label: "Pen Tool",
        shortcut: "P",
    },
    EngineTool {
        id: "rectangle",
        label: "Rectangle Tool",
        shortcut: "R",
    },
    EngineTool {
        id: "hand",
        label: "Hand Tool",
        shortcut: "H",
    },
    EngineTool {
        id: "text",
        label: "Text Tool",
        shortcut: "T",
    },
];

/// Timeline-toolbar local tool ids (NOT engine tools; N14 owns behavior).
pub const TIMELINE_TOOLS: [(&str, &str, &str); 9] = [
    ("select", "Selection", "V"),
    ("cut", "Cut", "C"),
    ("rippleEdit", "Ripple Edit", "B"),
    ("trackSelect", "Track Select", "A"),
    ("slip", "Slip", "Y"),
    ("pen", "Pen", "P"),
    ("rectangle", "Rectangle", "R"),
    ("hand", "Hand", "H"),
    ("text", "Text", "T"),
];

/// Media-toolbar volume contract (VolumeSlider + handleVolumeChange).
pub const VOLUME_MIN: f64 = 0.0;
pub const VOLUME_MAX: f64 = 200.0;
pub const VOLUME_UNITY: f64 = 100.0;

/// Clamp + round to whole percent (TS `Math.max(0,Math.min(200,Math.round(v)))`).
pub fn clamp_volume(v: f64) -> f64 {
    v.clamp(VOLUME_MIN, VOLUME_MAX).round()
}

/// Media-toolbar tool order (left→right in the scroll row).
pub const MEDIA_TOOLS: [&str; 9] = [
    "upload", "text", "videos", "captions", "images", "audios", "snapshot", "volume", "waveform",
];

#[cfg(test)]
mod tests {
    use super::*;
    /// N1: tool ids/shortcuts match TS exactly (keyboard map in N14).
    #[test]
    fn engine_tool_ids_match_editing_toolbar() {
        let ids: Vec<&str> = ENGINE_TOOLS.iter().map(|t| t.id).collect();
        assert_eq!(
            ids,
            vec![
                "select",
                "trackSelect",
                "rippleEdit",
                "razor",
                "pen",
                "rectangle",
                "hand",
                "text"
            ]
        );
        assert_eq!(ENGINE_TOOLS[3].shortcut, "C");
    }
    #[test]
    fn volume_clamp_matches_handle_volume_change() {
        assert_eq!(clamp_volume(250.0), 200.0);
        assert_eq!(clamp_volume(-5.0), 0.0);
        assert_eq!(clamp_volume(99.6), 100.0);
    }
}
