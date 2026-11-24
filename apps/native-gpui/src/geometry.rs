//! Pure geometry constants for the 1600x900 Octavius edit workspace.
//! Source: apps/editor-ui layout contracts + verify/N1_SHELL.md (logical px).

pub const WINDOW_WIDTH: f32 = 1600.0;
pub const WINDOW_HEIGHT: f32 = 900.0;

pub const NAVBAR_HEIGHT: f32 = 48.0;
/// `px-3` (12px) horizontal padding on the navbar root.
pub const NAVBAR_PAD_X: f32 = 12.0;
/// `pt-2` on the editor layout root in editor.tsx.
pub const LAYOUT_TOP_PAD: f32 = 8.0;
/// ResizableHandle is `w-2` = 8px horizontally, but vertical handles are 16px
/// due to `data-[panel-group-direction=vertical]:h-4` overriding `h-2` in the React layout.
pub const PANEL_GAP: f32 = 8.0;
pub const PANEL_GAP_VERTICAL: f32 = 16.0;
pub const RULER_HEIGHT: f32 = 28.0;
pub const TRACK_LABEL_WIDTH: f32 = 140.0;
pub const GROUP_SEPARATOR_HEIGHT: f32 = 4.0;
pub const RESIZE_HANDLE: f32 = 8.0;
pub const RESIZE_HANDLE_VERTICAL: f32 = 16.0;

/// Timeline chrome (timeline-header-toolbar.tsx / header.tsx).
pub const TIMELINE_HEADER_HEIGHT: f32 = 50.0;
pub const TIMELINE_QUICK_BAR_HEIGHT: f32 = 24.0;
/// Timeline playhead (playhead.tsx).
pub const PLAYHEAD_WIDTH: f32 = 14.0;
pub const PLAYHEAD_DIAMOND_W: f32 = 12.0;
pub const PLAYHEAD_DIAMOND_H: f32 = 10.0;
/// Default zoom 0.1 → 10 px/sec (engine/time-scale.ts).
pub const PX_PER_SECOND: f32 = 10.0;

/// Double-click expansion (panel-expand-animation.ts).
pub const EXPAND_MAX_W: f32 = 800.0;
pub const EXPAND_MAX_W_TIMELINE: f32 = 1440.0;
pub const EXPAND_SIDE_MARGIN: f32 = 56.0;
pub const EXPAND_SIDE_MARGIN_TIMELINE: f32 = 32.0;
pub const EXPAND_MAX_H: f32 = 700.0;
pub const EXPAND_V_MARGIN: f32 = 120.0;
pub const EXPAND_NAVBAR_GAP: f32 = 12.0;

/// Keyframe Editor strip (keyframe-editor-strip.tsx).
pub const KEYFRAME_LEFT_COL: f32 = 176.0;
pub const KEYFRAME_DEFAULT_H: f32 = 210.0;
pub const KEYFRAME_MIN_H: f32 = 150.0;
pub const KEYFRAME_MAX_H: f32 = 320.0;
pub const KEYFRAME_HEADER_H: f32 = 30.0;
pub const KEYFRAME_LANE_H: f32 = 26.0;
pub const KEYFRAME_RULER_H: f32 = 22.0;
pub const KEYFRAME_RESIZE_H: f32 = 5.0;

/// Video Scopes floating window (video-scopes-panel/part_01.tsx).
pub const SCOPES_X: f32 = 80.0;
pub const SCOPES_Y: f32 = 80.0;
pub const SCOPES_W: f32 = 600.0;
pub const SCOPES_H: f32 = 500.0;

/// Outer split: left / center / right. The optional AI panel is a dock and is
/// not part of this three-column contract.
pub const OUTER_SPLIT: [f32; 3] = [25.0, 55.0, 20.0];
pub const LEFT_SPLIT: [f32; 2] = [59.0, 41.0];
pub const CENTER_SPLIT: [f32; 2] = [60.0, 40.0];
pub const TOP_SPLIT: [f32; 2] = [70.0, 30.0];

/// Split a total length by percentages, with the rounding remainder assigned
/// to the last segment so the parts always sum exactly to the total.
pub fn split_px(total: f32, ratios: &[f32]) -> Vec<f32> {
    let sum: f32 = ratios.iter().sum();
    if sum <= 0.0 || ratios.is_empty() {
        return Vec::new();
    }
    let mut parts: Vec<f32> = ratios
        .iter()
        .map(|ratio| (total * ratio / sum).floor())
        .collect();
    let assigned: f32 = parts.iter().sum();
    if let Some(last) = parts.last_mut() {
        *last += total - assigned;
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn outer_split_sums_to_window_width() {
        let parts = split_px(WINDOW_WIDTH, &OUTER_SPLIT);
        assert_eq!(parts.len(), 3);
        assert!(close(parts.iter().sum(), WINDOW_WIDTH));
        assert!(close(parts[0], 400.0));
        assert!(close(parts[1], 880.0));
        assert!(close(parts[2], 320.0));
    }

    #[test]
    fn nested_splits_are_deterministic() {
        assert!(close(split_px(400.0, &LEFT_SPLIT)[0], 236.0));
        assert!(close(split_px(880.0, &CENTER_SPLIT)[0], 528.0));
        assert!(close(split_px(852.0, &TOP_SPLIT)[0], 596.0));
    }

    #[test]
    fn split_rejects_invalid_ratios() {
        assert!(split_px(100.0, &[]).is_empty());
        assert!(split_px(100.0, &[0.0, 0.0]).is_empty());
    }

    #[test]
    fn workspace_constants_match_reference() {
        assert_eq!(NAVBAR_HEIGHT, 48.0);
        assert_eq!(NAVBAR_PAD_X, 12.0);
        assert_eq!(LAYOUT_TOP_PAD, 8.0);
        assert_eq!(PANEL_GAP, 8.0);
        assert_eq!(PANEL_GAP_VERTICAL, 16.0);
        assert_eq!(RULER_HEIGHT, 28.0);
        assert_eq!(TRACK_LABEL_WIDTH, 140.0);
        assert_eq!(RESIZE_HANDLE, 8.0);
        assert_eq!(RESIZE_HANDLE_VERTICAL, 16.0);
    }

    #[test]
    fn timeline_constants_match_react_source() {
        assert_eq!(TIMELINE_HEADER_HEIGHT, 50.0);
        assert_eq!(TIMELINE_QUICK_BAR_HEIGHT, 24.0);
        assert_eq!(PX_PER_SECOND, 10.0);
        assert_eq!(PLAYHEAD_WIDTH, 14.0);
        assert_eq!(PLAYHEAD_DIAMOND_W, 12.0);
        assert_eq!(PLAYHEAD_DIAMOND_H, 10.0);
        assert_eq!(GROUP_SEPARATOR_HEIGHT, 4.0);
    }

    #[test]
    fn panel_constants_match_react_source() {
        assert_eq!(EXPAND_MAX_W, 800.0);
        assert_eq!(EXPAND_MAX_W_TIMELINE, 1440.0);
        assert_eq!(EXPAND_MAX_H, 700.0);
        assert_eq!(KEYFRAME_LEFT_COL, 176.0);
        assert_eq!(KEYFRAME_DEFAULT_H, 210.0);
        assert_eq!(KEYFRAME_HEADER_H, 30.0);
        assert_eq!(KEYFRAME_LANE_H, 26.0);
        assert_eq!(SCOPES_W, 600.0);
        assert_eq!(SCOPES_H, 500.0);
    }
}
