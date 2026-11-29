//! Native preview surface: present the renderer's GPU texture directly to a
//! Win32 child window instead of reading it back and shipping it to the WebView.
//!
//! Activation authority is the Rust environment variable
//! `OCTAVIUS_NATIVE_PREVIEW_SURFACE`; React queries [`PreviewSurfaceStatus`] and
//! follows `octavius://preview-surface-state`. There is no second client-side
//! switch (review P0-3). Any failure deactivates the surface and the existing
//! ORPV/WebView path resumes on the next frame (review P0-6).

use crate::browser::region::CssRect;
use crate::AppState;
use ner_gpu::{PresentResult, SurfacePresenter};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager};

mod commands;
mod win32;

pub(crate) use commands::*;

pub(crate) const SURFACE_ENV: &str = "OCTAVIUS_NATIVE_PREVIEW_SURFACE";
pub(crate) const STATE_EVENT: &str = "octavius://preview-surface-state";

static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Opt-in read from the environment on every call. Cheap, and avoids a cached
/// flag disagreeing with the process that actually owns the presenter.
pub(crate) fn opted_in() -> bool {
    std::env::var_os(SURFACE_ENV).is_some_and(|value| value == "1" || value == "true")
}

/// True only while a configured presenter is live. `Acquire` pairs with the
/// `Release` store in `set_active` (conc-atomic-ordering).
pub(crate) fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

/// Per-state activation authority for the presentation path.
///
/// The global flag is a cheap fast path, but the per-state `failed`,
/// `presenter` and `hwnd` fields are the authority: a sticky presentation
/// failure must win over a stale global read (e.g. a `set_bounds` completion
/// racing a failed `present`). When this returns false the WebView/ORPV path
/// stays authoritative and the editing overlays remain visible.
pub(crate) fn active_for(state: &AppState) -> bool {
    if !active() {
        return false;
    }
    let guard = state.preview_surface.lock();
    !guard.failed && guard.presenter.is_some() && guard.hwnd.is_some()
}

fn set_active(value: bool) {
    ACTIVE.store(value, Ordering::Release);
}

pub(crate) fn deactivate() {
    set_active(false);
}

/// State owned by `AppState`. `presenter` is declared first so its `Drop` runs
/// before any implicit cleanup of the HWND field (review P0-6).
pub(crate) struct PreviewSurfaceState {
    pub(crate) presenter: Option<SurfacePresenter>,
    pub(crate) hwnd: Option<isize>,
    pub(crate) visible: bool,
    pub(crate) last_error: Option<String>,
    /// Sticky failure. Once presentation fails, this process stays on the
    /// WebView path until an explicit detach/reload — a heartbeat must never
    /// silently reactivate a surface that just proved it cannot present.
    pub(crate) failed: bool,
}

impl Default for PreviewSurfaceState {
    fn default() -> Self {
        Self {
            presenter: None,
            hwnd: None,
            visible: true,
            last_error: None,
            failed: false,
        }
    }
}

impl Drop for PreviewSurfaceState {
    fn drop(&mut self) {
        // Drop the wgpu surface (which borrows the HWND) before anything else.
        // The HWND itself is destroyed explicitly by `detach`, on the UI thread.
        drop(self.presenter.take());
    }
}

/// The single activation/status contract shared by Rust and React.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSurfaceStatus {
    pub opted_in: bool,
    pub active: bool,
    pub detail: Option<String>,
}

pub(crate) fn status(state: &AppState) -> PreviewSurfaceStatus {
    let guard = state.preview_surface.lock();
    PreviewSurfaceStatus {
        opted_in: opted_in(),
        active: active() && !guard.failed && guard.presenter.is_some() && guard.hwnd.is_some(),
        detail: guard.last_error.clone(),
    }
}

fn emit_status(app: &tauri::AppHandle, state: &AppState) {
    let status = status(state);
    tracing::info!(
        target: "native_preview",
        opted_in = status.opted_in,
        active = status.active,
        detail = status.detail.as_deref().unwrap_or("none"),
        "[NATIVE-PREVIEW][SURFACE] state"
    );
    if let Err(error) = app.emit(STATE_EVENT, status) {
        tracing::warn!(target: "native_preview", %error, "preview surface state emit failed");
    }
}

/// Create the child window. The presenter is created lazily by `set_bounds`,
/// when the first real physical extent is known.
pub(crate) fn attach(app: &tauri::AppHandle, state: &AppState) -> Result<PreviewSurfaceStatus, String> {
    if !opted_in() || state.preview_surface.lock().failed {
        return Ok(status(state));
    }
    if state.preview_surface.lock().hwnd.is_some() {
        return Ok(status(state));
    }
    let parent = crate::browser::chromium_host::win32_window::hwnd_of(app)
        .ok_or_else(|| "preview surface: main window HWND unavailable".to_string())? as isize;
    let hwnd = win32::create(app, parent)?;
    {
        let mut guard = state.preview_surface.lock();
        guard.hwnd = Some(hwnd);
        guard.last_error = None;
    }
    emit_status(app, state);
    Ok(status(state))
}

