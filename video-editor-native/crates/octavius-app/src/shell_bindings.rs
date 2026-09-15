//! Shell → Slint property bindings (N1 wiring contract).
//!
//! TS authority: `editor.tsx` regions + `panel-visibility-context.tsx`.
//! This module is Slint-agnostic on purpose: it maps [`AppState`] + viewport
//! to [`RegionPx`] — ABSOLUTE logical-px geometry for `ui/main.slint`
//! MainWindow properties. Rust, not Slint layouts, owns every number
//! (equivalent of react-resizable-panels emitting px to the DOM; see
//! N1-SHOT: px on Slint layout children propagates min→window and winit
//! auto-fits → feedback loop, so regions are plain positioned Rectangles).
//! `apps/desktop` applies the struct to the real window; unit tests pin
//! the mapping so binding regressions fail here, not in screenshots.

use crate::app_state::{
    AppState, PanelId, ALT_MEDIA_TOOLBAR_DEFAULT, ALT_MIN, ALT_SCENE_DEFAULT, CENTER_MIN,
    CENTER_PREVIEW_DEFAULT, CENTER_PREVIEW_MIN, CENTER_SIDE_DEFAULT, CENTER_SIDE_MIN,
    CENTER_TIMELINE_DEFAULT, CENTER_TOP_DEFAULT, HANDLE_PX, LAYOUT_PT_PX, LEFT_MIN,
    LEFT_PROJECT_DEFAULT, LEFT_SOURCE_DEFAULT, NAVBAR_H_PX, OUTER_AI_DEFAULT, OUTER_AI_MIN,
    OUTER_CENTER_DEFAULT, OUTER_CENTER_MIN, OUTER_LEFT_DEFAULT, OUTER_RIGHT_DEFAULT,
    OUTER_RIGHT_MIN,
};
use serde::{Deserialize, Serialize};

pub use crate::app_state::HANDLE_PX as HANDLE;

/// One-to-one with the absolute-geometry `in property` set on `MainWindow`
/// (ui/main.slint). Coordinates: logical px, origin = client top-left.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct RegionPx {
    pub navbar_h: f64,
    pub content_y: f64,
    pub region_h: f64,
    pub left_x: f64,
    pub left_w: f64,
    pub center_x: f64,
    pub center_w: f64,
    pub right_x: f64,
    pub right_w: f64,
    pub ai_x: f64,
    pub ai_w: f64,
    pub top_h: f64,
    pub timeline_y: f64,
    pub timeline_h: f64,
    pub source_h: f64,
    pub project_y: f64,
    pub project_h: f64,
    pub preview_w: f64,
    pub side_x: f64,
    pub side_w: f64,
}

