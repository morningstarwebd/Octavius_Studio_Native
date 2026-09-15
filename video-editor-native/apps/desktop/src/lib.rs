//! octavius-desktop library surface: generated Slint shell plus the Rust
//! window/state authority shared by the executable and headless tests.

use octavius_app::app_state::AppState;
use octavius_app::shell_bindings::{bind_shell, compute_layout};
use octavius_core::model::Project;

slint::include_modules!();

/// Initial client box (TS viewport on a typical dev display; captures
/// override via OCTAVIUS_W/H env for exact logical px).
pub const INITIAL_W: f64 = 1600.0;
pub const INITIAL_H: f64 = 900.0;

/// Pushes all shell state + absolute geometry onto the Slint window.
pub fn apply_state(
    window: &MainWindow,
    app: &AppState,
    project: &Project,
    can_undo: bool,
    can_redo: bool,
) {
    let (cw, ch) = content_size(window);
    let has_clip = !project.clips.is_empty();
    let b = bind_shell(app, &project.name, &app.workspace, "select", has_clip);
    let px = compute_layout(cw, ch, app);
    let p = &app.panels;
    window.set_project_name(b.project_name.clone().into());
    window.set_source_monitor(p.source_monitor);
    window.set_project_panel(p.project_panel);
    window.set_effect_controls(p.effect_controls);
    window.set_preview(p.preview);
    window.set_keyframe_panel(p.keyframe_panel);
    window.set_timeline(p.timeline);
    window.set_video_scopes(p.video_scopes);
    window.set_rotoscope_panel(p.rotoscope_panel);
    window.set_ai_chat(p.ai_chat);
    window.set_workspace(b.workspace.clone().into());
    window.set_right_tab(b.right_tab.clone().into());
    window.set_has_clip_selected(has_clip);
    window.set_compact(b.compact);
    window.set_notice_kind(b.notice_kind.clone().into());
    window.set_notice_title(b.notice_title.clone().into());
    window.set_drag_name(b.drag_name.clone().into());
    window.set_drag_type(b.drag_type.clone().into());
    window.set_drag_over_timeline(b.drag_over_timeline);
    window.set_can_undo(can_undo);
    window.set_can_redo(can_redo);
    window.set_navbar_h(px.navbar_h as f32);
    window.set_content_y(px.content_y as f32);
    window.set_region_h(px.region_h as f32);
    window.set_left_x(px.left_x as f32);
    window.set_left_w(px.left_w as f32);
    window.set_center_x(px.center_x as f32);
    window.set_center_w(px.center_w as f32);
    window.set_right_x(px.right_x as f32);
    window.set_right_w(px.right_w as f32);
    window.set_ai_x(px.ai_x as f32);
    window.set_ai_w(px.ai_w as f32);
    window.set_top_h(px.top_h as f32);
    window.set_timeline_y(px.timeline_y as f32);
    window.set_timeline_h(px.timeline_h as f32);
    window.set_source_h(px.source_h as f32);
    window.set_project_y(px.project_y as f32);
    window.set_project_h(px.project_h as f32);
    window.set_preview_w(px.preview_w as f32);
    window.set_side_x(px.side_x as f32);
    window.set_side_w(px.side_w as f32);
}

/// Client box in Slint logical px (physical / scale). OCTAVIUS_W/H override
/// for exact captures.
pub fn content_size(window: &MainWindow) -> (f64, f64) {
    if let (Ok(w), Ok(h)) = (std::env::var("OCTAVIUS_W"), std::env::var("OCTAVIUS_H")) {
        if let (Ok(w), Ok(h)) = (w.parse::<f64>(), h.parse::<f64>()) {
            return (w, h);
        }
    }
    let phys = window.window().size();
    let scale = window.window().scale_factor() as f64;
    if scale > 0.0 && phys.width > 0 && phys.height > 0 {
        return (phys.width as f64 / scale, phys.height as f64 / scale);
    }
    (INITIAL_W, INITIAL_H)
}

/// Pin the platform viewport in logical px. Winit's physical interpretation is
/// DPI-hostile on Windows 125% captures; Slint logical geometry is authoritative.
pub fn pin_window(window: &MainWindow) {
    let (w, h) = match (std::env::var("OCTAVIUS_W"), std::env::var("OCTAVIUS_H")) {
        (Ok(w), Ok(h)) if w.parse::<f64>().is_ok() && h.parse::<f64>().is_ok() => {
            (w.parse::<f64>().unwrap(), h.parse::<f64>().unwrap())
        }
        _ => (INITIAL_W, INITIAL_H),
    };
    window.window().set_size(slint::LogicalSize::new(w as f32, h as f32));
}
