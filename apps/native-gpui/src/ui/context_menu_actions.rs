//! P10 typed row â†’ engine-command mapping. Every non-separator row maps to
//! real `EditorCommand`s from a `Project` snapshot or `Unsupported(reason)`.
//! React truth: `timeline-context-menu-manager.tsx:80-362`, `clip-context-menu.tsx`,
//! `context-menu.tsx`, `track-headers/part_02.tsx`. Clip rows prefer the captured id.

use crate::bridge::BridgeEntity;
use crate::ui::context_menus::{
    LabelSwatchDef, MenuItemDef, CLIP_CONTEXT_ROWS, LABEL_SWATCHES, TRACK_CONTEXT_ROWS,
};
use crate::ui::panel_48_menu_patch as patch;
use gpui::Context;
use octavius_core::commands::{self, EditorCommand, RippleScope};
use octavius_core::model::{Project, TrackType};

pub const UNKNOWN_ROW: &str = "unrecognised row";
pub const STUB_ROW: &str = "React stub: no native EditorCommand";
pub const DISABLED_ROW: &str = "disabled in React base capture";
pub const NO_SELECTION: &str = "no actionable clip/selection in project snapshot";

#[derive(Debug, Clone, PartialEq)]
pub enum ContextAction {
    Commands(Vec<EditorCommand>),
    /// First click stages React-style ripple preview; second click dispatches.
    PreviewRipple(patch::RipplePreview),
    Unsupported(&'static str),
}
impl ContextAction {
    pub fn commands(&self) -> &[EditorCommand] {
        match self { Self::Commands(cmds) => cmds, _ => &[] }
    }
    pub fn is_supported(&self) -> bool { matches!(self, Self::Commands(_) | Self::PreviewRipple(_)) }
    pub fn reason(&self) -> Option<&'static str> {
        match self { Self::Unsupported(reason) => Some(*reason), _ => None }
    }
}

/// 28 clip + 14 swatch + 4 track = 46 non-separator rows (brief's "39" is an
/// arithmetic slip; track has 5 rows including one separator).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowCoverage { pub clip: usize, pub label: usize, pub track: usize }
pub const fn expected_row_coverage() -> RowCoverage { RowCoverage { clip: 28, label: 14, track: 4 } }

fn one(command: EditorCommand) -> ContextAction { ContextAction::Commands(vec![command]) }
fn unsupported(reason: &'static str) -> ContextAction { ContextAction::Unsupported(reason) }
fn ids(project: &Project) -> Vec<String> { project.ui.selection.clone() }
fn commands(result: Option<Vec<EditorCommand>>) -> ContextAction {
    match result { Some(cmds) => ContextAction::Commands(cmds), None => unsupported(NO_SELECTION) }
}
/// React `LABEL_NAME_TO_KEY` (`clip-context-menu.tsx:33-47`). "None" â†’ `""`,
/// which React sends as `undefined`; native sends `label: None`.
fn label_key(name: &str) -> Option<&'static str> {
    Some(match name {
        "Aqua" => "aqua", "Blue" => "blue", "Cyan" => "cyan", "Green" => "green",
        "Magenta" => "magenta", "Olive" => "olive", "Orange" => "orange",
        "Purple" => "purple", "Red" => "red", "Rose" => "rose", "Sky Blue" => "sky",
        "Tan" => "tan", "Yellow" => "yellow", "None" => "", _ => return None,
    })
}

fn select_track_clips(project: &Project, captured: Option<&str>) -> ContextAction {
    let Some(id) = patch::resolve(project, captured) else { return unsupported(NO_SELECTION) };
    match project.clips.get(id).and_then(|clip| project.tracks.get(&clip.track_id)) {
        Some(track) => one(EditorCommand::SetSelection { clipIds: track.clip_ids.clone() }),
        None => unsupported(NO_SELECTION),
    }
}

