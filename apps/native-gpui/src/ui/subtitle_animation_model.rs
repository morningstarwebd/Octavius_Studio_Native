//! Constants and tests for the Subtitle/Animations gallery.
//! Ground truth: `animation-gallery-panel/part_01.tsx:17-32,278-340` and
//! `part_02.tsx:132-176`. No rendering here.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimationCardDef {
    pub name: &'static str,
    pub category: &'static str,
    pub key: &'static str,
}

/// None card plus the 12 entries in React's `ANIMATIONS` array, in order.
pub const ANIMATION_CARDS: &[AnimationCardDef] = &[
    AnimationCardDef { name: "None", category: "No Animation", key: "none" },
    AnimationCardDef { name: "Slide Up", category: "slide", key: "slideUp" },
    AnimationCardDef { name: "Slide Down", category: "slide", key: "slideDown" },
    AnimationCardDef { name: "Slide Left", category: "slide", key: "slideLeft" },
    AnimationCardDef { name: "Slide Right", category: "slide", key: "slideRight" },
    AnimationCardDef { name: "Pop Up", category: "pop", key: "popUp" },
    AnimationCardDef { name: "Pop Down", category: "pop", key: "popDown" },
    AnimationCardDef { name: "Zoom In", category: "zoom", key: "zoomIn" },
    AnimationCardDef { name: "Zoom Out", category: "zoom", key: "zoomOut" },
    AnimationCardDef { name: "Typewriter", category: "type", key: "typewriter" },
    AnimationCardDef { name: "Spin", category: "spin", key: "spin" },
    AnimationCardDef { name: "Flip", category: "flip", key: "flip" },
    AnimationCardDef { name: "Rotation", category: "rotate", key: "rotation" },
];

pub const PREVIEW_WORDS: [&str; 3] = ["Your", "Text", "Here"];
pub const PREVIEW_HEIGHT_PX: f32 = 84.0;
pub const PREVIEW_BG_HEX: u32 = 0x0E0E12;
pub const CARD_BG_HEX: u32 = 0x1D1D23;
pub const ACTIVE_BORDER_HEX: u32 = 0xA78BFA;
pub const CARD_GAP_PX: f32 = 8.0;
pub const CARD_PAD_X_PX: f32 = 8.0;
pub const CARD_PAD_Y_PX: f32 = 6.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_has_none_plus_twelve_animations_in_react_order() {
        assert_eq!(ANIMATION_CARDS.len(), 13);
        let names: Vec<&str> = ANIMATION_CARDS.iter().map(|card| card.name).collect();
        assert_eq!(
            names,
            vec![
                "None", "Slide Up", "Slide Down", "Slide Left", "Slide Right",
                "Pop Up", "Pop Down", "Zoom In", "Zoom Out", "Typewriter",
                "Spin", "Flip", "Rotation",
            ]
        );
        assert_eq!(ANIMATION_CARDS[0].category, "No Animation");
        assert_eq!(ANIMATION_CARDS[1].category, "slide");
        assert_eq!(ANIMATION_CARDS[12].category, "rotate");
    }

    #[test]
    fn card_geometry_matches_react_inline_styles() {
        assert_eq!(PREVIEW_WORDS, ["Your", "Text", "Here"]);
        assert_eq!(PREVIEW_HEIGHT_PX, 84.0);
        assert_eq!(PREVIEW_BG_HEX, 0x0E0E12);
        assert_eq!(CARD_BG_HEX, 0x1D1D23);
        assert_eq!(ACTIVE_BORDER_HEX, 0xA78BFA);
    }
}
