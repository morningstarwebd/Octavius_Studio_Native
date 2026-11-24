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
}
