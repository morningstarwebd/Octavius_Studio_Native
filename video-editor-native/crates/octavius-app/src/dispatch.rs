//! Native action-dispatch bridge — N3.5.
//!
//! TS authority: `engine-core.ts` `EngineStore.dispatch`: pre-mutation history
//! push (skipping `SET_EXPORT_STATE` / `SET_SELECTION` / `SET_PLAYHEAD` /
//! `UNDO` / `REDO` via `is_undoable`), then reducer, then subscribers
//! re-render. This [`Store`] is the native equivalent: Slint callbacks
//! dispatch [`EditorCommand`]s here; the desktop shell re-projects `project`
//! onto the window via `apply_state` after every dispatch (the subscriber
//! step). There is exactly one command architecture — the UI never duplicates
//! reducer logic.
//!
//! Panel visibility / active-tool view state stays in [`AppState`](crate::app_state::AppState)
//! (the React-context equivalent, not engine commands); only engine mutations
//! flow through [`Store::dispatch`].

use octavius_core::commands::EditorCommand;
use octavius_core::history::History;
use octavius_core::model::{create_empty_project, Clip, Project};
use octavius_core::reducer::{is_undoable, reduce};

/// Engine store: project + undo history with TS-exact dispatch ordering.
///
/// TS authority: `engine-core.ts` `EngineStore` — reducer no-change returns
/// before history, per-dispatch push only outside batches, `beginBatch` /
/// `endBatch` collapsing a gesture into one undo entry, `cancelBatch` for
/// abort-with-restore (curve editor Revert; native drag-Esc uses it too).
#[derive(Debug)]
pub struct Store {
    pub project: Project,
    pub history: History,
    /// TS `timeline/clip-clipboard.ts` module buffer: deep copies of copied
    /// clips (ids reassigned at paste). Lives on the store so every native
    /// emitter (menu, shortcut, context menu) shares one clipboard.
    pub clipboard: Vec<Clip>,
    batch_depth: usize,
    batch_before: Option<Project>,
}

impl Store {
    pub fn new(name: &str) -> Self {
        Self {
            project: create_empty_project(name),
            history: History::new(),
            clipboard: Vec::new(),
            batch_depth: 0,
            batch_before: None,
        }
    }

    /// Test helper: a store whose project has the cold-open V1/A1 pair removed,
    /// so a test can lay out exactly the tracks it declares.
    ///
    /// `Store::new` now cold-opens with the TS `createEmptyProject` track pair
    /// (V1+A1, mutually paired) — which is correct product behaviour, but it
    /// means tests that add their own `v1`/`a1` would otherwise end up with
    /// duplicates. This helper restores the previous "no lanes" starting point
    /// for geometry/lane-count assertions.
    #[cfg(test)]
    pub fn new_without_default_lanes(name: &str) -> Self {
        let mut s = Self::new(name);
        s.project.tracks.clear();
        for seq in s.project.sequences.values_mut() {
            seq.track_ids.clear();
        }
        s
    }

    /// TS `EngineStore.dispatch`: history-excluded commands reduce directly;
    /// others snapshot pre-mutation state and push only when the reducer
    /// actually changed something (`next === state` returns early in TS).
    /// Inside a batch, per-dispatch pushes are suspended — `end_batch`
    /// records one entry for the whole gesture.
    pub fn dispatch(&mut self, cmd: EditorCommand) -> bool {
        if !is_undoable(&cmd) {
            return reduce(&mut self.project, cmd);
        }
        let before = self.project.clone();
        if !reduce(&mut self.project, cmd) {
            return false;
        }
        if self.batch_depth == 0 {
            self.history.push(&before);
        }
        true
    }

