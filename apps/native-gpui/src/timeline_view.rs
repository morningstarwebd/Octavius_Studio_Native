//! Engine-backed timeline with live interaction. Track rows and playhead come
//! from the authoritative Store; clicks dispatch real `EditorCommand`s through
//! the bridge so behaviour is visible, not decorative.

use crate::bridge::BridgeEntity;
use crate::design_tokens;
use crate::geometry;
use crate::ui::panel_visibility::VisibilityEntity;
use gpui::{
    div, px, Context, CursorStyle, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window,
};
use octavius_core::commands::EditorCommand;
use octavius_core::model::ActiveTool;

/// Default zoom 0.1 → 10 px/sec (engine/time-scale.ts).
pub const PX_PER_SECOND: f32 = geometry::PX_PER_SECOND;
const TOTAL_MS: f64 = 10_000.0;
const DISPLAY_FPS: f64 = 30.0;
const TOOL_RAIL_WIDTH: f32 = 44.0;
const TRACK_HEIGHT: f32 = 36.0;
/// Number of 10-second groups rendered. Wide enough that the lane content
/// exceeds the viewport and the horizontal scroll container is exercised.
const RULER_GROUPS: usize = 20;
pub const TOOL_IDS: [&str; 8] = ["t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7"];
const BAR_IDS: [&str; 10] = ["b0", "b1", "b2", "b3", "b4", "b5", "b6", "b7", "b8", "b9"];
pub const TOOLS: [ActiveTool; 8] = [
    ActiveTool::Select,
    ActiveTool::TrackSelect,
    ActiveTool::RippleEdit,
    ActiveTool::Razor,
    ActiveTool::Pen,
    ActiveTool::Rectangle,
    ActiveTool::Hand,
    ActiveTool::Text,
];
pub const TOOL_GLYPHS: [&str; 8] = ["↖", "☰", "⇄", "✂", "✎", "□", "✋", "T"];
/// React inserts separators before the pen (4) and hand (6) tools.
pub const RAIL_SEPARATOR_BEFORE: [usize; 2] = [4, 6];

#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub x: f32,
    pub major: bool,
    pub label: String,
}

/// `HH:MM:SS:FF` exactly as `lib/format/time.ts formatTimecode`.
pub fn format_timecode(ms: f64, fps: u32) -> String {
    let floor_ms = ms.max(0.0).floor() as u64;
    let hours = floor_ms / 3_600_000;
    let minutes = (floor_ms / 60_000) % 60;
    let seconds = (floor_ms / 1_000) % 60;
    let total_frames = (floor_ms as f64 / 1000.0 * fps as f64).floor() as u64;
    let frames = total_frames % fps as u64;
    format!("{:02}:{:02}:{:02}:{:02}", hours, minutes, seconds, frames)
}

pub fn ruler_label(second: usize) -> String {
    format_timecode(second as f64 * 1000.0, DISPLAY_FPS as u32)
}

pub fn ticks(duration_ms: f64, px_per_second: f32) -> Vec<Tick> {
    let seconds = ((duration_ms / 1000.0).ceil() as usize).max(60);
    let mut result = Vec::new();
    for second in 0..=seconds {
        let major = second % 10 == 0;
        result.push(Tick {
            x: second as f32 * px_per_second,
            major,
            label: if major {
                ruler_label(second)
            } else {
                String::new()
            },
        });
    }
    result
}

pub fn playhead_x(playhead_ms: f64, px_per_second: f32) -> f32 {
    (playhead_ms as f32 / 1000.0 * px_per_second).max(0.0)
}

fn short_time(ms: f64) -> String {
    format_timecode(ms, DISPLAY_FPS as u32)
}

pub struct TimelineView {
    bridge: BridgeEntity,
    visibility: VisibilityEntity,
    active_tool: ActiveTool,
    zoom: u32,
}

impl TimelineView {
    pub fn new(bridge: BridgeEntity, visibility: VisibilityEntity) -> Self {
        Self {
            bridge,
            visibility,
            active_tool: ActiveTool::Select,
            zoom: 100,
        }
    }

