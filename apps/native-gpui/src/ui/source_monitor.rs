//! Source monitor render + actions. The empty-state chrome is the pre-P07
//! `ui/panels.rs::source` tree verbatim (built-export appearance truth); a
//! loaded source supplies real frame-derived timecodes and insert actions.

use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px};

use crate::bridge::BridgeEntity;
use crate::design_tokens;
use crate::ui::panels::InteractivePanel;
use crate::ui::source_monitor_model as model;
use crate::ui::source_monitor_model::{InsertKind, SourceMonitorDto};
use octavius_core::commands::EditorCommand;

pub const MEDIA_MIN_H: f32 = 120.0;
pub const SCRUBBER_H: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceAction {
    MarkIn,
    MarkOut,
    PrevFrame,
    TogglePlay,
    NextFrame,
    Insert(InsertKind),
    ToggleMute,
}

fn dispatch<T: 'static>(bridge: &BridgeEntity, command: EditorCommand, cx: &mut Context<T>) {
    bridge.update(cx, |bridge, cx| {
        bridge.dispatch(command, cx);
    });
}

/// All Source actions are rebuilt from engine truth at event time.
pub fn apply_source_action<T: 'static>(
    panel: &mut InteractivePanel,
    action: SourceAction,
    cx: &mut Context<T>,
) {
    let snapshot = panel.bridge.read(cx).project_snapshot();
    let playhead = panel.bridge.read(cx).playhead_ms();
    let playing = panel.bridge.read(cx).is_playing();
    // Same clip-id gate as the renderer: marks from a previously selected clip
    // must not be resurrected by an event on the new source.
    let selected = if snapshot.ui.selection.len() == 1 {
        snapshot.ui.selection[0].as_str()
    } else {
        ""
    };
    let marks_match = panel.source_marks_clip.as_deref() == Some(selected) && !selected.is_empty();
    let dto = model::from_project(
        &snapshot,
        if marks_match { panel.source_mark_in } else { None },
        if marks_match { panel.source_mark_out } else { None },
    );
    match action {
        // React keeps Source marks in component-local media time. Dispatching
        // global timeline marks leaked source state into the whole project.
        SourceAction::MarkIn => {
            if let Some(source) = &dto {
                if !marks_match {
                    panel.source_mark_out = None;
                }
                panel.source_mark_in = Some(source.current_ms);
                panel.source_marks_clip = Some(source.clip_id.clone());
            }
        }
        SourceAction::MarkOut => {
            if let Some(source) = &dto {
                if !marks_match {
                    panel.source_mark_in = None;
                }
                panel.source_mark_out = Some(source.current_ms);
                panel.source_marks_clip = Some(source.clip_id.clone());
            }
        }
        SourceAction::PrevFrame => {
            let step = dto.as_ref().map(SourceMonitorDto::frame_step_ms).unwrap_or(1000.0 / model::DEFAULT_FPS);
            dispatch(&panel.bridge, EditorCommand::SetPlayhead { timeMs: (playhead - step).max(0.0) }, cx)
        }
        SourceAction::NextFrame => {
            let step = dto.as_ref().map(SourceMonitorDto::frame_step_ms).unwrap_or(1000.0 / model::DEFAULT_FPS);
            dispatch(&panel.bridge, EditorCommand::SetPlayhead { timeMs: playhead + step }, cx)
        }
        SourceAction::TogglePlay => dispatch(&panel.bridge, EditorCommand::SetPlaying { playing: !playing }, cx),
        SourceAction::Insert(kind) => {
            let Some(source) = dto else {
                panel.source_notice = Some(model::Notice {
                    tone: model::Tone::Error,
                    message: model::EMPTY_HINT.to_string(),
                });
                cx.notify();
                return;
            };
            match source.drop_intent(kind) {
                Ok(intent) => {
                    let outcome = panel.bridge.update(cx, |bridge, cx| bridge.drop_media(intent, cx));
                    panel.source_notice = if outcome.success { None } else { Some(model::failure_notice(&outcome)) };
                }
                Err(notice) => panel.source_notice = Some(notice),
            }
        }
        SourceAction::ToggleMute => {
            // React only mutes the source media element. Never touch the
            // project master volume: that would silently overwrite a user's
            // global setting (audit finding P07-M3).
            panel.source_muted = !panel.source_muted;
        }
    }
    cx.notify();
}

/// Mirrors `InteractivePanel::action_sized` (panels.rs:478-502) so the empty
/// state renders identically; the click is bound only when enabled.
fn transport_button<T: 'static>(
    id: &'static str,
    glyph: &'static str,
    size: f32,
    enabled: bool,
    cx: &mut Context<T>,
    action: SourceAction,
    on_action: impl Fn(&mut T, SourceAction, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let mut element = div()
        .id(SharedString::from(id))
        .w(px(size))
        .h(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.0))
        .text_size(px(12.0))
        .text_color(design_tokens::muted_foreground())
        .hover(|s| s.bg(gpui::rgba(0xFFFFFF15)).text_color(gpui::rgba(0xFFFFFFFF)))
        .child(glyph);
    if enabled {
        element = element.on_click(cx.listener(move |this, _event, _window, cx| on_action(this, action, cx)));
    }
    element.into_any_element()
}

