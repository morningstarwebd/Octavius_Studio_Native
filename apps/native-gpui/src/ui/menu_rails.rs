//! Menu rails and side panels (Row 18 of master execution plan).
//! Ground truth: schema/panels/menu_rails.json and research/08_MENUS_TOOLBARS.md.
//! Nine media-insertion side panels selected from the vertical rail.

use crate::bridge::BridgeEntity;
use crate::design_tokens;
use gpui::{
    div, px, Context, CursorStyle, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
};

pub const VERTICAL_RAIL_ITEMS: [&str; 9] = [
    "Audios",
    "Captions",
    "Elements",
    "Images",
    "SFX",
    "Texts",
    "Transitions",
    "Videos",
    "Voice Over",
];

pub const HORIZONTAL_RAIL_ITEMS: [&str; 6] = [
    "Texts",
    "Videos",
    "Captions",
    "Images",
    "Audios",
    "Transitions",
];

pub const RAIL_GLYPHS: [&str; 9] = ["♫", "▤", "▣", "🖼", "≋", "T", "◖", "▶", "🎙"];

pub const SEARCH_PLACEHOLDERS: [&str; 9] = [
    "Search music...",
    "Auto Caption Generator",
    "Search elements...",
    "Search images...",
    "Search sound effects...",
    "Add text",
    "Search transitions...",
    "Search videos...",
    "Generate AI voice over",
];

pub struct MenuRails {
    pub active_item: usize,
    pub search_query: String,
    pub bridge: BridgeEntity,
}

impl MenuRails {
    pub fn new(bridge: BridgeEntity) -> Self {
        Self {
            active_item: 0,
            search_query: String::new(),
            bridge,
        }
    }

    fn vertical_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rail = div()
            .id("vertical-rail")
            .w(px(48.0))
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .py(px(6.0))
            .gap(px(4.0))
            .bg(design_tokens::muted())
            .border_r_1()
            .border_color(design_tokens::border());

