//! Program Monitor transport strip. Reads transport state exclusively from the
//! authoritative Store through EngineBridge; it owns no playback state.

use crate::bridge::BridgeEntity;
use crate::design_tokens;
use crate::ui::program_transport_model as transport_model;
use gpui::{
    div, px, relative, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window,
};
use octavius_core::commands::EditorCommand;

/// GPUI 0.2.2 exposes no element-bounds readback inside a click handler, so
/// the seek bar and volume bar are split into equal flex segments. 50 segments
/// give 2% seek resolution and 40 give 5-unit volume resolution across the
/// full visible width — no dead zone and no window-coordinate arithmetic.
const SEEK_SEGMENTS: usize = 50;
const VOLUME_SEGMENTS: usize = 40;

/// `MM:SS` display used by the Program Monitor strip (golden-era `fmtTime`).
fn short_time(ms: f64) -> String {
    let seconds = (ms / 1000.0).max(0.0) as u64;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

pub struct Transport {
    bridge: BridgeEntity,
    last_nonzero_volume: f64,
    zoom: u32,
}

impl Transport {
    pub fn new(bridge: BridgeEntity) -> Self {
        Self {
            bridge,
            last_nonzero_volume: 100.0,
            zoom: 100,
        }
    }

    /// Broadcast a clip-volume change to exactly the audible targets React
    /// resolves (`selectAudibleVolumeTargets`), never to the master fader.
    fn apply_volume(&mut self, value: f64, cx: &mut Context<Self>) {
        let project = self.bridge.read(cx).project_snapshot();
        let targets = transport_model::audible_targets(&project);
        let value = transport_model::clamp_volume(value);
        for id in targets {
            self.dispatch(octavius_core::commands::set_volume(&id, value), cx);
        }
    }

    fn dispatch(&mut self, command: EditorCommand, cx: &mut Context<Self>) {
        self.bridge.update(cx, |bridge, cx| {
            bridge.dispatch(command, cx);
        });
    }

    fn button(
        &self,
        id: &'static str,
        label: &'static str,
        cx: &mut Context<Self>,
        toggle: bool,
        width: f32,
        height: f32,
        primary: bool,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w(px(width))
            .h(px(height))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.0))
            .bg(if primary {
                design_tokens::input()
            } else {
                design_tokens::card()
            })
            .text_size(px(12.0))
            .text_color(if primary {
                design_tokens::primary()
            } else {
                design_tokens::muted_foreground()
            })
            .child(label)
            .on_click(cx.listener(move |this, _event, _window, cx| {
                let playing = this.bridge.read(cx).is_playing();
                let next = if toggle { !playing } else { playing };
                this.bridge.update(cx, |bridge, cx| {
                    bridge.set_playing(next, cx);
                });
            }))
    }

    fn step(
        &self,
        id: &'static str,
        label: &'static str,
        cx: &mut Context<Self>,
        direction: i32,
        fps: f64,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w(px(26.0))
            .h(px(26.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .text_size(px(12.0))
            .text_color(design_tokens::muted_foreground())
            .child(label)
            .on_click(cx.listener(move |this, _event, _window, cx| {
                let current = this.bridge.read(cx).playhead_ms();
                let target = transport_model::step_target_ms(current, direction, fps);
                this.bridge.update(cx, |bridge, cx| {
                    bridge.set_playhead(target, cx);
                });
            }))
    }
}

impl Render for Transport {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let project = self.bridge.read(cx).project_snapshot();
        let playhead = self.bridge.read(cx).playhead_ms();
        let playing = self.bridge.read(cx).is_playing();
        let total = transport_model::total_ms(&project);
        let fps = transport_model::safe_fps(&project);
        let targets = transport_model::audible_targets(&project);
        let volume = transport_model::volume_value(&project, &targets);
        self.last_nonzero_volume = transport_model::remembered_volume(volume, self.last_nonzero_volume);
        let progress = (playhead / total.max(1.0)).clamp(0.0, 1.0);

        div()
            .w_full()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(design_tokens::border())
            .bg(design_tokens::card())
            // Seek progress track — click maps the 120px fill span to a
            // normalised position, then to a frame-safe SetPlayhead command.
            .child(
                div()
                    .id("transport-seek")
                    .relative()
                    .w_full()
                    .h(px(2.0))
                    .bg(design_tokens::secondary())
                    .child(
                        div()
                            .absolute()
                            .left(px(0.0))
                            .top(px(0.0))
                            .h_full()
                            .w(relative(progress as f32))
                            .bg(design_tokens::primary()),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .children((0..SEEK_SEGMENTS).map(|index| {
                                let normalised = (index as f64 + 0.5) / SEEK_SEGMENTS as f64;
                                div()
                                    .flex_1()
                                    .id(SharedString::from(format!("seek-segment-{index}")))
                                    .cursor(gpui::CursorStyle::PointingHand)
                                    .on_click(cx.listener(move |this, _e, _window, cx| {
                                        let target = transport_model::seek_target_ms(normalised, total);
                                        this.bridge.update(cx, |bridge, cx| {
                                            bridge.set_playhead(target, cx);
                                        });
                                    }))
                            })),
                    ),
            )
            // Control row.
            .child(
                div()
                    .w_full()
                    .h(px(38.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(10.0))
                    .child(self.step("transport-prev", "◀", cx, -1, fps))
                    .child(self.button(
                        "transport-play",
                        if playing { "❚❚" } else { "▶" },
                        cx,
                        true,
                        30.0,
                        30.0,
                        true,
                    ))
                    .child(self.step("transport-next", "▶|", cx, 1, fps))
                    .child(div().w(px(1.0)).h(px(14.0)).bg(design_tokens::border()))
                    .child(
                        div()
                            .id("transport-mute")
                            .text_size(px(12.0))
                            .text_color(design_tokens::muted_foreground())
                            .child(if volume <= 0.0 { "◗" } else { "◖" })
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                let project = this.bridge.read(cx).project_snapshot();
                                let ids = transport_model::audible_targets(&project);
                                let current = transport_model::volume_value(&project, &ids);
                                let next = if current > 0.0 { 0.0 } else { this.last_nonzero_volume };
                                this.apply_volume(next, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("transport-volume")
                            .w(px(56.0))
                            .h(px(10.0))
                            .flex()
                            .items_center()
                            .bg(design_tokens::card())
                            .child(
                                div()
                                    .relative()
                                    .w(px(56.0))
                                    .h(px(2.0))
                                    .child(
                                        div().absolute().left(px(0.0)).top(px(0.0)).h_full()
                                            .w(relative((volume / 200.0) as f32))
                                            .bg(design_tokens::primary()),
                                    )
                                    .child(
                                        div().absolute().inset_0().flex()
                                            .children((0..VOLUME_SEGMENTS).map(|index| {
                                                let value = transport_model::volume_from_ratio(
                                                    (index as f64 + 0.5) / VOLUME_SEGMENTS as f64,
                                                );
                                                div().flex_1()
                                                    .id(SharedString::from(format!("volume-segment-{index}")))
                                                    .cursor(gpui::CursorStyle::PointingHand)
                                                    .on_click(cx.listener(move |this, _e, _window, cx| {
                                                        this.apply_volume(value, cx);
                                                        cx.notify();
                                                    }))
                                            })),
                                    ),
                            ),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(design_tokens::foreground())
                            .child(format!(
                                "{} / {}",
                                short_time(playhead),
                                short_time(total)
                            )),
                    )
                    .child(div().flex_1())
                    .child(div().text_size(px(12.0)).text_color(design_tokens::muted_foreground()).child("▦"))
                    .child(
                        div()
                            .id("transport-zoom")
                            .h(px(26.0))
                            .px(px(8.0))
                            .flex()
                            .items_center()
                            .rounded(px(7.0))
                            .bg(design_tokens::input())
                            .border_1()
                            .border_color(design_tokens::border())
                            .text_size(px(11.0))
                            .text_color(design_tokens::muted_foreground())
                            .child(format!("{}%", self.zoom))
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.zoom = if this.zoom >= 200 { 25 } else { this.zoom + 25 };
                                let zoom = this.zoom as f64 / 100.0;
                                this.dispatch(EditorCommand::SetZoom { zoom }, cx);
                                cx.notify();
                            })),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_time_formats_mm_ss() {
        assert_eq!(short_time(0.0), "00:00");
        assert_eq!(short_time(9_999.0), "00:09");
        assert_eq!(short_time(10_000.0), "00:10");
        assert_eq!(short_time(61_000.0), "01:01");
    }
}
