//! Typed global shortcut registry. React truth: `editor.tsx:226-228`,
//! `menu-bar.tsx:716,765`, `layout/editor-context.tsx:32`,
//! `recordly/ui/use-recording-shortcuts.ts:77-92`.
//!
//! The model is pure so the exact combos and their commands are testable
//! without a GPUI key event. Wiring consumes `resolve` at event time from
//! authoritative engine state; it never stores playback truth locally.

use octavius_core::commands::EditorCommand;

/// Canonical React combos (lowercase, `mod` = Ctrl/Cmd).
pub const SHORTCUTS: [(&str, &str); 8] = [
    ("mod+z", "Undo"),
    ("mod+shift+z", "Redo"),
    ("mod+y", "Redo (Ctrl+Y)"),
    ("mod+f", "Find clips"),
    ("mod+alt+k", "Keyboard Shortcuts"),
    ("escape", "Exit fullscreen"),
    ("space", "Play/Pause"),
    ("c", "Split at playhead"),
];

pub fn is_registered(combo: &str) -> bool {
    SHORTCUTS.iter().any(|(keys, _)| *keys == combo)
}

/// Resolve a combo to a command. `playing` and `clip_id` come from engine truth
/// at event time; combos that only open a dialog return `None` here.
pub fn resolve(
    combo: &str,
    playing: bool,
    split_target: Option<(&str, f64)>,
) -> Option<EditorCommand> {
    match combo {
        "mod+z" => Some(EditorCommand::Undo),
        "mod+shift+z" | "mod+y" => Some(EditorCommand::Redo),
        "space" => Some(EditorCommand::SetPlaying { playing: !playing }),
        // React `splitClip(clip.id, playheadMs)` — never invent an id or time.
        "c" => split_target.and_then(|(id, at)| {
            if at > 0.0 {
                Some(EditorCommand::SplitClip {
                    clipId: id.to_string(),
                    splitTimeMs: at,
                })
            } else {
                None
            }
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn react_shortcut_registry_is_exact() {
        assert_eq!(SHORTCUTS.len(), 8);
        assert!(is_registered("mod+z"));
        assert!(is_registered("mod+shift+z"));
        assert!(is_registered("space"));
        assert!(!is_registered("mod+q"));
    }

    #[test]
    fn combos_resolve_to_engine_commands() {
        assert!(matches!(resolve("mod+z", false, None), Some(EditorCommand::Undo)));
        assert!(matches!(resolve("mod+y", false, None), Some(EditorCommand::Redo)));
        assert!(matches!(
            resolve("space", true, None),
            Some(EditorCommand::SetPlaying { playing: false })
        ));
        assert!(matches!(
            resolve("space", false, None),
            Some(EditorCommand::SetPlaying { playing: true })
        ));
        assert!(resolve("mod+f", false, None).is_none(), "dialog openers are UI actions");
    }

    #[test]
    fn shell_registers_shortcuts_on_the_root_element() {
        let shell = include_str!("../shell.rs");
        assert!(
            shell.contains(".capture_key_down(cx.listener("),
            "shortcuts must be registered on the root element's dispatch node"
        );
        assert!(
            shell.contains("shortcut_model::resolve("),
            "key events must resolve through the typed model"
        );
        // `capture_key_down` only fires in Capture, so both-phase double
        // dispatch is impossible by construction.
        assert!(
            shell.contains("app.stop_propagation()"),
            "a handled shortcut must stop propagation after the first dispatch"
        );
        assert!(
            shell.contains("shortcut_model::resolve(&combo, playing, target)"),
            "the handler must pass a real split target, never None"
        );
        assert!(
            shell.contains("window.focused(app).is_some()"),
            "bare keys must be suppressed while a text field has focus"
        );
    }

    #[test]
    fn key_listener_is_on_root_element_not_a_sibling_canvas() {
        let shell = include_str!("../shell.rs");
        // `window.on_key_event` attaches to the ACTIVE dispatch node. A zero-size
        // sibling canvas is never an ancestor of the focused element, so its
        // listener is never on a key dispatch path. The root element is.
        assert!(
            !shell.contains("window.on_key_event("),
            "no window-level key listener may be registered from a canvas"
        );
        assert!(
            shell.contains(".capture_key_down(cx.listener(|this, event: &KeyDownEvent"),
            "key shortcuts must be attached to the root element's dispatch node"
        );
        assert!(
            shell.contains("dispatch_shortcut(&this.bridge, &event.keystroke, window, cx)"),
            "the root handler must route through the typed shortcut resolver"
        );
        // Window-scope mouse listeners are valid and must stay inside paint.
        assert!(shell.contains("gpui::canvas("), "the drag canvas must exist");
        let render_start = shell
            .find("fn render(&mut self, window: &mut Window, cx: &mut Context<Self>)")
            .expect("AppShell::render must exist");
        let canvas_start = shell[render_start..]
            .find("gpui::canvas(")
            .expect("the paint canvas must exist inside render");
        let direct_mouse = shell[render_start..]
            .find("window.on_mouse_event(")
            .expect("the drag mouse listeners must exist");
        assert!(
            direct_mouse > canvas_start,
            "window.on_mouse_event must be inside the canvas paint callback"
        );
    }

    #[test]
    fn split_never_invents_a_clip_id() {
        assert!(resolve("c", false, None).is_none());
        assert!(resolve("c", false, Some(("clip-1", 0.0))).is_none());
        match resolve("c", false, Some(("clip-1", 1_250.0))) {
            Some(EditorCommand::SplitClip { clipId, splitTimeMs }) => {
                assert_eq!(clipId, "clip-1");
                assert_eq!(splitTimeMs, 1_250.0);
            }
            _ => panic!("expected SplitClip"),
        }
    }
}
