//! Constants and tests for the Screen Recording adoption view.
//! Ground truth: recordly-inspector.tsx:24-43, 88-133.

pub const SECTIONS: [(&str, &str); 4] = [
    ("Scene", "▣"),
    ("Motion", "✦"),
    ("Cursor", "➤"),
    ("Annotations", "✎"),
];
pub const ADOPTION_DESCRIPTION: &str =
    "Add recording overlays to this clip for a replayed cursor, framed padding and click-driven zoom.";
pub const ADOPTION_BUTTON: &str = "Add recording overlays";

/// React `activeLabel = SECTIONS.find(section.id === active)?.label ?? "Scene"`.
pub fn section_label(index: usize) -> &'static str {
    SECTIONS.get(index).unwrap_or(&SECTIONS[0]).0
}

pub fn is_selected(index: usize, selected: usize) -> bool {
    index == selected
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_and_adoption_copy_are_exact() {
        assert_eq!(SECTIONS.len(), 4);
        assert_eq!(SECTIONS[0].0, "Scene");
        assert_eq!(SECTIONS[1].0, "Motion");
        assert_eq!(SECTIONS[2].0, "Cursor");
        assert_eq!(SECTIONS[3].0, "Annotations");
        assert_eq!(ADOPTION_BUTTON, "Add recording overlays");
        assert!(ADOPTION_DESCRIPTION.contains("replayed cursor"));
        assert!(ADOPTION_DESCRIPTION.contains("click-driven zoom"));
    }

    #[test]
    fn every_section_can_be_the_active_header() {
        for (index, (label, _)) in SECTIONS.iter().enumerate() {
            assert_eq!(section_label(index), *label);
            assert!(is_selected(index, index));
            assert!(!is_selected(index, index + 1));
        }
        assert_eq!(section_label(99), "Scene", "React falls back to Scene");
    }

    /// GPUI 0.2.2 has no render-tree test harness in this crate, so the two
    /// wiring points that P13 adopted are guarded at the source level. Each
    /// assertion reddens if a caller restores the old hardcoded Scene state.
    #[test]
    fn render_uses_selected_section_instead_of_hardcoded_scene() {
        let source = include_str!("recording_tab.rs");
        assert!(
            source.contains("section_label(selected)"),
            "header must derive from the selected section"
        );
        assert!(
            source.contains(".child(active)"),
            "header must render the selected section label"
        );
        assert!(
            source.contains("is_selected(index, selected)"),
            "tool highlight must follow the selected section"
        );
        assert!(
            source.contains(".on_click(cx.listener"),
            "all four tools must be clickable"
        );
        assert!(
            !source.contains(".child(SECTIONS[0].0)"),
            "hardcoded Scene header would regress the adoption"
        );
        assert!(
            !source.contains("index == 0"),
            "hardcoded first-tool selection would regress the adoption"
        );
        let host = include_str!("panels.rs");
        assert!(
            host.contains("this.recording_section = index;"),
            "the click callback must write the clicked index to panel state"
        );
    }
}