/// Computes absolute region geometry from viewport + visibility,
/// implementing the TS ResizablePanel contracts exactly: defaultSize shares
/// over visible panels, minSize clamps (left min = useMinSizePx(300) =
/// min(40, 300/w*100)%), 8px handles iff both neighbors, 100% when solo.
///
/// `content_w`/`client_h` = client box; regions span below navbar+pt-2.
pub fn compute_layout(content_w: f64, client_h: f64, app: &AppState) -> RegionPx {
    let p = &app.panels;
    let left_vis = p.source_monitor || p.project_panel;
    let right_vis = p.effect_controls;
    let ai_vis = p.ai_chat;
    let avail_h = (client_h - NAVBAR_H_PX - LAYOUT_PT_PX).max(0.0);

    // Outer row: shares 25/55/20/24 over visible; handles 8px per boundary.
    let mut shares: Vec<(&str, f64, f64)> = Vec::new(); // (id, default, min_pct)
    if left_vis {
        shares.push((
            "left",
            OUTER_LEFT_DEFAULT,
            crate::app_state::min_size_pct(300.0, content_w),
        ));
    }
    shares.push(("center", OUTER_CENTER_DEFAULT, OUTER_CENTER_MIN));
    if right_vis {
        shares.push(("right", OUTER_RIGHT_DEFAULT, OUTER_RIGHT_MIN));
    }
    if ai_vis {
        shares.push(("ai", OUTER_AI_DEFAULT, OUTER_AI_MIN));
    }
    let handles_outer = (left_vis as u8 + right_vis as u8 + ai_vis as u8) as f64 * HANDLE_PX;
    let widths = split_row(content_w - handles_outer, &shares, content_w);
    let gx = |id: &str| widths.get(id).copied().unwrap_or(0.0);

    // Absolute x flow: visible blocks + 8px handles.
    let mut x = 0.0;
    let (left_x, left_w) = if left_vis {
        let w = gx("left");
        let r = (x, w);
        x += w + HANDLE_PX;
        r
    } else {
        (x, 0.0)
    };
    let center_w = gx("center");
    let center_x = x;
    x += center_w;
    let (right_x, right_w) = if right_vis {
        x += HANDLE_PX;
        let w = gx("right");
        let r = (x, w);
        x += w;
        r
    } else {
        (x, 0.0)
    };
    let (ai_x, ai_w) = if ai_vis {
        x += HANDLE_PX;
        let w = gx("ai");
        (x, w)
    } else {
        (x, 0.0)
    };

    // Left column: source 59 / project 41 + handle iff both.
    let (source_h, project_h, project_y) = if p.source_monitor && p.project_panel {
        let avail = (avail_h - HANDLE_PX).max(0.0);
        let (a, b) = split_pair(
            avail,
            avail_h,
            LEFT_SOURCE_DEFAULT,
            LEFT_PROJECT_DEFAULT,
            LEFT_MIN,
            LEFT_MIN,
        );
        (a, b, LAYOUT_PT_PX + NAVBAR_H_PX + a + HANDLE_PX)
    } else if p.source_monitor {
        (avail_h, 0.0, 0.0)
    } else if p.project_panel {
        (0.0, avail_h, NAVBAR_H_PX + LAYOUT_PT_PX)
    } else {
        (0.0, 0.0, 0.0)
    };

    // Center column: top 60 / timeline 40 + handle iff both (else solo 100).
    let show_top = p.preview || p.keyframe_panel;
    let (top_h, timeline_h) = if show_top && p.timeline {
        let avail = (avail_h - HANDLE_PX).max(0.0);
        split_pair(
            avail,
            avail_h,
            CENTER_TOP_DEFAULT,
            CENTER_TIMELINE_DEFAULT,
            CENTER_MIN,
            CENTER_MIN,
        )
    } else if show_top {
        (avail_h, 0.0)
    } else {
        (0.0, avail_h)
    };
    let timeline_y = if show_top {
        NAVBAR_H_PX + LAYOUT_PT_PX + top_h + HANDLE_PX
    } else {
        NAVBAR_H_PX + LAYOUT_PT_PX
    };

    // Top row: preview 70 / side 30 + handle iff both (else solo 100).
    let (preview_w, side_w) = if p.preview && p.keyframe_panel {
        let avail = (center_w - HANDLE_PX).max(0.0);
        split_pair(
            avail,
            center_w,
            CENTER_PREVIEW_DEFAULT,
            CENTER_SIDE_DEFAULT,
            CENTER_PREVIEW_MIN,
            CENTER_SIDE_MIN,
        )
    } else if p.preview {
        (center_w, 0.0)
    } else {
        (0.0, center_w)
    };
    let side_x = center_x
        + preview_w
        + if p.preview && p.keyframe_panel {
            HANDLE_PX
        } else {
            0.0
        };

    RegionPx {
        navbar_h: NAVBAR_H_PX,
        content_y: NAVBAR_H_PX + LAYOUT_PT_PX,
        region_h: avail_h,
        left_x,
        left_w,
        center_x,
        center_w,
        right_x,
        right_w,
        ai_x,
        ai_w,
        top_h,
        timeline_y,
        timeline_h,
        source_h,
        project_y,
        project_h,
        preview_w,
        side_x,
        side_w,
    }
}

/// Splits `avail` px across (id, default_share, min_pct) entries: proportional
/// shares, then min clamps (deficit absorbed by the largest entry, mirroring
/// react-resizable-panels clamping). Returns id → px.
fn split_row(
    avail: f64,
    shares: &[(&str, f64, f64)],
    content_w: f64,
) -> std::collections::HashMap<String, f64> {
    let mut out = std::collections::HashMap::new();
    let total: f64 = shares.iter().map(|(_, s, _)| s).sum();
    if total <= 0.0 || avail <= 0.0 {
        for (id, _, _) in shares {
            out.insert(id.to_string(), 0.0);
        }
        return out;
    }
    // Initial proportional split.
    let mut vals: Vec<(String, f64, f64)> = shares
        .iter()
        .map(|(id, s, m)| (id.to_string(), s / total * avail, m / 100.0 * content_w))
        .collect();
    // Clamp small entries to min; take the deficit from the largest entry.
    for i in 0..vals.len() {
        if vals[i].1 < vals[i].2 {
            let id = vals[i].0.clone();
            let deficit = vals[i].2 - vals[i].1;
            vals[i].1 = vals[i].2;
            if let Some(big) = vals
                .iter_mut()
                .filter(|v| v.0 != id)
                .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
            {
                big.1 = (big.1 - deficit).max(0.0);
            }
        }
    }
    for (id, v, _) in vals {
        out.insert(id, v.max(0.0));
    }
    out
}

