//! Applied-transition chips on the timeline. React ground truth:
//! `timeline.tsx:661-693` — absolute chip at the cut, click selects the
//! transition, two ew-resize edges update its duration inside a batch.

use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px};

use crate::bridge::BridgeEntity;
use crate::ui::transition_apply as apply;
use crate::ui::transition_patch as patch;

const STEP_MS: f64 = 100.0;

/// Delete click: React's toolbar removes every selected transition AND deletes
/// every selected clip in the same action (`editing-toolbar.tsx:91-108`).
pub fn delete_commands(
    project: &octavius_core::model::Project,
    selection: &[String],
) -> Vec<octavius_core::commands::EditorCommand> {
    use crate::ui::timeline_edit_model::{TimelineEditAction, edit_command};
    let mut commands = patch::delete_commands_for_selection(project, selection);
    let clips = patch::selected_clip_ids(selection, project);
    if let Some(command) = edit_command(TimelineEditAction::Delete, &clips, 0.0) {
        commands.push(command);
    }
    commands
}

fn resize_edge<T: 'static>(
    id: SharedString,
    side: &'static str,
    cx: &mut Context<T>,
    bridge: &BridgeEntity,
    transition_id: String,
    current: f64,
) -> AnyElement {
    let delta = if side == "left" { -STEP_MS } else { STEP_MS };
    let bridge = bridge.clone();
    div()
        .id(id)
        .absolute()
        .top(px(0.0))
        .w(px(4.0))
        .h_full()
        .cursor(gpui::CursorStyle::ResizeLeftRight)
        .hover(|style| style.bg(gpui::rgba(0xFBBF2480)))
        .on_click(cx.listener(move |_this, _event, _window, cx| {
            apply::step_duration(&bridge, &transition_id, current, delta, cx);
        }))
        .into_any_element()
}

/// Render every applied transition whose outgoing clip lives on `track_id`.
pub fn render_chips<T: 'static>(
    project: &octavius_core::model::Project,
    track_id: &str,
    px_per_second: f32,
    track_height: f32,
    bridge: &BridgeEntity,
    cx: &mut Context<T>,
) -> Vec<AnyElement> {
    let mut chips = Vec::new();
    for transition in project.transitions.values() {
        let Some(outgoing) = project.clips.get(&transition.outgoing_clip_id) else {
            continue;
        };
        if outgoing.track_id != track_id {
            continue;
        }
        let (left, width, top, height) = patch::chip_geometry(
            transition.duration_ms,
            transition.alignment,
            outgoing.display.to,
            px_per_second,
            track_height,
        );
        let is_selected = project.ui.selection.contains(&transition.id);
        let id = transition.id.clone();
        let label = transition.kind.clone();
        let border = if is_selected {
            gpui::rgba(0xFFFFFFE6)
        } else {
            gpui::rgba(0xF59E0B99)
        };
        let border_width = if is_selected { 2.0 } else { 1.0 };
        let mut chip = div()
            .id(SharedString::from(format!("tr-chip-{}", transition.id)))
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .h(px(height))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .border(px(border_width))
            .border_color(border)
            .cursor(gpui::CursorStyle::PointingHand)
            .on_click(cx.listener({
                let id = id.clone();
                let bridge = bridge.clone();
                move |_this, _event, _window, cx| apply::select_chip(&bridge, &id, cx)
            }))
            .child(
                div()
                    .w_full()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(4.0))
                    .text_size(px(8.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .bg(gpui::rgba(0xFFFFFF99))
                    .text_color(gpui::rgba(0x111827FF))
                    .truncate()
                    .child(label),
            );
        chip = chip.child(resize_edge(
            SharedString::from(format!("tr-chip-left-{}", transition.id)),
            "left",
            cx,
            bridge,
            id.clone(),
            transition.duration_ms,
        ));
        chip = chip.child(resize_edge(
            SharedString::from(format!("tr-chip-right-{}", transition.id)),
            "right",
            cx,
            bridge,
            id,
            transition.duration_ms,
        ));
        chips.push(chip.into_any_element());
    }
    chips
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn chip_step_is_react_minimum_granularity() {
        assert_eq!(STEP_MS, 100.0);
        let command = serde_json::to_value(patch::duration_command("tr", 100.0, -STEP_MS)).unwrap();
        assert_eq!(command["payload"]["changes"]["durationMs"], json!(100.0));
    }
}
