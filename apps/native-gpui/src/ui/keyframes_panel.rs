//! Keyframes and Curve panels for the center column right tabs.
//! Faithfully mirrors React measurements/center-keyframes-tab.json and center-curve-tab.json.

use gpui::*;
use crate::design_tokens;

pub const MOTION_PROPERTIES: &[&str] = &crate::ui::keyframes_model::MOTION_PROPERTIES;

pub fn render_keyframes_panel<T: 'static>(
    clip_name: Option<&str>,
    selected_prop: Option<usize>,
    timeline_open: bool,
    cx: &mut Context<T>,
    on_toggle_timeline: impl Fn(&mut T, &mut Context<T>) + Copy + 'static,
    on_select_prop: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let name = clip_name.unwrap_or("No clip selected");

    let mut body = div()
        .id("center-keyframes-body")
        .flex_1()
        .w_full()
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .px(px(8.0))
        .py(px(6.0));

    // Clip identity row (keyframe-panel.tsx:370-413).
    body = body.child(
        div()
            .w_full()
            .h(px(32.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(4.0))
            .border_b_1()
            .border_color(design_tokens::border())
            .child(
                div()
                    .w(px(7.0))
                    .h(px(7.0))
                    .rounded_full()
                    .bg(gpui::rgb(0xA78BFA)),
            )
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(design_tokens::foreground())
                    .child(name.to_string()),
            )
            .child(div().text_size(px(11.0)).text_color(design_tokens::muted_dim()).child("‹"))
            .child(div().text_size(px(11.0)).text_color(design_tokens::muted_dim()).child("›"))
            .child(div().text_size(px(11.0)).text_color(design_tokens::muted_dim()).child("+"))
            .child(div().text_size(px(11.0)).text_color(design_tokens::muted_dim()).child("⧉"))
            .child(div().text_size(px(11.0)).text_color(design_tokens::muted_dim()).child("⌫"))
            .child(div().text_size(px(11.0)).text_color(design_tokens::muted_dim()).child("▤")),
    );

    // Animation tracks label + count (keyframe-panel.tsx:418-421).
    body = body.child(
        div()
            .w_full()
            .px(px(4.0))
            .pt(px(8.0))
            .pb(px(4.0))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(9.0))
                    .text_color(design_tokens::muted_dim())
                    .child(crate::ui::keyframes_model::ANIMATION_TRACKS.to_uppercase()),
            )
            .child(
                div()
                    .text_size(px(9.0))
                    .text_color(design_tokens::muted_dim())
                    .child(crate::ui::keyframes_model::ANIMATED_COUNT),
            ),
    );

    // Section MOTION
    body = body.child(
        div()
            .w_full()
            .pt(px(8.0))
            .pb(px(4.0))
            .px(px(4.0))
            .text_size(px(9.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(design_tokens::muted_dim())
            .child("MOTION"),
    );

    // 7 Motion Properties; the React capture's scroll viewport shows 4.
    let mut rows = div().w_full().h(px(100.0)).overflow_hidden();
    for (idx, &prop) in MOTION_PROPERTIES.iter().enumerate() {
        let is_sel = selected_prop == Some(idx);
        rows = rows.child(
            div()
                .id(SharedString::from(format!("kf-prop-{}", idx)))
                .w_full()
                .h(px(24.0))
                .flex()
                .items_center()
                .justify_between()
                .px(px(6.0))
                .rounded(px(4.0))
                .bg(if is_sel {
                    gpui::rgba(0x7C5CFF26)
                } else {
                    gpui::rgba(0x00000000)
                })
                .text_size(px(10.0))
                .text_color(if is_sel {
                    design_tokens::primary()
                } else {
                    design_tokens::foreground()
                })
                .hover(|s| s.bg(gpui::rgba(0xFFFFFF0D)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().text_color(design_tokens::muted_dim()).child("◇"))
                        .child(prop),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(design_tokens::muted_dim())
                        .child("—"),
                )
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    on_select_prop(this, idx, cx);
                })),
        );
    }
    body = body.child(rows);

    // Selected keyframe section
    body = body.child(
        div()
            .w_full()
            .pt(px(6.0))
            .pb(px(4.0))
            .px(px(4.0))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(div().text_size(px(10.0)).text_color(gpui::rgb(0xA78BFA)).child("◆"))
                    .child(
                        div()
                            .text_size(px(9.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(design_tokens::foreground())
                            .child(crate::ui::keyframes_model::SELECTED_KEYFRAME.to_uppercase()),
                    ),
            )
            .child(
                div()
                    .px(px(4.0))
                    .py(px(1.0))
                    .rounded(px(3.0))
                    .bg(design_tokens::input())
                    .text_size(px(8.0))
                    .text_color(design_tokens::muted_dim())
                    .child("AUTO"),
            ),
    );
    body = body.child(
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.0))
            .px(px(16.0))
            .py(px(28.0))
            .text_center()
            .child(div().text_size(px(16.0)).text_color(design_tokens::muted_dim()).child("◇"))
            .child(
                div()
                    .text_size(px(9.0))
                    .line_height(px(14.0))
                    .text_color(design_tokens::muted_dim())
                    .child(crate::ui::keyframes_model::EMPTY_HINT),
            ),
    );

    // TIMELINE drawer
    let mut timeline = div()
        .w_full()
        .border_t_1()
        .border_color(design_tokens::border())
        .child(
            div()
                .id("keyframe-timeline-drawer-hdr")
                .h(px(28.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .px(px(6.0))
                .text_size(px(9.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(design_tokens::muted_dim())
                .child(if timeline_open { "⌄" } else { "›" })
                .child("TIMELINE")
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    on_toggle_timeline(this, cx);
                })),
        );

    if timeline_open {
        timeline = timeline.child(
            div()
                .h(px(48.0))
                .w_full()
                .flex()
                .items_center()
                .px(px(8.0))
                .text_size(px(9.0))
                .text_color(design_tokens::muted_dim())
                .child("00:00:00:00 ─────── 00:00:05:00 ─────── 00:00:10:00"),
        );
    }

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(body)
        .child(timeline)
        .into_any_element()
}