    fn dispatch(&mut self, command: EditorCommand, cx: &mut Context<Self>) {
        self.bridge.update(cx, |bridge, cx| {
            bridge.dispatch(command, cx);
        });
    }

    /// Verification-only: open the floating panels for reproducible captures.
    pub fn apply_verify_state(&mut self, state: &str, cx: &mut Context<Self>) {
        self.visibility.update(cx, |visibility, cx| {
            match state {
                "scopes" => visibility.scopes_open = true,
                "keyframes" => visibility.keyframes_open = true,
                "both" => {
                    visibility.scopes_open = true;
                    visibility.keyframes_open = true;
                }
                _ => {}
            }
            cx.notify();
        });
    }

    fn seek(&mut self, ms: f64, cx: &mut Context<Self>) {
        self.dispatch(EditorCommand::SetPlayhead { timeMs: ms.max(0.0) }, cx);
    }

    fn selected_clip_ids(&self, cx: &Context<Self>) -> Vec<String> {
        self.bridge.read(cx).project_snapshot().ui.selection.clone()
    }

    fn delete_selection(&mut self, cx: &mut Context<Self>) {
        let selection = self.selected_clip_ids(cx);
        let project = self.bridge.read(cx).project_snapshot();
        for command in crate::ui::timeline_transitions::delete_commands(&project, &selection) { self.dispatch(command, cx); }
    }

    fn split_selection(&mut self, playhead_ms: f64, cx: &mut Context<Self>) {
        use crate::ui::timeline_edit_model::{edit_command, TimelineEditAction};
        let selection = self.selected_clip_ids(cx);
        if let Some(command) = edit_command(TimelineEditAction::Split, &selection, playhead_ms) {
            self.dispatch(command, cx);
        }
    }

    fn clone_selection(&mut self, cx: &mut Context<Self>) {
        use crate::ui::timeline_edit_model::{edit_command, TimelineEditAction};
        let selection = self.selected_clip_ids(cx);
        if let Some(command) = edit_command(TimelineEditAction::Clone, &selection, 0.0) {
            self.dispatch(command, cx);
        }
    }

