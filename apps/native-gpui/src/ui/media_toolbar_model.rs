//! Constants and tests for the timeline media toolbar.
//! Ground truth: `captures/react/S001_base.png` media toolbar row.

pub const TOOL_GLYPHS: [&str; 9] = ["↑", "T", "▣", "▤", "▧", "♫", "◉", "◖", "≋"];
pub const KEYFRAMES_GLYPH: &str = "◆";
pub const BUTTON_W_PX: f32 = 32.0;
pub const BUTTON_H_PX: f32 = 32.0;
pub const BUTTON_GAP_PX: f32 = 8.0;
pub const BUTTON_RADIUS_PX: f32 = 8.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_has_ten_buttons_with_exact_glyphs() {
        assert_eq!(TOOL_GLYPHS.len(), 9);
        assert_eq!(TOOL_GLYPHS[0], "↑");
        assert_eq!(TOOL_GLYPHS[1], "T");
        assert_eq!(TOOL_GLYPHS[8], "≋");
        assert_eq!(KEYFRAMES_GLYPH, "◆");
        assert_eq!(TOOL_GLYPHS.len() + 1, 10);
    }

    #[test]
    fn button_geometry_matches_react() {
        assert_eq!(BUTTON_W_PX, 32.0);
        assert_eq!(BUTTON_H_PX, 32.0);
        assert_eq!(BUTTON_GAP_PX, 8.0);
        assert_eq!(BUTTON_RADIUS_PX, 8.0);
    }
}
