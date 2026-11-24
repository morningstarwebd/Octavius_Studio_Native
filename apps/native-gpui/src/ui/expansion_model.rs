//! Tests for panel expansion geometry and scrim approximation.
//! Ground truth: `panel-expand-animation.ts` and `geometry.rs:32-39`.

#[cfg(test)]
mod tests {
    use crate::geometry::{
        EXPAND_MAX_H, EXPAND_MAX_W, EXPAND_MAX_W_TIMELINE, EXPAND_NAVBAR_GAP,
        EXPAND_SIDE_MARGIN, EXPAND_SIDE_MARGIN_TIMELINE, EXPAND_V_MARGIN,
    };

    #[test]
    fn expansion_constants_match_react_animation() {
        assert_eq!(EXPAND_MAX_W, 800.0);
        assert_eq!(EXPAND_MAX_W_TIMELINE, 1440.0);
        assert_eq!(EXPAND_SIDE_MARGIN, 56.0);
        assert_eq!(EXPAND_SIDE_MARGIN_TIMELINE, 32.0);
        assert_eq!(EXPAND_MAX_H, 700.0);
        assert_eq!(EXPAND_V_MARGIN, 120.0);
        assert_eq!(EXPAND_NAVBAR_GAP, 12.0);
    }
}