pub fn render_curve_panel<T: 'static>(
    clip_name: Option<&str>,
    _cx: &mut Context<T>,
) -> AnyElement {
    use crate::ui::curve_model::{
        ADD_KEYFRAMES, CLIP_COLOR_HEX, EMPTY_HELPER, EMPTY_TITLE, PROPERTY_LABEL,
        PROPERTY_PLACEHOLDER, TYPE_LABEL,
    };

    let name = clip_name.unwrap_or("No clip selected");

    div()
        .id("center-curve-body")
        .size_full()
        .flex()
        .flex_col()
        .bg(gpui::rgb(0x101014))
        .border_1()
        .border_color(gpui::rgba(0xFFFFFF0F))
        .rounded(px(8.0))
        .overflow_hidden()
        // Clip identity row (curve-tab.tsx:245-250).
        .child(
            div()
                .w_full()
                .h(px(40.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(12.0))
                .border_b_1()
                .border_color(gpui::rgba(0xFFFFFF0F))
                .child(
                    div()
                        .w(px(7.0))
                        .h(px(7.0))
                        .rounded_full()
                        .bg(gpui::rgb(CLIP_COLOR_HEX)),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(gpui::rgba(0xFFFFFFE6))
                        .child(name.to_string()),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(gpui::rgba(0xFFFFFF4D))
                        .child(TYPE_LABEL),
                ),
        )
        // Property row (curve-tab.tsx:253-268).
        .child(
            div()
                .w_full()
                .min_h(px(48.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(8.0))
                .border_b_1()
                .border_color(gpui::rgba(0xFFFFFF0A))
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(gpui::rgba(0xFFFFFF4D))
                        .child(PROPERTY_LABEL),
                )
                .child(
                    div()
                        .h(px(34.0))
                        .max_w(px(220.0))
                        .flex_1()
                        .px(px(8.0))
                        .rounded(px(7.0))
                        .bg(gpui::rgb(0x09090C))
                        .border_1()
                        .border_color(gpui::rgba(0xFFFFFF14))
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(13.0))
                        .text_color(gpui::rgba(0xFFFFFF8C))
                        .child(PROPERTY_PLACEHOLDER)
                        .child(div().text_size(px(10.0)).child("⌄")),
                ),
        )
        // Empty state (curve-tab.tsx:297-322).
        .child(
            div()
                .flex_1()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .px(px(24.0))
                .py(px(32.0))
                .text_center()
                .child(
                    div()
                        .text_size(px(20.0))
                        .text_color(gpui::rgba(0xFFFFFF4D))
                        .child("⌁"),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gpui::rgba(0xFFFFFFD9))
                        .child(EMPTY_TITLE),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .line_height(px(17.0))
                        .text_color(gpui::rgba(0xFFFFFF59))
                        .child(EMPTY_HELPER),
                )
                .child(
                    div()
                        .mt(px(16.0))
                        .h(px(32.0))
                        .px(px(16.0))
                        .rounded(px(7.0))
                        .border_1()
                        .border_color(gpui::rgba(0xA78BFA66))
                        .flex()
                        .items_center()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(gpui::rgb(0xC4B2FF))
                        .child(ADD_KEYFRAMES),
                ),
        )
        // Footer (curve-tab.tsx:449-452): all actions disabled without staged
        // edits; Apply is muted, not the filled primary button.
        .child(
            div()
                .w_full()
                .h(px(46.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .px(px(10.0))
                .border_t_1()
                .border_color(gpui::rgba(0xFFFFFF0F))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(gpui::rgba(0xFFFFFF80))
                                .child("↺ Reset"),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(gpui::rgba(0xFFFFFF80))
                                .child("Revert"),
                        ),
                )
                .child(
                    div()
                        .h(px(30.0))
                        .px(px(14.0))
                        .rounded(px(7.0))
                        .bg(gpui::rgba(0xFFFFFF0F))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(gpui::rgba(0xFFFFFF4D))
                        .child("✓ Apply"),
                ),
        )
        .into_any_element()
}
