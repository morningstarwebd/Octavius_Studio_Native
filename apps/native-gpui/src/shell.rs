//! Phase 1 application shell: navbar, four workspace panes, panel visibility.
//! Presentation only — no engine state, no commands, no video surface yet.

use crate::bridge::EngineBridge;
use crate::design_tokens;
use crate::geometry;
use crate::timeline_view::TimelineView;
use crate::transport::Transport;
use crate::video_surface::VideoSurface;
use crate::ui::menu_rails::MenuRails;
use crate::ui::navbar::Navbar;
use crate::ui::panel_visibility::{PanelKey, PanelVisibility, VisibilityEntity};
use crate::ui::panels::{InteractivePanel, PanelKind};
use gpui::{
    div, px, AnyElement, App, AppContext, Context, CursorStyle, DispatchPhase, Entity, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Point, Render, SharedString, StatefulInteractiveElement, Styled, Window,
};

/// Panels that participate in double-click expansion (mirrors the React
/// `FLOATING_PANEL_IDS` + non-floating fullscreen behaviour).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelId {
    Source,
    Media,
    Preview,
    Transition,
    Timeline,
    EffectControls,
}

impl PanelId {
    fn label(self) -> &'static str {
        match self {
            Self::Source => "Source Monitor",
            Self::Media => "Project Panel",
            Self::Preview => "Program Monitor",
            Self::Transition => "Transitions",
            Self::Timeline => "Timeline",
            Self::EffectControls => "Effect Controls",
        }
    }
}

/// Mutable split ratios, seeded from the pinned geometry constants. Ratios are
/// percentages; `split_px` normalises them, so keeping each pair's sum stable
/// is enough to make a drag feel linear.
#[derive(Clone, Debug)]
struct SplitRatios {
    outer: [f32; 3],
    left: [f32; 2],
    center: [f32; 2],
    top: [f32; 2],
}