/// Splits `avail` px across two entries with default-share ratio + min clamps.
/// Mins are % of the group `axis` (avail + handle), matching TS minSize.
fn split_pair(
    avail: f64,
    axis: f64,
    def_a: f64,
    def_b: f64,
    min_a_pct: f64,
    min_b_pct: f64,
) -> (f64, f64) {
    let total = def_a + def_b;
    let mut a = avail * def_a / total;
    let mut b = avail * def_b / total;
    let min_a = axis * min_a_pct / 100.0;
    let min_b = axis * min_b_pct / 100.0;
    if a < min_a {
        b = (b - (min_a - a)).max(0.0);
        a = min_a;
    }
    if b < min_b {
        a = (a - (min_b - b)).max(0.0);
        b = min_b;
    }
    (a.max(0.0), b.max(0.0))
}

/// Alt branch (compact <1024px): scene 65 / media 35 of full height.
pub fn compute_compact(content_h: f64) -> (f64, f64) {
    split_pair(
        content_h,
        content_h,
        ALT_SCENE_DEFAULT,
        ALT_MEDIA_TOOLBAR_DEFAULT,
        ALT_MIN,
        ALT_MIN,
    )
}

/// Applies a panel toggle callback id (Slint `toggle-panel(string)`) to state.
/// Unknown ids are ignored (TS: no-op for unknown keys).
pub fn apply_toggle(app: &mut AppState, id: &str) {
    let panel = match id {
        "sourceMonitor" => PanelId::SourceMonitor,
        "projectPanel" => PanelId::ProjectPanel,
        "effectControls" => PanelId::EffectControls,
        "preview" => PanelId::Preview,
        "keyframePanel" => PanelId::KeyframePanel,
        "timeline" => PanelId::Timeline,
        "videoScopes" => PanelId::VideoScopes,
        "rotoscopePanel" => PanelId::RotoscopePanel,
        "aiChat" => PanelId::AiChat,
        _ => return,
    };
    app.toggle_panel(panel);
}

/// Snapshot of the Slint-visible shell props (window title + region props
/// applied by octavius-desktop; kept as plain Rust for headless tests).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct ShellBindings {
    pub project_name: String,
    pub left_visible: bool,
    pub top_row_visible: bool,
    pub preview_share: f64,
    pub sidepanel_share: f64,
    pub workspace: String,
    pub active_tool: String,
    pub right_tab: String,
    pub has_clip_selected: bool,
    pub compact: bool,
    pub notice_kind: String,
    pub notice_title: String,
    pub drag_name: String,
    pub drag_type: String,
    pub drag_over_timeline: bool,
}

