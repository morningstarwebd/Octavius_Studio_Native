//! Stateful, interactive panel chrome matching `verify/n1-react-golden.png`.
//! Every visible control dispatches a real `EditorCommand` through the bridge
//! or updates local UI state that is reflected on the next frame.

use crate::bridge::BridgeEntity;
use crate::design_tokens;
use crate::ui::effect_controls_model as effect_model;
use crate::ui::effect_controls_patch as effect_patch;
use crate::ui::keyframes_panel::keyframes_actions as kf_actions;
use crate::ui::keyframes_panel::keyframes_actions::KeyframeControl;
use crate::ui::media_bin;
use crate::ui::media_bin_model::{
    group_has_rows, partition_unfiled, AssetRowDto, GROUP_LABELS,
};
use crate::ui::transition_patch::Notice;
use gpui::{
    div, img, px, AnyElement, Context, CursorStyle, Div, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, ObjectFit, ParentElement, Render, RenderImage,
    SharedString, Stateful, StatefulInteractiveElement, Styled, StyledImage, Window,
};
use octavius_core::commands::EditorCommand;
use std::sync::Arc;

pub const SOURCE_MONITOR: &str = "Source: No clip selected";
pub const SOURCE_EMPTY_HINT: &str = "Select a media asset to open in Source";
pub const SOURCE_TIMECODE_EMPTY: &str = "--:--:--:--";
pub const SOURCE_FRAME_EMPTY: &str = "Frame -- / --";
pub const SOURCE_MEDIA_MIN_H: f32 = 120.0;
pub const SOURCE_SCRUBBER_H: f32 = 24.0;
pub const SOURCE_TRANSPORT_BTN_SIZE: f32 = 28.0;

pub const CREATE_NEW_ITEMS: [&str; 3] = ["Folder", "Adjustment Layer", "Color Matte"];
pub const MEDIA_EMPTY_TITLE: &str = "Import media to get started";
pub const MEDIA_EMPTY_BODY: &str = "Videos, images and audio â€” or drag files anywhere in this panel.";

pub const MEDIA: &str = "Media";
pub const PREVIEW: &str = "Program Monitor";
pub const TRANSITION: &str = "Transitions";
pub const EFFECT_CONTROLS: &str = "Effect Controls";
pub const TIMECODE: &str = "00:00:00:00";

pub const EFFECT_CONTROLS_TABS: [&str; 4] = ["Effect Controls", "Text", "Subtitle", "Recording"];
pub const EFFECT_CONTROLS_EMPTY: &str = "Select a clip to see properties";
pub const EFFECT_SECTIONS_ORDER: [&str; 8] = [
    "Color",
    "Motion",
    "Opacity",
    "Adjustments",
    "Audio",
    "Crop",
    "Applied Effects",
    "Clip Info",
];
pub const TEXT_SECTIONS_ORDER: [&str; 9] = [
    "Edit",
    "Presets",
    "Format",
    "Spacing",
    "Colors",
    "Effects",
    "Background",
    "Transform",
    "Animations",
];
pub const TEXT_EMPTY: &str = "Select a text or caption clip";
pub const SUBTITLE_TABS: [&str; 3] = ["Edit", "Animations", "Presets"];
pub const SUBTITLE_EMPTY: &str = "Select a caption clip";
pub const PROPERTY_ROW_LABEL_W: f32 = 72.0;
pub const PROPERTY_ROW_SLIDER_H: f32 = 2.0;
pub const PROPERTY_ROW_NUMERIC_W: f32 = 52.0;
pub const PROPERTY_ROW_UNIT_W: f32 = 24.0;
pub const PROPERTY_ROW_RESET_SIZE: f32 = 8.0;
pub const SUBTITLE_DEFAULT_BOX_OPACITY: f32 = 80.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKind {
    Source,
    Media,
    Preview,
    Transition,
    EffectControls,
}

/// One entity per panel. Local state is only UI state; project truth stays in
/// the Store and is read through `BridgeEntity`.
pub struct InteractivePanel {
    kind: PanelKind,
    pub(crate) bridge: BridgeEntity,
    pub(crate) tab: usize,
    apply_at: usize,
    pub(crate) selected_transition: Option<usize>,
    search_transition: String,
    selected_anim: Option<usize>,
    selected_preset: Option<usize>,
    pub(crate) selected_kf_prop: Option<usize>,
    pub(crate) kf_timeline_open: bool,
    /// P11: keyframe selected by clicking a lane diamond; empty until then.
    pub(crate) kf_selected_keyframe: Option<String>,
    /// P11: ▤ visible local strip state (shell strip ownership blocks a real dock).
    pub(crate) kf_strip_open: bool,
    /// P11: curve staging draft (committed + preview track), engine-owned truth.
    pub(crate) kf_ui: kf_actions::KeyframeUiState,
    view: usize,
    /// Drawer state: DISSOLVE and the four Film Impact groups.
    dissolve_open: bool,
    groups_open: [bool; 4],
    /// Drawer state for the Effect Controls property stack.
    properties_open: bool,
    /// Context menu for Create New (Folder, Adjustment Layer, Color Matte).
    pub create_menu_open: bool,
    /// P01 media bin: local filter text and selected upload id. Project truth
    /// (uploads/folders) stays in the engine Store.
    pub media_search: String,
    pub selected_asset_id: Option<String>,
    /// Engine decline surfaced to the user (React uses a sonner toast).
    pub media_error: Option<String>,
    pub transition_notice: Option<Notice>,
    pub source_notice: Option<crate::ui::source_monitor_model::Notice>,
    pub source_muted: bool,
    /// Source-local marks in media time (React keeps these component-local).
    pub source_mark_in: Option<f64>,
    pub source_mark_out: Option<f64>,
    /// Clip id the marks belong to; a different selection must not inherit them.
    pub source_marks_clip: Option<String>,
    pub recording_section: usize,
    /// GPUI 0.2.2 has no text-input element; a focused div with key handling
    /// reproduces the React search box behaviour.
    pub search_focus: FocusHandle,
    // Effect Controls section drawers (order: Color, Motion, Opacity, Adjustments, Audio, Crop, Applied Effects, Clip Info)
    pub sec_color_open: bool,
    pub sec_motion_open: bool,
    pub sec_opacity_open: bool,
    pub sec_adjustments_open: bool,
    pub sec_time_remap_open: bool,
    pub sec_audio_open: bool,
    pub sec_crop_open: bool,
    pub sec_applied_open: bool,
    pub sec_clip_info_open: bool,
    // Text panel section drawers (Edit, Presets, Format, Spacing, Colors, Effects, Background, Transform, Animations)
    pub text_edit_open: bool,
    pub text_presets_open: bool,
    pub text_format_open: bool,
    pub text_spacing_open: bool,
    pub text_colors_open: bool,
    pub text_effects_open: bool,
    pub text_background_open: bool,
    pub text_transform_open: bool,
    pub text_animations_open: bool,
    // Subtitle panel state
    pub subtitle_subtab: usize,
    pub sub_settings_open: bool,
    pub sub_colors_open: bool,
    pub sub_box_opacity: f32,
    /// Program Monitor: last presented decoded still, released from the GPUI
    /// sprite atlas when a new frame replaces it.
    preview_key: Option<String>,
    preview_image: Option<Arc<RenderImage>>,
}

