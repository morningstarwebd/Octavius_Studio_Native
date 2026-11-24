//! P01 — Media bin renderer driven by engine-owned uploads.
//!
//! Geometry and copy come from `measurements/S201_media_bin_dataset.json`:
//! group headers 396×23, list rows 396×32.5, metadata column 112px right-aligned.
//! Every row action is a real callback supplied by `panels.rs`, which dispatches
//! an `EditorCommand` to the engine through `EngineBridge`.

use gpui::*;
use octavius_core::model::UploadType;

use crate::design_tokens;
use crate::ui::media_bin_model::{AssetRowDto, NO_MATCH_PREFIX};

pub const GROUP_HEADER_H: f32 = 23.0;
pub const ROW_H: f32 = 32.5;
pub const ROW_PADDING_X: f32 = 12.0;
pub const META_W: f32 = 112.0;
pub const GRID_CARD_W: f32 = 182.0;
pub const GRID_CARD_H: f32 = 126.3;

/// Callback pair used by both list rows and grid cards.
pub trait AssetActions<T: 'static>: Send + Sync {
    fn select(&self, this: &mut T, id: String, cx: &mut Context<T>);
    fn add(&self, this: &mut T, id: String, cx: &mut Context<T>);
}

impl<T: 'static, S, A> AssetActions<T> for (S, A)
where
    S: Fn(&mut T, String, &mut Context<T>) + Send + Sync + 'static,
    A: Fn(&mut T, String, &mut Context<T>) + Send + Sync + 'static,
{
    fn select(&self, this: &mut T, id: String, cx: &mut Context<T>) {
        (self.0)(this, id, cx);
    }
    fn add(&self, this: &mut T, id: String, cx: &mut Context<T>) {
        (self.1)(this, id, cx);
    }
}

pub fn type_glyph(upload_type: &UploadType) -> &'static str {
    match upload_type {
        UploadType::Video => "▶",
        UploadType::Image => "▣",
        UploadType::Audio => "♫",
        UploadType::Adjustment => "▤",
        UploadType::ColorMatte => "◐",
    }
}

fn type_color(upload_type: &UploadType) -> gpui::Rgba {
    match upload_type {
        UploadType::Video => gpui::rgba(0x60A5FAFF),
        UploadType::Image => gpui::rgba(0x4ADE80FF),
        UploadType::Audio => gpui::rgba(0xC084FCFF),
        UploadType::Adjustment => gpui::rgba(0x9CA3AFFF),
        UploadType::ColorMatte => design_tokens::foreground(),
    }
}