impl Default for SplitRatios {
    fn default() -> Self {
        Self {
            outer: geometry::OUTER_SPLIT,
            left: geometry::LEFT_SPLIT,
            center: geometry::CENTER_SPLIT,
            top: geometry::TOP_SPLIT,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum SplitGroup {
    OuterLeft,
    OuterRight,
    Left,
    Center,
    Top,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DragAxis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Debug)]
struct DragHandle {
    group: SplitGroup,
    axis: DragAxis,
    start: f32,
    /// Logical-pixel extent of the container along the drag axis.
    total: f32,
    start_ratios: [f32; 3],
}

/// Minimum percentage any single pane may be squeezed to during a drag.
const MIN_SPLIT: f32 = 12.0;

pub struct AppShell {
    navbar: Entity<Navbar>,
    #[allow(dead_code)]
    bridge: Entity<EngineBridge>,
    transport: Entity<Transport>,
    video_surface: Entity<VideoSurface>,
    timeline_view: Entity<TimelineView>,
    source_panel: Entity<InteractivePanel>,
    media_panel: Entity<InteractivePanel>,
    preview_panel: Entity<InteractivePanel>,
    transition_panel: Entity<InteractivePanel>,
    effect_panel: Entity<InteractivePanel>,
    menu_rails: Entity<MenuRails>,
    /// Set by a double-click on a panel; that panel then fills the workspace.
    expanded: Option<PanelId>,
    /// Shared show/hide flags driven by the navbar Window menu.
    visibility: VisibilityEntity,
    /// Live split ratios, adjustable by dragging the dividers.
    splits: SplitRatios,
    /// Which divider is currently being dragged, if any.
    drag: Option<DragHandle>,
}

impl AppShell {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let bridge = cx.new(|cx| EngineBridge::new(cx));
        let visibility = cx.new(|_| PanelVisibility::new());
        let navbar = cx.new(|_| Navbar::new("Edit", bridge.clone(), visibility.clone()));
        let transport = cx.new(|_| Transport::new(bridge.clone()));
        let timeline_view = cx.new(|_| TimelineView::new(bridge.clone(), visibility.clone()));
        let source_panel = cx.new(|cx| InteractivePanel::new(PanelKind::Source, bridge.clone(), cx));
        let media_panel = cx.new(|cx| InteractivePanel::new(PanelKind::Media, bridge.clone(), cx));
        let preview_panel = cx.new(|cx| InteractivePanel::new(PanelKind::Preview, bridge.clone(), cx));
        let transition_panel =
            cx.new(|cx| InteractivePanel::new(PanelKind::Transition, bridge.clone(), cx));
        let effect_panel =
            cx.new(|cx| InteractivePanel::new(PanelKind::EffectControls, bridge.clone(), cx));
        let menu_rails = cx.new(|_| MenuRails::new(bridge.clone()));
        // Periodic, cheap preview check. `refresh_preview` keys on the clip and
        // time bucket, so this does no ffmpeg work while the still is unchanged.
        cx.spawn(|this: gpui::WeakEntity<AppShell>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let mut last_tick = std::time::Instant::now();
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(100))
                        .await;
                    let now = std::time::Instant::now();
                    let elapsed_ms = now.duration_since(last_tick).as_secs_f64() * 1000.0;
                    last_tick = now;
                    this.update(&mut cx, |shell, cx| {
                        shell.bridge.update(cx, |bridge, cx| {
                            if bridge.is_playing() {
                                let at = bridge.playhead_ms() + elapsed_ms;
                                let project = bridge.project_snapshot();
                                let end = project
                                    .clips
                                    .values()
                                    .map(|clip| clip.display.to)
                                    .fold(0.0_f64, f64::max);
                                let next = if end > 0.0 && at >= end { 0.0 } else { at };
                                bridge.dispatch(
                                    octavius_core::commands::EditorCommand::SetPlayhead {
                                        timeMs: next,
                                    },
                                    cx,
                                );
                            }
                            bridge.refresh_preview(cx);
                        });
                    })
                    .ok();
                }
            }
        })
        .detach();
        Self {
            navbar,
            bridge,
            transport,
            video_surface: cx.new(|_| VideoSurface::new()),
            timeline_view,
            source_panel,
            media_panel,
            preview_panel,
            transition_panel,
            effect_panel,
            menu_rails,
            expanded: None,
            visibility,
            splits: SplitRatios::default(),
            drag: None,
        }
    }

    /// Wrap a panel so a double-click expands it and a second double-click or
    /// the close button restores the workspace.
    fn expandable(
        &self,
        id: PanelId,
        content: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let expanded = self.expanded == Some(id);
        div()
            .id(SharedString::from(format!("panel-shell-{:?}", id)))
            .size_full()
            .flex()
            .flex_col()
            .min_h(px(0.0))
            .bg(design_tokens::card())
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                if event.click_count == 2 {
                    this.expanded = if this.expanded == Some(id) { None } else { Some(id) };
                    cx.notify();
                }
                }))
            .border_1()
            .border_color(if expanded {
                design_tokens::primary()
            } else {
                design_tokens::border()
            })
            .rounded(px(8.0))
            .child(content)
    }

    /// Double-click expansion overlay. Floating panels expand to the centred
    /// rect from `panel-expand-animation.ts` with a scrim; the non-floating
    /// Effect Controls panel fills the viewport (`fixed inset-0`).
    fn expanded_overlay(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let id = self.expanded.expect("expanded overlay requires a panel");
        let content: AnyElement = match id {
            PanelId::Source => self.source_panel.clone().into_any_element(),
            PanelId::Media => self.media_panel.clone().into_any_element(),
            PanelId::Preview => self.preview_panel.clone().into_any_element(),
            PanelId::Transition => self.transition_panel.clone().into_any_element(),
            PanelId::Timeline => self.timeline_view.clone().into_any_element(),
            PanelId::EffectControls => self.effect_panel.clone().into_any_element(),
        };
        let is_floating = matches!(
            id,
            PanelId::Source
                | PanelId::Media
                | PanelId::Preview
                | PanelId::Transition
                | PanelId::Timeline
        );

        let viewport = window.viewport_size();
        let vw = f32::from(viewport.width);
        let vh = f32::from(viewport.height);

        let (max_w, side_margin) = if id == PanelId::Timeline {
            (
                geometry::EXPAND_MAX_W_TIMELINE,
                geometry::EXPAND_SIDE_MARGIN_TIMELINE,
            )
        } else {
            (geometry::EXPAND_MAX_W, geometry::EXPAND_SIDE_MARGIN)
        };
        let w = max_w.min((vw - side_margin).max(360.0));
        let h = geometry::EXPAND_MAX_H.min((vh - geometry::EXPAND_V_MARGIN).max(320.0));
        let left = (vw - w) / 2.0;
        let top = (geometry::NAVBAR_HEIGHT + geometry::EXPAND_NAVBAR_GAP).max((vh - h) / 2.0);

        let panel = div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(w))
            .h(px(h))
            .flex()
            .flex_col()
            .rounded(px(8.0))
            .bg(design_tokens::card())
            .border_1()
            .border_color(design_tokens::border())
            .shadow_lg()
            .child(
                div()
                    .h(px(30.0))
                    .w_full()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .bg(design_tokens::muted())
                    .border_b_1()
                    .border_color(design_tokens::border())
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(design_tokens::foreground())
                            .child(format!("{}  —  expanded (double-click to restore)", id.label())),
                    )
                    .child(
                        div()
                            .id("expanded-close")
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .text_size(px(13.0))
                            .text_color(design_tokens::muted_foreground())
                            .child("✕")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.expanded = None;
                                cx.notify();
                            })),
                    ),
            )
            .child(div().flex_1().min_h(px(0.0)).child(content));

        let panel = if is_floating { panel } else { panel.left(px(0.0)).top(px(0.0)).w(px(vw)).h(px(vh)).rounded(px(0.0)) };

        div()
            .absolute()
            .inset(px(0.0))
            .child(div().absolute().inset(px(0.0)).bg(gpui::rgba(0x00000066)))
            .child(panel)
            .into_any_element()
    }

    /// Activate the opt-in native video surface and place it exactly over the
    /// Program Monitor rectangle. Called after the window handle exists.
    pub fn activate_video_surface(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        parent_hwnd: isize,
    ) -> Result<(), String> {
        let scale = window.scale_factor().max(0.001);
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);
        let outer = geometry::split_px(width, &geometry::OUTER_SPLIT);
        let left = outer.first().copied().unwrap_or(0.0);
        let middle = outer.get(1).copied().unwrap_or(0.0);
        let top = geometry::split_px(middle, &geometry::TOP_SPLIT);
        let preview = top.first().copied().unwrap_or(0.0);
        let height = f32::from(viewport.height)
            - geometry::NAVBAR_HEIGHT
            - geometry::LAYOUT_TOP_PAD
            - geometry::PANEL_GAP;
        let timeline = height * self.splits.center[1] / 100.0;
        let top_height = (height - timeline - geometry::RESIZE_HANDLE).max(0.0);

        // Win32 `ClientToScreen` on the parent HWND is the authoritative
        // device-pixel origin for an owned popup. GPUI's `window_bounds()`
        // origin is in *logical* pixels and must not be used here.
        self.video_surface.update(cx, |surface, _cx| {
            surface.attach(parent_hwnd)?;
            surface.place(
                left + geometry::PANEL_GAP,
                geometry::NAVBAR_HEIGHT + geometry::LAYOUT_TOP_PAD,
                preview,
                top_height - 34.0,
                scale,
            )
        })
    }

    pub fn video_surface_active(&self, cx: &gpui::App) -> bool {
        self.video_surface.read(cx).is_active()
    }

    /// Verification-only: present one test pattern through the native surface.
    pub fn present_debug_frame(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        self.video_surface.update(cx, |surface, _cx| surface.present_debug_frame())
    }

    /// Verification-only: apply an initial UI state so captures can prove an
    /// interaction works. Gated behind OCTAVIUS_GPUI_VERIFY in main.rs.
    pub fn apply_verify_state(&mut self, state: &str, cx: &mut Context<Self>) {
        match state {
            "menu" => {
                self.visibility.update(cx, |visibility, cx| {
                    visibility.window_menu_open = true;
                    cx.notify();
                });
            }
            "no-source" => {
                self.visibility.update(cx, |visibility, cx| {
                    visibility.source = false;
                    cx.notify();
                });
            }
            "no-right" => {
                self.visibility.update(cx, |visibility, cx| {
                    visibility.effect_controls = false;
                    cx.notify();
                });
            }
            "expand-source" => self.expanded = Some(PanelId::Source),
            "expand-timeline" => self.expanded = Some(PanelId::Timeline),
            "menu-rails" => {
                self.visibility.update(cx, |visibility, cx| {
                    visibility.menu_rails_open = true;
                    cx.notify();
                });
            }
            "export" => {
                self.visibility.update(cx, |visibility, cx| {
                    visibility.export_popover_open = true;
                    cx.notify();
                });
            }
            "shortcuts" => {
                self.visibility.update(cx, |visibility, cx| {
                    visibility.shortcuts_dialog_open = true;
                    cx.notify();
                });
            }
            "clip_context" => {
                let id = self.bridge.read(cx).project_snapshot().ui.selection.first().cloned();
                crate::ui::panel_48_menu_patch::capture(id);
                crate::ui::panel_48_menu_patch::clear_ripple();
                self.visibility.update(cx, |visibility, cx| {
                    visibility.clip_context_open = true;
                    // Fit the 624px menu inside the 844px client and near
                    // React's S011 x=600 origin.
                    visibility.clip_context_origin = (420.0, 115.0);
                    cx.notify();
                });
            }
            "label_submenu" => {
                let id = self.bridge.read(cx).project_snapshot().ui.selection.first().cloned();
                crate::ui::panel_48_menu_patch::capture(id);
                crate::ui::panel_48_menu_patch::clear_ripple();
                self.visibility.update(cx, |visibility, cx| {
                    visibility.clip_context_open = true;
                    visibility.clip_context_origin = (420.0, 115.0);
                    visibility.label_submenu_open = true;
                    cx.notify();
                });
            }
            "track_context" => {
                crate::ui::panel_48_menu_patch::clear();
                crate::ui::panel_48_menu_patch::clear_ripple();
                self.visibility.update(cx, |visibility, cx| {
                    visibility.track_context_open = true;
                    // y=738 pushed the menu below the 844px client; place it
                    // mid-screen so all four rows are capturable.
                    visibility.track_context_origin = (300.0, 350.0);
                    cx.notify();
                });
            }
            "effect_controls" => {
                // Verification-only video clip reproducing React S001_base:
                // test-video.mp4, scale 0.85, anchors 0.5, three applied effects.
                self.visibility.update(cx, |visibility, cx| {
                    visibility.source = false;
                    visibility.media = false;
                    visibility.transition = false;
                    visibility.timeline = false;
                    visibility.effect_controls = true;
                    visibility.ai_chat = true;
                    cx.notify();
                });
                // Widen the right column so the panel is inside the captured
                // client; the true 316.8px width overflows the 1539px client
                // once the Agent X column is added. Recorded as a limitation.
                self.splits.outer = [0.0, 55.0, 45.0];
                use octavius_core::commands::{EditorCommand, TransformPatch};
                use octavius_core::model::AppliedEffect;
                let clip_id = "clip-video-interview-1".to_string();
                let effects = vec![
                    AppliedEffect {
                        id: "fx-lumetri".to_string(),
                        kind: "lumetri-color".to_string(),
                        params: serde_json::json!({}),
                        enabled: true,
                    },
                    AppliedEffect {
                        id: "fx-blur".to_string(),
                        kind: "gaussian-blur".to_string(),
                        params: serde_json::json!({}),
                        enabled: true,
                    },
                    AppliedEffect {
                        id: "fx-crop".to_string(),
                        kind: "crop".to_string(),
                        params: serde_json::json!({}),
                        enabled: true,
                    },
                ];
                self.bridge.update(cx, |bridge, cx| {
                    bridge.dispatch(
                        EditorCommand::UpdateClip {
                            clipId: clip_id.clone(),
                            details: Some(serde_json::json!({"src": "http://x/test-video.mp4"})),
                            transform: Some(TransformPatch {
                                x: Some(0.0),
                                y: Some(0.0),
                                scale_x: Some(0.85),
                                scale_y: Some(0.85),
                                rotate: Some(0.0),
                                opacity: Some(1.0),
                                anchor_x: Some(0.5),
                                anchor_y: Some(0.5),
                                ..Default::default()
                            }),
                            display: None,
                            trim: None,
                            name: Some("test-video.mp4".to_string()),
                            appliedEffects: Some(effects),
                        },
                        cx,
                    );
                    bridge.dispatch(
                        EditorCommand::SetSelection {
                            clipIds: vec![clip_id],
                        },
                        cx,
                    );
                });
                self.effect_panel.update(cx, |panel, cx| {
                    panel.select_tab_for_verify(0, cx);
                });
            }
            "text_tab" => {
                // Verification-only fixture reproducing the React S004 edited
                // project: a clip named test-video.mp4 with text details.
                self.visibility.update(cx, |visibility, cx| {
                    visibility.source = false;
                    visibility.media = false;
                    visibility.transition = false;
                    visibility.timeline = false;
                    visibility.effect_controls = true;
                    // Push the right panel away from the window's right edge so
                    // right-aligned field values are inside the captured client.
                    visibility.ai_chat = true;
                    cx.notify();
                });
                // The capture client is narrower than the logical viewport;
                // widen the right column so the whole Text panel is inside it.
                self.splits.outer = [0.0, 55.0, 45.0];
                use octavius_core::commands::EditorCommand;
                let clip_id = "clip-video-interview-1".to_string();
                self.bridge.update(cx, |bridge, cx| {
                    // The project fixture is loaded at startup via
                    // OCTAVIUS_GPUI_DEMO (LoadProject is a no-op in the reducer).
                    bridge.dispatch(
                        EditorCommand::UpdateClip {
                            clipId: clip_id.clone(),
                            details: Some(serde_json::json!({"text": "Heading and some body"})),
                            transform: None,
                            display: None,
                            trim: None,
                            name: Some("test-video.mp4".to_string()),
                            appliedEffects: None,
                        },
                        cx,
                    );
                    bridge.dispatch(
                        EditorCommand::SetSelection {
                            clipIds: vec![clip_id],
                        },
                        cx,
                    );
                });
                self.effect_panel.update(cx, |panel, cx| {
                    panel.select_tab_for_verify(1, cx);
                });
            }
            "subtitle_tab" | "recording_tab" | "subtitle_animations" | "subtitle_presets" => {
                // Verification-only caption fixture matching React S005/S006/S007/S008.
                self.visibility.update(cx, |visibility, cx| {
                    visibility.source = false;
                    visibility.media = false;
                    visibility.transition = false;
                    visibility.timeline = false;
                    visibility.effect_controls = true;
                    visibility.ai_chat = true;
                    cx.notify();
                });
                // Widen the right column so the panel is fully inside the
                // captured client. Text wrapping therefore differs from React's
                // 316.8px sidebar; recorded as a capture limitation.
                self.splits.outer = [0.0, 55.0, 45.0];
                use octavius_core::commands::EditorCommand;
                let clip_id = "clip-video-interview-1".to_string();
                self.bridge.update(cx, |bridge, cx| {
                    bridge.dispatch(
                        EditorCommand::UpdateClip {
                            clipId: clip_id.clone(),
                            details: Some(serde_json::json!({
                                "src": "caption://demo",
                                "text": "Welcome to Octavius Studio the video editor",
                                "fontSize": 48,
                                "fontFamily": "Inter",
                                "color": "#ffffff"
                            })),
                            transform: None,
                            display: None,
                            trim: None,
                            name: Some("Caption 1".to_string()),
                            appliedEffects: None,
                        },
                        cx,
                    );
                    bridge.dispatch(
                        EditorCommand::SetSelection {
                            clipIds: vec![clip_id],
                        },
                        cx,
                    );
                });
                let effect_tab = if state == "recording_tab" { 3 } else { 2 };
                let subtitle_subtab = match state {
                    "subtitle_animations" => 1,
                    "subtitle_presets" => 2,
                    _ => 0,
                };
                self.effect_panel.update(cx, |panel, cx| {
                    panel.select_tab_for_verify(effect_tab, cx);
                    panel.select_subtab_for_verify(subtitle_subtab, cx);
                });
            }
            "scopes" | "keyframes" | "both" => {
                let state = state.to_string();
                self.timeline_view.update(cx, |view, cx| {
                    view.apply_verify_state(&state, cx);
                });
            }
            "keyframes_panel" => {
                // React S009: Keyframes tab with a video clip selected.
                self.transition_panel.update(cx, |panel, cx| {
                    panel.select_tab_for_verify(1, cx);
                });
                use octavius_core::commands::EditorCommand;
                self.bridge.update(cx, |bridge, cx| {
                    bridge.dispatch(
                        EditorCommand::UpdateClip {
                            clipId: "clip-video-interview-1".to_string(),
                            details: None,
                            transform: None,
                            display: None,
                            trim: None,
                            name: Some("test-video.mp4".to_string()),
                            appliedEffects: None,
                        },
                        cx,
                    );
                    bridge.dispatch(
                        EditorCommand::SetSelection {
                            clipIds: vec!["clip-video-interview-1".to_string()],
                        },
                        cx,
                    );
                });
            }
            "effects_tab" => {
                self.media_panel.update(cx, |panel, cx| {
                    panel.select_tab_for_verify(1, cx);
                });
            }
            "media_assets" => {
                // P01: seed the exact React fixture rows through the engine so
                // the capture shows the populated bin, not the empty state.
                self.media_panel.update(cx, |panel, cx| {
                    panel.select_tab_for_verify(0, cx);
                    panel.seed_verify_assets(cx);
                });
            }
            "curve" => {
                // React S010: Curve tab selected with a video clip selected.
                self.transition_panel.update(cx, |panel, cx| {
                    panel.select_tab_for_verify(2, cx);
                });
                use octavius_core::commands::EditorCommand;
                self.bridge.update(cx, |bridge, cx| {
                    bridge.dispatch(
                        EditorCommand::UpdateClip {
                            clipId: "clip-video-interview-1".to_string(),
                            details: None,
                            transform: None,
                            display: None,
                            trim: None,
                            name: Some("test-video.mp4".to_string()),
                            appliedEffects: None,
                        },
                        cx,
                    );
                    bridge.dispatch(
                        EditorCommand::SetSelection {
                            clipIds: vec!["clip-video-interview-1".to_string()],
                        },
                        cx,
                    );
                });
            }
            _ => {}
        }
        cx.notify();
    }

    /// Convert a live mouse position into a ratio change from the drag's origin.
    fn apply_drag(&mut self, drag: &DragHandle, position: Point<Pixels>, cx: &mut Context<Self>) {
        let current = if drag.axis == DragAxis::Horizontal {
            f32::from(position.x)
        } else {
            f32::from(position.y)
        };
        let delta_px = current - drag.start;
        let mut delta = delta_px / drag.total.max(1.0) * 100.0;

        match drag.group {
            SplitGroup::OuterLeft | SplitGroup::Left => {
                let a = drag.start_ratios[0];
                let b = drag.start_ratios[1];
                delta = delta.clamp(MIN_SPLIT - a, b - MIN_SPLIT);
                let pair = [a + delta, b - delta];
                match drag.group {
                    SplitGroup::OuterLeft => self.splits.outer = [pair[0], pair[1], drag.start_ratios[2]],
                    SplitGroup::Left => self.splits.left = pair,
                    _ => unreachable!(),
                }
            }
            SplitGroup::OuterRight | SplitGroup::Center | SplitGroup::Top => {
                let (i, j) = match drag.group {
                    SplitGroup::OuterRight => (1, 2),
                    _ => (0, 1),
                };
                let a = drag.start_ratios[i];
                let b = drag.start_ratios[j];
                delta = delta.clamp(MIN_SPLIT - a, b - MIN_SPLIT);
                let mut ratios = drag.start_ratios;
                ratios[i] = a + delta;
                ratios[j] = b - delta;
                match drag.group {
                    SplitGroup::OuterRight => self.splits.outer = ratios,
                    SplitGroup::Center => self.splits.center = [ratios[0], ratios[1]],
                    SplitGroup::Top => self.splits.top = [ratios[0], ratios[1]],
                    _ => unreachable!(),
                }
            }
        }
        cx.notify();
    }

    /// Absolute vertical divider positioned at `offset` within its container.
    fn v_handle(
        &self,
        group: SplitGroup,
        offset: f32,
        height: f32,
        total: f32,
        ratios: [f32; 3],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(SharedString::from(format!("resize-{:?}", group)))
            .absolute()
            .left(px(offset - 3.0))
            .top(px(0.0))
            .w(px(8.0))
            .h(px(height))
            .cursor(CursorStyle::ResizeLeftRight)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                    this.drag = Some(DragHandle {
                        group,
                        axis: DragAxis::Horizontal,
                        start: f32::from(event.position.x),
                        total,
                        start_ratios: ratios,
                    });
                    cx.notify();
                }),
            )
            .child(
                div()
                    .w(px(2.0))
                    .h_full()
                    .ml(px(3.0))
                    .bg(design_tokens::border()),
            )
    }

    /// Absolute horizontal divider positioned at `offset` within its container.
    fn h_handle(
        &self,
        group: SplitGroup,
        offset: f32,
        width: f32,
        total: f32,
        ratios: [f32; 3],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(SharedString::from(format!("resize-{:?}", group)))
            .absolute()
            .top(px(offset - 8.0))
            .left(px(0.0))
            .w(px(width))
            .h(px(geometry::RESIZE_HANDLE_VERTICAL))
            .cursor(CursorStyle::ResizeUpDown)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                    this.drag = Some(DragHandle {
                        group,
                        axis: DragAxis::Vertical,
                        start: f32::from(event.position.y),
                        total,
                        start_ratios: ratios,
                    });
                    cx.notify();
                }),
            )
            .child(
                div()
                    .h(px(2.0))
                    .w_full()
                    .mt(px(7.0))
                    .bg(design_tokens::border()),
            )
    }

    /// Floating Video Scopes window. Geometry from video-scopes-panel/part_01.tsx:
    /// viewport-fixed (80,80), 600x500, min 300x250. Rendered at root so it is
    /// never clipped by the timeline panel.
    fn scopes_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::ui::scopes_model::{
            GRID_GAP_PX, GRID_PAD_PX, SCOPE_CARDS, WINDOW_TITLE,
        };
        let scope_card = |title: &'static str, tag: &'static str| {
            div()
                .flex()
                .flex_1()
                .min_h(px(0.0))
                .flex_col()
                .rounded(px(6.0))
                .border_1()
                .border_color(design_tokens::border())
                .bg(design_tokens::timeline_surface())
                .child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(8.0))
                        .py(px(4.0))
                        .border_b_1()
                        .border_color(design_tokens::border())
                        .child(div().text_size(px(10.0)).text_color(design_tokens::muted_foreground()).child(title))
                        .child(div().text_size(px(9.0)).text_color(design_tokens::muted_dim()).child(tag)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h(px(0.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(9.0))
                        .text_color(design_tokens::muted_dim())
                        .child("scope"),
                )
        };

        div()
            .absolute()
            .left(px(geometry::SCOPES_X))
            .top(px(geometry::SCOPES_Y))
            .w(px(geometry::SCOPES_W))
            .h(px(geometry::SCOPES_H))
            .flex()
            .flex_col()
            .rounded(px(8.0))
            .bg(design_tokens::scopes_bg())
            .border_1()
            .border_color(design_tokens::border())
            .shadow_lg()
            .child(
                div()
                    .w_full()
                    .h(px(24.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(12.0))
                    .py(px(6.0))
                    .border_b_1()
                    .border_color(design_tokens::border())
                    .child(
                        div().flex().items_center().gap(px(8.0))
                            .child(div().text_size(px(12.0)).text_color(design_tokens::muted_dim()).child("✥"))
                            .child(div().text_size(px(12.0)).font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(design_tokens::foreground()).child(WINDOW_TITLE)),
                    )
                    .child(
                        div().flex().items_center().gap(px(4.0))
                            .child(div().id("scopes-settings").px(px(4.0))
                                .text_size(px(12.0)).text_color(design_tokens::muted_dim()).child("⚙"))
                            .child(div().id("scopes-close").px(px(4.0))
                                .text_size(px(12.0)).text_color(design_tokens::muted_dim()).child("✕")
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    this.visibility.update(cx, |visibility, cx| {
                                        visibility.scopes_open = false;
                                        cx.notify();
                                    });
                                }))),
                    ),
            )
            .child({
                let mut grid = div()
                    .flex_1()
                    .min_h(px(0.0))
                    .grid()
                    .grid_cols(2)
                    .grid_rows(2)
                    .gap(px(GRID_GAP_PX))
                    .p(px(GRID_PAD_PX));
                for &(title, tag) in SCOPE_CARDS.iter() {
                    grid = grid.child(scope_card(title, tag));
                }
                grid
            })
    }

    /// Media toolbar icon strip above the timeline (media-toolbar.tsx).
    /// Order from media_toolbar.json: Upload, Type, Video, Captions, Images, Audio, Snapshot, Volume, AudioWaveform, Diamond.
    fn media_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::ui::media_toolbar_model::{
            BUTTON_GAP_PX, BUTTON_H_PX, BUTTON_RADIUS_PX, BUTTON_W_PX, KEYFRAMES_GLYPH,
            TOOL_GLYPHS as GLYPHS,
        };
        let mut row = div()
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(BUTTON_GAP_PX))
            .py(px(8.0))
            .px(px(8.0))
            .bg(design_tokens::media_toolbar())
            .border_b_1()
            .border_color(design_tokens::border());
        for (index, glyph) in GLYPHS.iter().enumerate() {
            let id = SharedString::from(format!("media-tool-{}", index));
            row = row.child(
                div()
                    .id(id)
                    .w(px(BUTTON_W_PX))
                    .h(px(BUTTON_H_PX))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(BUTTON_RADIUS_PX))
                    .border_1()
                    .border_color(gpui::rgba(0xFFFFFF10))
                    .bg(design_tokens::tool_button_bg())
                    .text_size(px(14.0))
                    .text_color(design_tokens::tool_icon())
                    .hover(|s| s.bg(gpui::rgba(0xFFFFFF20)).text_color(gpui::rgba(0xFFFFFFFF)))
                    .child(*glyph)
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        if index == 0 {
                            this.bridge
                                .update(cx, |bridge, cx| bridge.prompt_and_import_media(cx));
                        }
                    })),
            );
        }
        let keyframes_open = self.visibility.read(cx).keyframes_open;
        row.child(
            div()
                .id("media-keyframes")
                .w(px(BUTTON_W_PX))
                .h(px(BUTTON_H_PX))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(BUTTON_RADIUS_PX))
                .border_1()
                .border_color(if keyframes_open {
                    gpui::rgba(0xA78BFA66)
                } else {
                    gpui::rgba(0xFFFFFF10)
                })
                .bg(design_tokens::tool_button_bg())
                .text_size(px(14.0))
                .text_color(if keyframes_open {
                    design_tokens::foreground()
                } else {
                    design_tokens::tool_icon()
                })
                .child(KEYFRAMES_GLYPH)
                .on_click(cx.listener(|this, _e, _w, cx| {
                    this.visibility.update(cx, |visibility, cx| {
                        visibility.keyframes_open = !visibility.keyframes_open;
                        cx.notify();
                    });
                })),
        )
    }

    /// Keyframe Editor strip docked under the timeline. Geometry is lifted
    /// verbatim from keyframe-editor-strip.tsx. Rendered by the shell so it
    /// receives an exact pixel height.
    fn keyframe_strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tool = |id: &'static str, glyph: &'static str, cx: &mut Context<Self>| {
            div()
                .id(SharedString::from(id))
                .w(px(24.0))
                .h(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .text_size(px(12.0))
                .text_color(design_tokens::muted_dim())
                .child(glyph)
                .on_click(cx.listener(|this, _e, _w, cx| {
                    // Tool buttons are present; keyframe editing itself is
                    // deferred until clips carry animated properties.
                    this.visibility.update(cx, |visibility, cx| {
                        cx.notify();
                        let _ = visibility;
                    });
                }))
        };

        div()
            .w_full()
            .h(px(geometry::KEYFRAME_DEFAULT_H))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(design_tokens::border())
            .bg(design_tokens::panel_muted())
            // 5px drag handle with a 3x40px pill.
            .child(
                div()
                    .w_full()
                    .h(px(geometry::KEYFRAME_RESIZE_H))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .w(px(40.0))
                            .h(px(3.0))
                            .rounded_full()
                            .bg(design_tokens::border()),
                    ),
            )
            // 30px header.
            .child(
                div()
                    .w_full()
                    .h(px(geometry::KEYFRAME_HEADER_H))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .px(px(8.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(design_tokens::primary())
                            .child("◆"),
                    )
                    .child(
                        div()
                            .text_size(px(9.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(design_tokens::muted_dim())
                            .child("KEYFRAME EDITOR"),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(design_tokens::muted_dim())
                            .child("No clip selected"),
                    )
                    .child(div().flex_1())
                    .child(tool("kf-prev", "‹", cx))
                    .child(tool("kf-add", "+", cx))
                    .child(tool("kf-next", "›", cx))
                    .child(tool("kf-delete", "⌫", cx))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(design_tokens::muted_foreground())
                            .child("00:00:00:00"),
                    )
                    .child(tool("kf-zoom-out", "−", cx))
                    .child(tool("kf-zoom-in", "+", cx))
                    .child(
                        div()
                            .id("keyframe-strip-close")
                            .w(px(24.0))
                            .h(px(24.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            .text_size(px(14.0))
                            .text_color(design_tokens::muted_dim())
                            .child("✕")
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.visibility.update(cx, |visibility, cx| {
                                    visibility.keyframes_open = false;
                                    cx.notify();
                                });
                            })),
                    ),
            )
            // Body: React shows the empty state instead of ruler/lanes when no
            // clip is selected, which is the authoritative state here.
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .px(px(24.0))
                    .text_center()
                    .child(
                        div()
                            .text_size(px(24.0))
                            .text_color(design_tokens::border())
                            .child("◆"),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(design_tokens::muted_dim())
                            .child("Select a clip to edit its animation tracks."),
                    ),
            )
    }

    pub fn update_video_surface_visibility(&mut self, cx: &mut Context<Self>) {
        let ws = self.navbar.read(cx).workspace().to_string();
        let visibility = self.visibility.read(cx).clone();
        let show_preview = visibility.get(PanelKey::Preview);
        let is_expanded = self.expanded.is_some();
        let occluded = visibility.scopes_open
            || visibility.window_menu_open
            || visibility.export_popover_open
            || visibility.shortcuts_dialog_open
            || visibility.clip_context_open
            || visibility.track_context_open;
        let should_be_visible = show_preview && ws == "Edit" && !is_expanded && !occluded;
        self.video_surface.update(cx, |surface, _cx| {
            surface.set_visible(should_be_visible);
        });
    }

    fn window_dropdown_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let visibility = self.visibility.read(cx).clone();
        let vis = self.visibility.clone();
        div()
            .id("window-dropdown-backdrop")
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |_this, _event: &MouseDownEvent, _window, cx| {
                    vis.update(cx, |visibility, cx| {
                        visibility.window_menu_open = false;
                        cx.notify();
                    });
                }),
            )
            .child(
                div()
                    .id("window-menu-dropdown")
                    .absolute()
                    .top(px(geometry::NAVBAR_HEIGHT - 4.0))
                    .left(px(560.0))
                    .w(px(260.0))
                    .flex()
                    .flex_col()
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .bg(design_tokens::popover())
                    .border_1()
                    .border_color(design_tokens::border())
                    .shadow_lg()
                    .child(
                        div()
                            .h(px(22.0))
                            .px(px(12.0))
                            .flex()
                            .items_center()
                            .text_size(px(11.0))
                            .text_color(design_tokens::muted_foreground())
                            .child("Workspace ▸"),
                    )
                    .child(self.menu_item_row(PanelKey::Source, "Source Monitor", &visibility, cx))
                    .child(self.menu_item_row(PanelKey::Media, "Project Panel", &visibility, cx))
                    .child(self.menu_item_row(PanelKey::Preview, "Preview", &visibility, cx))
                    .child(self.menu_item_row(PanelKey::EffectControls, "Effect Controls", &visibility, cx))
                    .child(self.menu_item_row(PanelKey::Transition, "Keyframe Panel", &visibility, cx))
                    .child(self.menu_item_row(PanelKey::Timeline, "Timeline", &visibility, cx))
                    .child(div().w_full().h(px(1.0)).my(px(4.0)).bg(design_tokens::border()))
                    .child(self.menu_item_row(PanelKey::VideoScopes, "Video Scopes", &visibility, cx))
                    .child(div().w_full().h(px(1.0)).my(px(4.0)).bg(design_tokens::border()))
                    .child(self.menu_item_row(PanelKey::Rotoscope, "Rotoscope Panel", &visibility, cx))
                    .child(div().w_full().h(px(1.0)).my(px(4.0)).bg(design_tokens::border()))
                    .child(
                        div()
                            .h(px(22.0))
                            .px(px(12.0))
                            .flex()
                            .items_center()
                            .text_size(px(11.0))
                            .text_color(design_tokens::muted_foreground())
                            .child("Browser"),
                    ),
            )
    }

    fn menu_item_row(
        &self,
        key: PanelKey,
        label: &'static str,
        visibility: &PanelVisibility,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = visibility.get(key);
        let vis = self.visibility.clone();
        div()
            .id(SharedString::from(format!("menu-item-{:?}", key)))
            .h(px(24.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .justify_between()
            .rounded(px(4.0))
            .hover(|s| s.bg(gpui::rgba(0xFFFFFF15)))
            .cursor(CursorStyle::PointingHand)
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(design_tokens::foreground())
                    .child(label),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(if active {
                        design_tokens::primary()
                    } else {
                        gpui::rgba(0x00000000)
                    })
                    .child("✓"),
            )
            .on_click(cx.listener(move |_this, _event, _window, cx| {
                vis.update(cx, |visibility, cx| {
                    visibility.toggle(key);
                    cx.notify();
                });
            }))
    }

    fn export_popover_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let is_mp4 = self.visibility.read(cx).export_format_mp4;
        let vis_toggle = self.visibility.clone();
        let vis_close = self.visibility.clone();

        div()
            .id("export-popover-backdrop")
            .absolute()
            .inset_0()
            .w_full()
            .h_full()
            .flex()
            .items_start()
            .justify_end()
            .pt(px(48.0))
            .pr(px(16.0))
            .child(
                div()
                    .id("export-popover-container")
                    .absolute()
                    .left(px(950.0))
                    .top(px(55.0))
                    .w(px(240.0))
                    .h(px(152.0))
                    .flex()
                    .flex_col()
                    .p(px(12.0))
                    .gap(px(10.0))
                    .rounded(px(8.0))
                    .bg(design_tokens::card())
                    .border_1()
                    .border_color(design_tokens::border())
                    .shadow_lg()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(design_tokens::muted_foreground())
                            .child("Export settings"),
                    )
                    .child(
                        div()
                            .id("export-format-selector")
                            .h(px(36.0))
                            .w_full()
                            .px(px(12.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .rounded(px(6.0))
                            .bg(design_tokens::input())
                            .border_1()
                            .border_color(design_tokens::border())
                            .cursor(CursorStyle::PointingHand)
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(design_tokens::foreground())
                                    .child(if is_mp4 { "MP4 Video (.mp4)" } else { "JSON Timeline (.json)" }),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(design_tokens::muted_dim())
                                    .child("▾"),
                            )
                            .on_click(cx.listener(move |_this, _e, _w, cx| {
                                vis_toggle.update(cx, |visibility, cx| {
                                    visibility.export_format_mp4 = !visibility.export_format_mp4;
                                    cx.notify();
                                });
                            })),
                    )
                    .child(
                        div()
                            .id("export-confirm-btn")
                            .h(px(32.0))
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.0))
                            .bg(design_tokens::export_bg())
                            .text_color(design_tokens::export_text())
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor(CursorStyle::PointingHand)
                            .child("Export Now")
                            .on_click(cx.listener(move |_this, _e, _w, cx| {
                                vis_close.update(cx, |visibility, cx| {
                                    visibility.export_popover_open = false;
                                    cx.notify();
                                });
                            })),
                    ),
            )
    }

    fn shortcuts_dialog_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let vis = self.visibility.clone();
        let vis_close = self.visibility.clone();
        div()
            .id("shortcuts-dialog-backdrop")
            .absolute()
            .inset_0()
            .bg(gpui::rgba(0x00000066))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |_this, _event: &MouseDownEvent, _window, cx| {
                    vis.update(cx, |visibility, cx| {
                        visibility.shortcuts_dialog_open = false;
                        cx.notify();
                    });
                }),
            )
            .child(
                div()
                    .id("shortcuts-dialog-card")
                    .w(px(420.0))
                    .h(px(305.0))
                    .flex()
                    .flex_col()
                    .p(px(16.0))
                    .rounded(px(8.0))
                    .bg(design_tokens::popover())
                    .border_1()
                    .border_color(design_tokens::border())
                    .shadow_2xl()
                    .child(
                        div()
                            .h(px(30.0))
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .border_b_1()
                            .border_color(design_tokens::border())
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(design_tokens::foreground())
                                    .child("Keyboard Shortcuts"),
                            )
                            .child(
                                div()
                                    .id("shortcuts-close-btn")
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .text_size(px(12.0))
                                    .text_color(design_tokens::muted_foreground())
                                    .cursor(CursorStyle::PointingHand)
                                    .child("✕")
                                    .on_click(cx.listener(move |_this, _e, _w, cx| {
                                        vis_close.update(cx, |visibility, cx| {
                                            visibility.shortcuts_dialog_open = false;
                                            cx.notify();
                                        });
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .py(px(12.0))
                            .gap(px(8.0))
                            .child(self.shortcut_row("Show keyboard shortcuts", "Alt+Ctrl+K"))
                            .child(self.shortcut_row("Exit fullscreen panel", "Esc"))
                            .child(self.shortcut_row("Find clips", "Ctrl+F"))
                            .child(self.shortcut_row("Redo", "Ctrl+Shift+Z"))
                            .child(self.shortcut_row("Redo (Ctrl+Y)", "Ctrl+Y"))
                            .child(self.shortcut_row("Undo", "Ctrl+Z")),
                    ),
            )
    }

    fn shortcut_row(&self, action: &'static str, key: &'static str) -> impl IntoElement {
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(11.0))
            .child(div().text_color(design_tokens::muted_foreground()).child(action))
            .child(
                div()
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .bg(design_tokens::muted())
                    .border_1()
                    .border_color(design_tokens::border())
                    .text_color(design_tokens::foreground())
                    .child(key),
            )
    }

    fn color_workspace(&self, _window: &Window, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("color-workspace-root")
            .size_full()
            .flex()
            .flex_col()
            .p(px(8.0))
            .gap(px(8.0))
            .bg(design_tokens::background())
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(44.0))
                            .rounded(px(8.0))
                            .bg(design_tokens::card())
                            .border_1().border_color(design_tokens::border())
                            .flex().flex_col().items_center().py(px(8.0)).gap(px(8.0))
                            .text_size(px(14.0)).text_color(design_tokens::muted_foreground())
                            .child("◎").child("〰").child("◑").child("☵").child("⬡").child("⌖"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .rounded(px(8.0))
                            .bg(design_tokens::stage())
                            .border_1().border_color(design_tokens::border())
                            .flex().flex_col()
                            .child(
                                div().h(px(32.0)).px(px(12.0)).flex().items_center().justify_between()
                                    .border_b_1().border_color(design_tokens::border())
                                    .text_size(px(11.0)).text_color(design_tokens::foreground())
                                    .child("Color Viewer — Program")
                                    .child(div().text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("Rec.709")),
                            )
                            .child(
                                div().flex_1().flex().items_center().justify_center()
                                    .text_size(px(12.0)).text_color(design_tokens::muted_dim())
                                    .child("Primary Grading Node Active"),
                            ),
                    )
                    .child(
                        div()
                            .w(px(380.0))
                            .rounded(px(8.0))
                            .bg(design_tokens::card())
                            .border_1().border_color(design_tokens::border())
                            .flex().flex_col()
                            .child(
                                div().h(px(32.0)).px(px(12.0)).flex().items_center()
                                    .border_b_1().border_color(design_tokens::border())
                                    .text_size(px(11.0)).font_weight(FontWeight::MEDIUM)
                                    .text_color(design_tokens::foreground()).child("Color Scopes (Parade / Waveform)"),
                            )
                            .child(
                                div().flex_1().grid().grid_cols(2).grid_rows(2).gap(px(4.0)).p(px(6.0))
                                    .child(div().bg(design_tokens::scopes_bg()).rounded(px(4.0)).flex().items_center().justify_center().text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("RGB Parade"))
                                    .child(div().bg(design_tokens::scopes_bg()).rounded(px(4.0)).flex().items_center().justify_center().text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("Waveform Luma"))
                                    .child(div().bg(design_tokens::scopes_bg()).rounded(px(4.0)).flex().items_center().justify_center().text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("Vectorscope"))
                                    .child(div().bg(design_tokens::scopes_bg()).rounded(px(4.0)).flex().items_center().justify_center().text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("Histogram")),
                            ),
                    ),
            )
            .child(
                div()
                    .h(px(240.0))
                    .w_full()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .rounded(px(8.0))
                            .bg(design_tokens::card())
                            .border_1().border_color(design_tokens::border())
                            .flex().flex_col()
                            .child(
                                div().h(px(30.0)).px(px(12.0)).flex().items_center().gap(px(16.0))
                                    .border_b_1().border_color(design_tokens::border())
                                    .text_size(px(11.0)).font_weight(FontWeight::MEDIUM)
                                    .text_color(design_tokens::foreground())
                                    .child("Primary Wheels").child("Curves").child("HDR").child("Color Warper"),
                            )
                            .child(
                                div().flex_1().flex().items_center().justify_around().p(px(8.0))
                                    .child(div().flex().flex_col().items_center().gap(px(4.0)).child(div().w(px(64.0)).h(px(64.0)).rounded_full().border_1().border_color(design_tokens::border()).bg(gpui::rgba(0x18181DFF))).child(div().text_size(px(9.0)).text_color(design_tokens::muted_foreground()).child("Lift")))
                                    .child(div().flex().flex_col().items_center().gap(px(4.0)).child(div().w(px(64.0)).h(px(64.0)).rounded_full().border_1().border_color(design_tokens::border()).bg(gpui::rgba(0x18181DFF))).child(div().text_size(px(9.0)).text_color(design_tokens::muted_foreground()).child("Gamma")))
                                    .child(div().flex().flex_col().items_center().gap(px(4.0)).child(div().w(px(64.0)).h(px(64.0)).rounded_full().border_1().border_color(design_tokens::border()).bg(gpui::rgba(0x18181DFF))).child(div().text_size(px(9.0)).text_color(design_tokens::muted_foreground()).child("Gain")))
                                    .child(div().flex().flex_col().items_center().gap(px(4.0)).child(div().w(px(64.0)).h(px(64.0)).rounded_full().border_1().border_color(design_tokens::border()).bg(gpui::rgba(0x18181DFF))).child(div().text_size(px(9.0)).text_color(design_tokens::muted_foreground()).child("Offset"))),
                            ),
                    )
                    .child(
                        div()
                            .w(px(340.0))
                            .rounded(px(8.0))
                            .bg(design_tokens::card())
                            .border_1().border_color(design_tokens::border())
                            .flex().flex_col()
                            .child(
                                div().h(px(30.0)).px(px(12.0)).flex().items_center()
                                    .border_b_1().border_color(design_tokens::border())
                                    .text_size(px(11.0)).font_weight(FontWeight::MEDIUM)
                                    .text_color(design_tokens::foreground()).child("Node Graph / Grade Stack"),
                            )
                            .child(
                                div().flex_1().flex().items_center().justify_center().gap(px(12.0))
                                    .child(div().px(px(8.0)).py(px(4.0)).rounded(px(4.0)).bg(design_tokens::muted()).border_1().border_color(design_tokens::border()).text_size(px(10.0)).child("Source"))
                                    .child("→")
                                    .child(div().px(px(8.0)).py(px(4.0)).rounded(px(4.0)).bg(gpui::rgba(0xA78BFA22)).border_1().border_color(design_tokens::primary()).text_size(px(10.0)).text_color(design_tokens::primary()).child("Node 01"))
                                    .child("→")
                                    .child(div().px(px(8.0)).py(px(4.0)).rounded(px(4.0)).bg(design_tokens::muted()).border_1().border_color(design_tokens::border()).text_size(px(10.0)).child("Output")),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn audio_workspace(&self, _window: &Window, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("audio-workspace-root")
            .size_full()
            .flex()
            .flex_col()
            .p(px(8.0))
            .gap(px(8.0))
            .bg(design_tokens::background())
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(240.0))
                            .rounded(px(8.0))
                            .bg(design_tokens::card())
                            .border_1().border_color(design_tokens::border())
                            .flex().flex_col()
                            .child(
                                div().h(px(32.0)).px(px(12.0)).flex().items_center()
                                    .border_b_1().border_color(design_tokens::border())
                                    .text_size(px(11.0)).font_weight(FontWeight::MEDIUM)
                                    .text_color(design_tokens::foreground()).child("Audio Assets"),
                            )
                            .child(
                                div().flex_1().p(px(8.0)).flex().flex_col().gap(px(4.0))
                                    .child(div().px(px(6.0)).py(px(4.0)).rounded(px(4.0)).bg(design_tokens::muted()).text_size(px(10.0)).child("♫ dialogue_stem_01.wav"))
                                    .child(div().px(px(6.0)).py(px(4.0)).rounded(px(4.0)).text_size(px(10.0)).text_color(design_tokens::muted_foreground()).child("♫ background_music.mp3"))
                                    .child(div().px(px(6.0)).py(px(4.0)).rounded(px(4.0)).text_size(px(10.0)).text_color(design_tokens::muted_foreground()).child("♫ sfx_riser_sub.wav")),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .rounded(px(8.0))
                            .bg(design_tokens::stage())
                            .border_1().border_color(design_tokens::border())
                            .flex().flex_col()
                            .child(
                                div().h(px(32.0)).px(px(12.0)).flex().items_center().justify_between()
                                    .border_b_1().border_color(design_tokens::border())
                                    .text_size(px(11.0)).text_color(design_tokens::foreground())
                                    .child("Waveform Editor — Master Bus")
                                    .child(div().text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("48 kHz / 24-bit")),
                            )
                            .child(
                                div().flex_1().flex().items_center().justify_center()
                                    .text_size(px(12.0)).text_color(design_tokens::muted_dim())
                                    .child("≋≋≋ Audio Waveform Multitrack ≋≋≋"),
                            ),
                    )
                    .child(
                        div()
                            .w(px(320.0))
                            .rounded(px(8.0))
                            .bg(design_tokens::card())
                            .border_1().border_color(design_tokens::border())
                            .flex().flex_col()
                            .child(
                                div().h(px(32.0)).px(px(12.0)).flex().items_center()
                                    .border_b_1().border_color(design_tokens::border())
                                    .text_size(px(11.0)).font_weight(FontWeight::MEDIUM)
                                    .text_color(design_tokens::foreground()).child("Core Console / Channel Strip"),
                            )
                            .child(
                                div().flex_1().p(px(8.0)).flex().flex_col().gap(px(6.0))
                                    .child(div().p(px(6.0)).rounded(px(4.0)).bg(design_tokens::muted()).child(div().text_size(px(10.0)).font_weight(FontWeight::MEDIUM).child("Parametric EQ (4-Band)")))
                                    .child(div().p(px(6.0)).rounded(px(4.0)).bg(design_tokens::muted()).child(div().text_size(px(10.0)).font_weight(FontWeight::MEDIUM).child("Dynamics / Compressor")))
                                    .child(div().p(px(6.0)).rounded(px(4.0)).bg(design_tokens::muted()).child(div().text_size(px(10.0)).font_weight(FontWeight::MEDIUM).child("Peak Limiter"))),
                            ),
                    ),
            )
            .child(
                div()
                    .h(px(220.0))
                    .w_full()
                    .rounded(px(8.0))
                    .bg(design_tokens::card())
                    .border_1().border_color(design_tokens::border())
                    .flex().flex_col()
                    .child(
                        div().h(px(30.0)).px(px(12.0)).flex().items_center().justify_between()
                            .border_b_1().border_color(design_tokens::border())
                            .text_size(px(11.0)).font_weight(FontWeight::MEDIUM)
                            .text_color(design_tokens::foreground())
                            .child("Audio Mixer Console")
                            .child(div().text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("Master Output: -0.2 dBFS")),
                    )
                    .child(
                        div().id("audio-mixer-scroll").flex_1().flex().gap(px(8.0)).p(px(8.0)).overflow_x_scroll()
                            .child(div().w(px(80.0)).h_full().rounded(px(4.0)).bg(design_tokens::muted()).flex().flex_col().items_center().p(px(4.0)).child(div().text_size(px(9.0)).font_weight(FontWeight::BOLD).child("A1: Dialog")).child(div().flex_1()).child(div().text_size(px(8.0)).child("S / M")))
                            .child(div().w(px(80.0)).h_full().rounded(px(4.0)).bg(design_tokens::muted()).flex().flex_col().items_center().p(px(4.0)).child(div().text_size(px(9.0)).font_weight(FontWeight::BOLD).child("A2: Music")).child(div().flex_1()).child(div().text_size(px(8.0)).child("S / M")))
                            .child(div().w(px(80.0)).h_full().rounded(px(4.0)).bg(design_tokens::muted()).flex().flex_col().items_center().p(px(4.0)).child(div().text_size(px(9.0)).font_weight(FontWeight::BOLD).child("A3: SFX")).child(div().flex_1()).child(div().text_size(px(8.0)).child("S / M")))
                            .child(div().w(px(90.0)).h_full().rounded(px(4.0)).bg(gpui::rgba(0x2E2E38FF)).border_1().border_color(design_tokens::primary()).flex().flex_col().items_center().p(px(4.0)).child(div().text_size(px(9.0)).font_weight(FontWeight::BOLD).text_color(design_tokens::primary()).child("MASTER")).child(div().flex_1()).child(div().text_size(px(8.0)).child("0.0 dB"))),
                    ),
            )
            .into_any_element()
    }

    fn agenting_workspace(&self, _window: &Window, _cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("agenting-workspace-root")
            .size_full()
            .flex()
            .flex_col()
            .p(px(8.0))
            .gap(px(8.0))
            .bg(design_tokens::background())
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .rounded(px(8.0))
                    .bg(design_tokens::card())
                    .border_1().border_color(design_tokens::border())
                    .flex().flex_col()
                    .child(
                        div().h(px(40.0)).px(px(14.0)).flex().items_center().justify_between()
                            .border_b_1().border_color(design_tokens::border())
                            .child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(design_tokens::foreground()).child("Agent X — Autonomous Production Studio"))
                            .child(div().text_size(px(10.0)).text_color(design_tokens::primary()).child("Connected")),
                    )
                    .child(
                        div().id("agenting-chat-scroll").flex_1().p(px(16.0)).flex().flex_col().gap(px(12.0)).overflow_y_scroll()
                            .child(
                                div().w_full().p(px(12.0)).rounded(px(6.0)).bg(design_tokens::muted())
                                    .flex().flex_col().gap(px(4.0))
                                    .child(div().text_size(px(10.0)).font_weight(FontWeight::BOLD).text_color(design_tokens::primary()).child("Agent X"))
                                    .child(div().text_size(px(11.0)).text_color(design_tokens::foreground()).child("Hello! I am ready to analyze footage, generate captions, adjust audio levels, or perform edits across your project.")),
                            ),
                    )
                    .child(
                        div().h(px(56.0)).p(px(8.0)).border_t_1().border_color(design_tokens::border())
                            .child(
                                div().size_full().rounded(px(6.0)).bg(design_tokens::muted())
                                    .border_1().border_color(design_tokens::border())
                                    .px(px(12.0)).flex().items_center().justify_between()
                                    .child(div().text_size(px(11.0)).text_color(design_tokens::muted_dim()).child("Ask Agent X to perform an edit, cut silence, or apply a grade..."))
                                    .child(div().px(px(10.0)).py(px(4.0)).rounded(px(4.0)).bg(design_tokens::primary()).text_size(px(10.0)).font_weight(FontWeight::MEDIUM).text_color(gpui::rgba(0x1B1430FF)).child("Send")),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn body(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let visibility = self.visibility.read(cx).clone();
        let show_source = visibility.get(PanelKey::Source);
        let show_media = visibility.get(PanelKey::Media);
        let show_preview = visibility.get(PanelKey::Preview);
        let show_transition = visibility.get(PanelKey::Transition);
        let show_timeline = visibility.get(PanelKey::Timeline);
        let show_effect = visibility.get(PanelKey::EffectControls);

        // viewport_size() returns Size<Pixels>, which is already in logical pixels.
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);
        let height = f32::from(viewport.height)
            - geometry::NAVBAR_HEIGHT
            - geometry::LAYOUT_TOP_PAD
            - geometry::PANEL_GAP;

        // Outer columns: only visible columns contribute width, so the
        // remaining ones grow to fill the workspace when a column is hidden.
        let left_visible = show_source || show_media;
        let right_visible = show_effect;
        let mut outer_ratios: Vec<f32> = Vec::new();
        if left_visible {
            outer_ratios.push(self.splits.outer[0]);
        }
        outer_ratios.push(self.splits.outer[1]);
        if right_visible {
            outer_ratios.push(self.splits.outer[2]);
        }
        let outer_gaps = if outer_ratios.len() > 1 {
            (outer_ratios.len() - 1) as f32 * geometry::PANEL_GAP
        } else {
            0.0
        };
        let outer_parts = geometry::split_px((width - outer_gaps).max(0.0), &outer_ratios);
        let mut part = 0;
        let left_w = if left_visible {
            let value = outer_parts[part];
            part += 1;
            value
        } else {
            0.0
        };
        let middle_w = outer_parts[part];
        part += 1;
        let right_w = if right_visible { outer_parts[part] } else { 0.0 };

        // Left column heights.
        let mut left_ratios: Vec<f32> = Vec::new();
        if show_source {
            left_ratios.push(self.splits.left[0]);
        }
        if show_media {
            left_ratios.push(self.splits.left[1]);
        }
        let left_gaps = if left_ratios.len() > 1 {
            (left_ratios.len() - 1) as f32 * geometry::PANEL_GAP_VERTICAL
        } else {
            0.0
        };
        let left_parts = if left_ratios.is_empty() {
            Vec::new()
        } else {
            geometry::split_px((height - left_gaps).max(0.0), &left_ratios)
        };
        let mut left_part = 0;
        let source_h = if show_source {
            let value = left_parts[left_part];
            left_part += 1;
            value
        } else {
            0.0
        };
        let media_h = if show_media { left_parts[left_part] } else { 0.0 };

        // Middle column: top (preview/transition) + timeline.
        let top_visible = show_preview || show_transition;
        let mut center_ratios: Vec<f32> = Vec::new();
        if top_visible {
            center_ratios.push(self.splits.center[0]);
        }
        if show_timeline {
            center_ratios.push(self.splits.center[1]);
        }
        let center_gaps = if center_ratios.len() > 1 {
            (center_ratios.len() - 1) as f32 * geometry::PANEL_GAP_VERTICAL
        } else {
            0.0
        };
        let center_parts = if center_ratios.is_empty() {
            Vec::new()
        } else {
            geometry::split_px((height - center_gaps).max(0.0), &center_ratios)
        };
        let mut center_part = 0;
        let top_h = if top_visible {
            let value = center_parts[center_part];
            center_part += 1;
            value
        } else {
            0.0
        };
        let timeline_h = if show_timeline {
            center_parts[center_part]
        } else {
            0.0
        };

        // Top row widths (preview + transition share the center-top area).
        let mut top_ratios: Vec<f32> = Vec::new();
        if show_preview {
            top_ratios.push(self.splits.top[0]);
        }
        if show_transition {
            top_ratios.push(self.splits.top[1]);
        }
        let top_gaps = if top_ratios.len() > 1 {
            (top_ratios.len() - 1) as f32 * geometry::PANEL_GAP
        } else {
            0.0
        };
        let top_parts = if top_ratios.is_empty() {
            Vec::new()
        } else {
            geometry::split_px((middle_w - top_gaps).max(0.0), &top_ratios)
        };
        let preview_w = if show_preview {
            top_parts.get(0).copied().unwrap_or(0.0)
        } else {
            0.0
        };

        let mut columns: Vec<AnyElement> = Vec::new();

        if left_visible {
            let mut left = div()
                .relative()
                .w(px(left_w))
                .h(px(height))
                .flex()
                .flex_col()
                .gap(px(geometry::PANEL_GAP_VERTICAL));
            if show_source {
                left = left.child(div().w_full().h(px(source_h)).overflow_hidden().child(self.expandable(
                    PanelId::Source,
                    self.source_panel.clone(),
                    cx,
                )));
            }
            if show_media {
                left = left.child(div().w_full().h(px(media_h)).overflow_hidden().child(self.expandable(
                    PanelId::Media,
                    self.media_panel.clone(),
                    cx,
                )));
            }
            if show_source && show_media {
                left = left.child(self.h_handle(
                    SplitGroup::Left,
                    source_h + geometry::PANEL_GAP_VERTICAL / 2.0,
                    left_w,
                    height,
                    [self.splits.left[0], self.splits.left[1], 0.0],
                    cx,
                ));
            }
            columns.push(left.into_any_element());
        }

        let mut middle = div()
            .relative()
            .w(px(middle_w))
            .h(px(height))
            .flex()
            .flex_col()
            .gap(px(geometry::PANEL_GAP_VERTICAL));
        if top_visible {
            let mut top = div().relative().w_full().h(px(top_h)).flex().gap(px(geometry::PANEL_GAP)).overflow_hidden();
            if show_preview {
                top = top.child(
                    div()
                        .w(px(preview_w))
                        .flex_shrink_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(div().flex_1().min_h_0().child(self.expandable(
                            PanelId::Preview,
                            self.preview_panel.clone(),
                            cx,
                        )))
                        .child(self.transport.clone()),
                );
            }
            if show_transition {
                top = top.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(self.expandable(
                            PanelId::Transition,
                            self.transition_panel.clone(),
                            cx,
                        )),
                );
            }
            if show_preview && show_transition {
                top = top.child(self.v_handle(
                    SplitGroup::Top,
                    preview_w + geometry::PANEL_GAP / 2.0,
                    top_h,
                    middle_w,
                    [self.splits.top[0], self.splits.top[1], 0.0],
                    cx,
                ));
            }
            middle = middle.child(top);
        }
        if show_timeline {
            let mut timeline = div()
                .h(px(timeline_h))
                .flex()
                .flex_col()
                .child(self.media_toolbar(cx))
                .child(div().flex_1().min_h(px(0.0)).child(self.expandable(
                    PanelId::Timeline,
                    self.timeline_view.clone(),
                    cx,
                )));
            if visibility.keyframes_open {
                timeline = timeline.child(self.keyframe_strip(cx));
            }
            middle = middle.child(timeline);
        }
        if top_visible && show_timeline {
            middle = middle.child(self.h_handle(
                SplitGroup::Center,
                top_h + geometry::PANEL_GAP_VERTICAL / 2.0,
                middle_w,
                height,
                [self.splits.center[0], self.splits.center[1], 0.0],
                cx,
            ));
        }
        columns.push(middle.into_any_element());

        if right_visible {
            columns.push(
                div()
                    .w(px(right_w))
                    .h(px(height))
                    .child(self.expandable(
                        PanelId::EffectControls,
                        self.effect_panel.clone(),
                        cx,
                    ))
                    .into_any_element(),
            );
        }

        if visibility.ai_chat {
            columns.push(
                div()
                    .w(px(280.0))
                    .flex()
                    .flex_col()
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(design_tokens::border())
                    .bg(design_tokens::card())
                    .child(
                        div()
                            .h(px(36.0))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .px(px(12.0))
                            .border_b_1()
                            .border_color(design_tokens::border())
                            .text_size(px(12.0))
                            .text_color(design_tokens::foreground())
                            .child("Agent X"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .justify_center()
                            .px(px(24.0))
                            .text_center()
                            .text_size(px(11.0))
                            .text_color(design_tokens::muted_dim())
                            .child("Ask about your project, or describe an edit to perform."),
                    )
                    .child(
                        div()
                            .h(px(48.0))
                            .p(px(8.0))
                            .border_t_1()
                            .border_color(design_tokens::border())
                            .child(
                                div()
                                    .size_full()
                                    .rounded(px(6.0))
                                    .bg(design_tokens::muted())
                                    .border_1()
                                    .border_color(design_tokens::border())
                                    .px(px(10.0))
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.0))
                                    .text_color(design_tokens::muted_dim())
                                    .child("Message Agent X..."),
                            ),
                    )
                    .into_any_element(),
            );
        }

        let outer = div()
            .relative()
            .w_full()
            .flex()
            .flex_1()
            .pt(px(geometry::LAYOUT_TOP_PAD))
            .gap(px(geometry::PANEL_GAP))
            .children(columns);

        // Outer dividers sit in the 2px gaps; the hit area is widened to 8px
        // without disturbing the panel geometry.
        let outer = if left_visible {
            outer.child(self.v_handle(
                SplitGroup::OuterLeft,
                left_w + geometry::PANEL_GAP / 2.0,
                height,
                width,
                self.splits.outer,
                cx,
            ))
        } else {
            outer
        };
        let outer = if right_visible {
            outer.child(self.v_handle(
                SplitGroup::OuterRight,
                left_w + geometry::PANEL_GAP + middle_w + geometry::PANEL_GAP / 2.0,
                height,
                width,
                self.splits.outer,
                cx,
            ))
        } else {
            outer
        };

        outer.into_any_element()
    }
}

