//! Media & Projects panel matching React's project-panel.tsx.
//! Features 50/50 tab split (Media | Effects), asset toolbar, empty state,
//! and pinned full-width "+ Create New" footer.

use gpui::*;
use crate::design_tokens;

pub const MEDIA_EMPTY_TITLE: &str = "Import media to get started";
pub const MEDIA_EMPTY_BODY: &str = "Videos, images and audio — or drag files anywhere in this panel.";
pub const CREATE_NEW_ITEMS: [&str; 3] = ["Folder", "Adjustment Layer", "Color Matte"];

pub fn render_media_tabs<T: 'static>(
    active_tab: usize,
    cx: &mut Context<T>,
    on_tab: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    div()
        .w_full()
        .h(px(35.5))
        .flex()
        .items_center()
        .border_b_1()
        .border_color(design_tokens::border())
        .bg(design_tokens::muted())
        .child(
            div()
                .id("tab-media")
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_size(px(11.0))
                .font_weight(if active_tab == 0 { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if active_tab == 0 { design_tokens::foreground() } else { design_tokens::muted_foreground() })
                .border_b_2()
                .border_color(if active_tab == 0 { design_tokens::primary() } else { gpui::rgba(0x00000000) })
                .child("Media")
                .on_click(cx.listener(move |this, _e, _w, cx| on_tab(this, 0, cx))),
        )
        .child(
            div()
                .id("tab-effects")
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_size(px(11.0))
                .font_weight(if active_tab == 1 { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if active_tab == 1 { design_tokens::foreground() } else { design_tokens::muted_foreground() })
                .border_b_2()
                .border_color(if active_tab == 1 { design_tokens::primary() } else { gpui::rgba(0x00000000) })
                .child("Effects")
                .on_click(cx.listener(move |this, _e, _w, cx| on_tab(this, 1, cx))),
        )
        .into_any_element()
}

pub fn render_media_toolbar<T: 'static>(
    search: &str,
    view: usize,
    focus: &gpui::FocusHandle,
    cx: &mut Context<T>,
    on_import: impl Fn(&mut T, &mut Context<T>) + Copy + 'static,
    on_view: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
    on_key: impl Fn(&mut T, &gpui::KeyDownEvent, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let show_placeholder = search.is_empty();
    let border = gpui::rgba(0x34343EFF);
    let list_active = view == 0;
    let grid_active = view == 1;
    let list_bg = if list_active {
        gpui::rgba(0xFFFFFF1A)
    } else {
        gpui::rgba(0x00000000)
    };
    let grid_bg = if grid_active {
        gpui::rgba(0xFFFFFF1A)
    } else {
        gpui::rgba(0x00000000)
    };
    let search_text = search.to_string();
    let click_focus = focus.clone();

    div()
        .flex_shrink_0()
        .w_full()
        .h(px(40.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(8.0))
        .border_b_1()
        .border_color(design_tokens::border())
        .child(
            div()
                .id("media-search")
                .track_focus(focus)
                .flex_1()
                .h(px(28.0))
                .flex()
                .items_center()
                .px(px(8.0))
                .rounded(px(6.0))
                .bg(gpui::rgba(0x202027FF))
                .border_1()
                .border_color(border)
                .text_size(px(12.0))
                .text_color(if show_placeholder {
                    design_tokens::muted_dim()
                } else {
                    design_tokens::foreground()
                })
                .on_click(move |_event, window, _cx| click_focus.focus(window))
                .on_key_down(cx.listener(move |this: &mut T, event: &gpui::KeyDownEvent, _window, cx| {
                    on_key(this, event, cx);
                }))
                .child(if show_placeholder { "Search assets..." } else { "" })
                .child(search_text),
        )
        .child(
            div()
                .id("media-btn-import")
                .h(px(28.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .rounded(px(6.0))
                .bg(design_tokens::input())
                .border_1()
                .border_color(design_tokens::border())
                .text_size(px(11.0))
                .text_color(design_tokens::foreground())
                .hover(|s| s.bg(gpui::rgba(0xFFFFFF15)))
                .child("Import")
                .on_click(cx.listener(move |this, _e, _w, cx| on_import(this, cx))),
        )
        .child(
            div()
                .id("media-btn-record")
                .h(px(28.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .rounded(px(6.0))
                .bg(design_tokens::input())
                .border_1()
                .border_color(design_tokens::border())
                .text_size(px(11.0))
                .text_color(design_tokens::foreground())
                .hover(|s| s.bg(gpui::rgba(0xFFFFFF15)))
                .child("● Record")
                .on_click(cx.listener(move |this, _e, _w, cx| on_import(this, cx))),
        )
        .child(
            div()
                .id("media-view-list")
                .w(px(28.0))
                .h(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .bg(list_bg)
                .text_size(px(12.0))
                .text_color(if list_active {
                    design_tokens::foreground()
                } else {
                    design_tokens::muted_dim()
                })
                .hover(|s| s.text_color(design_tokens::foreground()))
                .child("▤")
                .on_click(cx.listener(move |this, _e, _w, cx| on_view(this, 0, cx))),
        )
        .child(
            div()
                .id("media-view-grid")
                .w(px(28.0))
                .h(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .bg(grid_bg)
                .text_size(px(12.0))
                .text_color(if grid_active {
                    design_tokens::foreground()
                } else {
                    design_tokens::muted_dim()
                })
                .hover(|s| s.text_color(design_tokens::foreground()))
                .child("▦")
                .on_click(cx.listener(move |this, _e, _w, cx| on_view(this, 1, cx))),
        )
        .into_any_element()
}

pub fn render_media_empty_state<T: 'static>(
    cx: &mut Context<T>,
    on_import: impl Fn(&mut T, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    div()
        .id("media-asset-container")
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .px(px(16.0))
        .py(px(8.0))
        .text_center()
        .child(
            div()
                .text_size(px(24.0))
                .text_color(gpui::rgba(0xFFFFFF66))
                .child("↑"),
        )
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(design_tokens::foreground())
                .child(MEDIA_EMPTY_TITLE),
        )
        .child(
            div()
                .max_w(px(220.0))
                .text_size(px(11.0))
                .text_color(design_tokens::muted_foreground())
                .child(MEDIA_EMPTY_BODY),
        )
        .child(
            div()
                .id("media-import-empty")
                .mt(px(6.0))
                .h(px(28.0))
                .px(px(16.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .bg(design_tokens::primary())
                .text_size(px(11.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(design_tokens::export_text())
                .hover(|s| s.opacity(0.9))
                .child("Import media")
                .on_click(cx.listener(move |this, _e, _w, cx| on_import(this, cx))),
        )
        .into_any_element()
}

pub fn render_create_new_footer<T: 'static>(
    menu_open: bool,
    cx: &mut Context<T>,
    on_toggle_menu: impl Fn(&mut T, &mut Context<T>) + Copy + 'static,
    on_select_item: impl Fn(&mut T, usize, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let mut footer = div()
        .flex_shrink_0()
        .relative()
        .w_full()
        .px(px(8.0))
        .py(px(4.0))
        .border_t_1()
        .border_color(design_tokens::border());

    if menu_open {
        let mut menu = div()
            .absolute()
            .bottom(px(36.0))
            .left(px(8.0))
            .right(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(design_tokens::popover())
            .border_1()
            .border_color(design_tokens::border())
            .shadow_lg();

        let icons = ["📁", "▤", "◐"];
        for (i, &label) in CREATE_NEW_ITEMS.iter().enumerate() {
            let icon = icons[i];
            menu = menu.child(
                div()
                    .id(SharedString::from(format!("create-menu-{}", i)))
                    .h(px(26.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(11.0))
                    .text_color(design_tokens::foreground())
                    .hover(|s| s.bg(gpui::rgba(0xFFFFFF15)))
                    .child(icon)
                    .child(label)
                    .on_click(cx.listener(move |this, _e, _w, cx| on_select_item(this, i, cx))),
            );
        }
        footer = footer.child(menu);
    }

    footer = footer.child(
        div()
            .id("media-create")
            .h(px(28.0))
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .bg(gpui::rgba(0x202027FF))
            .border_1()
            .border_color(gpui::rgba(0x34343EFF))
            .hover(|s| s.bg(gpui::rgba(0x292932FF)).border_color(gpui::rgba(0x3F3F4BFF)))
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(design_tokens::foreground())
            .child("+  Create New")
            .on_click(cx.listener(move |this, _e, _w, cx| on_toggle_menu(this, cx))),
    );

    footer.into_any_element()
}

pub fn render_effects_catalogue() -> AnyElement {
    use crate::ui::effects_catalogue_model::{
        ADJUST_ROWS, FOOTER_HINT, GROUP_COUNTS, GROUP_LABELS, SEARCH_PLACEHOLDER, TAB_COUNTS,
        TAB_LABELS,
    };

    // Sub-tab rail: Effects / Audio / Transitions with badge counts.
    let mut tabs = div().w_full().flex().border_b_1().border_color(design_tokens::border());
    for (idx, label) in TAB_LABELS.iter().enumerate() {
        tabs = tabs.child(
            div()
                .w_full()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(4.0))
                .py(px(6.0))
                .text_size(px(10.0))
                .font_weight(if idx == 0 { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .text_color(if idx == 0 { design_tokens::foreground() } else { design_tokens::muted_dim() })
                .border_b_2()
                .border_color(if idx == 0 { design_tokens::primary() } else { gpui::rgba(0x00000000) })
                .child(*label)
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(design_tokens::muted_dim())
                        .child(TAB_COUNTS[idx].to_string()),
                ),
        );
    }

    let mut list = div().id("effects-list").flex_1().w_full().overflow_y_scroll();
    for (index, label) in GROUP_LABELS.iter().enumerate() {
        let key = SharedString::from(format!("effect-group-{index}"));
        let open = index == 0; // ADJUST is expanded in the S003 capture.
        let mut group = div().id(key).w_full().flex_shrink_0().flex().flex_col()
            .child(
                div().w_full().h(px(28.0)).flex().items_center().gap(px(6.0))
                    .px(px(10.0)).border_b_1().border_color(design_tokens::border())
                    .text_size(px(10.0)).text_color(design_tokens::muted_foreground())
                    .child(if open { "⌄" } else { "›" })
                    .child(label.to_uppercase())
                    .child(div().flex_1())
                    .child(GROUP_COUNTS[index].to_string()),
            );
        if open {
            for row in ADJUST_ROWS.iter() {
                group = group.child(
                    div().w_full().h(px(24.0)).flex().items_center().gap(px(8.0))
                        .px(px(12.0)).text_size(px(10.0))
                        .text_color(design_tokens::foreground())
                        .child("⋮").child(*row),
                );
            }
        }
        list = list.child(group);
    }

    div().size_full().flex().flex_col()
        .child(tabs)
        .child(
            div().w_full().px(px(8.0)).py(px(6.0)).border_b_1().border_color(design_tokens::border()).child(
                div().h(px(24.0)).w_full().flex().items_center().px(px(8.0))
                    .rounded(px(6.0)).bg(gpui::rgba(0x202027FF)).border_1().border_color(gpui::rgba(0x34343EFF))
                    .text_size(px(11.0)).text_color(design_tokens::muted_dim()).child(SEARCH_PLACEHOLDER),
            ),
        )
        .child(list)
        .child(
            div().w_full().flex_shrink_0().py(px(6.0)).border_t_1().border_color(design_tokens::border())
                .text_center().text_size(px(10.0)).text_color(design_tokens::muted_dim())
                .child(FOOTER_HINT),
        )
        .into_any_element()
}
