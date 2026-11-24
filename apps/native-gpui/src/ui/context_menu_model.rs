//! Tests for the clip context menu structure.
//! Ground truth: `timeline/clip-context-menu.tsx:176-239` and
//! `captures/react/S011_clip_context.png`.

#[cfg(test)]
mod tests {
    use crate::ui::context_menus::{CLIP_CONTEXT_ROWS, LABEL_SWATCHES};

    #[test]
    fn clip_menu_has_all_react_rows_in_order() {
        let items: Vec<&str> = CLIP_CONTEXT_ROWS
            .iter()
            .filter(|item| !item.is_separator)
            .map(|item| item.label)
            .collect();
        assert_eq!(items.len(), 28);
        assert_eq!(items[0], "Cut");
        assert_eq!(items[1], "Copy");
        assert_eq!(items[2], "Paste");
        assert_eq!(items[3], "Paste Attributes...");
        assert_eq!(items[10], "Enable");
        assert_eq!(items[21], "Label");
        assert_eq!(items[items.len() - 1], "Rename...");
        assert_eq!(LABEL_SWATCHES.len(), 14);
        assert_eq!(LABEL_SWATCHES[0].name, "Aqua");
        assert_eq!(LABEL_SWATCHES[13].name, "None");
    }

    #[test]
    fn disabled_states_match_react_base_capture() {
        let disabled: Vec<&str> = CLIP_CONTEXT_ROWS
            .iter()
            .filter(|item| item.is_disabled)
            .map(|item| item.label)
            .collect();
        assert_eq!(
            disabled,
            vec![
                "Paste Attributes...",
                "Remove Attributes...",
                "Ungroup",
                "Synchronize",
                "Merge Clips...",
                "Unmerge",
                "Make Subsequence",
                "Fill Frame",
                "Adjustment Layer",
            ]
        );
        let checked: Vec<&str> = CLIP_CONTEXT_ROWS
            .iter()
            .filter(|item| item.is_checked)
            .map(|item| item.label)
            .collect();
        assert_eq!(checked, vec!["Enable"]);
    }
}
