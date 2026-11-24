//! Context menus for timeline clips, tracks, and the Label submenu.
//! Dimensions and z-order match measurements/timeline-clip-context-rich.json,
//! timeline-label-submenu.json, and timeline-track-context.json.

use gpui::*;
use crate::design_tokens;

pub struct MenuItemDef {
    pub label: &'static str,
    pub is_separator: bool,
    pub is_submenu: bool,
    pub is_checked: bool,
    pub is_disabled: bool,
}

pub const CLIP_CONTEXT_ROWS: &[MenuItemDef] = &[
    MenuItemDef { label: "Cut", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Copy", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Paste", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Paste Attributes...", is_separator: false, is_submenu: false, is_checked: false, is_disabled: true },
    MenuItemDef { label: "", is_separator: true, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Remove Attributes...", is_separator: false, is_submenu: false, is_checked: false, is_disabled: true },
    MenuItemDef { label: "Clear", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Ripple Delete", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "", is_separator: true, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Render Previews In-to-Out", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "", is_separator: true, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Auto Cut Silence", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Rotoscope Subject...", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "", is_separator: true, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Enable", is_separator: false, is_submenu: false, is_checked: true, is_disabled: false },
    MenuItemDef { label: "Link", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Group", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Ungroup", is_separator: false, is_submenu: false, is_checked: false, is_disabled: true },
    MenuItemDef { label: "", is_separator: true, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Select Track Clips", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Add Track...", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "", is_separator: true, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Synchronize", is_separator: false, is_submenu: false, is_checked: false, is_disabled: true },
    MenuItemDef { label: "Merge Clips...", is_separator: false, is_submenu: false, is_checked: false, is_disabled: true },
    MenuItemDef { label: "Unmerge", is_separator: false, is_submenu: false, is_checked: false, is_disabled: true },
    MenuItemDef { label: "Nest...", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Make Subsequence", is_separator: false, is_submenu: false, is_checked: false, is_disabled: true },
    MenuItemDef { label: "", is_separator: true, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Label", is_separator: false, is_submenu: true, is_checked: false, is_disabled: false },
    MenuItemDef { label: "", is_separator: true, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Speed/Duration...", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "", is_separator: true, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Scale to Frame Size", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Fit to Frame", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Fill Frame", is_separator: false, is_submenu: false, is_checked: false, is_disabled: true },
    MenuItemDef { label: "Adjustment Layer", is_separator: false, is_submenu: false, is_checked: false, is_disabled: true },
    MenuItemDef { label: "", is_separator: true, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Rename...", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
];

pub struct LabelSwatchDef {
    pub name: &'static str,
    pub color_hex: u32,
}

pub const LABEL_SWATCHES: &[LabelSwatchDef] = &[
    LabelSwatchDef { name: "Aqua", color_hex: 0x00FFFF },
    LabelSwatchDef { name: "Blue", color_hex: 0x007AFF },
    LabelSwatchDef { name: "Cyan", color_hex: 0x32ADE6 },
    LabelSwatchDef { name: "Green", color_hex: 0x34C759 },
    LabelSwatchDef { name: "Magenta", color_hex: 0xAF52DE },
    LabelSwatchDef { name: "Olive", color_hex: 0xA2845E },
    LabelSwatchDef { name: "Orange", color_hex: 0xFF9500 },
    LabelSwatchDef { name: "Purple", color_hex: 0x5856D6 },
    LabelSwatchDef { name: "Red", color_hex: 0xFF3B30 },
    LabelSwatchDef { name: "Rose", color_hex: 0xFF2D55 },
    LabelSwatchDef { name: "Sky Blue", color_hex: 0x64D2FF },
    LabelSwatchDef { name: "Tan", color_hex: 0xD1A374 },
    LabelSwatchDef { name: "Yellow", color_hex: 0xFFCC00 },
    LabelSwatchDef { name: "None", color_hex: 0x8E8E93 },
];

pub const TRACK_CONTEXT_ROWS: &[MenuItemDef] = &[
    MenuItemDef { label: "Add Track", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Delete Track", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "", is_separator: true, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Toggle Video Output", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
    MenuItemDef { label: "Toggle Audio Output", is_separator: false, is_submenu: false, is_checked: false, is_disabled: false },
];

pub fn render_clip_context_menu<T: 'static>(
    origin: (f32, f32),
    label_open: bool,
    cx: &mut Context<T>,
    on_close: impl Fn(&mut T, &mut Context<T>) + Copy + 'static,
    on_toggle_label: impl Fn(&mut T, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let mut menu = div()
        .id("clip-context-menu")
        .absolute()
        .left(px(origin.0))
        .top(px(origin.1))
        .w(px(220.0))
        .max_h(px(624.0))
        .bg(design_tokens::card())
        .border_1()
        .border_color(design_tokens::border())
        .rounded(px(6.0))
        .shadow_xl()
        .py(px(4.0))
        .overflow_y_scroll()
        .flex()
        .flex_col();

    for (idx, item) in CLIP_CONTEXT_ROWS.iter().enumerate() {
        if item.is_separator {
            menu = menu.child(
                div()
                    .w_full()
                    .h(px(1.0))
                    .my(px(4.0))
                    .bg(design_tokens::border()),
            );
            continue;
        }

        let is_label = item.is_submenu;
        let mut row = div()
            .id(SharedString::from(format!("clip-ctx-item-{}", idx)))
            .w_full()
            .h(px(24.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(11.0))
            .text_color(if item.is_disabled {
                design_tokens::muted_dim()
            } else {
                design_tokens::foreground()
            })
            .hover(|s| {
                if !item.is_disabled {
                    s.bg(design_tokens::primary()).text_color(design_tokens::background())
                } else {
                    s
                }
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(if item.is_checked { "✓" } else { "" })
                    .child(item.label),
            );
        if item.is_submenu {
            row = row.child(div().text_size(px(10.0)).child("▶"));
        }

        if is_label {
            row = row.on_click(cx.listener(move |this, _e, _w, cx| {
                on_toggle_label(this, cx);
            }));
        } else if !item.is_disabled {
            row = row.on_click(cx.listener(move |this, _e, _w, cx| {
                on_close(this, cx);
            }));
        }

        menu = menu.child(row);
    }

    let backdrop = div()
        .id("clip-context-backdrop")
        .absolute()
        .inset_0()
        .on_click(cx.listener(move |this, _e, _w, cx| {
            on_close(this, cx);
        }));

    // Must be an positioned overlay: as a flex child of the shell column the
    // menu's absolute coordinates were clipped and it never appeared in a capture.
    let mut root = div().absolute().inset_0().child(backdrop).child(menu);

    if label_open {
        root = root.child(render_label_submenu(
            (origin.0 + 223.0, origin.1 + 300.0),
            cx,
            on_close,
        ));
    }

    root.into_any_element()
}

pub fn render_label_submenu<T: 'static>(
    origin: (f32, f32),
    cx: &mut Context<T>,
    on_close: impl Fn(&mut T, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let mut menu = div()
        .id("label-submenu")
        .absolute()
        .left(px(origin.0))
        .top(px(origin.1))
        .w(px(140.0))
        .max_h(px(355.0))
        .bg(design_tokens::card())
        .border_1()
        .border_color(design_tokens::border())
        .rounded(px(6.0))
        .shadow_xl()
        .py(px(4.0))
        .overflow_y_scroll()
        .flex()
        .flex_col();

    for (idx, swatch) in LABEL_SWATCHES.iter().enumerate() {
        let is_none = swatch.name == "None";
        if is_none {
            menu = menu.child(
                div()
                    .w_full()
                    .h(px(1.0))
                    .my(px(4.0))
                    .bg(design_tokens::border()),
            );
        }

        let color = gpui::rgba((swatch.color_hex << 8) | 0xFF);
        let row = div()
            .id(SharedString::from(format!("label-swatch-{}", idx)))
            .w_full()
            .h(px(22.0))
            .px(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(10.0))
            .text_color(design_tokens::foreground())
            .hover(|s| s.bg(design_tokens::primary()).text_color(design_tokens::background()))
            .child(swatch.name)
            .child(
                div()
                    .w(px(10.0))
                    .h(px(10.0))
                    .rounded_full()
                    .bg(color),
            )
            .on_click(cx.listener(move |this, _e, _w, cx| {
                on_close(this, cx);
            }));

        menu = menu.child(row);
    }

    menu.into_any_element()
}

pub fn render_track_context_menu<T: 'static>(
    origin: (f32, f32),
    cx: &mut Context<T>,
    on_close: impl Fn(&mut T, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let mut menu = div()
        .id("track-context-menu")
        .absolute()
        .left(px(origin.0))
        .top(px(origin.1))
        .w(px(160.0))
        .h(px(115.0))
        .bg(design_tokens::card())
        .border_1()
        .border_color(design_tokens::border())
        .rounded(px(6.0))
        .shadow_xl()
        .py(px(4.0))
        .flex()
        .flex_col();

    for (idx, item) in TRACK_CONTEXT_ROWS.iter().enumerate() {
        if item.is_separator {
            menu = menu.child(
                div()
                    .w_full()
                    .h(px(1.0))
                    .my(px(4.0))
                    .bg(design_tokens::border()),
            );
            continue;
        }

        let row = div()
            .id(SharedString::from(format!("track-ctx-item-{}", idx)))
            .w_full()
            .h(px(24.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .text_size(px(11.0))
            .text_color(design_tokens::foreground())
            .hover(|s| s.bg(design_tokens::primary()).text_color(design_tokens::background()))
            .child(item.label)
            .on_click(cx.listener(move |this, _e, _w, cx| {
                on_close(this, cx);
            }));

        menu = menu.child(row);
    }

    let backdrop = div()
        .id("track-context-backdrop")
        .absolute()
        .inset_0()
        .on_click(cx.listener(move |this, _e, _w, cx| {
            on_close(this, cx);
        }));

    div().absolute().inset_0().child(backdrop).child(menu).into_any_element()
}
