//! Subtitle animation cards and caption template preset catalogues.
//! Animation geometry/strings owned by `subtitle_animation_model`; presets by
//! the local table below (R16 will migrate them to a typed model).

use gpui::*;

use crate::design_tokens;
use crate::ui::subtitle_animation_model::{
    AnimationCardDef, ANIMATION_CARDS, CARD_BG_HEX, CARD_GAP_PX, CARD_PAD_X_PX,
    CARD_PAD_Y_PX, PREVIEW_BG_HEX, PREVIEW_HEIGHT_PX, PREVIEW_WORDS,
};
use crate::ui::subtitle_preset_model::{
    CAPTION_PRESETS, FOOTER_CATEGORY_PX, FOOTER_NAME_PX,
    FOOTER_PAD_X_PX, FOOTER_PAD_Y_PX, PREVIEW_BG_HEX as PRESET_PREVIEW_BG,
    PREVIEW_HEIGHT_PX as PRESET_PREVIEW_HEIGHT, PREVIEW_TEXT,
};

fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

fn render_animation_card<T: 'static>(
    idx: usize,
    card: &AnimationCardDef,
    is_active: bool,
    cx: &mut Context<T>,
    on_select: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let is_none = card.key == "none";
    let border_color = if is_active {
        gpui::rgb(0xA78BFA)
    } else if is_none {
        gpui::rgba(0xFFFFFF1F) // rgba(255,255,255,0.12), dashed
    } else {
        gpui::rgba(0xFFFFFF0F) // rgba(255,255,255,0.06)
    };

    let mut outer = div()
        .id(SharedString::from(format!("anim-card-{idx}")))
        .w_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .rounded(px(8.0))
        .overflow_hidden()
        .border_1()
        .border_color(border_color)
        .bg(gpui::rgb(CARD_BG_HEX))
        .cursor_pointer();
    if !is_active && is_none {
        outer = outer.border_dashed();
    }

    // Preview: 84px tall #0E0E12 with "Your Text Here" at 15px/600.
    if is_none {
        outer = outer.child(
            div()
                .w_full()
                .h(px(PREVIEW_HEIGHT_PX))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgb(PREVIEW_BG_HEX))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(gpui::rgba(0xFFFFFF99))
                        .child("None"),
                ),
        );
    } else {
        let mut words = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0));
        for word in PREVIEW_WORDS.iter() {
            words = words.child(
                div()
                    .px(px(4.0))
                    .py(px(2.0))
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(gpui::rgb(0xFFFFFFFF))
                    .child(*word),
            );
        }
        outer = outer.child(
            div()
                .w_full()
                .h(px(PREVIEW_HEIGHT_PX))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::rgb(PREVIEW_BG_HEX))
                .child(words),
        );
    }

    // Footer: name 10px, category 8px (CSS capitalize), chevron.
    outer = outer.child(
        div()
            .w_full()
            .px(px(CARD_PAD_X_PX))
            .py(px(CARD_PAD_Y_PX))
            .flex()
            .items_center()
            .justify_between()
            .bg(gpui::rgb(CARD_BG_HEX))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(10.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(design_tokens::foreground())
                            .child(card.name),
                    )
                    .child(
                        div()
                            .text_size(px(8.0))
                            .text_color(design_tokens::muted_foreground())
                            .child(capitalize(card.category)),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.0))
                    .text_color(design_tokens::muted_foreground())
                    .child("⌄"),
            ),
    );

    outer.on_click(cx.listener(move |this, _e, _w, cx| on_select(this, idx, cx))).into_any_element()
}

pub fn render_animation_grid<T: 'static>(
    selected: Option<usize>,
    cx: &mut Context<T>,
    on_select: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let mut grid = div()
        .id("subtitle-animations-grid")
        .flex_1()
        .w_full()
        .overflow_y_scroll()
        .px(px(8.0))
        .py(px(8.0))
        .flex()
        .flex_col()
        .gap(px(CARD_GAP_PX));

    for (idx, card) in ANIMATION_CARDS.iter().enumerate() {
        // No animation selected means the None card is active in React.
        let is_active = selected == Some(idx) || (idx == 0 && selected.is_none());
        grid = grid.child(render_animation_card(idx, card, is_active, cx, on_select));
    }

    grid.into_any_element()
}

pub fn render_presets_grid<T: 'static>(
    selected: Option<usize>,
    cx: &mut Context<T>,
    on_select: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let mut list = div()
        .id("subtitle-presets-list")
        .flex_1()
        .w_full()
        .overflow_y_scroll()
        .px(px(8.0))
        .py(px(8.0))
        .flex()
        .flex_col()
        .gap(px(CARD_GAP_PX));

    for (idx, preset) in CAPTION_PRESETS.iter().enumerate() {
        let is_sel = selected == Some(idx);
        let border_color = if is_sel {
            gpui::rgb(0xA78BFA)
        } else {
            gpui::rgba(0xFFFFFF0F)
        };
        // React draws the templated caption on a 120px canvas. GPUI has no
        // canvas here, so the caption is a styled text node with a faint
        // colour wash approximating the preset's glow. Native-only animation
        // and per-template canvas effects are Deferred.
        let glow = gpui::rgba(((preset.color & 0xFFFFFF) << 8) | 0x18);
        list = list.child(
            div()
                .id(SharedString::from(format!("preset-card-{idx}")))
                .w_full()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .rounded(px(8.0))
                .overflow_hidden()
                .border_1()
                .border_color(border_color)
                .cursor_pointer()
                .child(
                    div()
                        .w_full()
                        .h(px(PRESET_PREVIEW_HEIGHT))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(gpui::rgb(PRESET_PREVIEW_BG))
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(glow)
                                .text_size(px(20.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(gpui::rgb(0xFFFFFF))
                                .child(PREVIEW_TEXT),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .px(px(FOOTER_PAD_X_PX))
                        .py(px(FOOTER_PAD_Y_PX))
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .bg(gpui::rgb(PRESET_PREVIEW_BG))
                        .border_t_1()
                        .border_color(gpui::rgba(0xFFFFFF0A))
                        .child(
                            div()
                                .text_size(px(FOOTER_NAME_PX))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(design_tokens::foreground())
                                .child(preset.name),
                        )
                        .child(
                            div()
                                .text_size(px(FOOTER_CATEGORY_PX))
                                .text_color(design_tokens::muted_foreground())
                                .child(capitalize(preset.category)),
                        ),
                )
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    on_select(this, idx, cx);
                })),
        );
    }

    list.into_any_element()
}