impl InteractivePanel {
    /// Verification-only tab selection for reproducible capture states.
    pub fn select_tab_for_verify(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.tab = tab;
        cx.notify();
    }

    /// Verification-only subtitle sub-tab selection for reproducible captures.
    pub fn select_subtab_for_verify(&mut self, subtab: usize, cx: &mut Context<Self>) {
        self.subtitle_subtab = subtab;
        cx.notify();
    }

    pub fn new(kind: PanelKind, bridge: BridgeEntity, cx: &mut Context<Self>) -> Self {
        Self {
            search_focus: cx.focus_handle(),
            kind,
            bridge,
            tab: 0,
            apply_at: 0,
            selected_transition: None,
            search_transition: String::new(),
            selected_anim: None,
            selected_preset: None,
            selected_kf_prop: None,
            kf_timeline_open: false,
            kf_selected_keyframe: None,
            kf_strip_open: false,
            kf_ui: kf_actions::KeyframeUiState::default(),
            view: 0,
            dissolve_open: true,
            groups_open: [false; 4],
            properties_open: false,
            create_menu_open: false,
            media_search: String::new(),
            selected_asset_id: None,
            media_error: None,
            transition_notice: None,
            source_notice: None,
            source_muted: false,
            source_mark_in: None,
            source_mark_out: None,
            source_marks_clip: None,
            recording_section: 0,
            // Effect Controls defaults: Adjustments and Crop default CLOSED; others OPEN.
            sec_color_open: true,
            sec_motion_open: true,
            sec_opacity_open: true,
            sec_adjustments_open: false,
            // Time Remapping is a nested, collapsed section in React.
            sec_time_remap_open: false,
            sec_audio_open: true,
            sec_crop_open: false,
            sec_applied_open: true,
            sec_clip_info_open: false,
            // Text panel defaults: Edit, Format OPEN; Spacing, Presets, Styling CLOSED.
            text_edit_open: true,
            text_presets_open: false,
            text_format_open: true,
            text_spacing_open: false,
            text_colors_open: false,
            text_effects_open: false,
            text_background_open: false,
            text_transform_open: false,
            text_animations_open: false,
            // Subtitle defaults: Edit subtab (0), Settings & Colors open, box opacity 80 (0.8).
            subtitle_subtab: 0,
            sub_settings_open: true,
            sub_colors_open: true,
            sub_box_opacity: 80.0,
            preview_key: None,
            preview_image: None,
        }
    }

    fn dispatch(&mut self, command: EditorCommand, cx: &mut Context<Self>) {
        self.bridge.update(cx, |bridge, cx| {
            bridge.dispatch(command, cx);
        });
    }

    fn playhead(&self, cx: &Context<Self>) -> f64 {
        self.bridge.read(cx).playhead_ms()
    }

    fn playing(&self, cx: &Context<Self>) -> bool {
        self.bridge.read(cx).is_playing()
    }

    /// Engine-owned uploads projected onto render rows. `AddUpload` prepends,
    /// so the stored order is already the React display order.
    fn asset_rows(&self, cx: &Context<Self>) -> Vec<AssetRowDto> {
        self.bridge
            .read(cx)
            .project_snapshot()
            .uploads
            .iter()
            .map(AssetRowDto::from_upload)
            .collect()
    }

    fn select_asset(&mut self, id: String, cx: &mut Context<Self>) {
        self.selected_asset_id = Some(id);
        cx.notify();
    }

    /// Double-click / hover `+` / context action. Uses the canonical engine
    /// drop operation rather than a hand-built `AddClip`.
    fn add_asset_to_timeline(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(row) = self.asset_rows(cx).into_iter().find(|row| row.id == id) else {
            return;
        };
        let file_type = match row.upload_type {
            octavius_core::model::UploadType::Audio => "audio",
            octavius_core::model::UploadType::Image => "image",
            octavius_core::model::UploadType::Adjustment => "adjustment",
            octavius_core::model::UploadType::ColorMatte => "colormatte",
            octavius_core::model::UploadType::Video => "video",
        };
        let duration_ms = row.duration_secs * 1000.0;
        let intent = octavius_app::timeline_ops::drop::DropIntent {
            asset_id: row.id.clone(),
            name: row.name.clone(),
            file_type: file_type.to_string(),
            src: row.playable_src.clone(),
            duration_ms,
            source_in_ms: Some(0.0),
            source_out_ms: Some(duration_ms),
            width: row.width as f64,
            height: row.height as f64,
            fps: 0.0,
            drop_time_ms: None,
            target_track_id: None,
            color: row.color.clone(),
        };
        let outcome = self.bridge.update(cx, |bridge, cx| bridge.drop_media(intent, cx));
        self.media_error = if outcome.success {
            self.selected_asset_id = Some(id);
            None
        } else {
            outcome.error
        };
        cx.notify();
    }