/// Place the child from a React-measured rectangle and create/resize the
/// presenter's swapchain to match.
pub(crate) fn set_bounds(
    app: &tauri::AppHandle,
    state: &AppState,
    rect: CssRect,
) -> Result<PreviewSurfaceStatus, String> {
    if !opted_in() || state.preview_surface.lock().failed {
        return Ok(status(state));
    }
    if state.preview_surface.lock().hwnd.is_none() {
        attach(app, state)?;
    }
    let parent = crate::browser::chromium_host::win32_window::hwnd_of(app)
        .ok_or_else(|| "preview surface: main window HWND unavailable".to_string())? as isize;
    let scale = app
        .get_webview_window("main")
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0);
    let (hwnd, visible) = {
        let guard = state.preview_surface.lock();
        (
            guard.hwnd.ok_or_else(|| "preview surface: not attached".to_string())?,
            guard.visible,
        )
    };
    let plan = win32::set_bounds(app, parent, hwnd, rect, scale, visible)?;
    let width = plan.bounds.width.max(1);
    let height = plan.bounds.height.max(1);

    let needs_create = state.preview_surface.lock().presenter.is_none();
    if needs_create {
        let device = state.shared_gpu_device.get_or_init_blocking(|| {
            ner_renderer::RenderPipeline::with_backend_blocking(640, 360, None).gpu_device()
        });
        let device = match device {
            Some(device) => device,
            None => {
                let error = "preview surface: no GPU adapter available".to_string();
                {
                    let mut guard = state.preview_surface.lock();
                    guard.last_error = Some(error.clone());
                    guard.failed = true;
                }
                deactivate();
                emit_status(app, state);
                return Err(error);
            }
        };
        // SAFETY: `hwnd` was created on the UI thread by `attach` and is still
        // alive; the presenter is dropped before the HWND in `detach`.
        let presenter = unsafe { SurfacePresenter::new(hwnd, device, width, height) };
        match presenter {
            Ok(presenter) => {
                let mut guard = state.preview_surface.lock();
                guard.presenter = Some(presenter);
                guard.last_error = None;
                set_active(true);
            }
            Err(error) => {
                {
                    let mut guard = state.preview_surface.lock();
                    guard.last_error = Some(error.to_string());
                    guard.failed = true;
                }
                deactivate();
                let _ = detach(app, state);
                emit_status(app, state);
                return Err(format!("preview surface: {error}"));
            }
        }
    } else {
        let result = {
            let mut guard = state.preview_surface.lock();
            match guard.presenter.as_mut() {
                Some(presenter) => presenter.resize(width, height).map_err(|e| e.to_string()),
                None => Ok(()),
            }
        };
        if let Err(error) = result {
            let mut guard = state.preview_surface.lock();
            guard.last_error = Some(error.clone());
            guard.failed = true;
            deactivate();
            emit_status(app, state);
            return Err(error);
        }
    }
    // Fail-closed completion: a presentation failure recorded while this
    // bounds update was in flight must NOT be re-enabled by a stale
    // `plan.visible`. Re-activating a surface that just proved it cannot
    // present would strand the WebView path and hide the editing overlays.
    let final_active = {
        let guard = state.preview_surface.lock();
        plan.visible && !guard.failed && guard.presenter.is_some() && guard.hwnd.is_some()
    };
    set_active(final_active);
    emit_status(app, state);
    Ok(status(state))
}

/// Show or hide without changing the swapchain extent.
pub(crate) fn set_visible(
    app: &tauri::AppHandle,
    state: &AppState,
    visible: bool,
) -> Result<PreviewSurfaceStatus, String> {
    let hwnd = state.preview_surface.lock().hwnd;
    if let Some(hwnd) = hwnd {
        win32::set_visible(app, hwnd, visible)?;
        let mut guard = state.preview_surface.lock();
        guard.visible = visible;
        set_active(visible && guard.presenter.is_some() && !guard.failed);
        drop(guard);
        emit_status(app, state);
    }
    Ok(status(state))
}

/// Present one rendered frame. Any error deactivates the surface so the next
/// frame takes the unchanged WebView/ORPV path.
pub(crate) fn present(
    state: &AppState,
    frame: &crate::preview_pipeline::RenderedFrame,
) -> Result<PresentResult, String> {
    if !active() {
        return Ok(PresentResult::Skipped);
    }
    let result = {
        let mut guard = state.preview_surface.lock();
        match guard.presenter.as_mut() {
            Some(presenter) => {
                if presenter.is_lost() {
                    Err("preview surface: device lost".to_string())
                } else {
                    let texture = frame.texture.as_deref().ok_or_else(|| {
                        "preview surface: frame has no GPU texture".to_string()
                    })?;
                    presenter
                        .present(texture, frame.device_generation)
                        .map_err(|error| error.to_string())
                }
            }
            None => Err("preview surface: presenter missing".to_string()),
        }
    };
    if let Err(error) = &result {
        let mut guard = state.preview_surface.lock();
        guard.last_error = Some(error.clone());
        guard.failed = true;
        drop(guard);
        deactivate();
        tracing::warn!(target: "native_preview", error = %error,
            "[NATIVE-PREVIEW][SURFACE] presentation failed; WebView path restored");
    }
    result
}

/// Tear down presenter BEFORE the HWND, then clear the activation flag.
pub(crate) fn detach(app: &tauri::AppHandle, state: &AppState) -> Result<PreviewSurfaceStatus, String> {
    deactivate();
    let hwnd = {
        let mut guard = state.preview_surface.lock();
        // Order matters: the wgpu surface borrows the window handle.
        drop(guard.presenter.take());
        guard.hwnd.take()
    };
    if let Some(hwnd) = hwnd {
        win32::destroy(app, hwnd)?;
    }
    {
        let mut guard = state.preview_surface.lock();
        guard.last_error = None;
        guard.failed = false;
    }
    emit_status(app, state);
    Ok(status(state))
}

/// Called from the window-close handler; never fails the shutdown path.
pub(crate) fn detach_for_shutdown(app: &tauri::AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        if let Err(error) = detach(app, &state) {
            tracing::warn!(target: "native_preview", %error, "preview surface shutdown detach failed");
        }
    }
}
