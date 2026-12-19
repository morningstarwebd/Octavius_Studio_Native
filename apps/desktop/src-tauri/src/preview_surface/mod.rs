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
use ner_gpu::{GpuCanonicalFrame, PresentResult, SurfacePresenter, GPU_F16_FORMAT};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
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
    /// Handle stored at attach so failure paths that receive no `AppHandle`
    /// (notably `present`) can still dispatch the HWND hide on the UI thread.
    pub(crate) app_handle: Option<tauri::AppHandle>,
    /// Mirror of the child HWND's physical visibility. Starts false: the
    /// child is created hidden and must never be exposed before its first
    /// successful native presentation (see `effective_visible`).
    pub(crate) visible: bool,
    /// Frontend/UI intent (React `set_visible` requests). Intent alone can
    /// never show the HWND — see `effective_visible`.
    pub(crate) want_visible: bool,
    /// Latched at the first successful native presentation; reset on detach.
    pub(crate) has_presented: bool,
    /// Whether the most recent native outcome was an actual presentation.
    /// Any fallthrough outcome (texture-less skip, swapchain timeout)
    /// clears it, hiding the child until the next successful present.
    pub(crate) presenting: bool,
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
            app_handle: None,
            visible: false,
            want_visible: true,
            has_presented: false,
            presenting: false,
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
        guard.app_handle = Some(app.clone());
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
            // Physical show is gated on effective visibility: before the
            // first successful native presentation (or during per-frame
            // ORPV fallback) bounds updates move/resize the hidden child
            // but never expose it.
            effective_visible(&guard),
        )
    };
    let plan = win32::set_bounds(app, parent, hwnd, rect, scale, visible)?;
    {
        let mut guard = state.preview_surface.lock();
        guard.visible = visible && plan.visible;
    }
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
                fail_surface(state, &error);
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
            fail_surface(state, &error);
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

/// Record frontend show/hide intent without changing the swapchain extent.
/// Physical visibility is reconciled by `sync_child_visibility`: a show
/// request before the first successful native presentation (or during
/// per-frame fallback) records intent only and exposes nothing.
pub(crate) fn set_visible(
    _app: &tauri::AppHandle,
    state: &AppState,
    visible: bool,
) -> Result<PreviewSurfaceStatus, String> {
    let hwnd = state.preview_surface.lock().hwnd;
    if hwnd.is_some() {
        {
            let mut guard = state.preview_surface.lock();
            guard.want_visible = visible;
        }
        sync_child_visibility(state);
        let guard = state.preview_surface.lock();
        set_active(visible && guard.presenter.is_some() && !guard.failed);
        drop(guard);
        emit_status(_app, state);
    }
    Ok(status(state))
}

/// Fail-closed deactivation shared by every genuine presentation failure:
/// mark the sticky failure, deactivate, and physically hide the child HWND
/// so its last swapchain image can never occlude the WebView preview while
/// ORPV resumes underneath. The presenter is NOT dropped here — teardown
/// ordering (presenter before HWND) stays with `detach`. Hiding goes
/// through the UI-thread dispatch in `win32::set_visible`; the lock is
/// released first. Idempotent: hiding an absent/already-hidden window (or
/// having no stored handle) is a no-op.
/// Record the desired physical visibility of the child HWND. Returns true
/// only when the logical state actually changed — callers dispatch to the
/// UI thread only on a real transition, so repeated skips/presents in the
/// same state cost no Win32 dispatch.
fn transition_visibility(state: &AppState, desired: bool) -> bool {
    let mut guard = state.preview_surface.lock();
    if guard.visible == desired {
        false
    } else {
        guard.visible = desired;
        true
    }
}

/// The only condition under which the child HWND may be physically
/// visible: UI intent wants it, at least one frame has been successfully
/// presented natively, the most recent native outcome presented (any
/// fallthrough outcome — texture-less skip or swapchain timeout — hides
/// it until the next success), and the surface has not failed. A frontend
/// `set_visible(true)` therefore cannot expose an uninitialised surface.
fn effective_visible(guard: &PreviewSurfaceState) -> bool {
    guard.want_visible && guard.has_presented && guard.presenting && !guard.failed
}

/// Reconcile the child HWND's physical visibility with
/// `effective_visible`. Dispatches via `win32::set_visible` (UI thread)
/// using the handle stored at attach, only on an actual transition; the
/// state lock is released before dispatching. No-op without HWND/handle.
fn sync_child_visibility(state: &AppState) {
    let desired = {
        let guard = state.preview_surface.lock();
        effective_visible(&guard)
    };
    if !transition_visibility(state, desired) {
        return;
    }
    let (hwnd, app_handle) = {
        let guard = state.preview_surface.lock();
        (guard.hwnd, guard.app_handle.clone())
    };
    if let (Some(hwnd), Some(app)) = (hwnd, app_handle) {
        if let Err(error) = win32::set_visible(&app, hwnd, desired) {
            tracing::warn!(target: "native_preview", %error, desired,
                "preview surface: child visibility dispatch failed");
        }
    }
}

