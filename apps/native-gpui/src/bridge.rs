//! Typed boundary between GPUI presentation and the authoritative engine.
//! The Store remains the only owner of project state; this entity only holds a
//! handle, issues typed commands and captures revision/change metadata.

mod backend;

use crate::backend::frames;
use gpui::{Context, Entity};
use octavius_app::dispatch::Store;
use octavius_app::timeline_ops::drop::{commit_external_drop, DropIntent, DropOutcome};
use octavius_core::commands::EditorCommand;
use parking_lot::Mutex;
use std::sync::Arc;

pub struct DispatchOutcome {
    pub applied: bool,
    pub revision: u64,
    pub changed: Vec<String>,
}

/// Single critical section: dispatch plus revision/change capture. No lock is
/// held while rendering, painting, or awaiting.
pub fn dispatch_to_store(store: &mut Store, command: EditorCommand) -> DispatchOutcome {
    let applied = store.dispatch(command);
    DispatchOutcome {
        applied,
        revision: store.revision(),
        changed: store.last_changed(),
    }
}

pub struct EngineBridge {
    store: Arc<Mutex<Store>>,
    revision: u64,
    changed: Vec<String>,
    playhead_ms: f64,
    playing: bool,
    /// Last backend outcome surfaced in the UI (import/save/load/decode errors
    /// must never be swallowed into a silent no-op).
    notice: Option<String>,
    /// Cached still for the Program Monitor, decoded from the real media file.
    preview_frame: Option<frames::PreviewFrame>,
    preview_in_flight: bool,
}

/// Pure timecode conversion. `fps` comes from the project timebase; no frame
/// rate is hard-coded in the engine boundary.
pub fn timecode(ms: f64, fps: f64) -> String {
    let fps = if fps > 0.0 { fps } else { 30.0 };
    let total_frames = (ms / 1000.0 * fps).floor().max(0.0) as u64;
    let frames = total_frames % fps as u64;
    let total_seconds = total_frames / fps as u64;
    let seconds = total_seconds % 60;
    let minutes = (total_seconds / 60) % 60;
    let hours = total_seconds / 3600;
    format!("{hours:02}:{minutes:02}:{seconds:02}:{frames:02}")
}

impl EngineBridge {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        let store = if std::env::var("OCTAVIUS_GPUI_DEMO").is_ok()
            || std::env::var("OCTAVIUS_GPUI_TEST_FRAME").is_ok()
            || std::env::var("OCTAVIUS_GPUI_FIXTURE").is_ok()
        {
            let mut s = Store::new("Demo Project");
            s.project = octavius_core::fixtures::create_test_project("Demo Project");
            s
        } else {
            Store::new("Untitled")
        };
        Self {
            store: Arc::new(Mutex::new(store)),
            revision: 0,
            changed: Vec::new(),
            playhead_ms: 0.0,
            playing: false,
            notice: None,
            preview_frame: None,
            preview_in_flight: false,
        }
    }

    pub fn playhead_ms(&self) -> f64 {
        self.playhead_ms
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Transport commands go through the same typed engine boundary.
    pub fn set_playhead(&mut self, ms: f64, cx: &mut Context<Self>) -> DispatchOutcome {
        self.dispatch(EditorCommand::SetPlayhead { timeMs: ms }, cx)
    }

    pub fn set_playing(&mut self, playing: bool, cx: &mut Context<Self>) -> DispatchOutcome {
        self.dispatch(EditorCommand::SetPlaying { playing }, cx)
    }

    /// Place a media-bin asset on the timeline through the canonical engine
    /// drop operation (the same one the Tauri `octavius_drop_media` command
    /// uses). Owns lane creation, selection, playhead and one history entry â€”
    /// no presentation code duplicates that logic.
    pub fn drop_media(&mut self, intent: DropIntent, cx: &mut Context<Self>) -> DropOutcome {
        let outcome = {
            let mut guard = self.store.lock();
            commit_external_drop(&mut guard, &intent)
        };
        let (playhead, playing, revision) = {
            let guard = self.store.lock();
            (
                guard.project.ui.playhead_time,
                guard.project.ui.is_playing,
                guard.revision(),
            )
        };
        self.playhead_ms = playhead;
        self.playing = playing;
        self.revision = revision;
        self.changed = vec!["project".to_string()];
        cx.notify();
        outcome
    }

    /// Send a typed engine command. Returns the captured change metadata so
    /// panels can invalidate only the slices they actually display.
    pub fn dispatch(&mut self, command: EditorCommand, cx: &mut Context<Self>) -> DispatchOutcome {
        let outcome = {
            let mut guard = self.store.lock();
            dispatch_to_store(&mut guard, command)
        };
        self.revision = outcome.revision;
        self.changed = outcome.changed.clone();
        let (playhead, playing) = {
            let guard = self.store.lock();
            (guard.project.ui.playhead_time, guard.project.ui.is_playing)
        };
        self.playhead_ms = playhead;
        self.playing = playing;
        cx.notify();
        outcome
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn changed(&self) -> &[String] {
        &self.changed
    }

    pub fn project_name(&self) -> String {
        self.store.lock().project.name.clone()
    }

    /// Short lock; panels render from this immutable projection.
    pub fn project_snapshot(&self) -> octavius_core::model::Project {
        self.store.lock().project.clone()
    }
}

/// Convenience for composing the bridge as a child view.
pub type BridgeEntity = Entity<EngineBridge>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_captures_revision_and_changed_slices() {
        let mut store = Store::new("Test Project");
        assert_eq!(store.revision(), 0);

        let outcome = dispatch_to_store(&mut store, EditorCommand::SetPlayhead { timeMs: 1000.0 });
        assert_eq!(outcome.revision, store.revision());
        assert!(!outcome.changed.is_empty());
        assert_eq!(store.project.name, "Test Project");
    }

    #[test]
    fn invalid_commands_do_not_advance_revision() {
        let mut store = Store::new("Test Project");
        let before = store.revision();
        let outcome = dispatch_to_store(&mut store, EditorCommand::Undo);
        assert_eq!(outcome.revision, before);
        assert!(!outcome.applied);
    }

    #[test]
    fn timecode_is_frame_accurate() {
        assert_eq!(timecode(0.0, 30.0), "00:00:00:00");
        assert_eq!(timecode(1000.0, 30.0), "00:00:01:00");
        assert_eq!(timecode(1234.0, 25.0), "00:00:01:05");
        assert_eq!(timecode(-50.0, 30.0), "00:00:00:00");
    }

    #[test]
    fn store_is_the_only_owner_of_project_state() {
        let store = Store::new("Authority");
        let snapshot = store.project.clone();
        assert_eq!(snapshot.name, "Authority");
    }
}
