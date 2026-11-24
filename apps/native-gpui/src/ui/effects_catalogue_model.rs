//! Constants and tests for the Effects catalogue tab.
//! Ground truth: `effects-tab/part_02.tsx:397-465`,
//! `data/video-effects/constants.ts:3-9`, and
//! `captures/react/S003_media_effects.png`.

pub const TAB_LABELS: [&str; 3] = ["Effects", "Audio", "Transitions"];
pub const TAB_COUNTS: [usize; 3] = [122, 32, 112];
pub const SEARCH_PLACEHOLDER: &str = "Search effects…";
pub const FOOTER_HINT: &str = "Double-click to apply · Drag to clip";

pub const GROUP_LABELS: [&str; 21] = [
    "Adjust", "Blur & Sharpen", "Color Correction", "Channel", "Distort",
    "Film Impact Essential FX", "Film Impact Lights & Blurs FX", "Film Impact Motion FX",
    "Film Impact Tools FX", "Stylize", "Transform", "Perspective", "Time", "Generate",
    "Keying", "Lights & Glows", "Noise & Grain", "Image Control", "Immersive Video",
    "Transition Effect", "Utility",
];

/// Counts from `data/video-effects/**` parsed by `verify/count_effects.py`.
pub const GROUP_COUNTS: [usize; 21] = [
    4, 10, 9, 1, 9, 7, 9, 1, 0, 15, 13, 3, 2, 8, 5, 9, 1, 8, 0, 0, 8,
];

pub const ADJUST_ROWS: [&str; 4] = [
    "Extract [Rust]",
    "Levels [Rust]",
    "Lighting Effects [Rust]",
    "ProcAmp [Rust]",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_rail_counts_are_exact() {
        assert_eq!(TAB_LABELS, ["Effects", "Audio", "Transitions"]);
        assert_eq!(TAB_COUNTS, [122, 32, 112]);
        assert_eq!(SEARCH_PLACEHOLDER, "Search effects…");
        assert_eq!(FOOTER_HINT, "Double-click to apply · Drag to clip");
    }

    #[test]
    fn groups_and_adjust_rows_are_exact() {
        assert_eq!(GROUP_LABELS.len(), 21);
        assert_eq!(GROUP_COUNTS.len(), 21);
        assert_eq!(GROUP_LABELS[0], "Adjust");
        assert_eq!(GROUP_LABELS[1], "Blur & Sharpen");
        assert_eq!(GROUP_COUNTS[1], 10);
        assert_eq!(ADJUST_ROWS.len(), 4);
        assert_eq!(ADJUST_ROWS[0], "Extract [Rust]");
        assert_eq!(ADJUST_ROWS[3], "ProcAmp [Rust]");
    }
}