/// One `AssetListItem` from `project-panel.tsx:424-461`.
fn render_row<T: 'static, A: AssetActions<T> + Copy + 'static>(
    row: &AssetRowDto,
    selected: bool,
    cx: &mut Context<T>,
    actions: A,
) -> AnyElement {
    let id = row.id.clone();
    let add_id = row.id.clone();
    let selected_bg = if selected {
        gpui::rgba(0xA78BFA1A)
    } else {
        gpui::rgba(0x00000000)
    };
    let selected_border = if selected {
        design_tokens::primary()
    } else {
        gpui::rgba(0x00000000)
    };
    let glyph = type_glyph(&row.upload_type);
    let glyph_color = type_color(&row.upload_type);
    let meta = row.meta.clone();
    let show_meta = !matches!(row.upload_type, UploadType::ColorMatte | UploadType::Adjustment);
    let name = row.name.clone();

    let mut element = div()
        .id(SharedString::from(format!("asset-row-{}", row.id)))
        .w_full()
        .h(px(ROW_H))
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(ROW_PADDING_X))
        .border_l_2()
        .border_color(selected_border)
        .bg(selected_bg)
        .cursor_pointer()
        .hover(|s| s.bg(gpui::rgba(0xFFFFFF08)))
        .on_click(cx.listener(move |this: &mut T, event: &ClickEvent, _window, cx| {
            // React uses onClick for select and onDoubleClick for add.
            if event.click_count() == 2 {
                actions.add(this, id.clone(), cx);
            } else {
                actions.select(this, id.clone(), cx);
            }
        }))
        .child(
            div()
                .w(px(14.0))
                .flex_shrink_0()
                .text_size(px(14.0))
                .text_color(glyph_color)
                .child(glyph),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(11.0))
                .text_color(design_tokens::foreground())
                .child(name),
        );
    if show_meta {
        element = element.child(
            div()
                .w(px(META_W))
                .flex_shrink_0()
                .text_right()
                .text_size(px(10.0))
                .text_color(design_tokens::muted_dim())
                .child(meta),
        );
    }
    element
        .child(
            div()
                .id(SharedString::from(format!("asset-add-{}", row.id)))
                .w(px(16.0))
                .h(px(16.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .text_size(px(12.0))
                .text_color(design_tokens::foreground())
                .hover(|s| s.bg(gpui::rgba(0xFFFFFF15)))
                .child("+")
                .on_click(cx.listener(move |this: &mut T, _event: &ClickEvent, _window, cx| {
                    actions.add(this, add_id.clone(), cx);
                })),
        )
        .into_any_element()
}

/// One `AssetGridItem` card (`project-panel.tsx:518-572`).
fn render_grid_card<T: 'static, A: AssetActions<T> + Copy + 'static>(
    row: &AssetRowDto,
    selected: bool,
    cx: &mut Context<T>,
    actions: A,
) -> AnyElement {
    let id = row.id.clone();
    let add_id = row.id.clone();
    let border = if selected {
        design_tokens::primary()
    } else {
        design_tokens::border()
    };
    let glyph = type_glyph(&row.upload_type);
    let glyph_color = type_color(&row.upload_type);
    let name = row.name.clone();
    let thumbnail_bg = if matches!(row.upload_type, UploadType::ColorMatte) {
        gpui::rgba(0x00000000)
    } else {
        design_tokens::panel_muted()
    };

    div()
        .id(SharedString::from(format!("asset-card-{}", row.id)))
        .w(px(GRID_CARD_W))
        .h(px(GRID_CARD_H))
        .flex()
        .flex_col()
        .rounded(px(6.0))
        .overflow_hidden()
        .border_1()
        .border_color(border)
        .cursor_pointer()
        .on_click(cx.listener(move |this: &mut T, event: &ClickEvent, _window, cx| {
            if event.click_count() == 2 {
                actions.add(this, id.clone(), cx);
            } else {
                actions.select(this, id.clone(), cx);
            }
        }))
        .child(
            div()
                .flex_1()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(thumbnail_bg)
                .child(
                    div()
                        .text_size(px(32.0))
                        .text_color(glyph_color)
                        .child(glyph),
                ),
        )
        .child(
            div()
                .h(px(22.0))
                .w_full()
                .flex()
                .items_center()
                .px(px(6.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .bg(design_tokens::card())
                .text_size(px(10.0))
                .text_color(design_tokens::muted_foreground())
                .child(name),
        )
        .child(
            div()
                .id(SharedString::from(format!("asset-card-add-{}", row.id)))
                .absolute()
                .top(px(44.0))
                .left(px(69.0))
                .h(px(23.0))
                .px(px(8.0))
                .flex()
                .items_center()
                .rounded(px(4.0))
                .bg(design_tokens::primary())
                .text_size(px(10.0))
                .text_color(design_tokens::export_text())
                .child("+ Add")
                .on_click(cx.listener(move |this: &mut T, _event: &ClickEvent, _window, cx| {
                    actions.add(this, add_id.clone(), cx);
                })),
        )
        .into_any_element()
}

/// Group header plus its rows, rendered only when the group is non-empty.
pub fn render_group<T: 'static, A: AssetActions<T> + Copy + 'static>(
    label: &str,
    rows: &[AssetRowDto],
    view: usize,
    selected: Option<&str>,
    cx: &mut Context<T>,
    actions: A,
) -> AnyElement {
    let header = div()
        .w_full()
        .h(px(GROUP_HEADER_H))
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(ROW_PADDING_X))
        .text_size(px(10.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(design_tokens::muted_foreground())
        .child(format!("{} ({})", label.to_uppercase(), rows.len()));

    let mut body = if view == 0 {
        div().w_full().flex().flex_col()
    } else {
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .gap(px(8.0))
            .px(px(12.0))
            .pb(px(8.0))
    };
    for row in rows {
        let is_selected = selected == Some(row.id.as_str());
        body = if view == 0 {
            body.child(render_row(row, is_selected, cx, actions))
        } else {
            body.child(render_grid_card(row, is_selected, cx, actions))
        };
    }

    div()
        .w_full()
        .flex_shrink_0()
        .mb(px(4.0))
        .child(header)
        .child(body)
        .into_any_element()
}

pub fn render_no_match(search: &str) -> AnyElement {
    div()
        .w_full()
        .h(px(96.0))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.0))
        .text_color(design_tokens::muted_foreground())
        .child(format!("{NO_MATCH_PREFIX}{search}\""))
        .into_any_element()
}
