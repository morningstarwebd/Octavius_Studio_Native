//! Presentational helpers for the React Text panel. Every value comes from
//! `text_tab_model` or `design_tokens`; no strings are invented here.

use gpui::*;

use crate::design_tokens;
use crate::ui::text_tab_model::{
    ALIGN_GLYPHS, CASE_LABEL, COLOURS_ROWS, EFFECTS_ROWS, IMPACT_CHIPS, STYLE_GLYPHS,
    TITLE_CHIPS,
};

pub fn section_header(title: &'static str, open: bool) -> AnyElement {
    div()
        .w_full()
        .pt(px(6.0))
        .pb(px(4.0))
        .border_t_1()
        .border_color(design_tokens::border())
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(9.0))
                .text_color(design_tokens::muted_dim())
                .child(if open { "▾" } else { "▸" }),
        )
        .child(
            div()
                .text_size(px(9.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(design_tokens::muted_dim())
                .child(title),
        )
        .into_any_element()
}

pub fn field_row(label: &'static str, value: String) -> AnyElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(10.0))
                .text_color(design_tokens::muted_foreground())
                .child(label),
        )
        .child(
            div()
                .h(px(22.0))
                .px(px(8.0))
                .rounded(px(4.0))
                .bg(design_tokens::input())
                .border_1()
                .border_color(design_tokens::border())
                .flex()
                .items_center()
                .text_size(px(10.0))
                .text_color(design_tokens::foreground())
                .child(value),
        )
        .into_any_element()
}

fn chip(label: &str, bg: Rgba, fg: Rgba) -> AnyElement {
    div()
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(3.0))
        .bg(bg)
        .text_size(px(9.0))
        .text_color(fg)
        .child(label.to_string())
        .into_any_element()
}

pub fn centered_message(message: &'static str, with_clock: bool) -> AnyElement {
    let mut body = div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .px(px(8.0))
        .text_size(px(9.0))
        .text_color(design_tokens::muted_foreground());
    if with_clock {
        body = body.child(
            div()
                .text_size(px(16.0))
                .text_color(design_tokens::muted_foreground())
                .child("◷"),
        );
    }
    body.child(message).into_any_element()
}

pub fn render_header(name: &str, type_label: &str) -> AnyElement {
    div()
        .w_full()
        .px(px(6.0))
        .py(px(6.0))
        .border_b_1()
        .border_color(design_tokens::border())
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(10.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(design_tokens::foreground())
                .child(name.to_string()),
        )
        .child(
            div()
                .text_size(px(8.0))
                .text_color(design_tokens::muted_foreground())
                .child(type_label.to_string()),
        )
        .into_any_element()
}

fn glyph_button(glyph: &str) -> AnyElement {
    div()
        .w(px(24.0))
        .h(px(24.0))
        .rounded(px(4.0))
        .bg(design_tokens::input())
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.0))
        .child(glyph.to_string())
        .into_any_element()
}

fn toggle_row(label: &'static str) -> AnyElement {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .py(px(2.0))
        .child(
            div()
                .text_size(px(9.0))
                .text_color(design_tokens::muted_foreground())
                .child(label),
        )
        .child(
            div()
                .w(px(14.0))
                .h(px(14.0))
                .rounded(px(7.0))
                .bg(design_tokens::foreground()),
        )
        .into_any_element()
}

pub fn render_presets() -> AnyElement {
    div()
        .w_full()
        .py(px(4.0))
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .text_size(px(8.0))
                .font_weight(FontWeight::BOLD)
                .text_color(design_tokens::muted_foreground())
                .child("TITLE"),
        )
        .child(
            div()
                .flex()
                .gap(px(4.0))
                .children(TITLE_CHIPS.iter().map(|c| {
                    chip(c, design_tokens::input(), design_tokens::foreground())
                })),
        )
        .child(
            div()
                .text_size(px(8.0))
                .font_weight(FontWeight::BOLD)
                .text_color(design_tokens::muted_foreground())
                .child("IMPACT"),
        )
        .child(
            div()
                .flex()
                .gap(px(4.0))
                .children(IMPACT_CHIPS.iter().map(|c| {
                    chip(c, design_tokens::input(), design_tokens::foreground())
                })),
        )
        .child(
            div()
                .text_size(px(8.0))
                .font_weight(FontWeight::BOLD)
                .text_color(design_tokens::muted_foreground())
                .child("Treatments"),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .gap(px(4.0))
                .child(chip("Bold White", design_tokens::input(), design_tokens::foreground()))
                .child(chip("UPPERCASE", design_tokens::input(), design_tokens::foreground()))
                .child(chip("Glow Border", design_tokens::treatment_cyan(), design_tokens::treatment_cyan()))
                .child(chip(
                    "Yellow Highlight",
                    design_tokens::treatment_yellow(),
                    design_tokens::foreground(),
                ))
                .child(chip("Red Border", design_tokens::treatment_red(), design_tokens::foreground())),
        )
        .into_any_element()
}

pub fn render_format() -> AnyElement {
    div()
        .w_full()
        .px(px(4.0))
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .children(STYLE_GLYPHS.iter().map(|g| glyph_button(g))),
        )
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .children(ALIGN_GLYPHS.iter().map(|g| glyph_button(g))),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(design_tokens::muted_foreground())
                        .child("Case"),
                )
                .child(
                    div()
                        .h(px(22.0))
                        .px(px(8.0))
                        .rounded(px(4.0))
                        .bg(design_tokens::input())
                        .text_size(px(9.0))
                        .text_color(design_tokens::foreground())
                        .child(CASE_LABEL),
                ),
        )
        .into_any_element()
}

pub fn render_toggle_section(rows: &'static [&'static str]) -> AnyElement {
    div()
        .w_full()
        .px(px(4.0))
        .children(rows.iter().map(|label| toggle_row(label)))
        .into_any_element()
}

pub const COLOUR_ROWS: &[&str] = &COLOURS_ROWS;
pub const EFFECT_ROWS: &[&str] = &EFFECTS_ROWS;
