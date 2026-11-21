//! Tauri command surface for the native preview experiment.

use super::*;
use tauri::State;

/// Query the one authoritative activation/status record.
#[tauri::command]
pub(crate) fn octavius_preview_surface_status(state: State<'_, AppState>) -> PreviewSurfaceStatus {
    status(&state)
}

/// Create the child window. Idempotent.
#[tauri::command]
pub(crate) fn octavius_preview_surface_attach(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PreviewSurfaceStatus, String> {
    attach(&app, &state)
}

/// Place the child and resize its swapchain from a React-measured rectangle.
#[tauri::command]
pub(crate) fn octavius_preview_surface_set_bounds(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<PreviewSurfaceStatus, String> {
    set_bounds(&app, &state, CssRect::new(x, y, width, height))
}

/// Show or hide the child without changing its extent.
#[tauri::command]
pub(crate) fn octavius_preview_surface_set_visible(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    visible: bool,
) -> Result<PreviewSurfaceStatus, String> {
    set_visible(&app, &state, visible)
}

/// Destroy the child and drop the presenter.
#[tauri::command]
pub(crate) fn octavius_preview_surface_detach(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<PreviewSurfaceStatus, String> {
    detach(&app, &state)
}

/// Geometry proof for the Win32 composition check (review P1-4).
#[tauri::command]
pub(crate) fn octavius_preview_surface_geometry_proof(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<win32::GeometryProof, String> {
    let parent = crate::browser::chromium_host::win32_window::hwnd_of(&app)
        .ok_or_else(|| "preview surface: main window HWND unavailable".to_string())? as isize;
    let hwnd = state
        .preview_surface
        .lock()
        .hwnd
        .ok_or_else(|| "preview surface: not attached".to_string())?;
    let scale = app
        .get_webview_window("main")
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0);
    win32::geometry_proof(&app, parent, hwnd, CssRect::new(x, y, width, height), scale)
}
