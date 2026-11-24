//! Typed Video Scopes floating-window contract.
//! Ground truth: `research/05_SCOPES.md:37-288` and
//! `captures/react/S084_video_scopes_window.png`.

/// Exact React window title (`video-scopes-panel/part_01.tsx`).
pub const WINDOW_TITLE: &str = "Video Scopes";

/// 2x2 scope cards in React DOM order: (title, tag).
pub const SCOPE_CARDS: [(&str, &str); 4] = [
    ("Waveform", "Luma"),
    ("RGB Parade", ""),
    ("Vectorscope", "YUV"),
    ("Histogram", ""),
];

/// Grid padding/gap from `getGridStyle` (6px).
pub const GRID_GAP_PX: f32 = 6.0;
pub const GRID_PAD_PX: f32 = 6.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_title_matches_react() {
        assert_eq!(WINDOW_TITLE, "Video Scopes");
    }

    #[test]
    fn scope_cards_match_react_order_and_tags() {
        assert_eq!(SCOPE_CARDS.len(), 4);
        assert_eq!(
            SCOPE_CARDS,
            [
                ("Waveform", "Luma"),
                ("RGB Parade", ""),
                ("Vectorscope", "YUV"),
                ("Histogram", ""),
            ]
        );
        assert_eq!(GRID_GAP_PX, 6.0);
        assert_eq!(GRID_PAD_PX, 6.0);
    }
}
