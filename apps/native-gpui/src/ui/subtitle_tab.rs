//! Subtitle and Screen Recording inspection tabs — render composition.
//! Model: `subtitle_tab_model`. Ground truth: subtitle-edit-panel.tsx.

use gpui::*;

use crate::design_tokens;
use crate::ui::subtitle_catalog::{render_animation_grid, render_presets_grid};
use crate::ui::subtitle_editable::{SubtitleEdit, render_toggle_row};
use crate::ui::subtitle_tab_model::{
    SubtitlePanelDto, ALIGN_GLYPHS, CAPTION_PREVIEW_LABEL, CASE_LABEL, COLOR_ROWS,
    DECOR_GLYPHS, EFFECT_ROWS, MODE_BREAK, MODE_LABEL, MODE_STRAIGHT, STYLE_GLYPHS, SUB_TABS,
    TEXT_BOX_LABEL,
};
use crate::ui::text_tab_sections::{field_row, section_header};
use octavius_core::model::Clip;

fn glyph_button<T: 'static>(
    glyph: &'static str,
    prefix: &'static str,
    index: usize,
    cx: &mut Context<T>,
    on_edit: impl Fn(&mut T, SubtitleEdit, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    div()
        .id(SharedString::from(format!("sub-{prefix}-{index}")))
        .w(px(24.0))
        .h(px(24.0))
        .rounded(px(4.0))
        .bg(design_tokens::input())
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.0))
        .cursor(CursorStyle::PointingHand)
        .on_click(cx.listener(move |this, _e, _w, cx| on_edit(this, SubtitleEdit::Format(index), cx)))
        .child(glyph.to_string())
        .into_any_element()
}

fn render_sub_bar<T: 'static>(
    subtab: usize,
    cx: &mut Context<T>,
    on_change_subtab: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let mut bar = div()
        .h(px(36.0))
        .w_full()
        .flex()
        .items_center()
        .gap(px(4.0))
        .px(px(8.0))
        .border_b_1()
        .border_color(design_tokens::border())
        .text_size(px(10.0));
    for (idx, &label) in SUB_TABS.iter().enumerate() {
        let active = subtab == idx;
        bar = bar.child(
            div()
                .id(SharedString::from(format!("subtab-pill-{idx}")))
                .px(px(10.0))
                .py(px(4.0))
                .rounded(px(4.0))
                .bg(if active { design_tokens::popover() } else { gpui::rgba(0x00000000) })
                .border_1()
                .border_color(if active { design_tokens::border() } else { gpui::rgba(0x00000000) })
                .text_color(if active { design_tokens::foreground() } else { design_tokens::muted_foreground() })
                .child(label)
                .on_click(cx.listener(move |this, _e, _w, cx| on_change_subtab(this, idx, cx))),
        );
    }
    bar.into_any_element()
}

fn render_caption_preview(dto: &SubtitlePanelDto) -> AnyElement {
    div()
        .w_full()
        .mb(px(4.0))
        .pb(px(8.0))
        .border_b_1()
        .border_color(design_tokens::border())
        .child(
            div()
                .w_full()
                .px(px(6.0))
                .py(px(4.0))
                .text_size(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(design_tokens::muted_foreground())
                .child(CAPTION_PREVIEW_LABEL),
        )
        .child(
            div()
                .w_full()
                .h(px(120.0))
                .rounded(px(4.0))
                .bg(design_tokens::stage())
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(60.0))
                        .h(px(4.0))
                        .rounded(px(2.0))
                        .bg(design_tokens::primary())
                        .child(""),
                ),
        )
        .into_any_element()
}

