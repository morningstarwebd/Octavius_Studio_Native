//! Effect Controls panel and Property Inspector matching React's effect-controls-panel.
//! Renders tabs (Effect Controls | Text | Subtitle | Recording), empty state,
//! and full property inspector with MOTION, OPACITY, ADJUSTMENTS, AUDIO, CROP,
//! APPLIED EFFECTS, and CLIP INFO sections.

use gpui::*;
use crate::design_tokens;

pub const EFFECT_CONTROLS_TABS: [&str; 4] = ["Effect Controls", "Text", "Subtitle", "Recording"];

pub fn render_effect_tabs<T: 'static>(
    active_tab: usize,
    cx: &mut Context<T>,
    on_tab: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let mut bar = div()
        .w_full()
        .h(px(35.5))
        .flex()
        .items_center()
        .border_b_1()
        .border_color(design_tokens::border())
        .bg(design_tokens::muted())
        .px(px(4.0));

    for (index, &label) in EFFECT_CONTROLS_TABS.iter().enumerate() {
        let active = active_tab == index;
        bar = bar.child(
            div()
                .id(SharedString::from(format!("tab-effect-{}", index)))
                .px(px(8.0))
                .py(px(4.0))
                .cursor_pointer()
                .text_size(px(10.0))
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if active { design_tokens::foreground() } else { design_tokens::muted_foreground() })
                .border_b_2()
                .border_color(if active { design_tokens::primary() } else { gpui::rgba(0x00000000) })
                .child(label)
                .on_click(cx.listener(move |this, _e, _w, cx| on_tab(this, index, cx))),
        );
    }

    bar.into_any_element()
}

pub fn render_empty_state() -> AnyElement {
    div()
        .flex_1()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .px(px(24.0))
        .text_center()
        .child(
            div()
                .text_size(px(28.0))
                .text_color(gpui::rgba(0xFFFFFF66))
                .child("◷"),
        )
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(design_tokens::foreground())
                .child("No clip selected"),
        )
        .child(
            div()
                .max_w(px(240.0))
                .text_size(px(11.0))
                .text_color(design_tokens::muted_foreground())
                .child("Select a clip in the timeline to edit its properties and effects."),
        )
        .into_any_element()
}

pub fn render_section_header(
    id: &'static str,
    title: &'static str,
    open: bool,
) -> impl IntoElement {
    div()
        .id(id)
        .w_full()
        .h(px(26.0))
        .px(px(10.0))
        .bg(gpui::rgba(0x202027FF))
        .border_y_1()
        .border_color(design_tokens::border())
        .flex()
        .items_center()
        .gap(px(6.0))
        .cursor_pointer()
        .child(
            div()
                .text_size(px(9.0))
                .text_color(design_tokens::muted_dim())
                .child(if open { "▾" } else { "▸" }),
        )
        .child(
            div()
                .text_size(px(9.0))
                .font_weight(FontWeight::BOLD)
                .text_color(design_tokens::foreground())
                .child(title),
        )
}

pub fn render_property_row(
    label: &'static str,
    value: f32,
    min: f32,
    max: f32,
    unit: &'static str,
) -> impl IntoElement {
    let pct = ((value - min) / (max - min)).clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(32.0))
        .px(px(10.0))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .w(px(72.0))
                .text_size(px(10.0))
                .text_color(design_tokens::muted_foreground())
                .child(label),
        )
        .child(
            div()
                .w(px(80.8))
                .h(px(2.0))
                .bg(design_tokens::border())
                .relative()
                .child(
                    div()
                        .absolute()
                        .left(px(pct * 73.8))
                        .top(px(-2.5))
                        .w(px(7.0))
                        .h(px(7.0))
                        .rounded_full()
                        .bg(design_tokens::primary()),
                ),
        )
        .child(
            div()
                .w(px(52.0))
                .h(px(24.0))
                .flex()
                .items_center()
                .justify_end()
                .px(px(6.0))
                .rounded(px(4.0))
                .bg(design_tokens::input())
                .border_1()
                .border_color(design_tokens::border())
                .text_size(px(10.0))
                .text_color(design_tokens::foreground())
                .child(format!("{:.0}", value)),
        )
        .child(
            div()
                .w(px(20.0))
                .text_size(px(10.0))
                .text_color(design_tokens::muted_dim())
                .child(unit),
        )
}
