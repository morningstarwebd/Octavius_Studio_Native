//! Editable counterparts of the Text panel's presentational helpers.
//! Visual geometry and strings are unchanged from `text_tab_sections.rs`;
//! only click targets are added. The caller builds typed commands from
//! current engine state at event time.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::design_tokens;
use crate::ui::text_tab_model::{
    ALIGN_GLYPHS, CASE_LABEL, IMPACT_CHIPS, STYLE_GLYPHS, TITLE_CHIPS,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextEdit {
    Preset(&'static str),
    /// group 0 = the four style glyphs B/I/U/S (index 0..3),
    /// 2 = align, 3 = case. The 4th align glyph is intentionally inert.
    Format(usize, usize),
    Toggle(&'static str, bool),
    FontSize(f64),
}

fn clickable<T: 'static>(
    id: SharedString,
    content: String,
    cx: &mut Context<T>,
    edit: TextEdit,
    on_edit: impl Fn(&mut T, TextEdit, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    div()
        .id(id)
        .cursor(gpui::CursorStyle::PointingHand)
        .on_click(cx.listener(move |this, _event, _window, cx| on_edit(this, edit, cx)))
        .child(content)
        .into_any_element()
}

fn chip<T: 'static>(
    label: &'static str,
    bg: gpui::Rgba,
    fg: gpui::Rgba,
    cx: &mut Context<T>,
    on_edit: impl Fn(&mut T, TextEdit, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    div()
        .id(SharedString::from(format!("text-chip-{label}")))
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(3.0))
        .bg(bg)
        .text_size(px(9.0))
        .text_color(fg)
        .cursor(gpui::CursorStyle::PointingHand)
        .on_click(cx.listener(move |this, _event, _window, cx| {
            on_edit(this, TextEdit::Preset(label), cx)
        }))
        .child(label.to_string())
        .into_any_element()
}

pub fn render_presets<T: 'static>(
    cx: &mut Context<T>,
    on_edit: impl Fn(&mut T, TextEdit, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    div()
        .w_full()
        .py(px(4.0))
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div().text_size(px(8.0)).font_weight(gpui::FontWeight::BOLD)
                .text_color(design_tokens::muted_foreground()).child("TITLE"),
        )
        .child(div().flex().gap(px(4.0)).children(TITLE_CHIPS.iter().map(|c| {
            chip(c, design_tokens::input(), design_tokens::foreground(), cx, on_edit)
        })))
        .child(
            div().text_size(px(8.0)).font_weight(gpui::FontWeight::BOLD)
                .text_color(design_tokens::muted_foreground()).child("IMPACT"),
        )
        .child(div().flex().gap(px(4.0)).children(IMPACT_CHIPS.iter().map(|c| {
            chip(c, design_tokens::input(), design_tokens::foreground(), cx, on_edit)
        })))
        .child(
            div().text_size(px(8.0)).font_weight(gpui::FontWeight::BOLD)
                .text_color(design_tokens::muted_foreground()).child("Treatments"),
        )
        .child(
            div().w_full().flex().flex_wrap().gap(px(4.0))
                .child(chip("Bold White", design_tokens::input(), design_tokens::foreground(), cx, on_edit))
                .child(chip("UPPERCASE", design_tokens::input(), design_tokens::foreground(), cx, on_edit))
                .child(chip("Glow Border", design_tokens::treatment_cyan(), design_tokens::treatment_cyan(), cx, on_edit))
                .child(chip("Yellow Highlight", design_tokens::treatment_yellow(), design_tokens::foreground(), cx, on_edit))
                .child(chip("Red Border", design_tokens::treatment_red(), design_tokens::foreground(), cx, on_edit)),
        )
        .into_any_element()
}

/// Pure mapping from the four rendered style-glyph positions to their edit
/// kinds. Used by both the renderer and the tests so the guard covers the
/// actual click path rather than a hand-built equivalent.
pub fn style_glyph_edit(index: usize) -> TextEdit {
    TextEdit::Format(0, index)
}

fn glyph<T: 'static>(
    glyph: &'static str,
    id: SharedString,
    edit: TextEdit,
    cx: &mut Context<T>,
    on_edit: impl Fn(&mut T, TextEdit, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    div()
        .id(id)
        .w(px(24.0))
        .h(px(24.0))
        .rounded(px(4.0))
        .bg(design_tokens::input())
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.0))
        .cursor(gpui::CursorStyle::PointingHand)
        .on_click(cx.listener(move |this, _event, _window, cx| {
            on_edit(this, edit, cx)
        }))
        .child(glyph.to_string())
        .into_any_element()
}

pub fn render_format<T: 'static>(
    cx: &mut Context<T>,
    on_edit: impl Fn(&mut T, TextEdit, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    div()
        .w_full()
        .px(px(4.0))
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(div().flex().gap(px(6.0)).children(
            STYLE_GLYPHS.iter().enumerate().map(|(index, g)| {
                glyph(g, SharedString::from(format!("text-style-{index}")), style_glyph_edit(index), cx, on_edit)
            }),
        ))
        .child(div().flex().gap(px(6.0)).children(
            ALIGN_GLYPHS.iter().enumerate().map(|(index, g)| {
                // The 4th align glyph is inert: React has only 3 align options.
                glyph(g, SharedString::from(format!("text-align-{index}")), TextEdit::Format(2, index), cx, on_edit)
            }),
        ))
        .child(
            div().w_full().flex().items_center().justify_between()
                .child(div().text_size(px(9.0)).text_color(design_tokens::muted_foreground()).child("Case"))
                .child(clickable(
                    SharedString::from("text-case"),
                    CASE_LABEL.to_string(),
                    cx,
                    TextEdit::Format(3, 0),
                    on_edit,
                )),
        )
        .into_any_element()
}