fn render_edit<T: 'static>(
    dto: SubtitlePanelDto,
    cx: &mut Context<T>,
    on_edit: impl Fn(&mut T, SubtitleEdit, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let count = format!("{} characters", dto.char_count);
    let size_value = format!("{}", dto.font_size as u64);

    let mut body = div()
        .id("righttab-subtitle-edit")
        .size_full()
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .px(px(6.0))
        .child(render_header(&dto.name, &dto.type_label));

    // TextSection with Caption Preview inserted before its content.
    body = body.child(section_header("Edit", true));
    body = body.child(render_caption_preview(&dto));
    body = body.child(
        div()
            .w_full()
            .px(px(4.0))
            .child(
                div()
                    .w_full()
                    .h(px(64.0))
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .bg(design_tokens::input())
                    .border_1()
                    .border_color(design_tokens::border())
                    .text_size(px(11.0))
                    .text_color(design_tokens::foreground())
                    .child(dto.text.clone()),
            )
            .child(
                div()
                    .w_full()
                    .pt(px(2.0))
                    .flex()
                    .justify_between()
                    .text_size(px(9.0))
                    .text_color(design_tokens::muted_dim())
                    .child(TEXT_BOX_LABEL)
                    .child(count),
            ),
    );
    body = body.child(
        div()
            .w_full()
            .py(px(6.0))
            .px(px(4.0))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(field_row("Font", dto.font_family.clone()))
            .child(field_row("Weight", dto.font_weight.clone()))
            .child(field_row("Face", dto.font_face.clone()))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(10.0)).text_color(design_tokens::muted_foreground()).child("Size"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(div().id("sub-size-minus").cursor(CursorStyle::PointingHand)
                                .on_click(cx.listener(move |this, _e, _w, cx| on_edit(this, SubtitleEdit::FontSize(dto.font_size - 1.0), cx)))
                                .text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("−"))
                            .child(div().h(px(22.0)).w(px(52.0)).px(px(6.0)).rounded(px(4.0))
                                .bg(design_tokens::input()).border_1().border_color(design_tokens::border())
                                .flex().items_center().text_size(px(10.0))
                                .text_color(design_tokens::foreground()).child(size_value))
                            .child(div().text_size(px(9.0)).text_color(design_tokens::muted_dim()).child("px"))
                            .child(div().id("sub-size-plus").cursor(CursorStyle::PointingHand)
                                .on_click(cx.listener(move |this, _e, _w, cx| on_edit(this, SubtitleEdit::FontSize(dto.font_size + 1.0), cx)))
                                .text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("+")),
                    ),
            ),
    );

    // Transform and Layout are separate collapsed sections in the React panel.
    body = body.child(section_header("Transform", false));
    body = body.child(section_header("Layout", true));
    body = body.child(
        div()
            .w_full()
            .px(px(4.0))
            .flex()
            .items_center()
            .justify_between()
            .py(px(2.0))
            .child(div().text_size(px(9.0)).text_color(design_tokens::muted_foreground()).child(MODE_LABEL))
            .child(
                div()
                    .id("sub-mode")
                    .cursor(CursorStyle::PointingHand)
                    .on_click(cx.listener(move |this, _e, _w, cx| on_edit(this, SubtitleEdit::Mode, cx)))
                    .h(px(22.0))
                    .px(px(8.0))
                    .rounded(px(4.0))
                    .bg(design_tokens::input())
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().text_size(px(9.0)).text_color(design_tokens::foreground())
                        .child(if dto.mode_straight { MODE_STRAIGHT } else { MODE_BREAK }))
                    .child(div().text_size(px(9.0)).text_color(design_tokens::muted_dim()).child("⌄")),
            ),
    );

    body = body.child(section_header("Format", true));
    body = body.child(
        div()
            .w_full()
            .px(px(4.0))
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(div().flex().gap(px(6.0)).children(STYLE_GLYPHS.iter().enumerate()
                .map(|(index, g)| glyph_button(g, "style", index, cx, on_edit))))
            .child(div().flex().gap(px(6.0)).children(DECOR_GLYPHS.iter().enumerate()
                .map(|(index, g)| glyph_button(g, "decor", index + 2, cx, on_edit))))
            .child(div().flex().gap(px(6.0)).children(ALIGN_GLYPHS.iter().enumerate()
                .map(|(index, g)| glyph_button(g, "align", index + 4, cx, on_edit))))
            .child(div().flex().items_center().justify_between()
                .child(div().text_size(px(9.0)).text_color(design_tokens::muted_foreground()).child("Case"))
                .child(div().id("sub-case").cursor(CursorStyle::PointingHand)
                    .on_click(cx.listener(move |this, _e, _w, cx| on_edit(this, SubtitleEdit::Format(7), cx)))
                    .h(px(22.0)).px(px(8.0)).rounded(px(4.0)).bg(design_tokens::input())
                    .text_size(px(9.0)).text_color(design_tokens::foreground()).child(CASE_LABEL))),
    );

    body = body.child(section_header("Colors", true));
    body = body.child(div().w_full().px(px(4.0)).children(
        COLOR_ROWS.iter().map(|label| render_toggle_row(label, cx, on_edit)),
    ));
    body = body.child(section_header("Background", false));
    body = body.child(section_header("Spacing", false));
    body = body.child(section_header("Effects", true));
    body = body.child(div().w_full().px(px(4.0)).children(
        EFFECT_ROWS.iter().map(|label| render_toggle_row(label, cx, on_edit)),
    ));

    body.into_any_element()
}

fn render_header(name: &str, type_label: &str) -> AnyElement {
    div()
        .w_full()
        .px(px(6.0))
        .py(px(6.0))
        .border_b_1()
        .border_color(design_tokens::border())
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_size(px(10.0)).font_weight(FontWeight::MEDIUM)
            .text_color(design_tokens::foreground()).child(name.to_string()))
        .child(div().text_size(px(8.0)).text_color(design_tokens::muted_foreground())
            .child(type_label.to_string()))
        .into_any_element()
}

pub fn render_subtitle_tab<T: 'static>(
    subtab: usize,
    clip: Option<&Clip>,
    selected_anim: Option<usize>,
    selected_preset: Option<usize>,
    cx: &mut Context<T>,
    on_change_subtab: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
    on_select_anim: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
    on_select_preset: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
    on_edit: impl Fn(&mut T, SubtitleEdit, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let content: AnyElement = if subtab == 1 {
        render_animation_grid(selected_anim, cx, on_select_anim)
    } else if subtab == 2 {
        render_presets_grid(selected_preset, cx, on_select_preset)
    } else {
        render_edit(SubtitlePanelDto::from_clip(clip), cx, on_edit)
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(render_sub_bar(subtab, cx, on_change_subtab))
        .child(content)
        .into_any_element()
}

