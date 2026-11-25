//! P10/P48 patch: context-clip identity and snapshot-derived clip commands.
//! `panel_visibility.rs` (outside this write scope) has no `context_clip_id`
//! field and the native shell still has no clip right-click handler, so this
//! module owns the single active menu's captured clip id (menus are mutually
//! exclusive). All helpers take a `Project` snapshot; no UI-owned selection is
//! ever substituted for an explicit captured id unless it is absent/invalid.
//!
//! React ground truth: `timeline-context-menu-manager.tsx:155-186` (Scale/Fit),
//! `:252-270` (Link toggle), `:235-251` (Enable link group),
//! `:305-315` (Rotoscope selection + panel).
use std::sync::{Mutex, MutexGuard, OnceLock};
use octavius_core::commands::{self, EditorCommand, TransformPatch};
use octavius_core::model::{Project, TimeRange};
static ACTIVE_CLIP: OnceLock<Mutex<Option<String>>> = OnceLock::new();
fn cell() -> &'static Mutex<Option<String>> {
    ACTIVE_CLIP.get_or_init(|| Mutex::new(None))
}
fn lock() -> MutexGuard<'static, Option<String>> {
    cell().lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Called when the shell opens a clip context menu (or its Label submenu).
pub fn capture(clip_id: Option<String>) {
    *lock() = clip_id;
}
pub fn captured() -> Option<String> {
    lock().clone()
}
pub fn clear() {
    *lock() = None;
}

/// Typed preview for React's RippleDeletePreviewPanel
/// (`timeline-context-menu-manager.tsx:211-234,380-387`). The first menu click
/// only stages this; `stage_or_confirm` emits the command on the second click.
#[derive(Debug, Clone, PartialEq)]
pub struct RipplePreview {
    pub ranges: Vec<TimeRange>,
    pub count: usize,
}
static RIPPLE: OnceLock<Mutex<Option<RipplePreview>>> = OnceLock::new();
fn ripple_lock() -> MutexGuard<'static, Option<RipplePreview>> {
    RIPPLE.get_or_init(|| Mutex::new(None)).lock().unwrap_or_else(|p| p.into_inner())
}
pub fn ripple_state() -> Option<RipplePreview> { ripple_lock().clone() }
pub fn clear_ripple() { *ripple_lock() = None; }
pub enum RippleGate { Staged, Confirmed(RipplePreview) }
pub fn stage_or_confirm(preview: RipplePreview) -> RippleGate {
    let mut state = ripple_lock();
    if state.as_ref() == Some(&preview) {
        RippleGate::Confirmed(state.take().unwrap())
    } else {
        *state = Some(preview);
        RippleGate::Staged
    }
}

fn overlaps(a: TimeRange, b: TimeRange) -> bool { a.from < b.to && b.from < a.to }

pub fn ripple_regions(project: &Project, captured: Option<&str>) -> Option<Vec<TimeRange>> {
    if let (Some(a), Some(b)) = (project.ui.mark_in, project.ui.mark_out) {
        if (a - b).abs() > f64::EPSILON {
            return Some(vec![TimeRange { from: a.min(b), to: a.max(b) }]);
        }
    }
    let selected = &project.ui.selection;
    if selected.len() > 1 {
        let regions: Vec<TimeRange> = selected.iter().filter_map(|id| project.clips.get(id))
            .map(|clip| clip.display).collect();
        if !regions.is_empty() { return Some(regions); }
    }
    let id = resolve(project, captured)?;
    project.clips.get(id).map(|clip| vec![clip.display])
}

/// Exact affected ranges plus the number of clips they overlap.
pub fn ripple_preview(project: &Project, captured: Option<&str>) -> Option<RipplePreview> {
    let ranges = ripple_regions(project, captured)?;
    let count = project.clips.values()
        .filter(|clip| ranges.iter().any(|range| overlaps(clip.display, *range))).count();
    Some(RipplePreview { ranges, count })
}