    /// TS `EngineStore.dispatch(cmd, { skipHistory: true })`: reduce without
    /// any history interaction. Transport paths (`SET_PLAYING`,
    /// scrub-pause, clock mirror) use this — TS passes `skipHistory` at
    /// every one of those call sites, so playing/pausing/seeking never
    /// burns undo entries.
    pub fn dispatch_transient(&mut self, cmd: EditorCommand) -> bool {
        reduce(&mut self.project, cmd)
    }

    /// TS `beginBatch`: outermost call snapshots pre-gesture state.
    pub fn begin_batch(&mut self) {
        if self.batch_depth == 0 {
            self.batch_before = Some(self.project.clone());
        }
        self.batch_depth += 1;
    }

    /// TS `endBatch`: innermost close pushes ONE entry when the gesture
    /// changed state, and always clears the redo future via `History::push`.
    pub fn end_batch(&mut self) {
        if self.batch_depth == 0 {
            return;
        }
        self.batch_depth -= 1;
        if self.batch_depth == 0 {
            if let Some(before) = self.batch_before.take() {
                if before != self.project {
                    self.history.push(&before);
                }
            }
        }
    }

    /// TS `cancelBatch(restore)`: abort without a history entry, optionally
    /// rolling state back (native drag-Esc path).
    pub fn cancel_batch(&mut self, restore: bool) {
        if self.batch_depth == 0 {
            return;
        }
        self.batch_depth = 0;
        if restore {
            if let Some(before) = self.batch_before.take() {
                self.project = before;
            }
        } else {
            self.batch_before = None;
        }
    }

    /// Opaque state snapshot for batch abort (TS `snapshot()`).
    pub fn snapshot(&self) -> Project {
        self.project.clone()
    }

    pub fn in_batch(&self) -> bool {
        self.batch_depth > 0
    }

    /// TS `engineStore.undo()` / `redo()` (called directly, never dispatched
    /// as `UNDO` / `REDO` commands — see main.slint shortcut wiring).
    pub fn undo(&mut self) -> bool {
        self.history.undo(&mut self.project)
    }

    pub fn redo(&mut self) -> bool {
        self.history.redo(&mut self.project)
    }

    pub fn can_undo(&self) -> bool {
        self.history.depth() > 0
    }

