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
pub mod color_picker_tokens;
pub mod colorpicker;
pub mod dispatch;
pub mod export_manager;
pub mod notices;
pub mod shell_bindings;
pub mod timeline;
pub mod timeline_ops;
pub mod timeline_view;
pub mod toolbars;
pub mod transition_ops;
pub mod ui_tokens;
