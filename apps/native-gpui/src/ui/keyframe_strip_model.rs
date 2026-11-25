//! Tests for the Keyframe Editor strip's hidden-by-default contract and
//! geometry. Ground truth: `panels/keyframe-editor-strip.tsx:6-16,41-48`.
//! P11: strip tool identities are mapped to the same typed keyframe controls
//! used by the panel. The tool chrome lives in `shell.rs` (P10/P11 owner's
//! file, outside this panel's write scope); the mapping is owned here.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripTool {
    Prev,
    Add,
    Next,
    Delete,
    ZoomOut,
    ZoomIn,
    Close,
}

impl StripTool {
    /// Tool ids are the literal `.id(...)` values in `shell.rs::keyframe_strip`.
    pub fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "kf-prev" => Self::Prev,
            "kf-add" => Self::Add,
            "kf-next" => Self::Next,
            "kf-delete" => Self::Delete,
            "kf-zoom-out" => Self::ZoomOut,
            "kf-zoom-in" => Self::ZoomIn,
            "keyframe-strip-close" => Self::Close,
            _ => return None,
        })
    }

    /// Only the four editing tools map to real keyframe commands; zoom and
    /// close are local view state and must dispatch nothing.
    pub fn dispatches_command(self) -> bool {
        matches!(self, Self::Prev | Self::Add | Self::Next | Self::Delete)
    }
}

pub const STRIP_TOOL_IDS: [&str; 7] = [
    "kf-prev", "kf-add", "kf-next", "kf-delete", "kf-zoom-out", "kf-zoom-in", "keyframe-strip-close",
];

#[cfg(test)]
mod tests {
    use crate::geometry::{
        KEYFRAME_DEFAULT_H, KEYFRAME_HEADER_H, KEYFRAME_LANE_H, KEYFRAME_LEFT_COL,
        KEYFRAME_MAX_H, KEYFRAME_MIN_H, KEYFRAME_RULER_H,
    };
    use crate::ui::keyframes_panel::keyframes_actions::{strip_tool_control, KeyframeControl};
    use crate::ui::panel_visibility::PanelVisibility;
    use super::*;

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

    #[test]
    fn every_strip_tool_has_a_typed_mapping() {
        let mapped: Vec<StripTool> = STRIP_TOOL_IDS.iter()
            .map(|id| StripTool::from_id(id).expect("shell tool id must be mapped"))
            .collect();
        assert_eq!(mapped.len(), 7);
        assert_eq!(mapped.iter().filter(|t| t.dispatches_command()).count(), 4);
        assert!(!StripTool::ZoomIn.dispatches_command());
        assert!(!StripTool::ZoomOut.dispatches_command());
        assert!(!StripTool::Close.dispatches_command());
        assert!(StripTool::from_id("not-a-tool").is_none());
    }

    #[test]
    fn strip_tools_map_to_typed_panel_controls() {
        assert_eq!(strip_tool_control(StripTool::Prev), Some(KeyframeControl::PrevKeyframe));
        assert_eq!(strip_tool_control(StripTool::Add), Some(KeyframeControl::AddKeyframe));
        assert_eq!(strip_tool_control(StripTool::Next), Some(KeyframeControl::NextKeyframe));
        assert_eq!(strip_tool_control(StripTool::Delete), Some(KeyframeControl::DeleteKeyframe));
        assert_eq!(strip_tool_control(StripTool::ZoomIn), None);
        assert_eq!(strip_tool_control(StripTool::ZoomOut), None);
        assert_eq!(strip_tool_control(StripTool::Close), None);
    }
}
