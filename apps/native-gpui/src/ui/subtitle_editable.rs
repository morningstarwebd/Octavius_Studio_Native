//! Typed edit dispatch for the Subtitle tab. Render code lives in
//! `subtitle_tab`; commands are built from the engine snapshot at event time.

use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px};
use octavius_core::commands::EditorCommand;

use crate::design_tokens;
use crate::ui::subtitle_patch as patch;
use crate::ui::text_patch as text;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SubtitleEdit {
    Mode,
    FontSize(f64),
    /// 0=B, 1=I, 2=U, 3=S, 4..6=align, 7=case
    Format(usize),
    Effect(&'static str),
}

pub fn format_target(index: usize) -> Option<text::FormatTarget> {
    match index {
        0 => Some(text::FormatTarget::Bold),
        1 => Some(text::FormatTarget::Italic),
        2 => Some(text::FormatTarget::Underline),
        3 => Some(text::FormatTarget::Strike),
        4 => Some(text::FormatTarget::Align(0)),
        5 => Some(text::FormatTarget::Align(1)),
        6 => Some(text::FormatTarget::Align(2)),
        7 => Some(text::FormatTarget::Case(0)),
        _ => None,
    }
}

/// Build typed commands for every selected caption clip.
pub fn commands_for_edit(
    edit: SubtitleEdit,
    clip_ids: &[String],
    details_by_id: &std::collections::HashMap<String, serde_json::Value>,
) -> Vec<EditorCommand> {
    let mut commands = Vec::new();
    for clip_id in clip_ids {
        let details = details_by_id.get(clip_id).cloned().unwrap_or_default();
        let built: Vec<EditorCommand> = match edit {
            SubtitleEdit::Mode => {
                // React `layout-section.tsx:37-38`: read back wordBehavior.
                let behavior = details.get("wordBehavior");
                let mode = behavior.and_then(|wb| wb.get("layoutMode"))
                    .or_else(|| behavior.and_then(|wb| wb.get("mode")))
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("straight");
                let break_mode = mode == "break";
                patch::mode_command(clip_id, !break_mode, &details).into_iter().collect()
            }
            SubtitleEdit::FontSize(target) => patch::font_size_command(clip_id, target, 0.0).into_iter().collect(),
            SubtitleEdit::Format(index) => {
                let target = if index == 7 {
                    // Case cycles through React's four options from current state.
                    let order = ["none", "uppercase", "lowercase", "capitalize"];
                    let current = details.get("textTransform")
                        .and_then(serde_json::Value::as_str).unwrap_or("none");
                    let next = order.iter().position(|value| *value == current)
                        .map(|position| (position + 1) % order.len()).unwrap_or(1);
                    Some(text::FormatTarget::Case(next))
                } else {
                    format_target(index)
                };
                target.and_then(|target| patch::format_command(clip_id, target, &details))
                    .into_iter().collect()
            }
            SubtitleEdit::Effect(label) => {
                let key = match label {
                    "Text Shadow" => "shadow",
                    "Glow" => "glow",
                    "Stroke" => "stroke",
                    _ => "",
                };
                if key.is_empty() {
                    Vec::new()
                } else {
                    let enabled = details.get("effects").and_then(|effects| effects.get(key))
                        .and_then(|effect| effect.get("enabled"))
                        .and_then(serde_json::Value::as_bool).unwrap_or(false);
                    patch::effect_toggle_command(clip_id, &details, key, !enabled)
                        .into_iter().collect()
                }
            }
        };
        commands.extend(built);
    }
    commands
}

pub fn apply_subtitle_edits<T: 'static>(
    bridge: &crate::bridge::BridgeEntity,
    edit: SubtitleEdit,
    cx: &mut Context<T>,
) {
    let snapshot = bridge.read(cx).project_snapshot();
    let ids = snapshot.ui.selection.clone();
    let details: std::collections::HashMap<String, serde_json::Value> = ids
        .iter()
        .filter_map(|id| snapshot.clips.get(id).map(|clip| (id.clone(), clip.details.clone())))
        .collect();
    for command in commands_for_edit(edit, &ids, &details) {
        bridge.update(cx, |bridge, cx| {
            bridge.dispatch(command, cx);
        });
    }
    cx.notify();
}

