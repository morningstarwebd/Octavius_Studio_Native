//! Render-only property row for the Effect Controls inspector.
//!
//! Visual geometry is byte-for-byte the React `PropertyRow` (label 72 px,
//! slider 2 px, numeric 52 px, unit 24 px, reset 8 px). The only addition is a
//! keyboard edit path: GPUI 0.2.2 has no text-input primitive on a plain div,
//! so arrow/Home/End keys on the focused numeric field are the equivalent of
//! React's `<Input onChange>`. The caller decides what command to dispatch.

use crate::design_tokens;
use gpui::{
    Context, CursorStyle, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

/// One row. `on_edit` receives the new numeric value and the owning view's
/// context; it must build and dispatch the typed command from current engine
/// state (never from a captured stale clip id).
pub fn render_property_row<T: 'static>(
    window: &mut Window,
    cx: &mut Context<T>,
    label: &'static str,
    val: f32,
    min: f32,
    max: f32,
    unit: &'static str,
    on_edit: impl Fn(&mut T, f64, &mut Context<T>) + Copy + 'static,
) -> impl IntoElement {
    let key = SharedString::from(format!("ec-prop-{label}"));
    let focus: FocusHandle = window
        .use_keyed_state(key, cx, |_, focus_cx| focus_cx.focus_handle())
        .read(cx)
        .clone();
    let focus_for_click = focus.clone();
    let pct = if max > min {
        ((val - min) / (max - min)).clamp(0.0, 1.0) * 100.0
    } else {
        0.0
    };

    div()
        .w_full()
        .h(px(26.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(8.0))
        .rounded(px(4.0))
        .hover(|s| s.bg(gpui::rgba(0xFFFFFF08)))
        .child(
            div()
                .w(px(12.0))
                .text_size(px(10.0))
                .text_color(design_tokens::muted_dim())
                .child("⏱"),
        )
        .child(
            div()
                .w(px(PROPERTY_LABEL_W))
                .flex_shrink_0()
                .text_size(px(10.0))
                .text_color(design_tokens::muted_foreground())
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h(px(PROPERTY_SLIDER_H))
                .rounded_full()
                .bg(gpui::rgba(0x34343EFF))
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(pct / 100.0))
                        .bg(design_tokens::primary()),
                ),
        )
        .child(
            div()
                .id(SharedString::from(format!("ec-prop-field-{label}")))
                .track_focus(&focus)
                .w(px(PROPERTY_NUMERIC_W))
                .h(px(20.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_end()
                .px(px(4.0))
                .rounded(px(3.0))
                .bg(gpui::rgba(0x18181DFF))
                .border_1()
                .border_color(gpui::rgba(0x282830FF))
                .text_size(px(10.0))
                .text_color(design_tokens::foreground())
                .cursor(CursorStyle::IBeam)
                .on_click(cx.listener(move |_this, _e, window, cx| {
                    window.focus(&focus_for_click);
                    cx.notify();
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _window, cx| {
                    // React's PropertyRow passes step={1} on every row.
                    let step = 1.0_f32;
                    let next = match event.keystroke.key.as_str() {
                        "up" | "right" => val + step,
                        "down" | "left" => val - step,
                        "home" => min,
                        "end" => max,
                        _ => return,
                    };
                    on_edit(this, next as f64, cx);
                    cx.notify();
                }))
                .child(format!("{:.1}", val)),
        )
        .child(
            div()
                .w(px(PROPERTY_UNIT_W))
                .flex_shrink_0()
                .text_size(px(9.0))
                .text_color(design_tokens::muted_dim())
                .child(unit),
        )
        .child(
            div()
                .w(px(12.0))
                .h(px(12.0))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(PROPERTY_RESET_SIZE))
                .text_color(design_tokens::muted_dim())
                .hover(|s| s.text_color(design_tokens::foreground()))
                .child("↺"),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::ui::panels::{
        PROPERTY_ROW_LABEL_W, PROPERTY_ROW_NUMERIC_W, PROPERTY_ROW_RESET_SIZE,
        PROPERTY_ROW_SLIDER_H, PROPERTY_ROW_UNIT_W,
    };

    #[test]
    fn row_geometry_matches_the_react_grounded_panels_constants() {
        // Cross-module comparison: a constant checked against itself is vacuous.
        assert_eq!(PROPERTY_LABEL_W, PROPERTY_ROW_LABEL_W);
        assert_eq!(PROPERTY_SLIDER_H, PROPERTY_ROW_SLIDER_H);
        assert_eq!(PROPERTY_NUMERIC_W, PROPERTY_ROW_NUMERIC_W);
        assert_eq!(PROPERTY_UNIT_W, PROPERTY_ROW_UNIT_W);
        assert_eq!(PROPERTY_RESET_SIZE, PROPERTY_ROW_RESET_SIZE);
    }
}

pub const PROPERTY_LABEL_W: f32 = 72.0;
pub const PROPERTY_SLIDER_H: f32 = 2.0;
pub const PROPERTY_NUMERIC_W: f32 = 52.0;
pub const PROPERTY_UNIT_W: f32 = 24.0;
pub const PROPERTY_RESET_SIZE: f32 = 8.0;
