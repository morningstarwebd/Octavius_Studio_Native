//! Keyframes and Curve panels for the center column right tabs.
//! Faithfully mirrors React measurements/center-keyframes-tab.json and center-curve-tab.json.
//! Chrome (strings, glyphs, geometry) is unchanged; controls dispatch real commands.

use gpui::*;
use crate::design_tokens;

#[path = "keyframes_actions.rs"]
pub mod keyframes_actions;

pub const MOTION_PROPERTIES: &[&str] = &crate::ui::keyframes_model::MOTION_PROPERTIES;
pub type UiCb<T> = fn(&mut T, &mut Context<T>);

fn glyph<T: 'static>(id: &'static str, text: &'static str, cx: &mut Context<T>, handler: UiCb<T>) -> AnyElement {
    div().id(SharedString::from(id)).text_size(px(11.0)).text_color(design_tokens::muted_dim())
        .child(text).on_click(cx.listener(move |this, _e, _w, cx| handler(this, cx)))
        .into_any_element()
}

pub fn render_keyframes_panel<T: 'static>(
    clip_name: Option<&str>, selected_prop: Option<usize>, timeline_open: bool,
    cx: &mut Context<T>, on_toggle_timeline: UiCb<T>, on_select_prop: fn(&mut T, usize, &mut Context<T>),
    on_prev: UiCb<T>, on_add: UiCb<T>, on_next: UiCb<T>, on_delete: UiCb<T>,
    on_duplicate: UiCb<T>, on_strip: UiCb<T>,
) -> AnyElement {
    let name = clip_name.unwrap_or("No clip selected");
    // Clip identity row (keyframe-panel.tsx:370-413); glyph order preserved.
    let header = div().w_full().h(px(32.0)).flex().items_center().gap(px(6.0)).px(px(4.0))
        .border_b_1().border_color(design_tokens::border())
        .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(gpui::rgb(0xA78BFA)))
        .child(div().flex_1().truncate().text_size(px(11.0)).font_weight(FontWeight::MEDIUM)
            .text_color(design_tokens::foreground()).child(name.to_string()))
        .child(glyph("kf-panel-prev", "‹", cx, on_prev))
        .child(glyph("kf-panel-next", "›", cx, on_next))
        .child(glyph("kf-panel-add", "+", cx, on_add))
        .child(glyph("kf-panel-dup", "⧉", cx, on_duplicate))
        .child(glyph("kf-panel-del", "⌫", cx, on_delete))
        .child(glyph("kf-panel-strip", "▤", cx, on_strip));

    let mut body = div().id("center-keyframes-body").flex_1().w_full().flex().flex_col()
        .overflow_y_scroll().px(px(8.0)).py(px(6.0)).child(header)
        // Animation tracks label + count (keyframe-panel.tsx:418-421).
        .child(div().w_full().px(px(4.0)).pt(px(8.0)).pb(px(4.0)).flex().items_center().justify_between()
            .child(div().text_size(px(9.0)).text_color(design_tokens::muted_dim())
                .child(crate::ui::keyframes_model::ANIMATION_TRACKS.to_uppercase()))
            .child(div().text_size(px(9.0)).text_color(design_tokens::muted_dim())
                .child(crate::ui::keyframes_model::ANIMATED_COUNT)))
        .child(div().w_full().pt(px(8.0)).pb(px(4.0)).px(px(4.0)).text_size(px(9.0))
            .font_weight(FontWeight::SEMIBOLD).text_color(design_tokens::muted_dim()).child("MOTION"));

    // 7 Motion Properties; the React capture's scroll viewport shows 4.
    let mut rows = div().w_full().h(px(100.0)).overflow_hidden();
    for (idx, &prop) in MOTION_PROPERTIES.iter().enumerate() {
        let is_sel = selected_prop == Some(idx);
        rows = rows.child(
            div().id(SharedString::from(format!("kf-prop-{}", idx))).w_full().h(px(24.0))
                .flex().items_center().justify_between().px(px(6.0)).rounded(px(4.0))
                .bg(if is_sel { gpui::rgba(0x7C5CFF26) } else { gpui::rgba(0x00000000) })
                .text_size(px(10.0))
                .text_color(if is_sel { design_tokens::primary() } else { design_tokens::foreground() })
                .hover(|s| s.bg(gpui::rgba(0xFFFFFF0D)))
                .child(div().flex().items_center().gap(px(6.0))
                    .child(div().text_color(design_tokens::muted_dim()).child("◇")).child(prop))
                .child(div().text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("—"))
                .on_click(cx.listener(move |this, _e, _w, cx| on_select_prop(this, idx, cx))),
        );
    }
    body = body.child(rows);

    // Selected keyframe section — unchanged empty-state chrome.
    body = body
        .child(div().w_full().pt(px(6.0)).pb(px(4.0)).px(px(4.0)).flex().items_center().justify_between()
            .child(div().flex().items_center().gap(px(6.0))
                .child(div().text_size(px(10.0)).text_color(gpui::rgb(0xA78BFA)).child("◆"))
                .child(div().text_size(px(9.0)).font_weight(FontWeight::SEMIBOLD)
                    .text_color(design_tokens::foreground())
                    .child(crate::ui::keyframes_model::SELECTED_KEYFRAME.to_uppercase())))
            .child(div().px(px(4.0)).py(px(1.0)).rounded(px(3.0)).bg(design_tokens::input())
                .text_size(px(8.0)).text_color(design_tokens::muted_dim()).child("AUTO")))
        .child(div().w_full().flex().flex_col().items_center().gap(px(8.0))
            .px(px(16.0)).py(px(28.0)).text_center()
            .child(div().text_size(px(16.0)).text_color(design_tokens::muted_dim()).child("◇"))
            .child(div().text_size(px(9.0)).line_height(px(14.0)).text_color(design_tokens::muted_dim())
                .child(crate::ui::keyframes_model::EMPTY_HINT)));

    // TIMELINE drawer.
    let mut timeline = div().w_full().border_t_1().border_color(design_tokens::border())
        .child(div().id("keyframe-timeline-drawer-hdr").h(px(28.0)).flex().items_center()
            .gap(px(6.0)).px(px(6.0)).text_size(px(9.0)).font_weight(FontWeight::SEMIBOLD)
            .text_color(design_tokens::muted_dim())
            .child(if timeline_open { "⌄" } else { "›" }).child("TIMELINE")
            .on_click(cx.listener(move |this, _e, _w, cx| on_toggle_timeline(this, cx))));
    if timeline_open {
        timeline = timeline.child(div().h(px(48.0)).w_full().flex().items_center().px(px(8.0))
            .text_size(px(9.0)).text_color(design_tokens::muted_dim())
            .child("00:00:00:00 ─────── 00:00:05:00 ─────── 00:00:10:00"));
    }
    div().size_full().flex().flex_col().child(body).child(timeline).into_any_element()
}

