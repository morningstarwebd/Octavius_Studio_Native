//! Undo history.
//!
//! TS source: `engine-core.ts` engine store (`MAX_HISTORY = 10`).
//!
//! DIVERGENCE (plan §4 binding): the approved plan mandates **120-step undo**
//! in native history, so `MAX_DEPTH = 120` here. TS keeps 10. The parity log
//! records this as an intentional plan-over-TS upgrade; all other history
//! rules (selection/playhead never undoable — see `reducer::is_undoable`)
//! match TS exactly.

use crate::model::Project;

const MAX_DEPTH: usize = 120;

#[derive(Debug, Clone)]
pub enum HistoryEntry {
    Snapshot(String),
    ParamDiff {
        clip_id: String,
        effect_id: String,
        before: serde_json::Value,
        after: serde_json::Value,
    },
}

/// Undo/redo stacks over serialized project snapshots or lightweight parameter diffs.
#[derive(Debug, Default)]
pub struct History {
    past: std::collections::VecDeque<HistoryEntry>,
    future: Vec<HistoryEntry>,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    /// Push pre-mutation snapshot. No-op for non-undoable commands
    /// (TS comment: "selection change as an edit, or (worst) fill the
    /// entire MAX_HISTORY with view state").
    pub fn push_cmd(&mut self, cmd: &crate::commands::EditorCommand, project: &Project) {
        if !crate::reducer::is_undoable(cmd) {
            return;
        }
        self.push(project);
    }

    /// Push lightweight parameter diff (~200 B) instead of whole-project snapshot.
    pub fn push_param_diff(
        &mut self,
        clip_id: String,
        effect_id: String,
        before: serde_json::Value,
        after: serde_json::Value,
    ) {
        self.past.push_back(HistoryEntry::ParamDiff {
            clip_id,
            effect_id,
            before,
            after,
        });
        while self.past.len() > MAX_DEPTH {
            self.past.pop_front();
        }
        self.future.clear();
    }

    /// Push pre-mutation snapshot. Drops oldest beyond 120.
    pub fn push(&mut self, project: &Project) {
        let snapshot = serde_json::to_string(project).unwrap_or_default();
        self.past.push_back(HistoryEntry::Snapshot(snapshot));
        while self.past.len() > MAX_DEPTH {
            self.past.pop_front();
        }
        self.future.clear();
    }

    fn restore(project: &mut Project, snapshot: &str) -> bool {
        match serde_json::from_str::<Project>(snapshot) {
            Ok(p) => {
                *project = p;
                true
            }
            Err(_) => false,
        }
    }

    pub fn undo(&mut self, project: &mut Project) -> bool {
        let entry = match self.past.pop_back() {
            Some(e) => e,
            None => return false,
        };
        match entry {
            HistoryEntry::Snapshot(snap) => {
                let cur = serde_json::to_string(project).unwrap_or_default();
                self.future.push(HistoryEntry::Snapshot(cur));
                Self::restore(project, &snap)
            }
            HistoryEntry::ParamDiff {
                clip_id,
                effect_id,
                before,
                after,
            } => {
                if let Some(c) = project.clips.get_mut(&clip_id) {
                    if let Some(e) = c.applied_effects.iter_mut().find(|e| e.id == effect_id) {
                        e.params = before.clone();
                        self.future.push(HistoryEntry::ParamDiff {
                            clip_id,
                            effect_id,
                            before,
                            after,
                        });
                        return true;
                    }
                }
                false
            }
        }
    }

    pub fn redo(&mut self, project: &mut Project) -> bool {
        let entry = match self.future.pop() {
            Some(e) => e,
            None => return false,
        };
        match entry {
            HistoryEntry::Snapshot(snap) => {
                let cur = serde_json::to_string(project).unwrap_or_default();
                self.past.push_back(HistoryEntry::Snapshot(cur));
                Self::restore(project, &snap)
            }
            HistoryEntry::ParamDiff {
                clip_id,
                effect_id,
                before,
                after,
            } => {
                if let Some(c) = project.clips.get_mut(&clip_id) {
                    if let Some(e) = c.applied_effects.iter_mut().find(|e| e.id == effect_id) {
                        e.params = after.clone();
                        self.past.push_back(HistoryEntry::ParamDiff {
                            clip_id,
                            effect_id,
                            before,
                            after,
                        });
                        return true;
                    }
                }
                false
            }
        }
    }

    pub fn depth(&self) -> usize {
        self.past.len()
    }

    /// Entries available for redo (TS canRedo).
    pub fn redo_depth(&self) -> usize {
        self.future.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::create_empty_project;

    #[test]
    fn history_caps_at_120_per_plan() {
        let mut h = History::new();
        let p = create_empty_project("t");
        for _ in 0..200 {
            h.push(&p);
        }
        assert_eq!(h.depth(), 120);
    }

    #[test]
    fn selection_never_enters_history_like_ts() {
        let mut h = History::new();
        let p = create_empty_project("t");
        h.push_cmd(
            &crate::commands::EditorCommand::SetSelection { clipIds: vec![] },
            &p,
        );
        h.push_cmd(
            &crate::commands::EditorCommand::SetPlayhead { timeMs: 5.0 },
            &p,
        );
        assert_eq!(h.depth(), 0);
        h.push_cmd(&crate::commands::delete_clip("x"), &p);
        assert_eq!(h.depth(), 1);
    }

    #[test]
    fn undo_redo_round_trip() {
        let mut h = History::new();
        let mut p = create_empty_project("t");
        h.push(&p);
        p.ui.playhead_time = 999.0;
        assert!(h.undo(&mut p));
        assert_eq!(p.ui.playhead_time, 0.0);
        assert_eq!(h.redo_depth(), 1);
        assert!(h.redo(&mut p));
        assert_eq!(p.ui.playhead_time, 999.0);
    }

    #[test]
    fn undo_redo_param_diff() {
        use crate::model::{AppliedEffect, Clip};
        let mut h = History::new();
        let mut p = create_empty_project("t");
        let mut clip: Clip = serde_json::from_value(serde_json::json!({
            "id": "c1",
            "type": "audio",
            "trackId": "a1",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 }
        })).unwrap();
        clip.applied_effects.push(AppliedEffect {
            id: "e1".into(),
            kind: "gain".into(),
            enabled: true,
            params: serde_json::json!({ "gain": 0.0 }),
        });
        p.clips.insert("c1".into(), clip);

        // Mutate params: 0.0 -> 6.0
        h.push_param_diff(
            "c1".into(),
            "e1".into(),
            serde_json::json!({ "gain": 0.0 }),
            serde_json::json!({ "gain": 6.0 }),
        );
        p.clips.get_mut("c1").unwrap().applied_effects[0].params = serde_json::json!({ "gain": 6.0 });

        // Undo -> restores 0.0 without cloning/serializing project
        assert!(h.undo(&mut p));
        assert_eq!(
            p.clips.get("c1").unwrap().applied_effects[0].params["gain"],
            0.0
        );
        assert_eq!(h.redo_depth(), 1);

        // Redo -> restores 6.0
        assert!(h.redo(&mut p));
        assert_eq!(
            p.clips.get("c1").unwrap().applied_effects[0].params["gain"],
            6.0
        );
    }
}
