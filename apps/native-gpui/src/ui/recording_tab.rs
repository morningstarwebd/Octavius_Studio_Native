//! Screen Recording tab — adoption view with the four-tool rail.
//! Ground truth: apps/editor-ui/src/features/editor/recordly/ui/recordly-inspector.tsx.
//! The Recordly-enabled panel is native-only and stays Deferred; this is the
//! exact deployed-build state with no Recordly data.

use gpui::*;

use crate::design_tokens;
use crate::ui::recording_tab_model::{ADOPTION_BUTTON, ADOPTION_DESCRIPTION, SECTIONS};

fn tool_button(label: &'static str, glyph: &'static str, selected: bool) -> AnyElement {
    div()
        .id(SharedString::from(format!("record-tool-{label}")))
        .w(px(40.0))
        .h(px(40.0))
        .rounded(px(8.0))
        .flex()
        .items_center()
        .justify_center()
        .bg(if selected { design_tokens::foreground_10() } else { gpui::rgba(0x00000000) })
        .text_size(px(20.0))
        .text_color(if selected {
            design_tokens::foreground()
        } else {
            design_tokens::muted_foreground()
        })
        .child(glyph)
        .into_any_element()
}

pub fn render_recording_tab() -> AnyElement {
    div()
        .id("righttab-recording-body")
        .size_full()
        .flex()
        .child(
            div()
                .w(px(64.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.0))
                .py(px(10.0))
                .border_r_1()
                .border_color(design_tokens::border())
                .children(SECTIONS.iter().enumerate().map(|(index, (label, glyph))| {
                    tool_button(label, glyph, index == 0)
                })),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .min_h(px(56.0))
                        .flex()
                        .items_center()
                        .px(px(20.0))
                        .py(px(12.0))
                        .border_b_1()
                        .border_color(design_tokens::border())
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(design_tokens::foreground())
                        .child(SECTIONS[0].0),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(20.0))
                        .px(px(20.0))
                        .pt(px(8.0))
                        .pb(px(24.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .line_height(px(18.0))
                                .text_color(design_tokens::muted_foreground())
                                .child(ADOPTION_DESCRIPTION),
                        )
                        .child(
                            div()
                                .h(px(28.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.0))
                                .px(px(10.0))
                                .bg(design_tokens::foreground_8())
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(design_tokens::foreground())
                                .child(ADOPTION_BUTTON),
                        ),
                ),
        )
        .into_any_element()
}
