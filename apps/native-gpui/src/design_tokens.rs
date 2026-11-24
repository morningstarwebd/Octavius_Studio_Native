//! Single owner of the Octavius dark design tokens used by the GPUI shell.
//! Values are copied verbatim from apps/editor-ui/src/app/globals.css.
//! No panel module may contain a raw hex colour.

use gpui::Rgba;

pub const BACKGROUND_HEX: u32 = 0x101014;
pub const FOREGROUND_HEX: u32 = 0xE6E6EC;
pub const MUTED_FOREGROUND_HEX: u32 = 0x9999A6;
pub const CARD_HEX: u32 = 0x17171C;
pub const POPOVER_HEX: u32 = 0x202027;
pub const SECONDARY_HEX: u32 = 0x1E1E26;
pub const MUTED_HEX: u32 = 0x1B1B21;
pub const BORDER_HEX: u32 = 0x34343E;
pub const INPUT_HEX: u32 = 0x202027;
pub const PRIMARY_HEX: u32 = 0xA78BFA;
pub const DESTRUCTIVE_HEX: u32 = 0xff6b61;
pub const ACCENT_DEEP_HEX: u32 = 0x7C5CFF;
pub const PLAYHEAD_HEX: u32 = 0xEF4444;
/// Slightly darker than the app background: video stage / ruler surface.
pub const STAGE_HEX: u32 = 0x0A0A0D;
/// Muted panel surface used by the timeline chrome and tool rail.
pub const PANEL_MUTED_HEX: u32 = 0x141419;
/// Dim secondary text (placeholders, inactive labels).
pub const MUTED_DIM_HEX: u32 = 0x6E6E79;
/// Inactive toolbar icon color (editing-toolbar.tsx, media-toolbar.tsx).
pub const TOOL_ICON_HEX: u32 = 0x9A9AA3;
/// Media toolbar button background (media-toolbar.tsx).
pub const TOOL_BUTTON_BG_HEX: u32 = 0x1B1B22;
/// Media toolbar bar background (media-toolbar.tsx `bg-[#0d0e0f]/95`).
pub const MEDIA_TOOLBAR_HEX: u32 = 0x0D0E0F;
/// Timeline surface (timeline.tsx `bg-[#0b0c0c]`).
pub const TIMELINE_SURFACE_HEX: u32 = 0x0B0C0C;
/// Ruler label color (ruler.tsx).
pub const RULER_LABEL_HEX: u32 = 0xB9B9C4;
/// Video Scopes window background (video-scopes-panel/part_01.tsx).
pub const SCOPES_BG_HEX: u32 = 0x111214;
/// Export button background / text (navbar.tsx).
pub const EXPORT_BG_HEX: u32 = 0xA78BFA;
pub const EXPORT_TEXT_HEX: u32 = 0x1B1430;
/// Text-tab decorative treatment colours (text-section.tsx DECORATIVE_TREATMENTS).
pub const TREATMENT_CYAN_HEX: u32 = 0x00FFFF;
pub const TREATMENT_YELLOW_HEX: u32 = 0xFFDE00;
pub const TREATMENT_RED_HEX: u32 = 0xFF3333;
/// `bg-foreground/10` — selected recording-tool button (recordly-inspector.tsx).
pub const FOREGROUND_10_HEX: u32 = 0xE6E6EC1A;
/// `bg-foreground/[0.08]` — default ActionButton (controls.tsx:247).
pub const FOREGROUND_8_HEX: u32 = 0xE6E6EC14;