    /// Create New items. The web build asks for a folder name via `prompt`;
    /// GPUI 0.2.2 has no dialog primitive, so a deterministic numbered name
    /// is used (recorded as an approximation in the ledger).
    fn create_asset(&mut self, index: usize, cx: &mut Context<Self>) {
        use octavius_core::model::{ProjectFolder, UploadType, UploadedFile};
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let id = format!("asset-{stamp}");
        let command = match index {
            0 => {
                let count = self.bridge.read(cx).project_snapshot().folders.len() + 1;
                EditorCommand::AddFolder {
                    folder: ProjectFolder {
                        id,
                        name: format!("Folder {count}"),
                        created_at: stamp as i64,
                    },
                }
            }
            _ => {
                let (upload_type, label, color) = if index == 1 {
                    (UploadType::Adjustment, "Adjustment Layer", None)
                } else {
                    (UploadType::ColorMatte, "Color Matte", Some("#3b82f6".to_string()))
                };
                let count = self
                    .asset_rows(cx)
                    .iter()
                    .filter(|row| row.upload_type == upload_type)
                    .count()
                    + 1;
                EditorCommand::AddUpload {
                    upload: UploadedFile {
                        id,
                        file_name: format!("{label} {count}"),
                        file_path: String::new(),
                        file_size: 0,
                        content_type: "image/png".to_string(),
                        upload_type,
                        object_url: String::new(),
                        status: "completed".to_string(),
                        progress: 100.0,
                        created_at: stamp as i64,
                        duration: Some(5.0),
                        width: Some(1920),
                        height: Some(1080),
                        fps: None,
                        color,
                        folder_id: None,
                        probe: None,
                        persist_status: None,
                        asset_ref: None,
                        decode_strategy: None,
                        native_path: None,
                        source_url: None,
                    },
                }
            }
        };
        self.dispatch(command, cx);
        self.create_menu_open = false;
        cx.notify();
    }

    /// Verification-only seed matching the React `acs_project_v1` fixture.
    /// `AddUpload` prepends, so dispatch in reverse display order.
    pub fn seed_verify_assets(&mut self, cx: &mut Context<Self>) {
        use octavius_core::model::{UploadType, UploadedFile};
        let snapshot = self.bridge.read(cx).project_snapshot();
        if snapshot.uploads.iter().any(|u| u.file_name == "test-video.mp4") {
            return;
        }
        let assets = [
            ("a1", "test-audio.wav", UploadType::Audio, 8.0, None, None, None),
            ("v2", "test-video-2.mp4", UploadType::Video, 5.0, Some(1280), Some(720), None),
            ("v1", "test-video.mp4", UploadType::Video, 6.0, Some(1280), Some(720), None),
        ];
        for (id, name, upload_type, duration, width, height, fps) in assets {
            self.dispatch(
                EditorCommand::AddUpload {
                    upload: UploadedFile {
                        id: id.to_string(),
                        file_name: name.to_string(),
                        file_path: String::new(),
                        file_size: 1_024_000,
                        content_type: if upload_type == UploadType::Audio {
                            "audio/wav".to_string()
                        } else {
                            "video/mp4".to_string()
                        },
                        upload_type,
                        object_url: "http://127.0.0.1:3000/__audit/test-video.mp4".to_string(),
                        status: "completed".to_string(),
                        progress: 100.0,
                        created_at: 0,
                        duration: Some(duration),
                        width,
                        height,
                        fps,
                        color: None,
                        folder_id: None,
                        probe: None,
                        persist_status: None,
                        asset_ref: None,
                        decode_strategy: None,
                        native_path: Some(format!("D:/media/{name}")),
                        source_url: None,
                    },
                },
                cx,
            );
        }
    }
}

/// Studio card surface: fills expandable card shell.
fn panel(body: impl IntoElement) -> impl IntoElement {
    div()
        .size_full()
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(body)
}

fn separator() -> impl IntoElement {
    div().w(px(1.0)).h(px(14.0)).bg(design_tokens::border())
}

impl InteractivePanel {
    /// Panel header. When tabs are supplied they are real clickable buttons.
    fn header(
        &self,
        title: &'static str,
        tabs: &[&'static str],
        height: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut bar = div()
            .h(px(height))
            .w_full()
            .flex()
            .items_center()
            .gap(px(4.0))
            .px(px(6.0))
            .bg(design_tokens::muted())
            .border_b_1()
            .border_color(design_tokens::border())
            .text_size(px(11.0));
        if tabs.is_empty() {
            bar = bar.child(
                div()
                    .px(px(4.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(design_tokens::foreground())
                    .child(title),
            );
        } else {
            for (index, tab) in tabs.iter().enumerate() {
                let active = self.tab == index;
                bar = bar.child(
                    div()
                        .id(SharedString::from(format!("tab-{}-{}", title, index)))
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(4.0))
                        .bg(if active {
                            gpui::rgba(0x202027FF)
                        } else {
                            gpui::rgba(0x00000000)
                        })
                        .border_1()
                        .border_color(if active {
                            gpui::rgba(0x34343EFF)
                        } else {
                            gpui::rgba(0x00000000)
                        })
                        .hover(|s| if !active { s.bg(gpui::rgba(0xFFFFFF0A)) } else { s })
                        .font_weight(if active {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if active {
                            design_tokens::foreground()
                        } else {
                            design_tokens::muted_dim()
                        })
                        .cursor(CursorStyle::PointingHand)
                        .child(*tab)
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            this.tab = index;
                            cx.notify();
                        })),
                );
            }
        }
        bar
    }

