//! Reveal / mask technology.
//!
//! The animation engine answers "what is the progress at this frame?" —
//! this module answers "which pixels are visible at that progress?".
//!
//! Preview reference: CSS `clip-path: inset(0 X% 0 0)` on the typography
//! wrapper (typewriter gallery preset) reveals the block left→right.

/// Which reveal technology is active. Extensible: geometric masks, shape
/// reveals, etc. land here as new variants instead of polluting animation
/// or glyph code.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RevealKind {
    None,
    /// Horizontal wipe: visible region = `[block_left, block_left + p * width]`.
    HorizontalWipe,
}

/// Convert a container wipe progress into a per-word cut position.
///
/// `word` spans `(left, right)` in canvas x; the wipe line is
/// `block_left + p * block_width`. Returns the absolute cut x, or `None`
/// when the whole word is already fully revealed.
pub fn word_cut_x(
    kind: RevealKind,
    p: f64,
    block_left: f64,
    block_width: f64,
    _word_left: f64,
    word_right: f64,
) -> Option<f64> {
    match kind {
        RevealKind::None => None,
        RevealKind::HorizontalWipe => {
            let cut = block_left + p.clamp(0.0, 1.0) * block_width;
            if cut >= word_right {
                None // fully revealed
            } else {
                Some(cut)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_is_fully_revealed() {
        assert_eq!(
            word_cut_x(RevealKind::None, 0.0, 0.0, 100.0, 10.0, 20.0),
            None
        );
    }

    #[test]
    fn wipe_zero_hides_everything() {
        assert_eq!(
            word_cut_x(RevealKind::HorizontalWipe, 0.0, 0.0, 100.0, 10.0, 20.0),
            Some(0.0)
        );
    }

    #[test]
    fn wipe_full_reveals_everything() {
        assert_eq!(
            word_cut_x(RevealKind::HorizontalWipe, 1.0, 0.0, 100.0, 10.0, 20.0),
            None
        );
    }

    #[test]
    fn partial_wipe_cuts_mid_word() {
        // block width 100, progress 0.5 → cut at 50; word spans 40..60.
        assert_eq!(
            word_cut_x(RevealKind::HorizontalWipe, 0.5, 0.0, 100.0, 40.0, 60.0),
            Some(50.0)
        );
    }
}
