//! Win32 child-window lifecycle for the native preview surface.
//!
//! All window operations run on the Tauri UI thread. No WebView2 controller is
//! involved — `with_webview` is used only as the UI-thread dispatch vehicle.

use crate::browser::region::{self, CssRect, RegionPlan};
use serde::Serialize;
use std::ffi::c_void;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowRect, MoveWindow,
    RegisterClassW, ShowWindow, WINDOW_STYLE, WNDCLASSW, SW_HIDE, SW_SHOW, WS_CHILD,
    WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
};

const CLASS_NAME: &str = "OCTAVIUS_PREVIEW_SURFACE";
const WINDOW_NAME: &str = "Octavius preview surface";

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Dispatch `work` onto the UI thread and return its result to the caller.
/// Mirrors the browser host's UI-thread rule without claiming its UI state.
fn on_ui_thread<T, F>(app: &tauri::AppHandle, what: &str, work: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    use tauri::Manager as _;
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| format!("preview surface: main window unavailable ({what})"))?;
    let (tx, rx) = std::sync::mpsc::channel::<Result<T, String>>();
    window
        .with_webview(move |_| {
            let _ = tx.send(work());
        })
        .map_err(|error| format!("preview surface: UI dispatch failed ({what}): {error:?}"))?;
    rx.recv()
        .map_err(|error| format!("preview surface: UI worker gone ({what}): {error}"))?
}

unsafe extern "system" fn surface_window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    // The child only hosts a swapchain; it has no behaviour of its own.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn create_child(parent: isize) -> Result<isize, String> {
    let instance = unsafe { GetModuleHandleW(None) }
        .map_err(|error| format!("preview surface: GetModuleHandleW: {error:?}"))?;
    let class = wide(CLASS_NAME);
    // Registering the class twice in one process is expected and harmless.
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(surface_window_proc),
            hInstance: HINSTANCE(instance.0),
            lpszClassName: windows::core::PCWSTR(class.as_ptr()),
            ..Default::default()
        });
    }
    let title = wide(WINDOW_NAME);
    // Created hidden and 1x1. The first real placement comes from React; a
    // flash of native surface in the wrong place must be impossible.
    // SAFETY: `parent` is the live main-window HWND; the class was registered
    // immediately above and the window proc has the signature Win32 requires.
    let child = unsafe {
        CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE(0),
            windows::core::PCWSTR(class.as_ptr()),
            windows::core::PCWSTR(title.as_ptr()),
            WINDOW_STYLE(WS_CHILD.0 | WS_CLIPCHILDREN.0 | WS_CLIPSIBLINGS.0),
            0,
            0,
            1,
            1,
            Some(HWND(parent as *mut c_void)),
            None,
            Some(HINSTANCE(instance.0)),
            None,
        )
    }
    .map_err(|error| format!("preview surface: CreateWindowExW: {error:?}"))?;
    Ok(child.0 as isize)
}

/// Create the child window on the UI thread.
pub(crate) fn create(app: &tauri::AppHandle, parent: isize) -> Result<isize, String> {
    on_ui_thread(app, "create", move || create_child(parent))
}

fn client_viewport(parent: isize) -> Result<region::Viewport, String> {
    let mut rect = RECT::default();
    // SAFETY: `parent` is the live main-window HWND supplied by `hwnd_of`.
    unsafe { GetClientRect(HWND(parent as *mut c_void), &mut rect) }
        .map_err(|error| format!("preview surface: GetClientRect: {error:?}"))?;
    Ok(region::Viewport::new(
        (rect.right - rect.left).max(0) as u32,
        (rect.bottom - rect.top).max(0) as u32,
    ))
}

/// Place and show (or hide) the child from a React-measured CSS rectangle.
pub(crate) fn set_bounds(
    app: &tauri::AppHandle,
    parent: isize,
    hwnd: isize,
    rect: CssRect,
    scale: f64,
    visible: bool,
) -> Result<RegionPlan, String> {
    on_ui_thread(app, "bounds", move || {
        let viewport = client_viewport(parent)?;
        // The child is parented to the main window, whose client area the
        // WebView2 fills; the webview origin is therefore (0, 0) in this space.
        let plan = region::plan(rect, scale, viewport, (0, 0))
            .map_err(|error| error.code().to_string())?;
        // SAFETY: `hwnd` was created by `create` and has not yet been destroyed.
        unsafe {
            // Always place the window, even while hidden: a later
            // visibility-only show (after the first successful native
            // presentation) must expose it at the current bounds, not at
            // the 1x1 creation size. Moving a hidden window is harmless.
            let bounds = plan.bounds;
            let _ = MoveWindow(
                HWND(hwnd as *mut c_void),
                bounds.x,
                bounds.y,
                bounds.width as i32,
                bounds.height as i32,
                true,
            );
            let _ = ShowWindow(
                HWND(hwnd as *mut c_void),
                if plan.visible && visible { SW_SHOW } else { SW_HIDE },
            );
        }
        Ok(plan)
    })
}

/// Show or hide without changing bounds.
pub(crate) fn set_visible(app: &tauri::AppHandle, hwnd: isize, visible: bool) -> Result<(), String> {
    on_ui_thread(app, "visibility", move || {
        // SAFETY: `hwnd` was created by `create` and has not yet been destroyed.
        unsafe {
            let _ = ShowWindow(
                HWND(hwnd as *mut c_void),
                if visible { SW_SHOW } else { SW_HIDE },
            );
        }
        Ok(())
    })
}

/// Proof that a reported CSS rectangle maps to the expected physical window.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeometryProof {
    pub expected: region::PhysicalRect,
    pub actual_x: i32,
    pub actual_y: i32,
    pub actual_width: i32,
    pub actual_height: i32,
}

pub(crate) fn geometry_proof(
    app: &tauri::AppHandle,
    parent: isize,
    hwnd: isize,
    rect: CssRect,
    scale: f64,
) -> Result<GeometryProof, String> {
    on_ui_thread(app, "geometry-proof", move || {
        let viewport = client_viewport(parent)?;
        let plan = region::plan(rect, scale, viewport, (0, 0))
            .map_err(|error| error.code().to_string())?;
        let mut actual = RECT::default();
        // SAFETY: both handles are live main/child windows created by this module.
        unsafe {
            GetWindowRect(HWND(hwnd as *mut c_void), &mut actual)
                .map_err(|error| format!("preview surface: GetWindowRect: {error:?}"))?;
            let mut top_left = POINT {
                x: actual.left,
                y: actual.top,
            };
            let mut bottom_right = POINT {
                x: actual.right,
                y: actual.bottom,
            };
            let _ = ScreenToClient(HWND(parent as *mut c_void), &mut top_left);
            let _ = ScreenToClient(HWND(parent as *mut c_void), &mut bottom_right);
            Ok(GeometryProof {
                expected: plan.bounds,
                actual_x: top_left.x,
                actual_y: top_left.y,
                actual_width: bottom_right.x - top_left.x,
                actual_height: bottom_right.y - top_left.y,
            })
        }
    })
}

/// Destroy the child window on the UI thread. The caller must drop the
/// `SurfacePresenter` FIRST so the `wgpu::Surface` never outlives its HWND.
pub(crate) fn destroy(app: &tauri::AppHandle, hwnd: isize) -> Result<(), String> {
    on_ui_thread(app, "destroy", move || {
        // SAFETY: `hwnd` was created by `create`; the presenter has been dropped.
        unsafe {
            let _ = DestroyWindow(HWND(hwnd as *mut c_void));
        }
        Ok(())
    })
}
