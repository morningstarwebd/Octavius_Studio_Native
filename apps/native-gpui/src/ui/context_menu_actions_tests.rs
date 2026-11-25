//! P10 tests for the typed context-menu action mapping (sibling of
//! `context_menu_actions.rs`, kept out of the production file for the 320-line
//! limit). Every test asserts a discriminating React-derived invariant.

use super::*;
use octavius_core::fixtures::create_test_project;

const A: &str = "clip-video-interview-1";
const B: &str = "clip-video-broll-2";
const C: &str = "clip-overlay-title-3";

fn project() -> Project {
    let mut p = create_test_project("P10");
    p.tracks.retain(|id, _| matches!(id.as_str(),
        "track-video-v1" | "track-video-v2" | "track-audio-a1"));
    p.ui.selection = vec![A.into(), B.into()];
    p.ui.mark_in = None;
    p.ui.mark_out = None;
    for id in [A, B, C] { p.clips.get_mut(id).unwrap().link_group_id = None; } // base capture is unlinked
    p
}
fn cmds(action: &ContextAction) -> Vec<EditorCommand> { action.commands().to_vec() }

/// Rows whose React handler is a dialog, custom DOM event, submenu opener,
/// or (for Nest) only a menu close. No single EditorCommand exists on click.
const NO_IMMEDIATE_COMMAND: &[(&str, &str)] = &[
    ("Render Previews In-to-Out", "timeline-context-menu-manager.tsx:94-110 — window CustomEvent PREVIEW_RENDER_IN_TO_OUT_EVENT"),
    ("Auto Cut Silence", "timeline-context-menu-manager.tsx:286-292 — opens AutoCutSilencePanel"),
    ("Add Track...", "timeline-context-menu-manager.tsx:301-304 — window CustomEvent opentrackmodal"),
    ("Nest...", "timeline-context-menu-manager.tsx:273-275 — only closes the menu"),
    ("Label", "clip-context-menu.tsx:210-229 — submenu opener, no command"),
    ("Speed/Duration...", "timeline-context-menu-manager.tsx:134-153,272 — opens SpeedDialog"),
    ("Rename...", "timeline-context-menu-manager.tsx:112-132,271 — opens RenameDialog"),
];

#[test]
fn expected_row_coverage_is_exact() {
    let p = project();
    assert_eq!(expected_row_coverage(), RowCoverage { clip: 28, label: 14, track: 4 });
    assert_eq!(expected_row_coverage().clip + expected_row_coverage().label + expected_row_coverage().track, 46);
    assert_eq!(CLIP_CONTEXT_ROWS.iter().filter(|r| !r.is_separator).count(), 28);
    assert_eq!(LABEL_SWATCHES.len(), 14);
    assert_eq!(TRACK_CONTEXT_ROWS.iter().filter(|r| !r.is_separator).count(), 4);
    assert_eq!(clip_actions(&p, None).len(), CLIP_CONTEXT_ROWS.len());
    assert_eq!(label_actions(&p).len(), LABEL_SWATCHES.len());
    assert_eq!(track_actions(&p).len(), TRACK_CONTEXT_ROWS.len());
    assert_eq!(checked_flags(&p, None).len(), CLIP_CONTEXT_ROWS.len());
    for r in CLIP_CONTEXT_ROWS.iter().filter(|r| !r.is_separator) {
        assert_ne!(clip_row_action(r.label, &p, None).reason(), Some(UNKNOWN_ROW), "{}", r.label);
    }
    for s in LABEL_SWATCHES {
        assert_ne!(swatch_action(s, &p).reason(), Some(UNKNOWN_ROW), "{}", s.name);
    }
    for r in TRACK_CONTEXT_ROWS.iter().filter(|r| !r.is_separator) {
        assert_ne!(track_row_action(r.label, &p).reason(), Some(UNKNOWN_ROW), "{}", r.label);
    }
}

#[test]
fn every_enabled_row_outside_allowlist_dispatches_a_command() {
    let p = project();
    let rows: Vec<&MenuItemDef> = CLIP_CONTEXT_ROWS.iter()
        .filter(|r| !r.is_separator && !r.is_disabled).collect();
    assert_eq!(rows.len(), 19);
    for row in rows {
        let action = clip_row_action(row.label, &p, None);
        if let Some((_, citation)) = NO_IMMEDIATE_COMMAND.iter().find(|(label, _)| *label == row.label) {
            assert!(!action.is_supported(), "{} must stay a no-command row: {}", row.label, citation);
        } else {
            assert!(action.is_supported(), "{} has a React command but dispatched nothing", row.label);
        }
    }
}

#[test]
fn cut_copy_paste_use_project_selection() {
    let p = project();
    let sel = p.ui.selection.clone();
    assert_eq!(cmds(&clip_row_action("Cut", &p, None)), vec![commands::cut_selection(sel.clone())]);
    assert_eq!(cmds(&clip_row_action("Copy", &p, None)), vec![commands::copy_selection(sel)]);
    assert_eq!(cmds(&clip_row_action("Paste", &p, None)), vec![commands::paste_at_playhead()]);
}

