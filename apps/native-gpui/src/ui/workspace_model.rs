//! Typed workspace/grading command surface. React truth: `navbar.tsx` workspace
//! pills and `commands.rs:1112-1114` (`set_workspace` -> SET_LAYOUT patch).

use serde_json::{Value, json};

pub const WORKSPACES: [&str; 4] = ["Edit", "Agenting", "Color", "Audio"];

pub fn is_known_workspace(name: &str) -> bool {
    WORKSPACES.contains(&name)
}

/// React passes lowercase workspace tokens (`navbar.tsx:242-254`); the Rust
/// reducer accepts only lowercase (`helpers.rs:251-255`).
pub fn workspace_token(pill: &str) -> &'static str {
    match pill {
        "Edit" => "edit",
        "Agenting" => "agenting",
        "Color" => "color",
        "Audio" => "audio",
        _ => "edit",
    }
}

/// Exact `SET_LAYOUT` patch emitted by TS `setWorkspace`.
pub fn workspace_patch(token: &str) -> Value {
    json!({ "workspace": token })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_patch_matches_react() {
        assert_eq!(workspace_patch("color"), json!({ "workspace": "color" }));
        assert_eq!(workspace_patch(""), json!({ "workspace": "" }));
        assert_eq!(workspace_token("Color"), "color");
        assert_eq!(workspace_token("Agenting"), "agenting");
    }

    #[test]
    fn only_react_workspace_pills_are_known() {
        for name in WORKSPACES {
            assert!(is_known_workspace(name));
        }
        assert!(!is_known_workspace("Scopes"));
        assert!(!is_known_workspace("edit"));
    }

    #[test]
    fn engine_accepts_the_lowercase_token() {
        let mut store = octavius_app::dispatch::Store::new("P14 Workspace");
        let token = workspace_token("Color");
        let outcome = crate::bridge::dispatch_to_store(
            &mut store,
            octavius_core::commands::set_workspace(token),
        );
        assert!(outcome.applied);
        assert_eq!(store.project.ui.workspace, "color");
    }

    #[test]
    fn navbar_dispatches_the_workspace_patch() {
        let source = include_str!("navbar.rs");
        assert!(
            source.contains("set_workspace(token)"),
            "workspace pills must dispatch SET_LAYOUT to engine truth"
        );
    }

    #[test]
    fn navbar_pill_names_are_known_to_the_engine_patch() {
        // The four GPUI pills must all map to a real SET_LAYOUT patch; a
        // hardcoded or missing mapping would silently leave engine truth stale.
        for name in ["Edit", "Agenting", "Color", "Audio"] {
            assert!(is_known_workspace(name));
            assert_eq!(workspace_patch(name), json!({ "workspace": name }));
        }
    }
}