/// Resolve and dispatch one keyboard shortcut using engine truth.
///
/// This is attached to the root element's dispatch node, which is an ancestor
/// of every focusable child. A window-level listener registered from a sibling
/// canvas is never on the root→focus dispatch path and therefore never fires.
fn dispatch_shortcut(
    bridge: &Entity<EngineBridge>,
    keystroke: &gpui::Keystroke,
    window: &Window,
    app: &mut App,
) {
    let modifiers = keystroke.modifiers;
    let key = keystroke.key.as_str();
    // Bare combos are suppressed while a text field has focus (typing `c` in
    // media search must not silently split the selected clip).
    if window.focused(app).is_some() && !key.is_empty() {
        let bare = !modifiers.control
            && !modifiers.platform
            && !modifiers.alt
            && !modifiers.shift;
        if bare {
            return;
        }
    }
    let combo = if modifiers.control || modifiers.platform {
        if modifiers.shift {
            format!("mod+shift+{key}")
        } else if modifiers.alt {
            format!("mod+alt+{key}")
        } else {
            format!("mod+{key}")
        }
    } else {
        key.to_string()
    };
    let (playing, target) = {
        let guard = bridge.read(app);
        let project = guard.project_snapshot();
        let target = if combo == "c" && project.ui.selection.len() == 1 {
            project.clips.get(&project.ui.selection[0]).and_then(|clip| {
                let at = project.ui.playhead_time;
                if at > clip.display.from && at < clip.display.to {
                    Some((clip.id.clone(), at))
                } else {
                    None
                }
            })
        } else {
            None
        };
        (guard.is_playing(), target)
    };
    // Project I/O uses native dialogs through the backend connector, not an
    // EditorCommand (the engine owns persistence but the shell owns paths).
    if combo == "mod+s" || combo == "mod+o" {
        app.stop_propagation();
        if combo == "mod+s" {
            bridge.update(app, |bridge, cx| bridge.prompt_and_save_project(cx));
        } else {
            bridge.update(app, |bridge, cx| bridge.prompt_and_load_project(cx));
        }
        return;
    }
    let target = target.as_ref().map(|(id, at)| (id.as_str(), *at));
    if let Some(command) = crate::ui::shortcut_model::resolve(&combo, playing, target) {
        app.stop_propagation();
        bridge.update(app, |bridge, cx| bridge.dispatch(command, cx));
    }
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // GPUI requires `window.on_key_event` / `window.on_mouse_event` to be
        // called during the PAINT phase (`debug_assert_paint`). Calling them
        // directly here (request_layout) panics at runtime with
        // "this method can only be called during paint". Register them from a
        // zero-size canvas element's paint callback instead; the typed model
        // still owns every combo and the command is built from engine truth.
        let drag_entity = cx.entity();
        let drag_active = self.drag.is_some();
        let listener_canvas = gpui::canvas(
            |_: gpui::Bounds<Pixels>, _: &mut Window, _: &mut App| (),
            move |_: gpui::Bounds<Pixels>, _: (), window: &mut Window, _app: &mut App| {
                // Mouse drag listeners are genuinely window-scope and belong here.
                // Keyboard shortcuts must NOT be registered here: this canvas is
                // a zero-size sibling whose dispatch node is never an ancestor of
                // the focused element, so its listener is never on a key dispatch
                // path. `AppShell::render` attaches those to the root element.
                // While a divider is held, track the pointer at window scope so
                // the drag continues even outside the slim handle.
                if drag_active {
                    let entity = drag_entity.clone();
                    let entity_up = entity.clone();
                    window.on_mouse_event(
                        move |event: &MouseMoveEvent,
                              _phase: DispatchPhase,
                              _window: &mut Window,
                              app: &mut App| {
                            entity.update(app, |shell, cx| {
                                if let Some(drag) = shell.drag.clone() {
                                    shell.apply_drag(&drag, event.position, cx);
                                }
                            });
                        },
                    );
                    window.on_mouse_event(
                        move |_event: &MouseUpEvent,
                              _phase: DispatchPhase,
                              _window: &mut Window,
                              app: &mut App| {
                            entity_up.update(app, |shell, cx| {
                                if shell.drag.take().is_some() {
                                    cx.notify();
                                }
                            });
                        },
                    );
                }
            },
        )
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .w(px(0.0))
        .h(px(0.0));

        self.update_video_surface_visibility(cx);

        let current_ws = self.navbar.read(cx).workspace().to_string();
        let body_content = match current_ws.as_str() {
            "Color" => self.color_workspace(window, cx),
            "Audio" => self.audio_workspace(window, cx),
            "Agenting" => self.agenting_workspace(window, cx),
            _ => self.body(window, cx),
        };

        let mut root = div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(design_tokens::background())
            .text_color(design_tokens::foreground())
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                dispatch_shortcut(&this.bridge, &event.keystroke, window, cx);
            }))
            .child(listener_canvas)
            .child(self.navbar.clone())
            .child(body_content);
        if self.visibility.read(cx).menu_rails_open && self.expanded.is_none() {
            let rails_drawer = div()
                .absolute()
                .left(px(0.0))
                .top(px(geometry::NAVBAR_HEIGHT))
                .bottom(px(0.0))
                .w(px(288.0))
                .bg(design_tokens::card())
                .border_r_1()
                .border_color(design_tokens::border())
                .shadow_lg()
                .child(self.menu_rails.clone());
            root = root.child(rails_drawer);
        }
        if self.visibility.read(cx).scopes_open && self.expanded.is_none() {
            root = root.child(self.scopes_overlay(cx));
        }
        if self.expanded.is_some() {
            root = root.child(self.expanded_overlay(window, cx));
        }
        if self.visibility.read(cx).window_menu_open {
            root = root.child(self.window_dropdown_overlay(cx));
        }
        if self.visibility.read(cx).export_popover_open {
            root = root.child(self.export_popover_overlay(cx));
        }
        if self.visibility.read(cx).clip_context_open {
            let vis = self.visibility.read(cx).clone();
            let snapshot = self.bridge.read(cx).project_snapshot();
            let captured = crate::ui::panel_48_menu_patch::captured();
            let cap = captured.as_deref();
            let acts = crate::ui::context_menu_actions::clip_actions(&snapshot, cap);
            let labels = crate::ui::context_menu_actions::label_actions(&snapshot);
            let flags = crate::ui::context_menu_actions::checked_flags(&snapshot, cap);
            let ripple = crate::ui::panel_48_menu_patch::ripple_state();
            root = root.child(crate::ui::context_menus::render_clip_context_menu(
                vis.clip_context_origin, vis.label_submenu_open, &acts, &labels, &flags, ripple.as_ref(), cx,
                |this, cx| { crate::ui::panel_48_menu_patch::clear(); crate::ui::panel_48_menu_patch::clear_ripple(); this.visibility.update(cx, |v, cx| { v.clip_context_open = false; v.label_submenu_open = false; cx.notify(); }); },
                |this, cx| this.visibility.update(cx, |v, cx| { v.label_submenu_open = !v.label_submenu_open; cx.notify(); }),
                |this, action, cx| crate::ui::context_menu_actions::dispatch(action, &this.bridge, cx),
            ));
        }
        if self.visibility.read(cx).track_context_open {
            let origin = self.visibility.read(cx).track_context_origin;
            let acts = crate::ui::context_menu_actions::track_actions(&self.bridge.read(cx).project_snapshot());
            root = root.child(crate::ui::context_menus::render_track_context_menu(
                origin, &acts, cx,
                |this, cx| this.visibility.update(cx, |v, cx| { v.track_context_open = false; cx.notify(); }),
                |this, action, cx| crate::ui::context_menu_actions::dispatch(action, &this.bridge, cx),
            ));
        }
        if self.visibility.read(cx).shortcuts_dialog_open {
            root = root.child(self.shortcuts_dialog_overlay(cx));
        }
        if let Some(notice) = self.bridge.read(cx).notice().map(str::to_owned) {
            let notice_bridge = self.bridge.clone();
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(12.0))
                    .right(px(16.0))
                    .max_w(px(420.0))
                    .px(px(12.0))
                    .py(px(8.0))
                    .bg(design_tokens::card())
                    .text_color(design_tokens::foreground())
                    .border_1()
                    .border_color(design_tokens::border())
                    .text_size(px(11.0))
                    .child(notice)
                    .id("backend-notice")
                    .on_click(cx.listener(move |_, _, _, cx| {
                        notice_bridge.update(cx, |bridge, cx| bridge.clear_notice(cx));
                    })),
            );
        }
        root
    }
}