pub fn background() -> Rgba {
    gpui::rgb(BACKGROUND_HEX)
}
pub fn foreground() -> Rgba {
    gpui::rgb(FOREGROUND_HEX)
}
pub fn muted_foreground() -> Rgba {
    gpui::rgb(MUTED_FOREGROUND_HEX)
}
pub fn card() -> Rgba {
    gpui::rgb(CARD_HEX)
}
pub fn popover() -> Rgba {
    gpui::rgb(POPOVER_HEX)
}
pub fn secondary() -> Rgba {
    gpui::rgb(SECONDARY_HEX)
}
pub fn muted() -> Rgba {
    gpui::rgb(MUTED_HEX)
}
pub fn border() -> Rgba {
    gpui::rgb(BORDER_HEX)
}
pub fn input() -> Rgba {
    gpui::rgb(INPUT_HEX)
}
pub fn primary() -> Rgba {
    gpui::rgb(PRIMARY_HEX)
}
pub fn destructive() -> Rgba {
    gpui::rgb(DESTRUCTIVE_HEX)
}
pub fn accent_deep() -> Rgba {
    gpui::rgb(ACCENT_DEEP_HEX)
}
pub fn playhead() -> Rgba {
    gpui::rgb(PLAYHEAD_HEX)
}
pub fn stage() -> Rgba {
    gpui::rgb(STAGE_HEX)
}
pub fn panel_muted() -> Rgba {
    gpui::rgb(PANEL_MUTED_HEX)
}
pub fn muted_dim() -> Rgba {
    gpui::rgb(MUTED_DIM_HEX)
}
pub fn tool_icon() -> Rgba {
    gpui::rgb(TOOL_ICON_HEX)
}
pub fn tool_button_bg() -> Rgba {
    gpui::rgb(TOOL_BUTTON_BG_HEX)
}
pub fn media_toolbar() -> Rgba {
    gpui::rgb(MEDIA_TOOLBAR_HEX)
}
pub fn timeline_surface() -> Rgba {
    gpui::rgb(TIMELINE_SURFACE_HEX)
}
pub fn ruler_label() -> Rgba {
    gpui::rgb(RULER_LABEL_HEX)
}
pub fn scopes_bg() -> Rgba {
    gpui::rgb(SCOPES_BG_HEX)
}
pub fn export_bg() -> Rgba {
    gpui::rgb(EXPORT_BG_HEX)
}
pub fn export_text() -> Rgba {
    gpui::rgb(EXPORT_TEXT_HEX)
}
pub fn treatment_cyan() -> Rgba {
    gpui::rgb(TREATMENT_CYAN_HEX)
}
pub fn treatment_yellow() -> Rgba {
    gpui::rgb(TREATMENT_YELLOW_HEX)
}
pub fn treatment_red() -> Rgba {
    gpui::rgb(TREATMENT_RED_HEX)
}
pub fn foreground_10() -> Rgba {
    gpui::rgba(FOREGROUND_10_HEX)
}
pub fn foreground_8() -> Rgba {
    gpui::rgba(FOREGROUND_8_HEX)
}

/// Control text size from globals.css (10-11px range).
pub const CONTROL_TEXT_PX: f32 = 11.0;
/// Input text size from globals.css.
pub const INPUT_TEXT_PX: f32 = 12.0;
/// --radius 0.5rem, expressed in px.
pub const PANEL_RADIUS_PX: f32 = 8.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_match_live_css() {
        assert_eq!(BACKGROUND_HEX, 0x101014);
        assert_eq!(FOREGROUND_HEX, 0xE6E6EC);
        assert_eq!(MUTED_FOREGROUND_HEX, 0x9999A6);
        assert_eq!(CARD_HEX, 0x17171C);
        assert_eq!(POPOVER_HEX, 0x202027);
        assert_eq!(SECONDARY_HEX, 0x1E1E26);
        assert_eq!(MUTED_HEX, 0x1B1B21);
        assert_eq!(BORDER_HEX, 0x34343E);
        assert_eq!(INPUT_HEX, 0x202027);
        assert_eq!(PRIMARY_HEX, 0xA78BFA);
        assert_eq!(DESTRUCTIVE_HEX, 0xff6b61);
        assert_eq!(ACCENT_DEEP_HEX, 0x7C5CFF);
        assert_eq!(PLAYHEAD_HEX, 0xEF4444);
        assert_eq!(STAGE_HEX, 0x0A0A0D);
        assert_eq!(PANEL_MUTED_HEX, 0x141419);
        assert_eq!(MUTED_DIM_HEX, 0x6E6E79);
        assert_eq!(TOOL_ICON_HEX, 0x9A9AA3);
        assert_eq!(TOOL_BUTTON_BG_HEX, 0x1B1B22);
        assert_eq!(MEDIA_TOOLBAR_HEX, 0x0D0E0F);
        assert_eq!(TIMELINE_SURFACE_HEX, 0x0B0C0C);
        assert_eq!(RULER_LABEL_HEX, 0xB9B9C4);
        assert_eq!(SCOPES_BG_HEX, 0x111214);
        assert_eq!(EXPORT_BG_HEX, 0xA78BFA);
        assert_eq!(EXPORT_TEXT_HEX, 0x1B1430);
        assert_eq!(TREATMENT_CYAN_HEX, 0x00FFFF);
        assert_eq!(TREATMENT_YELLOW_HEX, 0xFFDE00);
        assert_eq!(TREATMENT_RED_HEX, 0xFF3333);
        assert_eq!(FOREGROUND_10_HEX, 0xE6E6EC1A);
        assert_eq!(FOREGROUND_8_HEX, 0xE6E6EC14);
    }

    #[test]
    fn typography_and_radius_match_live_css() {
        assert_eq!(CONTROL_TEXT_PX, 11.0);
        assert_eq!(INPUT_TEXT_PX, 12.0);
        assert_eq!(PANEL_RADIUS_PX, 8.0);
    }
}