/// Raw mapping by label. Disabled rows map too (the surface stays total);
/// `dispatchable` is the render-time gate.
pub fn clip_row_action(label: &str, project: &Project, captured: Option<&str>) -> ContextAction {
    let selected = ids(project);
    match label {
        "Cut" if !selected.is_empty() => one(commands::cut_selection(selected)),
        "Copy" if !selected.is_empty() => one(commands::copy_selection(selected)),
        "Paste" => one(commands::paste_at_playhead()),
        // React Clear deletes the context clip (`[clipId]`), not the selection.
        "Clear" => match patch::resolve(project, captured) {
            Some(id) => one(commands::delete_clips(vec![id.to_string()])),
            None => unsupported(NO_SELECTION),
        },
        "Ripple Delete" => match patch::ripple_preview(project, captured) {
            Some(preview) => ContextAction::PreviewRipple(preview),
            None => unsupported(NO_SELECTION),
        },
        "Enable" => commands(patch::enable_commands(project, captured)),
        "Link" => match patch::link_command(project, captured, &selected) {
            Some(cmd) => one(cmd),
            None => unsupported(NO_SELECTION),
        },
        "Group" if selected.len() >= 2 => one(commands::link_clips(selected.clone())),
        "Ungroup" if !selected.is_empty() => one(commands::unlink_clips(selected.clone())),
        "Merge Clips..." if selected.len() >= 2 => one(commands::merge_clips(selected.clone())),
        "Select Track Clips" => select_track_clips(project, captured),
        "Scale to Frame Size" | "Fit to Frame" => match patch::resolve(project, captured) {
            Some(id) => commands(patch::scale_commands(project, id, label == "Scale to Frame Size")),
            None => unsupported(NO_SELECTION),
        },
        "Rotoscope Subject..." => match patch::resolve(project, captured) {
            Some(id) => ContextAction::Commands(patch::rotoscope_commands(id)),
            None => unsupported(NO_SELECTION),
        },
        _ => unsupported(STUB_ROW),
    }
}

pub fn swatch_action(swatch: &LabelSwatchDef, project: &Project) -> ContextAction {
    let Some(key) = label_key(swatch.name) else { return unsupported(UNKNOWN_ROW) };
    let payload = if key.is_empty() { None } else { Some(key.to_string()) };
    let selected = ids(project);
    if selected.is_empty() { return unsupported(NO_SELECTION) }
    ContextAction::Commands(selected.iter()
        .map(|id| commands::set_clip_label(id, payload.clone())).collect())
}

fn track_toggle(project: &Project, video: bool) -> ContextAction {
    let mut tracks: Vec<_> = project.tracks.values().filter(|track| {
        if video { matches!(track.track_type, TrackType::Video | TrackType::Overlay) }
        else { track.track_type == TrackType::Audio }
    }).collect();
    tracks.sort_by(|a, b| (a.order, &a.id).cmp(&(b.order, &b.id)));
    if tracks.is_empty() { return unsupported("no matching tracks") }
    // React `part_02.tsx:185-201` toggles `hidden` for BOTH video and audio.
    ContextAction::Commands(tracks.into_iter().map(|track| EditorCommand::UpdateTrack {
        trackId: track.id.clone(), locked: None, muted: None, hidden: Some(!track.hidden),
        name: None, order: None, pairedTrackId: None, solo: None,
    }).collect())
}

pub fn track_row_action(label: &str, project: &Project) -> ContextAction {
    match label {
        // React opens Add/Delete Tracks modals here; no immediate command.
        "Add Track" | "Delete Track" => unsupported(STUB_ROW),
        "Toggle Video Output" => track_toggle(project, true),
        "Toggle Audio Output" => track_toggle(project, false),
        _ => unsupported(UNKNOWN_ROW),
    }
}

fn dispatchable(row: &MenuItemDef, action: ContextAction) -> ContextAction {
    if row.is_disabled { unsupported(DISABLED_ROW) } else { action }
}
pub fn clip_actions(project: &Project, captured: Option<&str>) -> Vec<ContextAction> {
    CLIP_CONTEXT_ROWS.iter().map(|r| dispatchable(r, clip_row_action(r.label, project, captured))).collect()
}
pub fn checked_flags(project: &Project, captured: Option<&str>) -> Vec<bool> {
    CLIP_CONTEXT_ROWS.iter().map(|r| patch::checked(r.label, r.is_checked, project, captured)).collect()
}
pub fn label_actions(project: &Project) -> Vec<ContextAction> {
    LABEL_SWATCHES.iter().map(|s| swatch_action(s, project)).collect()
}
pub fn track_actions(project: &Project) -> Vec<ContextAction> {
    TRACK_CONTEXT_ROWS.iter().map(|r| dispatchable(r, track_row_action(r.label, project))).collect()
}

/// Single production dispatch path. A first Ripple Delete click only stages
/// the typed preview; the second identical click emits the real command.
pub fn dispatch<T: 'static>(action: ContextAction, bridge: &BridgeEntity, cx: &mut Context<T>) {
    match action {
        ContextAction::Commands(cmds) => for command in cmds {
            bridge.update(cx, |bridge, cx| { bridge.dispatch(command, cx); });
        },
        ContextAction::PreviewRipple(preview) => match patch::stage_or_confirm(preview) {
            patch::RippleGate::Staged => cx.notify(),
            patch::RippleGate::Confirmed(confirmed) => {
                bridge.update(cx, |bridge, cx| {
                    bridge.dispatch(commands::ripple_delete(confirmed.ranges, RippleScope::AllUnlocked, true), cx);
                });
                cx.notify();
            }
        },
        ContextAction::Unsupported(_) => {}
    }
}
#[cfg(test)]
#[path = "context_menu_actions_tests.rs"]
mod context_menu_actions_tests;
