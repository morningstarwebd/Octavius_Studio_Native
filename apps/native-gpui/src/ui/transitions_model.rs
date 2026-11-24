//! Tests for the already-implemented 112-entry Transitions browser.
//! Ground truth: React `data/adopted-transitions/catalog*.ts` (112 entries,
//! groups Dissolve/Wipe/Lights/Grunge/Transformers/Immersive) and
//! `panels/adopted-transition-panel.tsx:328-368`.

#[cfg(test)]
mod tests {
    use crate::ui::transitions_panel::{GROUPS_ORDER, TRANSITIONS};

    #[test]
    fn catalogue_has_112_entries_in_six_rendered_groups() {
        assert_eq!(TRANSITIONS.len(), 112);
        assert_eq!(
            GROUPS_ORDER,
            &["DISSOLVE", "WIPE", "LIGHTS", "GRUNGE", "TRANSFORMERS", "IMMERSIVE"]
        );
        let counts: Vec<usize> = GROUPS_ORDER
            .iter()
            .map(|group| TRANSITIONS.iter().filter(|item| item.group == *group).count())
            .collect();
        assert_eq!(counts, vec![17, 16, 16, 10, 42, 11]);
    }

    #[test]
    fn first_dissolve_rows_match_react_base_capture() {
        let names: Vec<&str> = TRANSITIONS.iter().take(8).map(|item| item.name).collect();
        assert_eq!(
            names,
            vec![
                "Cross Dissolve", "Dip to Black", "Non-Additive Dissolve", "Burn Alpha",
                "Dip to Color", "Luma Fade", "Film Dissolve", "Dip to White",
            ]
        );
        assert_eq!(TRANSITIONS[15].name, "Morph Cut");
        assert_eq!(TRANSITIONS[15].badge, Some("Soon"));
    }
}