fn curve_clip_row(name: &str) -> AnyElement {
    use crate::ui::curve_model::{CLIP_COLOR_HEX, TYPE_LABEL};
    div().w_full().h(px(40.0)).flex_shrink_0().flex().items_center().gap(px(8.0)).px(px(12.0))
        .border_b_1().border_color(gpui::rgba(0xFFFFFF0F))
        .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(gpui::rgb(CLIP_COLOR_HEX)))
        .child(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM)
            .text_color(gpui::rgba(0xFFFFFFE6)).child(name.to_string()))
        .child(div().flex_1())
        .child(div().text_size(px(10.0)).text_color(gpui::rgba(0xFFFFFF4D)).child(TYPE_LABEL))
        .into_any_element()
}

fn curve_property_row() -> AnyElement {
    use crate::ui::curve_model::{PROPERTY_LABEL, PROPERTY_PLACEHOLDER};
    div().w_full().min_h(px(48.0)).flex_shrink_0().flex().items_center().gap(px(8.0))
        .px(px(10.0)).py(px(8.0)).border_b_1().border_color(gpui::rgba(0xFFFFFF0A))
        .child(div().text_size(px(10.0)).text_color(gpui::rgba(0xFFFFFF4D)).child(PROPERTY_LABEL))
        .child(div().h(px(34.0)).max_w(px(220.0)).flex_1().px(px(8.0)).rounded(px(7.0))
            .bg(gpui::rgb(0x09090C)).border_1().border_color(gpui::rgba(0xFFFFFF14))
            .flex().items_center().justify_between().text_size(px(13.0))
            .text_color(gpui::rgba(0xFFFFFF8C)).child(PROPERTY_PLACEHOLDER)
            .child(div().text_size(px(10.0)).child("⌄")))
        .into_any_element()
}