#[test]
fn clear_targets_context_clip() {
    let p = project();
    assert_eq!(cmds(&clip_row_action("Clear", &p, None)),
        vec![EditorCommand::DeleteClip { clipIds: vec![A.into()] }]);
    assert_eq!(cmds(&clip_row_action("Clear", &p, Some(C))),
        vec![EditorCommand::DeleteClip { clipIds: vec![C.into()] }]);
}

#[test]
fn ripple_row_stages_preview_instead_of_dispatching() {
    let p = project();
    let action = clip_row_action("Ripple Delete", &p, None);
    let ContextAction::PreviewRipple(preview) = &action else {
        panic!("Ripple Delete must stage a preview, not dispatch: {action:?}");
    };
    let regions: Vec<_> = p.ui.selection.iter().map(|id| p.clips[id].display).collect();
    assert_eq!(preview.ranges, regions);
    let overlapping = p.clips.values().filter(|clip| preview.ranges.iter()
        .any(|range| clip.display.from < range.to && range.from < clip.display.to)).count();
    assert_eq!(preview.count, overlapping);
    assert!(preview.count > 0);
    assert!(cmds(&action).is_empty(), "first click must not emit RIPPLE_DELETE");
}

#[test]
fn link_toggles_by_context_group_and_unlink_merge_stay_exact() {
    let p = project();
    let sel = p.ui.selection.clone();
    assert_eq!(cmds(&clip_row_action("Link", &p, None)), vec![commands::link_clips(sel.clone())]);
    assert_eq!(cmds(&clip_row_action("Group", &p, None)), vec![commands::link_clips(sel.clone())]);
    assert_eq!(cmds(&clip_row_action("Ungroup", &p, None)), vec![commands::unlink_clips(sel.clone())]);
    assert_eq!(cmds(&clip_row_action("Merge Clips...", &p, None)), vec![commands::merge_clips(sel.clone())]);
    let mut linked = project();
    linked.clips.get_mut(A).unwrap().link_group_id = Some("g".into());
    assert_eq!(cmds(&clip_row_action("Link", &linked, Some(A))), vec![commands::unlink_clips(sel)]);
}

#[test]
fn scale_fit_and_rotoscope_rows_dispatch() {
    let p = project();
    let scale = cmds(&clip_row_action("Scale to Frame Size", &p, None));
    let fit = cmds(&clip_row_action("Fit to Frame", &p, None));
    assert!(matches!(scale[0], EditorCommand::UpdateClip { transform: Some(_), .. }));
    assert!(matches!(fit[0], EditorCommand::UpdateClip { transform: Some(_), .. }));
    assert_eq!(cmds(&clip_row_action("Rotoscope Subject...", &p, None)), patch::rotoscope_commands(A));
}

#[test]
fn set_clip_label_uses_all_14_canonical_keys_or_none() {
    let p = project();
    let sel = p.ui.selection.clone();
    let find = |name: &str| cmds(&swatch_action(LABEL_SWATCHES.iter()
        .find(|s| s.name == name).unwrap(), &p));
    let expected = [
        ("Aqua", "aqua"), ("Blue", "blue"), ("Cyan", "cyan"), ("Green", "green"),
        ("Magenta", "magenta"), ("Olive", "olive"), ("Orange", "orange"),
        ("Purple", "purple"), ("Red", "red"), ("Rose", "rose"), ("Sky Blue", "sky"),
        ("Tan", "tan"), ("Yellow", "yellow"), ("None", ""),
    ];
    for (name, key) in expected {
        let payload = if key.is_empty() { None } else { Some(key.to_string()) };
        let want: Vec<EditorCommand> = sel.iter()
            .map(|id| commands::set_clip_label(id, payload.clone())).collect();
        assert_eq!(find(name), want, "{}", name);
    }
}

#[test]
fn track_toggles_use_exact_update_track_shape() {
    let p = project();
    let video = cmds(&track_row_action("Toggle Video Output", &p));
    let audio = cmds(&track_row_action("Toggle Audio Output", &p));
    let exact = |id: &str| EditorCommand::UpdateTrack {
        trackId: id.into(), locked: None, muted: None, hidden: Some(true),
        name: None, order: None, pairedTrackId: None, solo: None,
    };
    assert_eq!(video, vec![exact("track-video-v1"), exact("track-video-v2")]);
    assert_eq!(audio, vec![exact("track-audio-a1")]);
}

#[test]
fn every_row_has_a_leading_glyph() {
    use crate::ui::context_menus::glyph_for;
    for row in CLIP_CONTEXT_ROWS.iter().chain(TRACK_CONTEXT_ROWS.iter())
        .filter(|r| !r.is_separator) {
        assert!(!glyph_for(row.label).is_empty(), "{}", row.label);
    }
    assert_eq!(glyph_for("Cut"), "✂");
    assert_eq!(glyph_for("Toggle Audio Output"), "♪");
}

#[test]
fn disabled_rows_never_produce_a_command() {
    let p = project();
    for row in CLIP_CONTEXT_ROWS.iter().chain(TRACK_CONTEXT_ROWS.iter()) {
        if row.is_disabled {
            let action = dispatchable(row, clip_row_action(row.label, &p, None));
            assert_eq!(action.reason(), Some(DISABLED_ROW), "{}", row.label);
            assert!(action.commands().is_empty(), "{}", row.label);
        }
    }
}
