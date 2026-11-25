//! Tests for the Label submenu.
//! Ground truth: `clip-context-menu.tsx:210-228` and
//! `docs/10_UI_PORT_ATLAS/all-about-front-end/screenshots/timeline-label-submenu.png`.

#[cfg(test)]
mod tests {
    use crate::ui::context_menus::LABEL_SWATCHES;

    #[test]
    fn label_submenu_has_14_exact_swatches() {
        let names: Vec<&str> = LABEL_SWATCHES.iter().map(|swatch| swatch.name).collect();
        assert_eq!(
            names,
            vec![
                "Aqua", "Blue", "Cyan", "Green", "Magenta", "Olive", "Orange", "Purple",
                "Red", "Rose", "Sky Blue", "Tan", "Yellow", "None",
            ]
        );
        assert_eq!(LABEL_SWATCHES.len(), 14);
        assert_eq!(LABEL_SWATCHES[0].color_hex, 0x00FFFF);
        assert_eq!(LABEL_SWATCHES[13].color_hex, 0x8E8E93);
    }
}
