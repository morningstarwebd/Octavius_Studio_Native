//! Constants and tests for the Curve panel empty state.
//! Ground truth: `curves/graph/curve-tab.tsx:245-320,449-452` and
//! `captures/react/S010_curve.png`.

pub const EMPTY_TITLE: &str = "No animated properties\non this clip";
pub const EMPTY_HELPER: &str =
    "Enable keyframing on any property (at least two keyframes) to edit its curve.";
pub const ADD_KEYFRAMES: &str = "Add Keyframes";
pub const PROPERTY_LABEL: &str = "Property";
pub const PROPERTY_PLACEHOLDER: &str = "Select property";
pub const TYPE_LABEL: &str = "VIDEO";
pub const FOOTER_ACTIONS: [&str; 3] = ["Reset", "Revert", "Apply"];
pub const CURVE_DOT_COLOR_HEX: u32 = 0xA78BFA;
pub const CLIP_COLOR_HEX: u32 = 0xA78BFA;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_state_strings_are_exact() {
        assert_eq!(EMPTY_TITLE, "No animated properties\non this clip");
        assert_eq!(
            EMPTY_HELPER,
            "Enable keyframing on any property (at least two keyframes) to edit its curve."
        );
        assert_eq!(ADD_KEYFRAMES, "Add Keyframes");
        assert_eq!(PROPERTY_LABEL, "Property");
        assert_eq!(PROPERTY_PLACEHOLDER, "Select property");
        assert_eq!(TYPE_LABEL, "VIDEO");
        assert_eq!(FOOTER_ACTIONS, ["Reset", "Revert", "Apply"]);
    }
}