    pub fn can_redo(&self) -> bool {
        self.history.redo_depth() > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeline::TimelineMetrics;
    use octavius_core::commands::{set_playhead, set_selection, EditorCommand};

    /// Mutating dispatch pushes a history entry and mutates (N3.5 bridge).
    #[test]
    fn dispatch_mutating_command_pushes_history_and_mutates() {
        let mut s = Store::new("t");
        assert!(!s.can_undo());
        let before = s.project.ui.zoom;
        assert!(s.dispatch(EditorCommand::SetZoom { zoom: before + 1.0 }));
        assert_eq!(s.project.ui.zoom, before + 1.0);
        assert!(s.can_undo());
    }

    /// TS exclusion: playhead moves never fill history.
    #[test]
    fn dispatch_playhead_skips_history_per_ts() {
        let mut s = Store::new("t");
        assert!(s.dispatch(set_playhead(500.0)));
        assert_eq!(s.project.ui.playhead_time, 500.0);
        assert!(!s.can_undo());
    }

    /// TS exclusion: selection changes never fill history.
    #[test]
    fn dispatch_selection_skips_history_per_ts() {
        let mut s = Store::new("t");
        assert!(s.dispatch(set_selection(vec!["c1".to_string()])));
        assert!(!s.can_undo());
    }

    /// Undo restores the exact pre-dispatch snapshot (edit then seek then
    /// undo: the seek is view state, the edit is what undo reverts).
    #[test]
    fn undo_restores_pre_dispatch_snapshot() {
        let mut s = Store::new("t");
        let (zoom0, play0) = (s.project.ui.zoom, s.project.ui.playhead_time);
        s.dispatch(EditorCommand::SetZoom { zoom: zoom0 + 1.0 });
        s.dispatch(set_playhead(750.0));
        assert!(s.undo());
        assert_eq!(s.project.ui.zoom, zoom0);
        assert_eq!(s.project.ui.playhead_time, play0);
        assert!(!s.can_undo());
        assert!(s.can_redo());
    }

    /// The Slint ruler-seek path: lanes-local px → metrics → playhead command
    /// → reduced state. Mirrors the `on_seek` handler in the desktop shell.
    #[test]
    fn seek_path_maps_px_through_metrics_into_playhead() {
        let mut s = Store::new("t");
        let m = TimelineMetrics::new(s.project.ui.zoom, s.project.ui.scroll_x);
        let ms = m.screen_x_to_ms(100.0);
        assert!(s.dispatch(set_playhead(ms)));
        assert_eq!(s.project.ui.playhead_time, ms.max(0.0));
        // Seeks stay out of history even on the wired path.
        assert!(!s.can_undo());
    }

    /// Transport never burns history (TS `skipHistory` at every transport
    /// call site): play/pause/stop/seek leave `can_undo` untouched.
    #[test]
    fn dispatch_transient_skips_history_like_ts_transport() {
        use octavius_core::commands::set_playing;
        let mut s = Store::new("t");
        assert!(s.dispatch_transient(set_playing(true)));
        assert!(s.project.ui.is_playing);
        assert!(!s.can_undo());
        assert!(s.dispatch_transient(set_playing(false)));
        assert!(!s.project.ui.is_playing);
        assert!(!s.can_undo());
    }

    /// TS `beginBatch/endBatch`: a gesture of N dispatches collapses into one
    /// undo entry; a single undo restores the pre-gesture state.
    #[test]
    fn batch_collapses_gesture_into_one_history_entry() {
        let mut s = Store::new("t");
        s.begin_batch();
        assert!(s.in_batch());
        s.dispatch(EditorCommand::SetZoom { zoom: 2.0 });
        s.dispatch(set_playhead(500.0));
        s.dispatch(EditorCommand::SetZoom { zoom: 3.0 });
        // Playhead is excluded; the two zooms share one entry.
        s.end_batch();
        assert!(!s.in_batch());
        assert_eq!(s.history.depth(), 1);
        assert!(s.undo());
        assert_eq!(s.history.depth(), 0);
    }

    /// TS `endBatch` pushes when the batch changed state — even for
    /// history-excluded commands (reference inequality, not undoability).
    #[test]
    fn batch_with_only_view_changes_still_pushes_per_ts() {
        let mut s = Store::new("t");
        s.begin_batch();
        s.dispatch(set_playhead(100.0));
        s.end_batch();
        assert_eq!(s.history.depth(), 1);
    }

    /// Nested batches collapse to the outermost close.
    #[test]
    fn nested_batches_close_once() {
        let mut s = Store::new("t");
        s.begin_batch();
        s.begin_batch();
        s.dispatch(EditorCommand::SetZoom { zoom: 2.0 });
        s.end_batch();
        assert!(s.in_batch());
        assert_eq!(s.history.depth(), 0);
        s.end_batch();
        assert_eq!(s.history.depth(), 1);
    }

    /// TS `cancelBatch(restore)`: abort without entry, state rolled back.
    #[test]
    fn cancel_batch_restores_without_history() {
        let mut s = Store::new("t");
        let before = s.snapshot();
        s.begin_batch();
        s.dispatch(EditorCommand::SetZoom { zoom: 2.0 });
        s.cancel_batch(true);
        assert_eq!(s.project, before);
        assert_eq!(s.history.depth(), 0);
        assert!(!s.in_batch());
    }

    /// Reducer no-change dispatches push no history (TS `next === state`).
    /// Native `UNDO`/`REDO` are reducer no-ops like their TS counterparts.
    #[test]
    fn noop_dispatch_pushes_no_history() {
        let mut s = Store::new("t");
        assert!(!s.dispatch(EditorCommand::Undo));
        assert_eq!(s.history.depth(), 0);
    }
}
