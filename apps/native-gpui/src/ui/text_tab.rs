//! Text properties inspection tab — render composition only.
//! Model: `text_tab_model`. Sections: `text_tab_sections`.
//! Ground truth: text-properties-panel.tsx:104-199 and research/01_TEXT.md.

use gpui::*;

use crate::design_tokens;
use crate::ui::subtitle_catalog::render_animation_grid;
use crate::ui::text_tab_model::{CAPTION_MESSAGE, EMPTY_MESSAGE, TextPanelDto, TextPanelState};
use crate::ui::text_tab_sections::{
    centered_message, field_row, render_format, render_header, render_presets,
    render_toggle_section, section_header, COLOUR_ROWS, EFFECT_ROWS,
};

use octavius_core::model::Clip;

fn render_text_panel<T: 'static>(
    dto: TextPanelDto,
    selected_anim: Option<usize>,
    cx: &mut Context<T>,
    on_select_anim: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let size_value = format!("{}", dto.font_size as u64);
    let count = format!("{} characters", dto.char_count);

    let mut body = div()
        .id("righttab-text-body")
        .size_full()
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .px(px(4.0))
        .child(render_header(&dto.name, &dto.type_label));

    // 1. Edit (open) — text box, live count, Font/Weight/Face/Size.
    body = body.child(section_header("Edit", true));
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
                    .justify_end()
                    .text_size(px(9.0))
                    .text_color(design_tokens::muted_dim())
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
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(design_tokens::muted_foreground())
                            .child("Size"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(design_tokens::muted_dim())
                                    .child("−"),
                            )
                            .child(
                                div()
                                    .h(px(22.0))
                                    .w(px(52.0))
                                    .px(px(6.0))
                                    .rounded(px(4.0))
                                    .bg(design_tokens::input())
                                    .border_1()
                                    .border_color(design_tokens::border())
                                    .flex()
                                    .items_center()
                                    .text_size(px(10.0))
                                    .text_color(design_tokens::foreground())
                                    .child(size_value),
                            )
                            .child(
                                div()
                                    .text_size(px(9.0))
                                    .text_color(design_tokens::muted_dim())
                                    .child("px"),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(design_tokens::muted_dim())
                                    .child("+"),
                            ),
                    ),
            ),
    );
    body = body.child(render_presets());

    // 2. Presets (collapsed in the base capture) — header only.
    body = body.child(section_header("Presets", false));
    // 3. Format (open) — Style / Align / Case.
    body = body.child(section_header("Format", true));
    body = body.child(render_format());
    // 4. Colors / 5. Effects.
    body = body.child(section_header("Colors", true));
    body = body.child(render_toggle_section(COLOUR_ROWS));
    body = body.child(section_header("Effects", true));
    body = body.child(render_toggle_section(EFFECT_ROWS));
    // 6. Background / 7. Transform (collapsed) — headers only in base capture.
    body = body.child(section_header("Background", false));
    body = body.child(section_header("Transform", false));
    // 8. Animations — 12 typed cards.
    body = body.child(section_header("Animations", true));
    body = body.child(
        div()
            .w_full()
            .h(px(240.0))
            .child(render_animation_grid(selected_anim, cx, on_select_anim)),
    );

    body.into_any_element()
}

pub fn render_text_tab<T: 'static>(
    clip: Option<&Clip>,
    selected_anim: Option<usize>,
    cx: &mut Context<T>,
    on_select_anim: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    match TextPanelDto::from_clip(clip) {
        TextPanelState::Empty => centered_message(EMPTY_MESSAGE, true),
        TextPanelState::Caption { name } => div()
            .size_full()
            .flex()
            .flex_col()
            .child(render_header(&name, "CAPTION"))
            .child(centered_message(CAPTION_MESSAGE, false))
            .into_any_element(),
        TextPanelState::Text(dto) => render_text_panel(dto, selected_anim, cx, on_select_anim),
    }
}