fn curve_empty_state<T: 'static>(cx: &mut Context<T>, on_add: UiCb<T>) -> AnyElement {
    use crate::ui::curve_model::{ADD_KEYFRAMES, EMPTY_HELPER, EMPTY_TITLE};
    div().flex_1().w_full().flex().flex_col().items_center().justify_center().gap(px(8.0))
        .px(px(24.0)).py(px(32.0)).text_center()
        .child(div().text_size(px(20.0)).text_color(gpui::rgba(0xFFFFFF4D)).child("⌁"))
        .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD)
            .text_color(gpui::rgba(0xFFFFFFD9)).child(EMPTY_TITLE))
        .child(div().text_size(px(11.0)).line_height(px(17.0))
            .text_color(gpui::rgba(0xFFFFFF59)).child(EMPTY_HELPER))
        .child(div().id("curve-add").mt(px(16.0)).h(px(32.0)).px(px(16.0)).rounded(px(7.0))
            .border_1().border_color(gpui::rgba(0xA78BFA66)).flex().items_center()
            .text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(gpui::rgb(0xC4B2FF))
            .child(ADD_KEYFRAMES).on_click(cx.listener(move |this, _e, _w, cx| on_add(this, cx))))
        .into_any_element()
}

fn curve_footer<T: 'static>(cx: &mut Context<T>, on_reset: UiCb<T>, on_revert: UiCb<T>, on_apply: UiCb<T>) -> AnyElement {
    // Footer (curve-tab.tsx:449-452): disabled without staged edits; Apply stays
    // muted, not the filled primary button. Chrome is identical in every state.
    let click = |id: &'static str, text: &'static str, handler: UiCb<T>| {
        div().id(SharedString::from(id)).text_size(px(11.0)).text_color(gpui::rgba(0xFFFFFF80))
            .child(text).on_click(cx.listener(move |this, _e, _w, cx| handler(this, cx)))
            .into_any_element()
    };
    div().w_full().h(px(46.0)).flex_shrink_0().flex().items_center().justify_between().px(px(10.0))
        .border_t_1().border_color(gpui::rgba(0xFFFFFF0F))
        .child(div().flex().items_center().gap(px(8.0))
            .child(click("curve-reset", "↺ Reset", on_reset))
            .child(click("curve-revert", "Revert", on_revert)))
        .child(div().id("curve-apply").h(px(30.0)).px(px(14.0)).rounded(px(7.0))
            .bg(gpui::rgba(0xFFFFFF0F)).flex().items_center().gap(px(4.0))
            .text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(gpui::rgba(0xFFFFFF4D))
            .child("✓ Apply").on_click(cx.listener(move |this, _e, _w, cx| on_apply(this, cx))))
        .into_any_element()
}

pub fn render_curve_panel<T: 'static>(
    clip_name: Option<&str>, cx: &mut Context<T>,
    on_add: UiCb<T>, on_reset: UiCb<T>, on_revert: UiCb<T>, on_apply: UiCb<T>,
) -> AnyElement {
    let name = clip_name.unwrap_or("No clip selected");
    div().id("center-curve-body").size_full().flex().flex_col().bg(gpui::rgb(0x101014))
        .border_1().border_color(gpui::rgba(0xFFFFFF0F)).rounded(px(8.0)).overflow_hidden()
        .child(curve_clip_row(name)).child(curve_property_row())
        .child(curve_empty_state(cx, on_add))
        .child(curve_footer(cx, on_reset, on_revert, on_apply))
        .into_any_element()
}