    /// Source transport button with a typed engine command and explicit size.
    fn action_sized(
        &self,
        id: &'static str,
        glyph: &'static str,
        width: f32,
        height: f32,
        command: EditorCommand,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w(px(width))
            .h(px(height))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.0))
            .text_size(px(12.0))
            .text_color(design_tokens::muted_foreground())
            .hover(|s| s.bg(gpui::rgba(0xFFFFFF15)).text_color(gpui::rgba(0xFFFFFFFF)))
            .child(glyph)
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.dispatch(command.clone(), cx);
            }))
    }

    /// Source transport button (standard 28x28px).
    fn action(
        &self,
        id: &'static str,
        glyph: &'static str,
        command: EditorCommand,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.action_sized(id, glyph, 28.0, 28.0, command, cx)
    }

    fn source(&self, cx: &mut Context<Self>) -> AnyElement {
        let project = self.bridge.read(cx).project_snapshot();
        // React resets Source marks whenever the source changes. Key them by
        // clip id so a stale mark can never insert an unrequested range.
        let selected = if project.ui.selection.len() == 1 {
            project.ui.selection[0].as_str()
        } else {
            ""
        };
        let marks = if self.source_marks_clip.as_deref() == Some(selected) && !selected.is_empty() {
            (self.source_mark_in, self.source_mark_out)
        } else {
            (None, None)
        };
        let dto = crate::ui::source_monitor_model::from_project(&project, marks.0, marks.1);
        crate::ui::source_monitor::render_source_panel(
            dto.as_ref(),
            self.source_notice.as_ref(),
            self.source_muted,
            self.playhead(cx),
            self.playing(cx),
            cx,
            |this, action, cx| crate::ui::source_monitor::apply_source_action(this, action, cx),
        )
    }

    /// Open the native file picker and import through the backend connector.
    fn prompt_import(&mut self, cx: &mut Context<Self>) {
        self.bridge
            .update(cx, |bridge, cx| bridge.prompt_and_import_media(cx));
    }

    fn media(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut body = div().size_full().min_h(px(0.0)).flex().flex_col().overflow_hidden()
            .child(crate::ui::media_panel::render_media_tabs(
                self.tab,
                cx,
                |this, tab_idx, cx| {
                    this.tab = tab_idx;
                    cx.notify();
                },
            ));

        if self.tab == 0 {
            body = body
                .child(crate::ui::media_panel::render_media_toolbar(
                    &self.media_search,
                    self.view,
                    &self.search_focus,
                    cx,
                    |this, cx| {
                        this.prompt_import(cx);
                    },
                    |this, view, cx| {
                        this.view = view;
                        cx.notify();
                    },
                    |this, event, cx| {
                        let key = event.keystroke.key.as_str();
                        if key == "backspace" {
                            this.media_search.pop();
                        } else if key == "escape" {
                            this.media_search.clear();
                        } else if key.chars().count() == 1
                            && !event.keystroke.modifiers.control
                            && !event.keystroke.modifiers.alt
                            && !event.keystroke.modifiers.platform
                        {
                            this.media_search.push_str(key);
                        }
                        cx.notify();
                    },
                ));

            if let Some(error) = self.media_error.clone() {
                body = body.child(
                    div()
                        .w_full()
                        .flex_shrink_0()
                        .px(px(12.0))
                        .py(px(6.0))
                        .text_size(px(10.0))
                        .text_color(design_tokens::destructive())
                        .child(error),
                );
            }

            let rows = self.asset_rows(cx);
            let search = self.media_search.clone();
            let groups = partition_unfiled(&rows, &search);
            let has_uploads = !rows.is_empty();
            let has_match = groups.iter().any(|group| group_has_rows(group));
            let selected = self.selected_asset_id.clone();
            let on_select = |this: &mut Self, id: String, cx: &mut Context<Self>| {
                this.select_asset(id, cx);
            };
            let on_add = |this: &mut Self, id: String, cx: &mut Context<Self>| {
                this.add_asset_to_timeline(id, cx);
            };
            let actions = (on_select, on_add);
            let list = if !has_uploads {
                crate::ui::media_panel::render_media_empty_state(cx, |this, cx| {
                    this.dispatch(EditorCommand::SetUploadModal { show: true }, cx);
                })
            } else if !has_match {
                media_bin::render_no_match(&search)
            } else {
                let mut container = div()
                    .id("media-asset-container")
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .overflow_y_scroll();
                for (index, group) in groups.iter().enumerate() {
                    if group_has_rows(group) {
                        container = container.child(media_bin::render_group(
                            GROUP_LABELS[index],
                            group,
                            self.view,
                            selected.as_deref(),
                            cx,
                            actions,
                        ));
                    }
                }
                container.into_any_element()
            };
            body = body.child(list).child(crate::ui::media_panel::render_create_new_footer(
                self.create_menu_open,
                cx,
                |this, cx| {
                    this.create_menu_open = !this.create_menu_open;
                    cx.notify();
                },
                |this, item_idx, cx| {
                    this.create_asset(item_idx, cx);
                },
            ));
        } else {
            body = body.child(crate::ui::media_panel::render_effects_catalogue());
        }
        panel(body).into_any_element()
    }

    fn preview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // A real decoded still is presented whenever a clip is under the
        // playhead and its native media source can be resolved.
        if let Some(frame) = self.bridge.read(cx).preview_frame().cloned() {
            if self.preview_key.as_deref() != Some(frame.key.as_str()) {
                if let Some(previous) = self.preview_image.take() {
                    let _ = window.drop_image(previous);
                }
                self.preview_key = Some(frame.key.clone());
                self.preview_image = Some(frame.image.clone());
            }
            return div()
                .relative()
                .size_full()
                .flex()
                .flex_col()
                .child(
                    div().absolute().left(px(12.0)).top(px(8.0))
                        .text_size(px(11.0)).text_color(design_tokens::foreground())
                        .child(PREVIEW),
                )
                .child(
                    div().flex_1().w_full().flex().items_center().justify_center().overflow_hidden()
                        .child(
                            img(frame.image.clone())
                                .w_full()
                                .h_full()
                                .object_fit(ObjectFit::Contain),
                        ),
                )
                .into_any_element();
        }

        div().relative().size_full().flex().flex_col()
            .child(
                div().absolute().left(px(12.0)).top(px(8.0))
                    .text_size(px(11.0)).text_color(design_tokens::foreground())
                    .child(PREVIEW),
            )
            .child(
                div().flex_1().w_full().flex().items_center().justify_center().py(px(16.0))
                    .child(
                        div().w(px(216.0)).h_full().flex().flex_col()
                            .items_center().justify_center().gap(px(14.0))
                            .border_1().border_dashed().border_color(design_tokens::border())
                            .rounded(px(4.0))
                            .id("preview-upload")
                            .on_click(cx.listener(|this, _, _, cx| this.prompt_import(cx)))
                            .child(
                                div().w(px(40.0)).h(px(40.0)).flex().items_center().justify_center()
                                    .rounded(px(8.0)).bg(design_tokens::primary())
                                    .text_size(px(22.0)).text_color(design_tokens::background())
                                    .child("+"),
                            )
                            .child(
                                div().flex().flex_col().items_center().gap(px(4.0)).text_center()
                                    .child(div().text_size(px(12.0))
                                        .text_color(design_tokens::muted_foreground()).child("Click to upload"))
                                    .child(div().text_size(px(10.0))
                                        .text_color(design_tokens::muted_dim())
                                        .child("Import media from the Media panel")),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn transition(&self, cx: &mut Context<Self>) -> AnyElement {
        const TABS: [&str; 3] = ["Transitions", "Keyframes", "Curve"];

        if self.tab == 1 || self.tab == 2 {
            let body = div().size_full().flex().flex_col().child(self.header(TRANSITION, &TABS, 36.0, cx));
            let project = self.bridge.read(cx).project_snapshot();
            let clip_name = project.ui.selection.first().and_then(|id| project.clips.get(id)).map(|c| c.name.as_str());
            if self.tab == 1 {
                let kf_panel = crate::ui::keyframes_panel::render_keyframes_panel(
                    clip_name, self.selected_kf_prop, self.kf_timeline_open, cx,
                    |this, cx| kf_actions::on_control(this, KeyframeControl::ToggleTimeline, cx),
                    |this, idx, cx| kf_actions::on_control(this, KeyframeControl::SelectProperty(idx), cx),
                    |this, cx| kf_actions::on_control(this, KeyframeControl::PrevKeyframe, cx),
                    |this, cx| kf_actions::on_control(this, KeyframeControl::AddKeyframe, cx),
                    |this, cx| kf_actions::on_control(this, KeyframeControl::NextKeyframe, cx),
                    |this, cx| kf_actions::on_control(this, KeyframeControl::DeleteKeyframe, cx),
                    |this, cx| kf_actions::on_control(this, KeyframeControl::DuplicateKeyframe, cx), |this, cx| kf_actions::on_control(this, KeyframeControl::ToggleStrip, cx),
                );
                return panel(body.child(kf_panel)).into_any_element();
            }
            let curve_panel = crate::ui::keyframes_panel::render_curve_panel(
                clip_name, cx, |this, cx| kf_actions::on_control(this, KeyframeControl::CurveAddKeyframes, cx), |this, cx| kf_actions::on_control(this, KeyframeControl::CurveReset, cx),
                |this, cx| kf_actions::on_control(this, KeyframeControl::CurveRevert, cx), |this, cx| kf_actions::on_control(this, KeyframeControl::CurveApply, cx),
            );
            return panel(body.child(curve_panel)).into_any_element();
        }

        // Subtab 0: Transitions
        let body = div().size_full().flex().flex_col()
            .child(self.header(TRANSITION, &TABS, 36.0, cx));
        let project = self.bridge.read(cx).project_snapshot();
        let has_target = project.ui.selection.first().is_some();

        let tr_panel = crate::ui::transitions_panel::render_transitions_panel(
            &self.search_transition,
            self.selected_transition,
            has_target,
            &self.bridge,
            cx,
            |this, idx, kind, cx| crate::ui::transition_apply::on_row_click(this, idx, kind, cx),
        );
        let notice = crate::ui::transition_apply::notice_element(self.transition_notice.as_ref());
        panel(body.child(notice).child(tr_panel)).into_any_element()
    }

    fn effect_property_row(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        label: &'static str,
        val: f32,
        min: f32,
        max: f32,
        unit: &'static str,
    ) -> impl IntoElement {
        // Thin adapter: the render lives in effect_controls_rows, and the
        // command is rebuilt from the authoritative selection at event time.
        crate::ui::effect_controls_rows::render_property_row(
            window,
            cx,
            label,
            val,
            min,
            max,
            unit,
            move |this: &mut Self, next: f64, cx: &mut Context<Self>| {
                // React dispatchEdit/dispatchTransform iterate every selected id.
                let ids = this.bridge.read(cx).project_snapshot().ui.selection.clone();
                for clip_id in ids {
                    let Some(patch) = effect_patch::property_patch(
                        &clip_id,
                        label,
                        next,
                        min as f64,
                        max as f64,
                    ) else {
                        continue;
                    };
                    this.dispatch(patch.into_command(), cx);
                }
            },
        )
    }

    fn effect_section_header(
        id: &'static str,
        title: &'static str,
        open: bool,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .w_full()
            .h(px(26.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(8.0))
            .bg(design_tokens::muted())
            .border_b_1()
            .border_color(design_tokens::border())
            .cursor(CursorStyle::PointingHand)
            .text_size(px(9.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(design_tokens::muted_foreground())
            .child(if open { "âŒ„" } else { "â€º" })
            .child(title)
    }

    fn effect_controls(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut body = div().size_full().flex().flex_col()
            .child(crate::ui::effect_controls::render_effect_tabs(
                self.tab,
                cx,
                |this, tab_idx, cx| {
                    this.tab = tab_idx;
                    cx.notify();
                },
            ));

        let project = self.bridge.read(cx).project_snapshot();
        let selected_clip = project
            .ui
            .selection
            .first()
            .and_then(|id| project.clips.get(id));

        if self.tab == 0 {
            // Tab 0: Effect Controls
            if let Some(clip) = selected_clip {
                let name = if clip.name.is_empty() {
                    SharedString::from(format!("{:?} Clip", clip.clip_type))
                } else {
                    SharedString::from(clip.name.clone())
                };
                let type_label = format!("{:?}", clip.clip_type).to_uppercase();
                // R12: single typed owner for every string and value in this
                // inspector. Mirrors React's EffectControlsInner section order.
                let dto = effect_model::EffectControlsDto::from_clip(clip);

                let mut inspector = div().id("clip-inspector").flex_1().w_full().flex().flex_col().overflow_y_scroll()
                    .child(
                        div().w_full().px(px(10.0)).py(px(8.0)).border_b_1().border_color(design_tokens::border())
                            .flex().items_center().justify_between()
                            .child(div().text_size(px(11.0)).font_weight(FontWeight::MEDIUM).text_color(design_tokens::foreground()).child(name.clone()))
                            .child(div().text_size(px(9.0)).font_weight(FontWeight::MEDIUM).text_color(design_tokens::muted_foreground())
                                .border_1().border_color(design_tokens::border()).rounded(px(3.0)).px(px(6.0)).py(px(2.0))
                                .child(type_label)),
                    );

                // Color is rendered by React only for colormatte clips. The
                // S001_base selection is a video clip, so it must be absent.
                if dto.is_colormatte {
                    inspector = inspector.child(
                        div().child(
                            Self::effect_section_header("sec-hdr-color", effect_model::SECTION_COLOR, self.sec_color_open)
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    this.sec_color_open = !this.sec_color_open;
                                    cx.notify();
                                })),
                        )
                    );
                    if self.sec_color_open {
                        inspector = inspector.child(
                            div().w_full().px(px(8.0)).py(px(6.0)).flex().items_center().gap(px(8.0))
                                .child(div().w(px(16.0)).h(px(16.0)).rounded(px(3.0)).bg(design_tokens::primary()))
                                .child(div().text_size(px(10.0)).text_color(design_tokens::muted_foreground()).child("Color Matte"))
                                .child(div().flex_1())
                                .child(div().text_size(px(10.0)).font_weight(FontWeight::MEDIUM).text_color(design_tokens::foreground()).child("#7C5CFF")),
                        );
                    }
                }

                // 2. Motion Section (default OPEN)
                inspector = inspector.child(
                    div().child(
                        Self::effect_section_header("sec-hdr-motion", effect_model::SECTION_MOTION, self.sec_motion_open)
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.sec_motion_open = !this.sec_motion_open;
                                cx.notify();
                            })),
                    )
                );
                if self.sec_motion_open && !dto.is_audio {
                    for row in &dto.motion {
                        inspector = inspector.child(self.effect_property_row(
                            window, cx,
                            row.label, row.value as f32, row.min as f32, row.max as f32, row.unit,
                        ));
                    }
                }

                // 3. Opacity Section (default OPEN)
                inspector = inspector.child(
                    div().child(
                        Self::effect_section_header("sec-hdr-opacity", effect_model::SECTION_OPACITY, self.sec_opacity_open)
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.sec_opacity_open = !this.sec_opacity_open;
                                cx.notify();
                            })),
                    )
                );
                if self.sec_opacity_open {
                    inspector = inspector.child(self.effect_property_row(
                        window, cx,
                        effect_model::ROW_OPACITY, dto.opacity as f32, 0.0, 100.0, "%",
                    ));
                    if !dto.is_audio {
                        // MaskEditor (mask-editor.tsx:191-281), rendered under
                        // Opacity for video/image/colormatte clips.
                        let masks_label = format!("{}{})", effect_model::MASKS_PREFIX, dto.mask_count);
                        inspector = inspector
                            .child(
                                div().w_full().px(px(8.0)).py(px(6.0)).flex().items_center().gap(px(8.0))
                                    .child(div().w(px(16.0)).h(px(16.0)).rounded(px(3.0)).bg(design_tokens::primary())
                                        .flex().items_center().justify_center()
                                        .text_size(px(8.0)).font_weight(FontWeight::BOLD)
                                        .text_color(design_tokens::foreground()).child("fx"))
                                    .child(div().text_size(px(10.0)).font_weight(FontWeight::MEDIUM)
                                        .text_color(design_tokens::foreground()).child(effect_model::ROW_MASK)),
                            )
                            .child(
                                div().w_full().px(px(8.0)).py(px(4.0)).flex().items_center().gap(px(8.0))
                                    .child(div().w(px(64.0)).text_size(px(9.0)).text_color(design_tokens::muted_foreground())
                                        .child(effect_model::ROW_BLEND_MODE))
                                    .child(div().flex_1().h(px(24.0)).px(px(8.0)).rounded(px(4.0))
                                        .bg(gpui::rgb(0x000000)).border_1().border_color(design_tokens::border())
                                        .flex().items_center().justify_between()
                                        .child(div().text_size(px(9.0)).text_color(design_tokens::foreground()).child(dto.blend_mode.clone()))
                                        .child(div().text_size(px(9.0)).text_color(design_tokens::muted_dim()).child("â–¾"))),
                            )
                            .child(
                                div().w_full().px(px(8.0)).py(px(4.0)).flex().items_center().justify_between()
                                    .child(div().flex().items_center().gap(px(6.0))
                                        .child(div().text_size(px(10.0)).text_color(design_tokens::muted_foreground()).child("â˜°"))
                                        .child(div().text_size(px(10.0)).font_weight(FontWeight::MEDIUM)
                                            .text_color(design_tokens::foreground()).child(masks_label)))
                                    .child(div().flex().items_center().gap(px(8.0))
                                        .child(div().text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("â—¯"))
                                        .child(div().text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("â–¢"))
                                        .child(div().text_size(px(10.0)).text_color(design_tokens::muted_dim()).child("âœŽ"))
                                        .child(div().text_size(px(10.0)).text_color(design_tokens::foreground()).child("âœ¦"))),
                            );
                        if dto.mask_count == 0 {
                            inspector = inspector.child(
                                div().w_full().px(px(8.0)).py(px(16.0)).text_center()
                                    .text_size(px(9.0)).text_color(design_tokens::muted_dim())
                                    .child(effect_model::MASKS_EMPTY_HELPER),
                            );
                        }
                        // Time Remapping is a nested EffectSection, collapsed by
                        // default in React. Expanding it exposes the donor's
                        // three Time Interpolation options (same order).
                        inspector = inspector.child(
                            div().child(
                                Self::effect_section_header(
                                    "sec-hdr-time-remap",
                                    effect_model::SECTION_TIME_REMAPPING,
                                    self.sec_time_remap_open,
                                )
                                .on_click(cx.listener(|this, _e, _w, cx| {
                                    this.sec_time_remap_open = !this.sec_time_remap_open;
                                    cx.notify();
                                })),
                            ),
                        );
                        if self.sec_time_remap_open {
                            inspector = inspector.child(
                                div().w_full().px(px(8.0)).py(px(4.0))
                                    .child(div().text_size(px(9.0)).font_weight(FontWeight::MEDIUM)
                                        .text_color(design_tokens::muted_foreground())
                                        .child(effect_model::ROW_TIME_INTERPOLATION)),
                            );
                            let selected = dto.time_interpolation.clone();
                            for (wire, label) in effect_model::TIME_INTERPOLATION_OPTIONS {
                                let active = selected == wire;
                                inspector = inspector.child(
                                    div()
                                        .id(SharedString::from(format!("ec-time-interpolation-{wire}")))
                                        .w_full().px(px(8.0)).py(px(4.0)).flex()
                                        .items_center().justify_between()
                                        .rounded(px(4.0))
                                        .border_1()
                                        .border_color(if active {
                                            design_tokens::primary()
                                        } else {
                                            design_tokens::border()
                                        })
                                        .cursor(CursorStyle::PointingHand)
                                        .child(div().text_size(px(10.0))
                                            .text_color(design_tokens::foreground()).child(label))
                                        .child(div().text_size(px(10.0))
                                            .text_color(if active {
                                                design_tokens::primary()
                                            } else {
                                                design_tokens::muted_dim()
                                            })
                                            .child(if active { "[x]" } else { "[ ]" }))
                                        .on_click(cx.listener(move |this, _e, _w, cx| {
                                            let ids = this.bridge.read(cx).project_snapshot().ui.selection.clone();
                                            for clip_id in ids {
                                                if let Some(patch) =
                                                    effect_patch::time_interpolation_patch(&clip_id, wire)
                                                {
                                                    this.dispatch(patch.into_command(), cx);
                                                }
                                            }
                                        })),
                                );
                            }
                        }
                    }
                }

                // 4. Adjustments Section (default CLOSED)
                inspector = inspector.child(
                    div().child(
                        Self::effect_section_header("sec-hdr-adjustments", effect_model::SECTION_ADJUSTMENTS, self.sec_adjustments_open)
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.sec_adjustments_open = !this.sec_adjustments_open;
                                cx.notify();
                            })),
                    )
                );
                if self.sec_adjustments_open && !dto.is_audio {
                    for row in &dto.adjustments {
                        inspector = inspector.child(self.effect_property_row(
                            window, cx,
                            row.label, row.value as f32, row.min as f32, row.max as f32, row.unit,
                        ));
                    }
                }

                // 5. Audio Section (default OPEN)
                inspector = inspector.child(
                    div().child(
                        Self::effect_section_header("sec-hdr-audio", effect_model::SECTION_AUDIO, self.sec_audio_open)
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.sec_audio_open = !this.sec_audio_open;
                                cx.notify();
                            })),
                    )
                );
                if self.sec_audio_open {
                    inspector = inspector.child(self.effect_property_row(
                        window, cx,
                        effect_model::ROW_VOLUME, dto.volume as f32, 0.0, 200.0, "%",
                    ));
                }

                // 6. Crop Section (default CLOSED)
                inspector = inspector.child(
                    div().child(
                        Self::effect_section_header("sec-hdr-crop", effect_model::SECTION_CROP, self.sec_crop_open)
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.sec_crop_open = !this.sec_crop_open;
                                cx.notify();
                            })),
                    )
                );
                if self.sec_crop_open {
                    for row in &dto.crop {
                        inspector = inspector.child(self.effect_property_row(
                            window, cx,
                            row.label, row.value as f32, row.min as f32, row.max as f32, row.unit,
                        ));
                    }
                }

                // 7. Applied Effects Section (default OPEN). React renders the
                // count inside the title and a BYPASS action on the header.
                let applied_title = format!(
                    "{} ({})", effect_model::SECTION_APPLIED, dto.effect_labels.len()
                );
                let mut applied_header = div().w_full().h(px(26.0)).flex().items_center().gap(px(6.0)).px(px(8.0))
                    .bg(design_tokens::muted()).border_b_1().border_color(design_tokens::border())
                    .cursor(CursorStyle::PointingHand).text_size(px(9.0))
                    .font_weight(FontWeight::SEMIBOLD).text_color(design_tokens::muted_foreground())
                    .id("sec-hdr-applied")
                    .on_click(cx.listener(|this, _e, _w, cx| {
                        this.sec_applied_open = !this.sec_applied_open;
                        cx.notify();
                    }))
                    .child(if self.sec_applied_open { "âŒ„" } else { "â€º" })
                    .child(applied_title)
                    .child(div().flex_1());
                if !dto.effect_labels.is_empty() {
                    applied_header = applied_header.child(
                        div().id("ec-bypass")
                            .h(px(20.0)).px(px(6.0)).flex().items_center().gap(px(4.0))
                            .rounded(px(4.0)).border_1().border_color(design_tokens::border())
                            .text_size(px(9.0)).text_color(design_tokens::muted_foreground())
                            .cursor(CursorStyle::PointingHand)
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                // React handleToggleBypassAll iterates every selected id.
                                let ids = this.bridge.read(cx).project_snapshot().ui.selection.clone();
                                for clip_id in ids {
                                    let project = this.bridge.read(cx).project_snapshot();
                                    let Some(clip) = project.clips.get(&clip_id) else { continue; };
                                    let effects = clip.applied_effects.clone();
                                    let all_bypassed = !effects.is_empty() && effects.iter().all(|fx| {
                                        fx.params.get("__muted").and_then(serde_json::Value::as_bool).unwrap_or(false)
                                    });
                                    if let Some(cmd) = effect_patch::bypass_command(&clip_id, &effects, all_bypassed) {
                                        this.dispatch(cmd, cx);
                                    }
                                }
                                cx.notify();
                            }))
                            .child("âš¡").child(effect_model::BYPASS_LABEL),
                    );
                }
                inspector = inspector.child(applied_header);
                if self.sec_applied_open {
                    if dto.effect_labels.is_empty() {
                        inspector = inspector.child(
                            div().w_full().py(px(8.0)).px(px(12.0)).text_size(px(10.0))
                                .text_color(design_tokens::muted_dim())
                                .child(effect_model::NO_EFFECTS_LABEL),
                        );
                    } else {
                        for (index, label) in dto.effect_labels.iter().enumerate() {
                            inspector = inspector.child(
                                div().w_full().min_h(px(28.0)).flex().items_center().justify_between().px(px(12.0))
                                    .border_b_1().border_color(design_tokens::border())
                                    .text_size(px(10.0)).text_color(design_tokens::foreground())
                                    .child(div().id(SharedString::from(format!("ec-fx-toggle-{index}")))
                                        .flex().items_center().gap(px(6.0)).cursor(CursorStyle::PointingHand)
                                        .on_click(cx.listener(move |this, _e, _w, cx| {
                                            let state = this.bridge.read(cx).project_snapshot();
                                            let Some(clip_id) = state.ui.selection.first().cloned() else { return; };
                                            let Some(effect) = state.clips.get(&clip_id)
                                                .and_then(|c| c.applied_effects.get(index)) else { return; };
                                            let muted = effect.params
                                                .get("__muted")
                                                .and_then(serde_json::Value::as_bool)
                                                .unwrap_or(false);
                                            if let Some(cmd) = effect_patch::mute_effect_command(
                                                &clip_id, &effect.id, !muted,
                                            ) {
                                                this.dispatch(cmd, cx);
                                                cx.notify();
                                            }
                                        }))
                                        .child("âœ“").child("FX").child(label.clone()))
                                    .child(div().id(SharedString::from(format!("ec-fx-remove-{index}")))
                                        .text_size(px(10.0)).text_color(design_tokens::muted_dim())
                                        .cursor(CursorStyle::PointingHand)
                                        .on_click(cx.listener(move |this, _e, _w, cx| {
                                            // React removeEffect loops every selected id.
                                            let ids = this.bridge.read(cx).project_snapshot().ui.selection.clone();
                                            for clip_id in ids {
                                                let state = this.bridge.read(cx).project_snapshot();
                                                let Some(effect) = state.clips.get(&clip_id)
                                                    .and_then(|c| c.applied_effects.get(index)) else { continue; };
                                                if let Some(cmd) = effect_patch::remove_effect_command(&clip_id, &effect.id) {
                                                    this.dispatch(cmd, cx);
                                                }
                                            }
                                            cx.notify();
                                        }))
                                        .child("â‹¯")),
                            );
                        }
                    }
                }

                // 8. Clip Info Section (default OPEN)
                inspector = inspector.child(
                    div().child(
                        Self::effect_section_header("sec-hdr-clip-info", effect_model::SECTION_CLIP_INFO, self.sec_clip_info_open)
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.sec_clip_info_open = !this.sec_clip_info_open;
                                cx.notify();
                            })),
                    )
                );
                if self.sec_clip_info_open {
                    for (label, value) in &dto.info {
                        inspector = inspector.child(
                            div().w_full().px(px(10.0)).py(px(4.0)).flex().items_center()
                                .justify_between().text_size(px(10.0))
                                .child(div().text_color(design_tokens::muted_foreground()).child(label.clone()))
                                .child(div().text_color(design_tokens::foreground()).child(value.clone())),
                        );
                    }
                }

                body = body.child(inspector);
            } else {
                body = body.child(crate::ui::effect_controls::render_empty_state());
            }
        } else if self.tab == 1 {
            // Tab 1: Text Properties Panel
            let text_panel = crate::ui::text_tab::render_text_tab(
                selected_clip,
                self.selected_anim,
                cx,
                |this, idx, cx| {
                    this.selected_anim = Some(idx);
                    cx.notify();
                },
                |this, edit, cx| crate::ui::text_tab_editable::apply_text_edits(&this.bridge, edit, cx),
            );
            body = body.child(text_panel);
        } else if self.tab == 2 {
            // Tab 2: Subtitle Panel
            let sub_panel = crate::ui::subtitle_tab::render_subtitle_tab(
                self.subtitle_subtab,
                selected_clip,
                self.selected_anim,
                self.selected_preset,
                cx,
                |this, subtab, cx| {
                    this.subtitle_subtab = subtab;
                    cx.notify();
                },
                |this, idx, cx| { this.selected_anim = Some(idx); crate::ui::subtitle_editable::apply_animation(&this.bridge, idx, cx); },
                |this, idx, cx| { this.selected_preset = Some(idx); crate::ui::subtitle_editable::apply_preset(&this.bridge, idx, cx); },
                |this, edit, cx| crate::ui::subtitle_editable::apply_subtitle_edits(&this.bridge, edit, cx),
            );
            body = body.child(sub_panel);
        } else {
            // Tab 3: Screen Recording
            let rec_panel = crate::ui::recording_tab::render_recording_tab(
                self.recording_section,
                cx,
                |this, index, cx| {
                    this.recording_section = index;
                    cx.notify();
                },
            );
            body = body.child(rec_panel);
        }
        panel(body).into_any_element()
    }
}