fn fail_surface(state: &AppState, error: &str) {
    {
        let mut guard = state.preview_surface.lock();
        guard.failed = true;
        guard.last_error = Some(error.to_string());
        guard.presenting = false;
    }
    deactivate();
    sync_child_visibility(state);
}

/// Present one rendered frame. A texture-less (CPU/fast-path) frame is a
/// per-frame skip, not a failure: the child HWND is hidden, the caller
/// falls through to ORPV for that frame, and the surface stays logically
/// available. The HWND is shown again only after a later GPU frame has
/// actually presented into the swapchain. Any genuine error deactivates
/// the surface (and hides the child HWND) so the next frame takes the
/// unchanged WebView/ORPV path.
pub(crate) fn present(
    state: &AppState,
    frame: &crate::preview_pipeline::RenderedFrame,
) -> Result<PresentResult, String> {
    if !active() {
        return Ok(PresentResult::Skipped);
    }
    // Texture-less (CPU/fast-path) frames cannot be blitted natively. That
    // is a per-frame miss, not a surface failure: skip without marking the
    // surface failed so the caller delivers this frame via ORPV and later
    // GPU frames can still present natively. The child HWND is hidden for
    // the duration of the fallback so its last swapchain image can never
    // occlude the WebView frame being delivered underneath; it is shown
    // again only after a later frame presents successfully (below).
    if frame.texture.is_none() {
        {
            let mut guard = state.preview_surface.lock();
            guard.presenting = false;
        }
        sync_child_visibility(state);
        return Ok(PresentResult::Skipped);
    }
    let result = (|| {
        let mut guard = state.preview_surface.lock();
        match guard.presenter.as_mut() {
            Some(presenter) => {
                if presenter.is_lost() {
                    Err("preview surface: device lost".to_string())
                } else {
                    let texture = frame.texture.as_ref().ok_or_else(|| {
                        "preview surface: frame has no GPU texture".to_string()
                    })?;
                    let surface_texture = Arc::clone(texture);
                    // Explicit representation boundary: a quality-profile
                    // texture stays FP16 until the presenter's blit converts
                    // it for the display. RGBA8 frames keep the existing
                    // preview contract. A mislabelled texture fails loudly.
                    let canonical = if surface_texture.format() == GPU_F16_FORMAT {
                        GpuCanonicalFrame::for_working(
                            surface_texture,
                            frame.device_generation,
                            frame.time_ms,
                            frame.key.frame_index,
                        )
                    } else {
                        GpuCanonicalFrame::for_preview(
                            surface_texture,
                            frame.device_generation,
                            frame.time_ms,
                            frame.key.frame_index,
                        )
                    }
                    .map_err(|error| error.to_string())?;
                    if canonical.descriptor.width != frame.width
                        || canonical.descriptor.height != frame.height
                    {
                        Err("preview surface: frame dimensions disagree with GPU texture".to_string())
                    } else {
                        presenter
                            .present_canonical(&canonical)
                            .map_err(|error| error.to_string())
                    }
                }
            }
            None => Err("preview surface: presenter missing".to_string()),
        }
    })();
    if let Err(error) = &result {
        fail_surface(state, error);
        tracing::warn!(target: "native_preview", error = %error,
            "[NATIVE-PREVIEW][SURFACE] presentation failed; WebView path restored");
    } else {
        // Record the outcome before reconciling visibility: a swapchain
        // `Timeout` skip falls through to ORPV in delivery, so it must hide
        // the child just like a texture-less frame (never leave the last
        // native image covering the newer WebView frame). A successful
        // presentation latches `has_presented` and re-shows the child —
        // the blit has already put this frame in the swapchain, so the
        // show can only expose the current frame.
        {
            let mut guard = state.preview_surface.lock();
            match &result {
                Ok(PresentResult::Presented) => {
                    guard.has_presented = true;
                    guard.presenting = true;
                }
                _ => guard.presenting = false,
            }
        }
        sync_child_visibility(state);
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
        guard.app_handle = None;
        guard.visible = false;
        guard.want_visible = true;
        guard.has_presented = false;
        guard.presenting = false;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn textureless_frame() -> crate::preview_pipeline::RenderedFrame {
        crate::preview_pipeline::RenderedFrame {
            width: 4,
            height: 4,
            ..Default::default()
        }
    }

    #[test]
    fn textureless_frame_skips_without_sticky_failure() {
        let state = AppState::new();
        set_active(true);
        let result = present(&state, &textureless_frame());
        let still_active = active();
        set_active(false);
        assert_eq!(result.unwrap(), PresentResult::Skipped);
        assert!(still_active, "texture-less frame must not deactivate the surface");
        let guard = state.preview_surface.lock();
        assert!(!guard.failed, "texture-less frame must not mark sticky failure");
        assert!(guard.last_error.is_none());
        assert!(!guard.visible, "texture-less fallback must hide the child HWND (logical mirror)");
    }

    #[test]
    fn repeated_textureless_frames_stay_hidden_without_failure() {
        let state = AppState::new();
        set_active(true);
        // No AppHandle stored: dispatch is a no-op, so this proves the state
        // machine (transition once, then steady) without Win32. Repeated
        // skips must not flip visibility back or mark failure.
        for _ in 0..3 {
            assert_eq!(
                present(&state, &textureless_frame()).unwrap(),
                PresentResult::Skipped
            );
        }
        let still_active = active();
        set_active(false);
        assert!(still_active);
        let guard = state.preview_surface.lock();
        assert!(!guard.failed);
        assert!(!guard.visible);
    }

    #[test]
    fn visibility_transitions_are_idempotent() {
        let state = AppState::new();
        // The child starts hidden (created without WS_VISIBLE, mirror false).
        assert!(!state.preview_surface.lock().visible);
        assert!(!transition_visibility(&state, false), "already hidden: no transition");
        assert!(transition_visibility(&state, true), "first show is a transition");
        assert!(!transition_visibility(&state, true), "second show must not re-dispatch");
        assert!(transition_visibility(&state, false), "hide after show is a transition");
        assert!(!transition_visibility(&state, false), "second hide must not re-dispatch");
    }

    #[test]
    fn initial_hidden_until_first_present_then_skip_hides_again() {
        let state = AppState::new();
        {
            let guard = state.preview_surface.lock();
            assert!(!guard.visible && !guard.has_presented && !guard.presenting);
            assert!(guard.want_visible, "frontend intent defaults to want-visible");
            assert!(!effective_visible(&guard), "intent alone must never expose the child");
        }
        // Frontend show intent is already recorded; sync must keep it hidden.
        sync_child_visibility(&state);
        assert!(!state.preview_surface.lock().visible);

        // First successful native presentation: latch + presenting -> shown.
        {
            let mut guard = state.preview_surface.lock();
            guard.has_presented = true;
            guard.presenting = true;
        }
        sync_child_visibility(&state);
        assert!(state.preview_surface.lock().visible, "shown only after first success");

        // Timeout / texture-less outcome: presenting cleared -> hidden again,
        // without becoming a sticky failure.
        {
            let mut guard = state.preview_surface.lock();
            guard.presenting = false;
        }
        sync_child_visibility(&state);
        {
            let guard = state.preview_surface.lock();
            assert!(!guard.visible);
            assert!(!guard.failed);
            assert!(guard.has_presented, "skip must not unlatch has_presented");
        }

        // Next successful presentation restores visibility.
        {
            let mut guard = state.preview_surface.lock();
            guard.presenting = true;
        }
        sync_child_visibility(&state);
        assert!(state.preview_surface.lock().visible);

        // Explicit frontend hide intent wins even while presenting.
        {
            let mut guard = state.preview_surface.lock();
            guard.want_visible = false;
        }
        sync_child_visibility(&state);
        assert!(!state.preview_surface.lock().visible);
    }

    #[test]
    fn fail_surface_deactivates_idempotently() {
        let state = AppState::new();
        set_active(true);
        {
            let mut guard = state.preview_surface.lock();
            // No AppHandle stored and no real window: the physical hide is a
            // no-op here; the state transition is what this test proves. The
            // Win32 hide itself is covered by runtime verification.
            guard.hwnd = Some(4242);
            guard.visible = true;
        }
        fail_surface(&state, "synthetic failure");
        fail_surface(&state, "synthetic failure again");
        let was_active = active();
        set_active(false);
        let guard = state.preview_surface.lock();
        assert!(guard.failed);
        assert!(!guard.visible, "failure must clear logical visibility");
        assert_eq!(guard.last_error.as_deref(), Some("synthetic failure again"));
        assert!(!was_active, "failure must deactivate the global flag");
    }

    #[test]
    fn genuine_presenter_error_still_fails_sticky_and_hides() {
        let state = AppState::new();
        let Some(device) = state.shared_gpu_device.get_or_init_blocking(|| {
            ner_renderer::RenderPipeline::with_backend_blocking(4, 4, None).gpu_device()
        }) else {
            return; // no GPU adapter on this host: nothing to fabricate
        };
        let texture = Arc::new(device.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("preview_surface_test_texture"),
            size: wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        }));
        set_active(true);
        // No presenter configured: a textured frame is a genuine error
        // (contrast with the texture-less skip above).
        let frame = crate::preview_pipeline::RenderedFrame {
            width: 4,
            height: 4,
            texture: Some(texture),
            device_generation: Some(device.generation()),
            ..Default::default()
        };
        let result = present(&state, &frame);
        let was_active = active();
        set_active(false);
        assert!(result.is_err(), "missing presenter must remain a genuine error: {result:?}");
        assert!(!was_active, "genuine presenter error must deactivate");
        let guard = state.preview_surface.lock();
        assert!(guard.failed, "genuine presenter error must mark sticky failure");
        assert!(!guard.visible, "genuine presenter error must hide the child");
    }
}
