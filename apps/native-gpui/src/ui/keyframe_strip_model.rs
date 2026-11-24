//! Tests for the Keyframe Editor strip's hidden-by-default contract and
//! geometry. Ground truth: `panels/keyframe-editor-strip.tsx:6-16,41-48`.

#[cfg(test)]
mod tests {
    use crate::geometry::{
        KEYFRAME_DEFAULT_H, KEYFRAME_HEADER_H, KEYFRAME_LANE_H, KEYFRAME_LEFT_COL,
        KEYFRAME_MAX_H, KEYFRAME_MIN_H, KEYFRAME_RULER_H,
    };
    use crate::ui::panel_visibility::PanelVisibility;

    #[test]
    fn strip_geometry_matches_react_constants() {
        assert_eq!(KEYFRAME_LEFT_COL, 176.0);
        assert_eq!(KEYFRAME_MIN_H, 150.0);
        assert_eq!(KEYFRAME_MAX_H, 320.0);
        assert_eq!(KEYFRAME_DEFAULT_H, 210.0);
        assert_eq!(KEYFRAME_HEADER_H, 30.0);
        assert_eq!(KEYFRAME_LANE_H, 26.0);
        assert_eq!(KEYFRAME_RULER_H, 22.0);
    }

    #[test]
    fn strip_is_hidden_by_default() {
        let visibility = PanelVisibility::default();
        assert!(!visibility.keyframes_open);
    }
}