/// Render the whole Source panel. The pre-P07 empty-state geometry, colours and
/// glyph set are preserved; only the bound data and actions are new.
#[allow(clippy::too_many_arguments)]
pub fn render_source_panel<T: 'static>(
    dto: Option<&SourceMonitorDto>,
    notice: Option<&model::Notice>,
    source_muted: bool,
    _playhead_ms: f64,
    playing: bool,
    cx: &mut Context<T>,
    on_action: impl Fn(&mut T, SourceAction, &mut Context<T>) + Copy + 'static,
) -> AnyElement {
    let header_title = dto.map(SourceMonitorDto::title).unwrap_or_else(|| model::TITLE_EMPTY.to_string());
    let (in_code, current_code, out_code) = dto
        .map(SourceMonitorDto::timecodes)
        .unwrap_or_else(|| (model::TIMECODE_EMPTY.to_string(), model::TIMECODE_EMPTY.to_string(), model::TIMECODE_EMPTY.to_string()));
    let frame_count = dto.map(SourceMonitorDto::frame_count).unwrap_or_else(|| model::FRAME_EMPTY.to_string());
    let total_frames = dto
        .map(SourceMonitorDto::total_frames)
        .map(|frames| frames.to_string())
        .unwrap_or_else(|| "--".to_string());
    let has_source = dto.is_some();
    let audio_ok = dto.map(|source| source.can_insert(InsertKind::Audio)).unwrap_or(false);
    let video_ok = dto.map(|source| source.can_insert(InsertKind::Video)).unwrap_or(false);
    let playhead_ratio = dto
        .map(|source| {
            let span = (source.source_out_ms - source.source_in_ms).max(1.0);
            ((source.current_ms - source.source_in_ms) / span).clamp(0.0, 1.0)
        })
        .unwrap_or(0.0);
    let side_color = if has_source { design_tokens::primary() } else { design_tokens::muted_dim() };
    let center_color = if has_source { design_tokens::foreground() } else { design_tokens::muted_dim() };
    let notice_text_color = match notice.map(|entry| entry.tone) {
        Some(model::Tone::Error) => design_tokens::destructive(),
        Some(model::Tone::Info) => design_tokens::primary(),
        None => design_tokens::muted_dim(),
    };

    let mut body = div()
        .size_full().min_h(px(0.0)).flex().flex_col().overflow_hidden()
        .child(
            div().h(px(24.0)).w_full().flex().items_center().gap(px(4.0)).px(px(6.0))
                .bg(design_tokens::muted()).border_b_1().border_color(design_tokens::border()).text_size(px(11.0))
                .child(div().px(px(4.0)).font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(design_tokens::foreground()).child(header_title)),
        )
        .child(
            div().flex_1().min_h(px(MEDIA_MIN_H)).w_full().flex().flex_col()
                .items_center().justify_center().gap(px(8.0)).px(px(12.0)).py(px(12.0))
                .bg(design_tokens::stage()).text_color(design_tokens::muted_dim())
                .child(div().text_size(px(32.0)).child("▤"))
                .child(div().text_size(px(10.0)).child(model::EMPTY_HINT)),
        );
    if let Some(entry) = notice {
        body = body.child(
            div().id("source-notice").w_full().px(px(12.0)).py(px(4.0))
                .border_t_1().border_color(design_tokens::border()).text_size(px(9.0))
                .text_color(notice_text_color).child(entry.message.clone()),
        );
    }
    body = body
        .child(
            div().w_full().px(px(12.0)).py(px(6.0)).border_t_1().border_color(design_tokens::border())
                .child(
                    div().w_full().flex().items_center().justify_between().mb(px(4.0)).gap(px(8.0))
                        .child(div().flex_1().text_size(px(10.0)).text_color(side_color).child(in_code))
                        .child(div().text_size(px(16.0)).font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(center_color).child(current_code))
                        .child(div().flex_1().text_right().text_size(px(10.0)).text_color(side_color).child(out_code)),
                )
                .child(
                    div().mt(px(4.0)).h(px(SCRUBBER_H)).w_full().flex().items_center()
                        .rounded_full().bg(design_tokens::popover()).border_1().border_color(design_tokens::border())
                        .child(
                            // The pre-P07 chrome placed a 2px primary marker at x=1.
                            div().ml(px(if has_source { (1.0 + playhead_ratio * 300.0) as f32 } else { 1.0 }))
                                .w(px(2.0)).h(px(12.0)).bg(design_tokens::primary()).rounded_full(),
                        ),
                )
                .child(
                    div().mt(px(2.0)).w_full().flex().justify_between().text_size(px(9.0))
                        .text_color(design_tokens::muted_dim())
                        .child("0").child(frame_count).child(total_frames),
                ),
        )
        .child(
            div().w_full().flex().items_center().justify_center().gap(px(4.0))
                .px(px(8.0)).py(px(6.0)).border_t_1().border_color(design_tokens::border())
                .child(transport_button("src-in", "[", 28.0, has_source, cx, SourceAction::MarkIn, on_action))
                .child(transport_button("src-prev", "◀", 28.0, has_source, cx, SourceAction::PrevFrame, on_action))
                .child(transport_button("src-play", if playing { "❚❚" } else { "▶" }, 28.0, has_source, cx, SourceAction::TogglePlay, on_action))
                .child(transport_button("src-next", "▶|", 28.0, has_source, cx, SourceAction::NextFrame, on_action))
                .child(transport_button("src-out", "]", 28.0, has_source, cx, SourceAction::MarkOut, on_action))
                .child(div().w(px(1.0)).h(px(14.0)).bg(design_tokens::border()))
                .child(transport_button("src-audio", "♪", 24.0, audio_ok, cx, SourceAction::Insert(InsertKind::Audio), on_action))
                .child(transport_button("src-video", "▣", 24.0, video_ok, cx, SourceAction::Insert(InsertKind::Video), on_action))
                .child(div().w(px(1.0)).h(px(14.0)).bg(design_tokens::border()))
                .child(transport_button("src-mute", if source_muted { "◗" } else { "◖" }, 24.0, has_source, cx, SourceAction::ToggleMute, on_action)),
        );
    body.into_any_element()
}