    fn tool_button(
        &self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let glyph = TOOL_GLYPHS[index];
        let tool = TOOLS[index];
        let active = self.active_tool == tool;
        div()
            .id(SharedString::from(format!("tool-{}", TOOL_IDS[index])))
            .w(px(32.0))
            .h(px(32.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .bg(if active {
                gpui::rgba(0x292932FF)
            } else {
                gpui::rgba(0x00000000)
            })
            .border_1()
            .border_color(if active {
                gpui::rgba(0xA78BFA66)
            } else {
                gpui::rgba(0x00000000)
            })
            .text_size(px(14.0))
            .text_color(if active {
                design_tokens::foreground()
            } else {
                gpui::rgba(0x9A9AA3FF)
            })
            .hover(|s| s.bg(gpui::rgba(0xFFFFFF0A)).text_color(design_tokens::foreground()))
            .child(glyph)
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.active_tool = tool;
                this.dispatch(EditorCommand::SetTool { tool }, cx);
                cx.notify();
            }))
    }

    /// Selection-driven toolbar button. The command is built at click time
    /// from authoritative engine state, never from empty placeholder ids.
    fn bar_button_action(
        &self,
        index: usize,
        glyph: &'static str,
        primary: bool,
        action: impl Fn(&mut Self, &mut Context<Self>) + Copy + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(SharedString::from(format!("bar-{}", BAR_IDS[index])))
            .w(px(28.0))
            .h(px(28.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .bg(if primary {
                design_tokens::primary()
            } else {
                design_tokens::input()
            })
            .border_1()
            .border_color(design_tokens::border())
            .text_size(px(12.0))
            .text_color(if primary {
                design_tokens::background()
            } else {
                design_tokens::muted_foreground()
            })
            .child(glyph)
            .on_click(cx.listener(move |this, _event, _window, cx| action(this, cx)))
    }

    fn bar_button(
        &self,
        index: usize,
        glyph: &'static str,
        _label: &'static str,
        primary: bool,
        command: EditorCommand,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(SharedString::from(format!("bar-{}", BAR_IDS[index])))
            .w(px(28.0))
            .h(px(28.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .bg(if primary {
                design_tokens::primary()
            } else {
                design_tokens::input()
            })
            .border_1()
            .border_color(design_tokens::border())
            .text_size(px(12.0))
            .text_color(if primary {
                design_tokens::background()
            } else {
                design_tokens::muted_foreground()
            })
            .child(glyph)
            .on_click(cx.listener(move |this, _event, _window, cx| {
                this.dispatch(command.clone(), cx);
            }))
    }

    fn header(&self, playhead_ms: f64, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = (playhead_ms / 1000.0 * DISPLAY_FPS).round() as u64;
        div()
            .w_full()
            .h(px(geometry::TIMELINE_HEADER_HEIGHT))
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(8.0))
            .border_b_1()
            .border_color(design_tokens::border())
            .child(self.bar_button(0, "⊗", "Clear", false, EditorCommand::ClearAll, cx))
            .child(self.bar_button_action(1, "🗑", false, |this, cx| this.delete_selection(cx), cx))
            .child(self.bar_button_action(2, "✂", false, move |this, cx| this.split_selection(playhead_ms, cx), cx))
            .child(self.bar_button_action(3, "⧉", false, |this, cx| this.clone_selection(cx), cx))
            .child(self.bar_button(4, "CC", "Generate Captions", false, EditorCommand::SetSelection { clipIds: Vec::new() }, cx))
            .child(div().w(px(8.0)))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .child(
                        div().id("bar-prev").text_size(px(11.0))
                            .text_color(design_tokens::muted_foreground()).child("<")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                let now = this.bridge.read(cx).playhead_ms();
                                this.seek(now - 1000.0 / DISPLAY_FPS, cx);
                            })),
                    )
                    .child(
                        div().id("bar-play").text_size(px(13.0))
                            .text_color(design_tokens::foreground()).child("▶")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                let playing = this.bridge.read(cx).is_playing();
                                this.dispatch(EditorCommand::SetPlaying { playing: !playing }, cx);
                            })),
                    )
                    .child(
                        div().id("bar-next").text_size(px(11.0))
                            .text_color(design_tokens::muted_foreground()).child(">")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                let now = this.bridge.read(cx).playhead_ms();
                                this.seek(now + 1000.0 / DISPLAY_FPS, cx);
                            })),
                    )
                    .child(
                        div().id("bar-in").text_size(px(11.0))
                            .text_color(design_tokens::muted_foreground()).child("[")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                let now = this.bridge.read(cx).playhead_ms();
                                this.dispatch(EditorCommand::SetMarkIn { timeMs: Some(now) }, cx);
                            })),
                    )
                    .child(
                        div().id("bar-out").text_size(px(11.0))
                            .text_color(design_tokens::muted_foreground()).child("]")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                let now = this.bridge.read(cx).playhead_ms();
                                this.dispatch(EditorCommand::SetMarkOut { timeMs: Some(now) }, cx);
                            })),
                    ),
            )
            .child(
                div().flex_1().flex().items_center().justify_center()
                    .text_size(px(11.0)).font_weight(FontWeight::MEDIUM)
                    .text_color(design_tokens::foreground())
                    .child(format!("{} | {} | Frame {}", short_time(playhead_ms), short_time(TOTAL_MS), frame)),
            )
            .child(
                div().flex_1().flex().items_center().justify_end().gap(px(6.0))
                    .child(
                        div().id("bar-zoom").text_size(px(12.0))
                            .text_color(design_tokens::muted_foreground()).child("⌕")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.zoom = if this.zoom >= 200 { 25 } else { this.zoom + 25 };
                                let zoom = this.zoom;
                                this.dispatch(EditorCommand::SetZoom { zoom: zoom as f64 / 100.0 }, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        div().w(px(56.0)).h(px(2.0)).bg(design_tokens::secondary())
                            .child(div().w(px((56.0 * self.zoom as f32 / 200.0).min(56.0))).h_full().bg(design_tokens::primary())),
                    ),
            )
    }

    /// 24px quick bar: snap (Magnet) then marker (Bookmark), matching
    /// timeline-header-toolbar.tsx. Scopes/Keyframe toggles live elsewhere.
    fn secondary_bar(&self, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .h(px(geometry::TIMELINE_QUICK_BAR_HEIGHT))
            .flex()
            .items_center()
            .gap(px(4.0))
            .px(px(4.0))
            .bg(design_tokens::panel_muted())
            .border_b_1()
            .border_color(design_tokens::border())
            .child(
                div()
                    .id("quick-snap")
                    .p(px(4.0))
                    .text_size(px(14.0))
                    .text_color(design_tokens::primary())
                    .child("⊞"),
            )
            .child(
                div()
                    .id("quick-marker")
                    .p(px(4.0))
                    .text_size(px(14.0))
                    .text_color(design_tokens::muted_dim())
                    .child("⚑"),
            )
    }

    fn tool_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rail = div()
            .w(px(TOOL_RAIL_WIDTH))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.0))
            .py(px(4.0))
            .bg(design_tokens::panel_muted())
            .border_r_1()
            .border_color(design_tokens::border());
        for index in 0..TOOLS.len() {
            if RAIL_SEPARATOR_BEFORE.contains(&index) {
                rail = rail.child(div().w(px(20.0)).h(px(1.0)).bg(design_tokens::border()));
            }
            rail = rail.child(self.tool_button(index, cx));
        }
        rail
    }

    /// Blank ruler corner that sits above the fixed track-label column.
    fn ruler_corner(&self) -> impl IntoElement {
        div()
            .h(px(geometry::RULER_HEIGHT))
            .w(px(geometry::TRACK_LABEL_WIDTH))
            .flex_shrink_0()
            .border_b_1()
            .border_color(design_tokens::border())
            .bg(design_tokens::panel_muted())
    }

    /// Ruler ticks only. The label column and playhead are rendered outside
    /// this element so the ticks scroll horizontally while labels stay pinned.
    fn ruler_ticks(&self, pps: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let mut ruler = div()
            .h(px(geometry::RULER_HEIGHT))
            .w_full()
            .flex()
            .bg(design_tokens::stage())
            .border_b_1()
            .border_color(design_tokens::border());
        for group in 0..RULER_GROUPS {
            let mut cell = div()
                .id(SharedString::from(format!("ruler-{}", group)))
                .w(px(pps * 10.0))
                .h_full()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    this.seek((group * 10) as f64 * 1000.0, cx);
                }));
            cell = cell.child(
                div().h(px(12.0)).pl(px(2.0)).text_size(px(9.0))
                    .text_color(design_tokens::muted_foreground())
                    .child(ruler_label(group * 10)),
            );
            let mut marks = div().w_full().flex();
            for second in 0..10 {
                let major = second == 0;
                marks = marks.child(
                    div().w(px(pps)).h(px(if major { 10.0 } else { 6.0 }))
                        .flex().items_start()
                        .child(div().w(px(if major { 1.0 } else { 0.5 }))
                            .h(px(if major { 9.0 } else { 4.0 }))
                            .bg(design_tokens::muted_dim())),
                );
            }
            ruler = ruler.child(cell.child(marks));
        }
        ruler
    }

    /// Fixed track-label cell, rendered in the pinned column outside the
    /// horizontal scroll region.
    fn track_label(&self, name: String, audio: bool) -> impl IntoElement {
        div()
            .h(px(TRACK_HEIGHT))
            .w(px(geometry::TRACK_LABEL_WIDTH))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .px(px(8.0))
            .border_r_1()
            .border_b_1()
            .border_color(design_tokens::border())
            .bg(design_tokens::panel_muted())
            .child(
                div().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD)
                    .text_color(design_tokens::foreground()).child(name),
            )
            .child(
                div().flex().items_center().gap(px(6.0)).text_size(px(10.0))
                    .text_color(design_tokens::muted_dim())
                    .child(if audio { "♪" } else { "◉" })
                    .child("▢")
                    .child(if audio { "M" } else { "" }),
            )
    }

    /// Lane background and clips that live inside the horizontal scroll region.
    fn track_lane(
        &self,
        track: &octavius_core::model::Track,
        project: &octavius_core::model::Project,
        pps: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut lane = div()
            .relative()
            .h(px(TRACK_HEIGHT))
            .w_full()
            .flex_shrink_0()
            .border_b_1()
            .border_color(design_tokens::border());

        let (bg_color, border_color) = match track.group {
            octavius_core::model::TrackGroup::Video => (
                gpui::rgba(0x4D52D940), // video rgba(77,82,217,0.25)
                gpui::rgba(0x4D52D999),
            ),
            octavius_core::model::TrackGroup::Audio => (
                gpui::rgba(0x54E3A840), // audio rgba(84,227,168,0.25)
                gpui::rgba(0x54E3A899),
            ),
            octavius_core::model::TrackGroup::Text => (
                gpui::rgba(0x7C5CFF40), // text rgba(124,92,255,0.25)
                gpui::rgba(0x7C5CFF99),
            ),
            octavius_core::model::TrackGroup::Subtitle => (
                gpui::rgba(0xA3A3A340), // subtitle rgba(163,163,163,0.25)
                gpui::rgba(0xA3A3A399),
            ),
        };

        for clip_id in &track.clip_ids {
            if let Some(clip) = project.clips.get(clip_id) {
                let start_x = (clip.display.from / 1000.0) as f32 * pps;
                let clip_w = (((clip.display.to - clip.display.from) / 1000.0) as f32 * pps).max(14.0);
                let is_selected = project.ui.selection.contains(&clip.id);
                let id_for_click = clip.id.clone();
                let clip_name = if clip.name.is_empty() {
                    SharedString::from(format!("{:?}", clip.clip_type))
                } else {
                    SharedString::from(clip.name.clone())
                };

                lane = lane.child(
                    div()
                        .id(SharedString::from(format!("clip-{}", clip.id)))
                        .absolute()
                        .left(px(start_x))
                        .top(px(2.0))
                        .w(px(clip_w))
                        .h(px(TRACK_HEIGHT - 4.0))
                        .rounded(px(4.0))
                        .bg(if is_selected {
                            gpui::rgba(0x7C5CFF66)
                        } else {
                            bg_color
                        })
                        .border_1()
                        .border_color(if is_selected {
                            gpui::rgba(0xA78BFAFF)
                        } else {
                            border_color
                        })
                        .px(px(6.0))
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .cursor(CursorStyle::PointingHand)
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            this.dispatch(
                                EditorCommand::SetSelection {
                                    clipIds: vec![id_for_click.clone()],
                                },
                                cx,
                            );
                        }))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(design_tokens::foreground())
                                .overflow_hidden()
                                .child(clip_name),
                        )
                        // Left trim handle (higher z-order on hover, cursor-ew-resize)
                        .child(
                            div()
                                .absolute()
                                .left(px(0.0))
                                .top(px(0.0))
                                .w(px(6.0))
                                .h_full()
                                .cursor(CursorStyle::ResizeLeftRight)
                                .hover(|s| s.bg(gpui::rgba(0xFBBF24B2))),
                        )
                        // Right trim handle (higher z-order on hover, cursor-ew-resize)
                        .child(
                            div()
                                .absolute()
                                .right(px(0.0))
                                .top(px(0.0))
                                .w(px(6.0))
                                .h_full()
                                .cursor(CursorStyle::ResizeLeftRight)
                                .hover(|s| s.bg(gpui::rgba(0xFBBF24B2))),
                        ),
                );
            }
        }

        lane.children(crate::ui::timeline_transitions::render_chips(
            project, &track.id, pps, TRACK_HEIGHT, &self.bridge, cx,
        ))
    }

}