/// Prefer the id captured at open time; fall back to project selection only
/// when the captured id is missing or absent from the authoritative project.
fn valid_id<'a>(project: &'a Project, id: Option<&'a str>) -> Option<&'a str> {
    id.filter(|id| project.clips.contains_key(*id))
}
pub fn resolve<'a>(project: &'a Project, captured: Option<&'a str>) -> Option<&'a str> {
    valid_id(project, captured)
        .or_else(|| valid_id(project, project.ui.selection.first().map(String::as_str)))
}

fn source_size(project: &Project, clip: &octavius_core::model::Clip) -> (f64, f64) {
    let details = |key: &str| clip.details.get(key).and_then(|v| v.as_f64()).filter(|v| *v > 0.0);
    if let (Some(w), Some(h)) = (details("width"), details("height")) {
        return (w, h);
    }
    let src = clip.details.get("src").and_then(|v| v.as_str());
    let upload = project.uploads.iter().find(|upload| {
        clip.asset_id.as_ref() == Some(&upload.id) || src.is_some_and(|src| src == upload.object_url)
    });
    if let Some((w, h)) = upload.and_then(|u| match (u.width, u.height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => Some((w as f64, h as f64)),
        _ => None,
    }) {
        return (w, h);
    }
    (1920.0, 1080.0) // React `applyScale` fallback
}

/// React `applyScale(mode)` (`timeline-context-menu-manager.tsx:155-186`):
/// scale = max(canvas/src) for cover, min(canvas/src) for contain, plus x/y=0.
pub fn scale_commands(project: &Project, clip_id: &str, cover: bool) -> Option<Vec<EditorCommand>> {
    let clip = project.clips.get(clip_id)?;
    let (src_w, src_h) = source_size(project, clip);
    let canvas = project.sequences.get(&project.root_sequence_id)
        .map(|sequence| sequence.canvas)
        .unwrap_or_default();
    let canvas_w = if canvas.width > 0 { canvas.width as f64 } else { 1920.0 };
    let canvas_h = if canvas.height > 0 { canvas.height as f64 } else { 1080.0 };
    let ratio_x = canvas_w / src_w;
    let ratio_y = canvas_h / src_h;
    let scale = if cover { ratio_x.max(ratio_y) } else { ratio_x.min(ratio_y) };
    Some(vec![commands::update_transform(clip_id, TransformPatch {
        x: Some(0.0), y: Some(0.0), scale_x: Some(scale), scale_y: Some(scale),
        ..Default::default()
    })])
}

/// React `onRotoscope` (`:305-315`): SET_SELECTION then open the panel.
pub fn rotoscope_commands(clip_id: &str) -> Vec<EditorCommand> {
    vec![
        commands::set_selection(vec![clip_id.to_string()]),
        EditorCommand::SetRotoscopePanelOpen { open: true },
    ]
}

/// React `onToggleLink` (`:252-270`): unlink when already linked, else link.
/// React requires two selected clips for either operation.
pub fn link_command(project: &Project, captured: Option<&str>, selected: &[String]) -> Option<EditorCommand> {
    let clip_id = resolve(project, captured)?;
    if selected.len() < 2 { return None }
    let linked = project.clips.get(clip_id)?.link_group_id.is_some();
    Some(if linked {
        commands::unlink_clips(selected.to_vec())
    } else {
        commands::link_clips(selected.to_vec())
    })
}

/// React `onToggleEnable` (`:235-251`): toggle the context clip's link group
/// only â€” never unrelated clips that merely happen to be selected.
pub fn enable_commands(project: &Project, captured: Option<&str>) -> Option<Vec<EditorCommand>> {
    let clip_id = resolve(project, captured)?;
    let clip = project.clips.get(clip_id)?;
    let enabled = clip.details.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
    let mut targets: Vec<String> = match &clip.link_group_id {
        Some(group) => project.clips.iter()
            .filter(|(_, other)| other.link_group_id.as_ref() == Some(group))
            .map(|(id, _)| id.clone()).collect(),
        None => vec![clip_id.to_string()],
    };
    targets.sort();
    if targets.is_empty() { return None }
    Some(targets.into_iter().map(|id| {
        commands::update_details(&id, serde_json::json!({"enabled": !enabled}))
    }).collect())
}