/// Builds bindings from shell + project state. Panel toggles route through
/// [`AppState::toggle_panel`] (instant) — animated genie/FLIP runs natively
/// in the desktop shell (N1 motion contracts).
pub fn bind_shell(
    app: &AppState,
    project_name: &str,
    workspace: &str,
    active_tool: &str,
    has_clip_selected: bool,
) -> ShellBindings {
    ShellBindings {
        project_name: project_name.to_string(),
        left_visible: app.left_column_visible(),
        top_row_visible: app.top_row_visible(),
        preview_share: app.preview_share(),
        sidepanel_share: app.sidepanel_share(),
        workspace: workspace.to_string(),
        active_tool: active_tool.to_string(),
        right_tab: app.right_tab.clone(),
        has_clip_selected,
        compact: app.compact,
        notice_kind: String::new(),
        notice_title: String::new(),
        drag_name: String::new(),
        drag_type: String::new(),
        drag_over_timeline: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// N1 gate: default bindings == TS initial render.
    #[test]
    fn default_bindings_match_ts_initial_render() {
        let b = bind_shell(
            &AppState::default(),
            "Untitled video",
            "edit",
            "select",
            false,
        );
        assert_eq!(b.project_name, "Untitled video");
        assert!(b.left_visible && b.top_row_visible);
        assert_eq!((b.preview_share, b.sidepanel_share), (70.0, 30.0));
        assert_eq!(b.right_tab, "effects");
        assert!(!b.has_clip_selected && !b.compact);
        assert!(b.notice_kind.is_empty() && b.drag_name.is_empty());
    }
    #[test]
    fn toggle_routing_matches_panel_ids() {
        let mut app = AppState::default();
        apply_toggle(&mut app, "timeline");
        assert!(!app.panels.timeline);
        let b = bind_shell(&app, "P", "edit", "razor", true);
        assert_eq!(b.active_tool, "razor");
        assert!(b.has_clip_selected);
        apply_toggle(&mut app, "bogus-id");
        assert!(!app.panels.timeline); // unchanged, no panic
    }
    #[test]
    fn hiding_all_panels_collapses_regions() {
        let mut app = AppState::default();
        for id in ["sourceMonitor", "projectPanel", "preview", "keyframePanel"] {
            apply_toggle(&mut app, id);
        }
        let b = bind_shell(&app, "P", "edit", "select", false);
        assert!(!b.left_visible && !b.top_row_visible);
    }
    /// N1-SHOT: Rust-owned absolute px — hand-computed from TS defaults.
    /// Client 1600×900: content row 1600×844 after navbar(48)+pt(8).
    #[test]
    fn layout_px_matches_resizable_contracts_at_1600() {
        let r = compute_layout(1600.0, 900.0, &AppState::default());
        assert_eq!(r.navbar_h, 48.0);
        assert_eq!(r.content_y, 56.0);
        assert!((r.region_h - 844.0).abs() < 1e-6);
        assert!((r.left_x - 0.0).abs() < 1e-6);
        assert!((r.left_w - 396.0).abs() < 1e-6, "left 25% of 1584");
        assert!((r.center_x - 404.0).abs() < 1e-6, "after left + 8px handle");
        assert!((r.center_w - 871.2).abs() < 1e-6, "center 55%");
        assert!((r.right_x - 1283.2).abs() < 1e-6);
        assert!((r.right_w - 316.8).abs() < 1e-6, "right 20%");
        assert!((r.top_h - 501.6).abs() < 1e-6, "top 60% of 836");
        assert!((r.timeline_y - 565.6).abs() < 1e-6);
        assert!((r.timeline_h - 334.4).abs() < 1e-6, "timeline 40%");
        assert!((r.source_h - 493.24).abs() < 1e-6, "source 59%");
        assert!((r.project_h - 342.76).abs() < 1e-6, "project 41%");
        assert!((r.preview_w - 604.24).abs() < 1e-6, "preview 70%");
        assert!((r.side_w - 258.96).abs() < 1e-6, "side 30%");
        // Right edge flush with viewport; regions + handles == content box.
        assert!((r.right_x + r.right_w - 1600.0).abs() < 1e-6);
        assert!((r.project_y - (56.0 + 493.24 + 8.0)).abs() < 1e-6);
    }
    #[test]
    fn solo_panels_take_100_without_handle() {
        let mut app = AppState::default();
        apply_toggle(&mut app, "keyframePanel");
        let r = compute_layout(1600.0, 900.0, &app);
        assert_eq!(r.side_w, 0.0);
        assert!((r.preview_w - r.center_w).abs() < 1e-6);
    }
    #[test]
    fn left_min_clamps_like_use_min_size_px() {
        // 400px content: left min = min(40, 300/400*100)=40% → 160px.
        let r = compute_layout(400.0, 900.0, &AppState::default());
        assert!((r.left_w - 160.0).abs() < 1e-6);
        // Row still fits exactly (deficit absorbed by largest = center).
        assert!((r.right_x + r.right_w - 400.0).abs() < 1e-6);
    }
    #[test]
    fn hidden_panels_release_space_and_handles() {
        let mut app = AppState::default();
        apply_toggle(&mut app, "effectControls");
        let r = compute_layout(1600.0, 900.0, &app);
        assert_eq!(r.right_w, 0.0);
        // Center absorbs the freed space exactly up to the viewport edge.
        assert!((r.center_x + r.center_w - 1600.0).abs() < 1e-6);
    }
}