/// Apply a gallery animation card to every selected clip.
pub fn apply_animation<T: 'static>(
    bridge: &crate::bridge::BridgeEntity,
    index: usize,
    cx: &mut Context<T>,
) {
    let ids = bridge.read(cx).project_snapshot().ui.selection.clone();
    for clip_id in ids {
        if let Some(command) = patch::animation_command(&clip_id, index) {
            bridge.update(cx, |bridge, cx| {
                bridge.dispatch(command, cx);
            });
        }
    }
    cx.notify();
}

/// Apply a caption preset to every selected clip. Full template expansion is
/// Deferred; the typed identity and base colour are owned here.
pub fn apply_preset<T: 'static>(
    bridge: &crate::bridge::BridgeEntity,
    index: usize,
    cx: &mut Context<T>,
) {
    let Some(definition) = crate::ui::subtitle_preset_model::CAPTION_PRESETS.get(index) else {
        return;
    };
    let ids = bridge.read(cx).project_snapshot().ui.selection.clone();
    for clip_id in ids {
        if let Some(command) = patch::preset_command(&clip_id, definition.id) {
            bridge.update(cx, |bridge, cx| {
                bridge.dispatch(command, cx);
            });
        }
    }
    cx.notify();
}

/// Editable toggle row. Fill/Gradient stay inert (colour pickers Deferred).
pub fn render_toggle_row<T: 'static>(
    label: &'static str,
    cx: &mut Context<T>,
    on_edit: impl Fn(&mut T, SubtitleEdit, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let actionable = matches!(label, "Text Shadow" | "Glow" | "Stroke");
    let mut row = div()
        .id(SharedString::from(format!("sub-toggle-{label}")))
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .py(px(2.0));
    if actionable {
        row = row.cursor(gpui::CursorStyle::PointingHand)
            .on_click(cx.listener(move |this, _event, _window, cx| {
                on_edit(this, SubtitleEdit::Effect(label), cx)
            }));
    }
    row.child(div().text_size(px(9.0)).text_color(design_tokens::muted_foreground())
        .child(label.to_string()))
        .child(div().w(px(14.0)).h(px(14.0)).rounded(px(7.0))
            .bg(design_tokens::foreground()))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_format_control_maps_to_a_distinct_target() {
        let expected = [
            Some(text::FormatTarget::Bold),
            Some(text::FormatTarget::Italic),
            Some(text::FormatTarget::Underline),
            Some(text::FormatTarget::Strike),
            Some(text::FormatTarget::Align(0)),
            Some(text::FormatTarget::Align(1)),
            Some(text::FormatTarget::Align(2)),
            Some(text::FormatTarget::Case(0)),
        ];
        for (index, target) in expected.iter().enumerate() {
            assert_eq!(format_target(index), *target, "index {index}");
        }
        assert_eq!(format_target(8), None);
    }

    #[test]
    fn edit_dispatch_covers_multi_selection_mode_and_case_cycle() {
        use serde_json::json;
        let ids = vec!["a".to_string(), "b".to_string()];
        let mut details = std::collections::HashMap::new();
        details.insert("a".to_string(), json!({ "wordBehavior": { "layoutMode": "straight", "mode": "straight" }, "textTransform": "uppercase" }));
        details.insert("b".to_string(), json!({ "wordBehavior": { "layoutMode": "straight", "mode": "straight" }, "textTransform": "uppercase" }));

        let commands = commands_for_edit(SubtitleEdit::Mode, &ids, &details);
        assert_eq!(commands.len(), 2);
        let wire = serde_json::to_value(&commands[0]).unwrap();
        assert_eq!(wire["payload"]["clipId"], json!("a"));
        assert_eq!(wire["payload"]["details"]["wordBehavior"]["layoutMode"], json!("break"));
        assert!(wire["payload"]["details"].get("wordLayoutMode").is_none());

        let commands = commands_for_edit(SubtitleEdit::Format(7), &ids, &details);
        assert_eq!(commands.len(), 2);
        let wire = serde_json::to_value(&commands[0]).unwrap();
        assert_eq!(wire["payload"]["details"]["textTransform"], json!("lowercase"));

        let commands = commands_for_edit(SubtitleEdit::Effect("Fill"), &ids, &details);
        assert!(commands.is_empty());
        let commands = commands_for_edit(SubtitleEdit::Effect("Glow"), &ids, &details);
        assert_eq!(commands.len(), 2);
        let wire = serde_json::to_value(&commands[0]).unwrap();
        assert_eq!(wire["payload"]["details"]["effects"]["glow"]["enabled"], json!(true));
    }
}