/// Snapshot-derived checked flags; the base-capture value is used when there
/// is no valid context clip so the captured geometry/flags stay byte-identical.
pub fn checked(label: &str, base: bool, project: &Project, captured: Option<&str>) -> bool {
    let Some(clip_id) = resolve(project, captured) else { return base };
    let Some(clip) = project.clips.get(clip_id) else { return base };
    match label {
        "Enable" => clip.details.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true),
        "Link" => clip.link_group_id.is_some(),
        _ => base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::fixtures::create_test_project;

    const A: &str = "clip-video-interview-1";
    const B: &str = "clip-video-broll-2";
    const C: &str = "clip-overlay-title-3";

    fn project() -> Project {
        let mut p = create_test_project("P10-patch");
        p.ui.selection = vec![A.into(), B.into()];
        // The rich fixture ships link groups; P10's captured base is unlinked.
        for id in [A, B, C] { p.clips.get_mut(id).unwrap().link_group_id = None; }
        p
    }
    fn cmds(result: Option<Vec<EditorCommand>>) -> Vec<EditorCommand> { result.unwrap_or_default() }

    #[test]
    fn scale_uses_react_cover_and_contain_ratio() {
        let mut p = project();
        p.clips.get_mut(A).unwrap().details = serde_json::json!({"width": 1000, "height": 1000});
        let seq_id = p.root_sequence_id.clone();
        p.sequences.get_mut(&seq_id).unwrap().canvas.width = 2000;
        p.sequences.get_mut(&seq_id).unwrap().canvas.height = 1000;
        let cover = cmds(scale_commands(&p, A, true));
        let contain = cmds(scale_commands(&p, A, false));
        let patch_of = |cmd: &EditorCommand| match cmd {
            EditorCommand::UpdateClip { transform: Some(t) , .. } => t.clone(),
            other => panic!("expected UpdateClip transform, got {other:?}"),
        };
        assert_eq!(patch_of(&cover[0]), TransformPatch {
            x: Some(0.0), y: Some(0.0), scale_x: Some(2.0), scale_y: Some(2.0),
            ..Default::default()
        });
        assert_eq!(patch_of(&contain[0]).scale_x, Some(1.0));
        assert_eq!(patch_of(&contain[0]).scale_y, Some(1.0));
    }

    #[test]
    fn scale_falls_back_to_upload_dimensions() {
        let mut p = project();
        p.clips.get_mut(A).unwrap().details = serde_json::json!({"src": "video://upload-1"});
        p.clips.get_mut(A).unwrap().asset_id = Some("upload-1".into());
        p.uploads.push(octavius_core::model::UploadedFile {
            id: "upload-1".into(), file_name: "u.mp4".into(), file_path: "u.mp4".into(),
            file_size: 1, content_type: "video/mp4".into(), progress: 1.0,
            upload_type: octavius_core::model::UploadType::Video,
            object_url: "video://upload-1".into(), status: "ready".into(), created_at: 0,
            duration: None, width: Some(500), height: Some(1000), fps: None, color: None,
            folder_id: None, probe: None, persist_status: None, asset_ref: None,
            decode_strategy: None, native_path: None, source_url: None,
        });
        let seq_id = p.root_sequence_id.clone();
        p.sequences.get_mut(&seq_id).unwrap().canvas.width = 1000;
        p.sequences.get_mut(&seq_id).unwrap().canvas.height = 1000;
        let scale = cmds(scale_commands(&p, A, true))[0].clone();
        // src 500x1000, canvas 1000x1000 -> cover max(2,1)=2, contain min(2,1)=1.
        assert!(matches!(scale, EditorCommand::UpdateClip { transform: Some(TransformPatch { scale_x: Some(v), .. }), .. } if (v - 2.0).abs() < f64::EPSILON));
        assert_eq!(cmds(scale_commands(&p, A, false))[0], commands::update_transform(A, TransformPatch {
            x: Some(0.0), y: Some(0.0), scale_x: Some(1.0), scale_y: Some(1.0), ..Default::default()
        }));
    }

    #[test]
    fn rotoscope_dispatches_selection_then_panel() {
        assert_eq!(rotoscope_commands(A), vec![
            commands::set_selection(vec![A.to_string()]),
            EditorCommand::SetRotoscopePanelOpen { open: true },
        ]);
    }

    #[test]
    fn link_toggles_by_context_clip_group() {
        let mut p = project();
        let selected = vec![A.to_string(), C.to_string()];
        assert_eq!(link_command(&p, Some(A), &selected), Some(commands::link_clips(selected.clone())));
        p.clips.get_mut(A).unwrap().link_group_id = Some("group-1".into());
        p.clips.get_mut(B).unwrap().link_group_id = Some("group-1".into());
        assert_eq!(link_command(&p, Some(A), &selected), Some(commands::unlink_clips(selected.clone())));
        assert_eq!(link_command(&p, Some(A), &[A.to_string()]), None);
    }

    #[test]
    fn enable_targets_only_the_context_link_group() {
        let mut p = project();
        p.ui.selection = vec![A.to_string(), C.to_string()];
        p.clips.get_mut(A).unwrap().link_group_id = Some("group-1".into());
        p.clips.get_mut(B).unwrap().link_group_id = Some("group-1".into());
        p.clips.get_mut(A).unwrap().details = serde_json::json!({"enabled": true});
        let issued = cmds(enable_commands(&p, Some(A)));
        // Deterministic id order: B sorts before A.
        assert_eq!(issued, vec![
            commands::update_details(B, serde_json::json!({"enabled": false})),
            commands::update_details(A, serde_json::json!({"enabled": false})),
        ]);
        assert!(!issued.iter().any(|cmd| format!("{cmd:?}").contains(C)));
    }

    #[test]
    fn resolve_prefers_captured_then_falls_back_to_selection() {
        let p = project();
        assert_eq!(resolve(&p, Some(B)), Some(B));
        assert_eq!(resolve(&p, Some("not-a-clip")), Some(A));
        assert_eq!(resolve(&p, None), Some(A));
    }

    #[test]
    fn checked_flags_follow_context_clip_without_geometry_change() {
        let mut p = project();
        assert!(!checked("Link", false, &p, None));
        p.clips.get_mut(A).unwrap().link_group_id = Some("group-1".into());
        p.clips.get_mut(A).unwrap().details = serde_json::json!({"enabled": false});
        assert!(checked("Link", false, &p, Some(A)));
        assert!(!checked("Enable", true, &p, Some(A)));
    }

    #[test]
    fn ripple_preview_stages_then_confirms_and_close_clears_it() {
        let mut p = project();
        p.ui.mark_in = Some(100.0);
        p.ui.mark_out = Some(200.0);
        let preview = ripple_preview(&p, None).unwrap();
        assert_eq!(preview.ranges, vec![TimeRange { from: 100.0, to: 200.0 }]);
        let overlapping = p.clips.values().filter(|clip| clip.display.from < 200.0
            && 100.0 < clip.display.to).count();
        assert_eq!(preview.count, overlapping);
        clear_ripple();
        assert!(matches!(stage_or_confirm(preview.clone()), RippleGate::Staged));
        assert_eq!(ripple_state(), Some(preview.clone()));
        assert!(matches!(stage_or_confirm(preview.clone()), RippleGate::Confirmed(_)));
        assert_eq!(ripple_state(), None);
        stage_or_confirm(preview);
        clear_ripple(); // menu close path
        assert_eq!(ripple_state(), None);
    }
}
