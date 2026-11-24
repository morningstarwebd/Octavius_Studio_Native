//! Tests for the track-header context menu.
//! Ground truth: `captures/react/S015_track_context.png` and
//! `timeline-track-context.json`.

#[cfg(test)]
mod tests {
    use crate::ui::context_menus::TRACK_CONTEXT_ROWS;

    #[test]
    fn track_menu_rows_are_exact() {
        let rows: Vec<&str> = TRACK_CONTEXT_ROWS.iter().map(|item| item.label).collect();
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0], "Add Track");
        assert_eq!(rows[1], "Delete Track");
        assert_eq!(rows[2], "");
        assert_eq!(rows[3], "Toggle Video Output");
        assert_eq!(rows[4], "Toggle Audio Output");
        assert!(TRACK_CONTEXT_ROWS[2].is_separator);
        assert_eq!(
            TRACK_CONTEXT_ROWS.iter().filter(|item| !item.is_separator).count(),
            4
        );
    }
}
