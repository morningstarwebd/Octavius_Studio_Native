//! Tests for the nine menu rails.
//! Ground truth: `schema/panels/menu_rails.json` and
//! `captures/react/S013_menu_rails.png`.

#[cfg(test)]
mod tests {
    use crate::ui::menu_rails::{
        HORIZONTAL_RAIL_ITEMS, RAIL_GLYPHS, SEARCH_PLACEHOLDERS, VERTICAL_RAIL_ITEMS,
    };

    #[test]
    fn nine_vertical_rails_with_exact_labels() {
        assert_eq!(VERTICAL_RAIL_ITEMS.len(), 9);
        assert_eq!(
            VERTICAL_RAIL_ITEMS,
            [
                "Audios", "Captions", "Elements", "Images", "SFX", "Texts",
                "Transitions", "Videos", "Voice Over",
            ]
        );
        assert_eq!(RAIL_GLYPHS.len(), 9);
        assert_eq!(SEARCH_PLACEHOLDERS.len(), 9);
        assert_eq!(SEARCH_PLACEHOLDERS[0], "Search music...");
        assert_eq!(SEARCH_PLACEHOLDERS[8], "Generate AI voice over");
    }

    #[test]
    fn horizontal_rail_has_six_items() {
        assert_eq!(HORIZONTAL_RAIL_ITEMS.len(), 6);
        assert_eq!(HORIZONTAL_RAIL_ITEMS[0], "Texts");
        assert_eq!(HORIZONTAL_RAIL_ITEMS[5], "Transitions");
    }
}