        for (idx, &label) in VERTICAL_RAIL_ITEMS.iter().enumerate() {
            let active = self.active_item == idx;
            let glyph = RAIL_GLYPHS[idx];
            rail = rail.child(
                div()
                    .id(SharedString::from(format!("rail-btn-{}", idx)))
                    .w(px(36.0))
                    .h(px(36.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .cursor(CursorStyle::PointingHand)
                    .bg(if active {
                        gpui::rgba(0x292932FF)
                    } else {
                        gpui::rgba(0x00000000)
                    })
                    .border_1()
                    .border_color(if active {
                        design_tokens::primary()
                    } else {
                        gpui::rgba(0x00000000)
                    })
                    .hover(|s| s.bg(gpui::rgba(0xFFFFFF10)))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(if active {
                                design_tokens::foreground()
                            } else {
                                design_tokens::muted_foreground()
                            })
                            .child(glyph),
                    )
                    .child(
                        div()
                            .text_size(px(8.0))
                            .text_color(if active {
                                design_tokens::primary()
                            } else {
                                design_tokens::muted_dim()
                            })
                            .child(label),
                    )
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        this.active_item = idx;
                        cx.notify();
                    })),
            );
        }

        rail
    }

    fn side_panel(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        let title = VERTICAL_RAIL_ITEMS[self.active_item];
        let placeholder = SEARCH_PLACEHOLDERS[self.active_item];

        let mut panel = div()
            .id("side-panel-drawer")
            .w(px(240.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(design_tokens::card())
            .border_r_1()
            .border_color(design_tokens::border());

        // Header
        panel = panel.child(
            div()
                .h(px(36.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .px(px(10.0))
                .border_b_1()
                .border_color(design_tokens::border())
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(design_tokens::foreground())
                        .child(title),
                ),
        );

        // Search Input
        panel = panel.child(
            div()
                .p(px(8.0))
                .border_b_1()
                .border_color(design_tokens::border())
                .child(
                    div()
                        .h(px(28.0))
                        .w_full()
                        .flex()
                        .items_center()
                        .px(px(8.0))
                        .rounded(px(6.0))
                        .bg(design_tokens::input())
                        .border_1()
                        .border_color(design_tokens::border())
                        .text_size(px(11.0))
                        .text_color(design_tokens::muted_dim())
                        .child(format!("⌕  {}", placeholder)),
                ),
        );

        // Content Area per panel
        let content = match self.active_item {
            0 => {
                // Audios
                div()
                    .id("menu-audios-list")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(self.media_item_tile("Background Music 1", "3:42", "♫"))
                    .child(self.media_item_tile("Cinematic Ambient", "2:15", "♫"))
                    .child(self.media_item_tile("Corporate Upbeat", "1:50", "♫"))
            }
            1 => {
                // Captions
                div()
                    .id("menu-captions-panel")
                    .flex_1()
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(design_tokens::muted_foreground())
                            .child("Generate speech-to-text captions for timeline audio tracks."),
                    )
                    .child(
                        div()
                            .h(px(28.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            .bg(design_tokens::primary())
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(design_tokens::export_text())
                            .child("Generate Captions"),
                    )
            }
            2 => {
                // Elements
                div()
                    .id("menu-elements-panel")
                    .flex_1()
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(self.media_item_tile("Adjustment Layer", "5.0s", "▤"))
                    .child(self.media_item_tile("Color Matte", "5.0s", "◐"))
            }
            3 => {
                // Images
                div()
                    .id("menu-images-panel")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(self.media_item_tile("Pexels Photo 1", "1920×1080", "🖼"))
                    .child(self.media_item_tile("Pexels Photo 2", "1920×1080", "🖼"))
            }
            4 => {
                // SFX (documented stub in React)
                div()
                    .id("menu-sfx-panel")
                    .flex_1()
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .text_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(design_tokens::foreground())
                            .child("Sound Effects"),
                    )
                    .child(
                        div()
                            .text_size(px(9.0))
                            .text_color(design_tokens::muted_dim())
                            .child("Sound effects library placeholder (documented React stub)"),
                    )
            }
            5 => {
                // Texts
                div()
                    .id("menu-texts-panel")
                    .flex_1()
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .h(px(28.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            .bg(gpui::rgba(0x202027FF))
                            .border_1()
                            .border_color(gpui::rgba(0x34343EFF))
                            .text_size(px(11.0))
                            .text_color(design_tokens::foreground())
                            .child("+ Add Text"),
                    )
            }
            6 => {
                // Transitions
                div()
                    .id("menu-transitions-panel")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(self.media_item_tile("Cross Dissolve", "0.5s", "◖"))
                    .child(self.media_item_tile("Dip to Black", "0.5s", "◖"))
                    .child(self.media_item_tile("Wipe", "0.5s", "◖"))
            }
            7 => {
                // Videos
                div()
                    .id("menu-videos-panel")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(self.media_item_tile("Pexels Video 1", "0:15", "▶"))
                    .child(self.media_item_tile("Pexels Video 2", "0:30", "▶"))
            }
            _ => {
                // Voice Over (documented stub in React)
                div()
                    .id("menu-voiceover-panel")
                    .flex_1()
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .text_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(design_tokens::foreground())
                            .child("AI Voice Over"),
                    )
                    .child(
                        div()
                            .text_size(px(9.0))
                            .text_color(design_tokens::muted_dim())
                            .child("AI Voice Over generator placeholder (documented React stub)"),
                    )
            }
        };

        panel.child(content)
    }

    fn media_item_tile(&self, title: &'static str, subtitle: &'static str, glyph: &'static str) -> impl IntoElement {
        div()
            .h(px(32.0))
            .w_full()
            .px(px(8.0))
            .flex()
            .items_center()
            .justify_between()
            .rounded(px(4.0))
            .bg(gpui::rgba(0x18181DFF))
            .border_1()
            .border_color(design_tokens::border())
            .hover(|s| s.bg(gpui::rgba(0x22222AFF)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(div().text_size(px(12.0)).text_color(design_tokens::muted_dim()).child(glyph))
                    .child(div().text_size(px(10.0)).text_color(design_tokens::foreground()).child(title)),
            )
            .child(
                div()
                    .text_size(px(9.0))
                    .text_color(design_tokens::muted_dim())
                    .child(subtitle),
            )
    }
}

impl Render for MenuRails {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("menu-rails-root")
            .h_full()
            .flex()
            .child(self.vertical_rail(cx))
            .child(self.side_panel(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_spec() {
        assert_eq!(VERTICAL_RAIL_ITEMS.len(), 9);
        assert_eq!(HORIZONTAL_RAIL_ITEMS.len(), 6);
        assert_eq!(SEARCH_PLACEHOLDERS.len(), 9);
        assert_eq!(
            VERTICAL_RAIL_ITEMS,
            [
                "Audios",
                "Captions",
                "Elements",
                "Images",
                "SFX",
                "Texts",
                "Transitions",
                "Videos",
                "Voice Over"
            ]
        );
        assert_eq!(
            HORIZONTAL_RAIL_ITEMS,
            ["Texts", "Videos", "Captions", "Images", "Audios", "Transitions"]
        );
    }
}
