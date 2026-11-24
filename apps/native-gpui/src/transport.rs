//! Program Monitor transport strip. Reads transport state exclusively from the
//! authoritative Store through EngineBridge; it owns no playback state.

use crate::bridge::BridgeEntity;
use crate::design_tokens;
use gpui::{
    div, px, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window,
};
use octavius_core::commands::EditorCommand;

/// Reference frame rate used for display until the project timebase is exposed
/// through the bridge (the store stores time in ms, not rational frames).
const DISPLAY_FPS: f64 = 30.0;
/// Total monitor duration shown in the transport (matches the React empty project).
const TOTAL_MS: f64 = 10_000.0;

/// `MM:SS` display used by the Program Monitor strip (golden-era `fmtTime`).
fn short_time(ms: f64) -> String {
    let seconds = (ms / 1000.0).max(0.0) as u64;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

pub struct Transport {
    bridge: BridgeEntity,
    volume: u32,
    zoom: u32,
}

impl Transport {
    pub fn new(bridge: BridgeEntity) -> Self {
        Self {
            bridge,
            volume: 80,
            zoom: 100,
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
        delta_ms: f64,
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
                this.bridge.update(cx, |bridge, cx| {
                    bridge.set_playhead((current + delta_ms).max(0.0), cx);
                });
            }))
    }
}

impl Render for Transport {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (playhead, playing) = {
            let bridge = self.bridge.read(cx);
            (bridge.playhead_ms(), bridge.is_playing())
        };
        let progress = (playhead / TOTAL_MS).clamp(0.0, 1.0);

        div()
            .w_full()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(design_tokens::border())
            .bg(design_tokens::card())
            // Seek progress track.
            .child(
                div()
                    .w_full()
                    .h(px(2.0))
                    .bg(design_tokens::secondary())
                    .child(
                        div()
                            .h_full()
                            .w(px((120.0 * progress) as f32))
                            .bg(design_tokens::primary()),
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
                    .child(self.step("transport-prev", "◀", cx, -1000.0 / DISPLAY_FPS))
                    .child(self.button(
                        "transport-play",
                        if playing { "❚❚" } else { "▶" },
                        cx,
                        true,
                        30.0,
                        30.0,
                        true,
                    ))
                    .child(self.step("transport-next", "▶|", cx, 1000.0 / DISPLAY_FPS))
                    .child(div().w(px(1.0)).h(px(14.0)).bg(design_tokens::border()))
                    .child(div().text_size(px(12.0)).text_color(design_tokens::muted_foreground()).child("◖"))
                    .child(
                        div()
                            .id("transport-volume")
                            .w(px(56.0))
                            .h(px(10.0))
                            .flex()
                            .items_center()
                            .bg(design_tokens::card())
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.volume = if this.volume >= 200 { 0 } else { this.volume + 20 };
                                let volume = this.volume as f64 / 100.0;
                                this.dispatch(EditorCommand::SetProjectMasterVolume { volume }, cx);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w(px(56.0 * self.volume as f32 / 200.0))
                                    .h(px(2.0))
                                    .bg(design_tokens::primary()),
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
                                short_time(TOTAL_MS)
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