pub fn render_toggle_section<T: 'static>(
    rows: &'static [&'static str],
    cx: &mut Context<T>,
    on_edit: impl Fn(&mut T, TextEdit, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    div()
        .w_full()
        .px(px(4.0))
        .children(rows.iter().map(|label| {
            // Fill/Gradient colour pickers are Deferred: no click affordance.
            let actionable = matches!(*label, "Text Shadow" | "Glow" | "Stroke");
            let mut row = div()
                .id(SharedString::from(format!("text-toggle-{label}")))
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .py(px(2.0));
            if actionable {
                row = row
                    .cursor(gpui::CursorStyle::PointingHand)
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        on_edit(this, TextEdit::Toggle(label, false), cx)
                    }));
            }
            row.child(div().text_size(px(9.0)).text_color(design_tokens::muted_foreground())
                .child(label.to_string()))
                .child(div().w(px(14.0)).h(px(14.0)).rounded(px(7.0))
                    .bg(design_tokens::foreground()))
                .into_any_element()
        }))
        .into_any_element()
}

pub fn render_font_size<T: 'static>(
    value: f64,
    cx: &mut Context<T>,
    on_edit: impl Fn(&mut T, TextEdit, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let size_value = format!("{}", value as u64);
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_size(px(10.0)).text_color(design_tokens::muted_foreground()).child("Size"))
        .child(
            div().flex().items_center().gap(px(4.0))
                .child(clickable(SharedString::from("text-size-minus"), "âˆ’".to_string(), cx,
                    TextEdit::FontSize(value - 1.0), on_edit))
                .child(
                    div().h(px(22.0)).w(px(52.0)).px(px(6.0)).rounded(px(4.0))
                        .bg(design_tokens::input()).border_1().border_color(design_tokens::border())
                        .flex().items_center().text_size(px(10.0))
                        .text_color(design_tokens::foreground()).child(size_value),
                )
                .child(div().text_size(px(9.0)).text_color(design_tokens::muted_dim()).child("px"))
                .child(clickable(SharedString::from("text-size-plus"), "+".to_string(), cx,
                    TextEdit::FontSize(value + 1.0), on_edit)),
        )
        .into_any_element()
}

/// Build the typed commands for one edit across every selected clip.
/// `details_by_id` is the engine snapshot at event time â€” no captured state.
pub fn commands_for_edit(
    edit: TextEdit,
    clip_ids: &[String],
    details_by_id: &std::collections::HashMap<String, serde_json::Value>,
) -> Vec<octavius_core::commands::EditorCommand> {
    use crate::ui::text_patch as patch;
    let mut commands = Vec::new();
    for clip_id in clip_ids {
        let details = details_by_id.get(clip_id).cloned().unwrap_or_default();
        let built: Vec<octavius_core::commands::EditorCommand> = match edit {
            TextEdit::Preset(label) => match patch::preset_for_label(label) {
                Some(preset) => patch::preset_command(clip_id, preset, &details).into_iter().collect(),
                None => Vec::new(),
            },
            TextEdit::Format(group, index) => {
                let target = match group {
                    0 => match index {
                        0 => Some(patch::FormatTarget::Bold),
                        1 => Some(patch::FormatTarget::Italic),
                        2 => Some(patch::FormatTarget::Underline),
                        3 => Some(patch::FormatTarget::Strike),
                        _ => None,
                    },
                    2 if index < 3 => Some(patch::FormatTarget::Align(index)),
                    3 => {
                        let current = details.get("textTransform").and_then(serde_json::Value::as_str)
                            .unwrap_or("none");
                        let order = ["none", "uppercase", "lowercase", "capitalize"];
                        let next = order.iter().position(|value| *value == current)
                            .map(|position| (position + 1) % order.len()).unwrap_or(1);
                        Some(patch::FormatTarget::Case(next))
                    }
                    _ => None, // the 4th align glyph is intentionally inert
                };
                target.and_then(|target| patch::format_command(clip_id, target, &details))
                    .into_iter().collect()
            }
            TextEdit::Toggle(label, _) => {
                let key = match label {
                    "Text Shadow" => "shadow",
                    "Glow" => "glow",
                    "Stroke" => "stroke",
                    _ => "", // Fill/Gradient colour pickers are Deferred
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
            TextEdit::FontSize(target) => patch::font_size_command(clip_id, target, 0.0)
                .into_iter().collect(),
        };
        commands.extend(built);
    }
    commands
}

/// Apply one Text-tab edit through the authoritative bridge. Kept out of the
/// grandfathered `panels.rs` so that file does not grow.
pub fn apply_text_edits<T: 'static>(
    bridge: &crate::bridge::BridgeEntity,
    edit: TextEdit,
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

#[cfg(test)]
#[path = "text_tab_editable_tests.rs"]
mod tests;
