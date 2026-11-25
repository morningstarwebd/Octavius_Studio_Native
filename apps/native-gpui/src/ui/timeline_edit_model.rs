//! P02 — selection-driven timeline edit commands.
//!
//! The old GPUI quick bar dispatched `DeleteClip { clipIds: vec![] }` and
//! `SplitClip { clipId: String::new() }`; the engine correctly declined all of
//! them. This module is the single place that turns authoritative selection
//! into a typed command, so a regression to empty ids is instantly visible.

use octavius_core::commands::EditorCommand;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimelineEditAction {
    Delete,
    Split,
    Clone,
}

pub fn edit_command(
    action: TimelineEditAction,
    selection: &[String],
    playhead_ms: f64,
) -> Option<EditorCommand> {
    match action {
        TimelineEditAction::Delete => {
            if selection.is_empty() {
                None
            } else {
                Some(EditorCommand::DeleteClip {
                    clipIds: selection.to_vec(),
                })
            }
        }
        TimelineEditAction::Split => selection.first().map(|clip_id| EditorCommand::SplitClip {
            clipId: clip_id.clone(),
            splitTimeMs: playhead_ms.max(0.0),
        }),
        TimelineEditAction::Clone => selection
            .first()
            .map(|clip_id| EditorCommand::CloneClip {
                clipId: clip_id.clone(),
            }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_selection_never_produces_an_empty_id_command() {
        let empty: Vec<String> = Vec::new();
        assert!(edit_command(TimelineEditAction::Delete, &empty, 1200.0).is_none());
        assert!(edit_command(TimelineEditAction::Split, &empty, 1200.0).is_none());
        assert!(edit_command(TimelineEditAction::Clone, &empty, 1200.0).is_none());
    }

    #[test]
    fn delete_carries_every_selected_clip() {
        let selection = vec!["c1".to_string(), "c2".to_string()];
        assert_eq!(
            edit_command(TimelineEditAction::Delete, &selection, 0.0),
            Some(EditorCommand::DeleteClip {
                clipIds: vec!["c1".to_string(), "c2".to_string()]
            })
        );
    }

    #[test]
    fn split_uses_first_selected_clip_and_current_playhead() {
        let selection = vec!["c1".to_string(), "c2".to_string()];
        assert_eq!(
            edit_command(TimelineEditAction::Split, &selection, 2500.0),
            Some(EditorCommand::SplitClip {
                clipId: "c1".to_string(),
                splitTimeMs: 2500.0,
            })
        );
        assert_eq!(
            edit_command(TimelineEditAction::Split, &selection, -5.0),
            Some(EditorCommand::SplitClip {
                clipId: "c1".to_string(),
                splitTimeMs: 0.0,
            })
        );
    }

    #[test]
    fn clone_carries_real_clip_id() {
        let selection = vec!["clip_abc".to_string()];
        assert_eq!(
            edit_command(TimelineEditAction::Clone, &selection, 999.0),
            Some(EditorCommand::CloneClip {
                clipId: "clip_abc".to_string()
            })
        );
    }
}