impl Render for TimelineView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let project = self.bridge.read(cx).project_snapshot();
        let playhead_ms = self.bridge.read(cx).playhead_ms();

        // Zoom scales the pixels-per-second so the zoom button has a real
        // visual effect and can widen the content past the viewport.
        let pps = PX_PER_SECOND * (self.zoom as f32 / 100.0);
        let playhead = playhead_x(playhead_ms, pps);
        let content_width = RULER_GROUPS as f32 * pps * 10.0;
        let content_height = geometry::RULER_HEIGHT + project.tracks.len() as f32 * TRACK_HEIGHT;

        let mut tracks: Vec<_> = project.tracks.values().collect();
        tracks.sort_by_key(|track| track.order);

        // Fixed column: ruler corner + track labels. It never scrolls.
        let mut label_col = div()
            .w(px(geometry::TRACK_LABEL_WIDTH))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(design_tokens::border())
            .child(self.ruler_corner());
        for track in &tracks {
            let audio = matches!(track.track_type, octavius_core::model::TrackType::Audio);
            label_col = label_col.child(self.track_label(track.name.clone(), audio));
        }

        // Scrollable content: ruler ticks + lanes share one horizontal scroll
        // state, so they always stay aligned. The playhead is an overlay.
        let mut content = div()
            .relative()
            .w(px(content_width))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(self.ruler_ticks(pps, cx));
        for track in &tracks {
            content = content.child(self.track_lane(track, &project, pps, cx));
        }
        // Playhead: 14px root translated -6px, 1px line, 12x10 triangle head.
        let playhead_left = (playhead - geometry::PLAYHEAD_WIDTH / 2.0).max(0.0);
        content = content.child(
            div()
                .absolute()
                .left(px(playhead_left))
                .top(px(0.0))
                .w(px(geometry::PLAYHEAD_WIDTH))
                .h(px(content_height))
                .child(
                    div()
                        .absolute()
                        .left(px(geometry::PLAYHEAD_WIDTH / 2.0))
                        .top(px(0.0))
                        .w(px(1.0))
                        .h(px(content_height))
                        .bg(design_tokens::playhead()),
                )
                .child(
                    div()
                        .absolute()
                        .left(px((geometry::PLAYHEAD_WIDTH - geometry::PLAYHEAD_DIAMOND_W) / 2.0))
                        .top(px(0.0))
                        .w(px(geometry::PLAYHEAD_DIAMOND_W))
                        .h(px(geometry::PLAYHEAD_DIAMOND_H))
                        .text_size(px(10.0))
                        .text_color(design_tokens::playhead())
                        .child("▼"),
                ),
        );

        let lane_scroll = div()
            .flex_1()
            .min_h(px(0.0))
            .h_full()
            .id("timeline-hscroll")
            .overflow_x_scroll()
            .overflow_y_hidden()
            .child(content);

        let root = div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(design_tokens::panel_muted())
            .child(self.header(playhead_ms, cx))
            .child(self.secondary_bar(cx))
            .child(
                div().flex_1().min_h(px(0.0)).flex().overflow_hidden()
                    .child(self.tool_rail(cx))
                    .child(label_col)
                    .child(lane_scroll),
            );
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_ten_seconds_apart() {
        let list = ticks(60_000.0, PX_PER_SECOND);
        assert_eq!(list.len(), 61);
        assert!(list[0].major);
        assert!(!list[1].major);
        assert_eq!(list[10].label, "00:00:10:00");
        assert_eq!(list[60].label, "00:01:00:00");
    }

    #[test]
    fn playhead_tracks_time() {
        assert_eq!(playhead_x(0.0, PX_PER_SECOND), 0.0);
        assert_eq!(playhead_x(1000.0, 10.0), 10.0);
        assert_eq!(playhead_x(-10.0, 10.0), 0.0);
    }

    #[test]
    fn ruler_labels_are_hh_mm_ss_ff() {
        assert_eq!(ruler_label(0), "00:00:00:00");
        assert_eq!(ruler_label(10), "00:00:10:00");
        assert_eq!(ruler_label(60), "00:01:00:00");
        assert_eq!(short_time(61_000.0), "00:01:01:00");
    }

    #[test]
    fn every_tool_has_a_stable_id_and_glyph() {
        assert_eq!(TOOLS.len(), TOOL_GLYPHS.len());
        assert_eq!(TOOL_IDS.len(), TOOLS.len());
        assert_eq!(TOOL_RAIL_WIDTH, 44.0);
        assert_eq!(
            TOOLS,
            [
                ActiveTool::Select,
                ActiveTool::TrackSelect,
                ActiveTool::RippleEdit,
                ActiveTool::Razor,
                ActiveTool::Pen,
                ActiveTool::Rectangle,
                ActiveTool::Hand,
                ActiveTool::Text,
            ]
        );
    }
}
