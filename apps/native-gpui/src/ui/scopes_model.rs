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

/// 2x2 card size inside the measured React scope window (`R27_scopes_compare.json`).
pub fn card_size(window_width: f32, window_height: f32) -> (f32, f32) {
    (
        (window_width - GRID_PAD_PX * 2.0 - GRID_GAP_PX) / 2.0,
        (window_height - GRID_PAD_PX * 2.0 - GRID_GAP_PX) / 2.0,
    )
}

pub fn card_origin(index: usize, card_width: f32, card_height: f32) -> (f32, f32) {
    let column = index % 2;
    let row = index / 2;
    (
        GRID_PAD_PX + column as f32 * (card_width + GRID_GAP_PX),
        GRID_PAD_PX + row as f32 * (card_height + GRID_GAP_PX),
    )
}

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

    #[test]
    fn two_by_two_grid_matches_measured_window() {
        let (width, height) = card_size(600.0, 500.0);
        assert_eq!((width, height), (291.0, 241.0));
        assert_eq!(card_origin(0, width, height), (6.0, 6.0));
        assert_eq!(card_origin(1, width, height), (303.0, 6.0));
        assert_eq!(card_origin(2, width, height), (6.0, 253.0));
        assert_eq!(card_origin(3, width, height), (303.0, 253.0));
    }
}