impl Render for InteractivePanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.kind {
            PanelKind::Source => self.source(cx),
            PanelKind::Media => self.media(cx),
            PanelKind::Preview => self.preview(window, cx),
            PanelKind::Transition => self.transition(cx),
            PanelKind::EffectControls => self.effect_controls(window, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_reference_copy() {
        assert_eq!(SOURCE_MONITOR, "Source: No clip selected");
        assert_eq!(SOURCE_EMPTY_HINT, "Select a media asset to open in Source");
        assert_eq!(SOURCE_TIMECODE_EMPTY, "--:--:--:--");
        assert_eq!(SOURCE_FRAME_EMPTY, "Frame -- / --");
        assert_eq!(SOURCE_MEDIA_MIN_H, 120.0);
        assert_eq!(SOURCE_SCRUBBER_H, 24.0);
        assert_eq!(SOURCE_TRANSPORT_BTN_SIZE, 28.0);
        assert_eq!(MEDIA_EMPTY_TITLE, "Import media to get started");
        assert_eq!(
            MEDIA_EMPTY_BODY,
            "Videos, images and audio â€” or drag files anywhere in this panel."
        );
        assert_eq!(CREATE_NEW_ITEMS, ["Folder", "Adjustment Layer", "Color Matte"]);
        assert_eq!(PREVIEW, "Program Monitor");
        assert_eq!(TIMECODE, "00:00:00:00");
    }

    #[test]
    fn effect_controls_and_subpanels_constants() {
        assert_eq!(EFFECT_CONTROLS_TABS, ["Effect Controls", "Text", "Subtitle", "Recording"]);
        assert_eq!(EFFECT_CONTROLS_EMPTY, "Select a clip to see properties");
        assert_eq!(
            EFFECT_SECTIONS_ORDER,
            ["Color", "Motion", "Opacity", "Adjustments", "Audio", "Crop", "Applied Effects", "Clip Info"]
        );
        assert_eq!(
            TEXT_SECTIONS_ORDER,
            ["Edit", "Presets", "Format", "Spacing", "Colors", "Effects", "Background", "Transform", "Animations"]
        );
        assert_eq!(TEXT_EMPTY, "Select a text or caption clip");
        assert_eq!(SUBTITLE_TABS, ["Edit", "Animations", "Presets"]);
        assert_eq!(SUBTITLE_EMPTY, "Select a caption clip");
        assert_eq!(PROPERTY_ROW_LABEL_W, 72.0);
        assert_eq!(PROPERTY_ROW_SLIDER_H, 2.0);
        assert_eq!(PROPERTY_ROW_NUMERIC_W, 52.0);
        assert_eq!(PROPERTY_ROW_UNIT_W, 24.0);
        assert_eq!(PROPERTY_ROW_RESET_SIZE, 8.0);
        assert_eq!(SUBTITLE_DEFAULT_BOX_OPACITY, 80.0);
    }

    #[test]
    fn panel_kinds_are_distinct() {
        assert_ne!(PanelKind::Source, PanelKind::Media);
        assert_ne!(PanelKind::Preview, PanelKind::Transition);
        assert_ne!(PanelKind::Transition, PanelKind::EffectControls);
    }
}
