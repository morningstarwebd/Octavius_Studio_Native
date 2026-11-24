//! Constants and tests for the Keyframes panel empty state.
//! Ground truth: `curves/graph/curve-tab.tsx` sibling `panels/keyframe-panel.tsx`
//! and `captures/react/S009_keyframes.png`.

pub const ANIMATION_TRACKS: &str = "Animation tracks";
pub const ANIMATED_COUNT: &str = "0 animated";
pub const MOTION_HEADER: &str = "Motion";
pub const MOTION_PROPERTIES: [&str; 7] = [
    "Position X", "Position Y", "Scale", "Rotation", "Anchor X", "Anchor Y", "Opacity",
];
pub const VISIBLE_MOTION_ROWS: usize = 4;
pub const SELECTED_KEYFRAME: &str = "Selected keyframe";
pub const AUTO_BADGE: &str = "AUTO";
pub const EMPTY_HINT: &str = "Select a property track, then a keyframe, to edit it here.";
pub const NO_KEYFRAMES_HINT: &str =
    "No keyframes yet. Toggle a stopwatch in the Inspector, or pick a property above and press the plus button.";
pub const TIMELINE_HEADER: &str = "Timeline";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyframe_panel_strings_are_exact() {
        assert_eq!(ANIMATION_TRACKS, "Animation tracks");
        assert_eq!(ANIMATED_COUNT, "0 animated");
        assert_eq!(MOTION_HEADER, "Motion");
        assert_eq!(MOTION_PROPERTIES.len(), 7);
        assert_eq!(MOTION_PROPERTIES[0], "Position X");
        assert_eq!(MOTION_PROPERTIES[3], "Rotation");
        assert_eq!(MOTION_PROPERTIES[6], "Opacity");
        assert_eq!(VISIBLE_MOTION_ROWS, 4);
        assert_eq!(SELECTED_KEYFRAME, "Selected keyframe");
        assert_eq!(AUTO_BADGE, "AUTO");
        assert_eq!(EMPTY_HINT, "Select a property track, then a keyframe, to edit it here.");
        assert_eq!(NO_KEYFRAMES_HINT, "No keyframes yet. Toggle a stopwatch in the Inspector, or pick a property above and press the plus button.");
        assert_eq!(TIMELINE_HEADER, "Timeline");
    }
}
