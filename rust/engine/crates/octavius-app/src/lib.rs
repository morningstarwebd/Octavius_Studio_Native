//! octavius-app — TS-EXACT conversion of shell stores + timeline metrics.
//!
//! TS sources:
//! - `panel-visibility-context.tsx` + editor.tsx regions → [`app_state`]
//! - `editor.tsx` → Slint prop mapping → [`shell_bindings`]
//! - `editing/media/timeline-toolbar.tsx` → [`toolbars`]
//! - `timeline/*` metrics → [`timeline`] (`ms_to_screen_x` authority)
//! - `editor-notice.tsx` (info/confirm/prompt, z-10070, w-340) → [`notices`]
//! - export wiring (setup modal + queue panel + progress) → [`export_manager`]
//! - `components/ui/*` + `color-picker/utils/*` contracts → [`ui_tokens`], [`colorpicker`]

pub mod app_state;
pub mod asset_store;
pub mod audio_ops;
pub mod changed_slices;
pub mod color_ops;
pub mod color_picker_tokens;
pub mod colorpicker;
pub mod dispatch;
pub mod dispatch_fenced;
pub mod export_manager;
pub mod interchange;
pub mod keyframe_ops;
pub mod media_ops;
pub mod notices;
pub mod persistence_ops;
pub mod preview_default;
pub mod shell_bindings;
pub mod source_ops;
pub mod text_ops;
pub mod timeline;
pub mod timeline_ops;
pub mod timeline_view;
pub mod toolbars;
pub mod transition_ops;
pub mod ui_tokens;
