//! Windows capture adapter.
//!
//! Source enumeration is rebuilt on Win32 rather than ported from Electron:
//! `EnumDisplayMonitors` for displays, `EnumWindows` + the DWM extended frame
//! bounds for windows (so a shadowed window reports its visible rectangle, not
//! the invisible resize border), and DPI-per-monitor for the scale factor.
//! Capture itself is the shared ffmpeg/gdigrab driver; cursor telemetry is
//! sampled here because `GetCursorPos` is also in physical virtual-screen
//! pixels, which is exactly what gdigrab records — normalization is one
//! subtraction and one division, never an inferred scale.

use std::ffi::c_void;
use std::mem::size_of;

use windows::core::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, IsIconic, IsWindowVisible,
};

use super::super::ffmpeg;
use super::super::types::{
    CaptureRect, RecordingCapabilities, RecordingError, RecordingSource,
};
use super::Buttons;

/// Windows smaller than this are tooltips and splitters, not content.
const MIN_WINDOW_WIDTH: i32 = 160;
const MIN_WINDOW_HEIGHT: i32 = 90;
/// A window list longer than this is not a picker, it is a wall.
const MAX_WINDOW_SOURCES: usize = 250;

pub fn capabilities() -> RecordingCapabilities {
    let devices = audio_devices();
    let ffmpeg = ffmpeg::find_ffmpeg();
    let (native_capture, reason) = match &ffmpeg {
        Ok(_) => (true, None),
        Err(error) => (false, Some(error.message.clone())),
    };
    RecordingCapabilities {
        platform: "windows".to_string(),
        native_capture,
        source_kinds: vec![
            "display".to_string(),
            "window".to_string(),
            "area".to_string(),
        ],
        pause_resume: native_capture,
        cursor_telemetry: native_capture,
        microphone: !devices.is_empty(),
        // DirectShow has no loopback device. System audio would need a WASAPI
        // loopback capture path, which this adapter does not implement, so the
        // UI must not offer it.
        system_audio: false,
        audio_device_count: devices.len(),
        motion_presets: RecordingCapabilities::motion_presets(),
        reason,
    }
}

pub fn audio_devices() -> Vec<String> {
    match ffmpeg::find_ffmpeg() {
        Ok(path) => ffmpeg::audio_devices(&path),
        Err(_) => Vec::new(),
    }
}

pub fn list_sources() -> Result<Vec<RecordingSource>, RecordingError> {
    let mut sources = displays();
    sources.extend(windows_sources(&sources));
    sources.sort_by(|a, b| {
        let area = |s: &RecordingSource| i64::from(s.width) * i64::from(s.height);
        area(b).cmp(&area(a))
    });
    Ok(sources)
}

// ─── Displays ───────────────────────────────────────────────────────────────

fn displays() -> Vec<RecordingSource> {
    struct Ctx {
        monitors: Vec<(HMONITOR, RECT)>,
    }
    unsafe extern "system" fn callback(
        monitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        // SAFETY: `data` is the `&mut Ctx` this function was called with; the
        // callback outlives exactly that borrow (EnumDisplayMonitors is
        // synchronous).
        let ctx = unsafe { &mut *(data.0 as *mut Ctx) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            ctx.monitors.push((monitor, info.rcMonitor));
        }
        BOOL(1)
    }

    let mut ctx = Box::new(Ctx {
        monitors: Vec::new(),
    });
    let _ = unsafe {
        EnumDisplayMonitors(None, None, Some(callback), LPARAM(&mut *ctx as *mut Ctx as isize))
    };
    // Deterministic ids: sort by virtual-screen position, not enumeration
    // order (which the OS does not guarantee).
    ctx.monitors.sort_by_key(|(_, rect)| (rect.left, rect.top));

    ctx.monitors
        .iter()
        .enumerate()
        .map(|(index, (monitor, rect))| {
            let scale = dpi_scale(*monitor);
            RecordingSource {
                id: format!("display:{index}"),
                kind: "display".to_string(),
                title: format!(
                    "Display {} ({}×{})",
                    index + 1,
                    rect.right - rect.left,
                    rect.bottom - rect.top
                ),
                app_name: None,
                x: rect.left,
                y: rect.top,
                width: (rect.right - rect.left).max(0) as u32,
                height: (rect.bottom - rect.top).max(0) as u32,
                scale_factor: scale,
                display_id: Some(format!("display:{index}")),
            }
        })
        .collect()
}

fn dpi_scale(monitor: HMONITOR) -> f64 {
    let mut dpi_x = 96u32;
    let mut dpi_y = 96u32;
    let result = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    if result.is_ok() && dpi_x > 0 {
        f64::from(dpi_x) / 96.0
    } else {
        1.0
    }
}

// ─── Windows ────────────────────────────────────────────────────────────────

/// Bounding rectangle of every display in virtual-screen coordinates. A
/// window's DWM frame can stick out past this (maximized windows especially),
/// and gdigrab requires the capture rect to lie fully inside the desktop.
fn virtual_screen(displays: &[RecordingSource]) -> Option<CaptureRect> {
    let first = displays.first()?;
    let (mut left, mut top) = (first.x, first.y);
    let (mut right, mut bottom) = (
        first.x + first.width as i32,
        first.y + first.height as i32,
    );
    for display in &displays[1..] {
        left = left.min(display.x);
        top = top.min(display.y);
        right = right.max(display.x + display.width as i32);
        bottom = bottom.max(display.y + display.height as i32);
    }
    Some(CaptureRect {
        x: left,
        y: top,
        width: (right - left).max(0) as u32,
        height: (bottom - top).max(0) as u32,
    })
}

fn windows_sources(displays: &[RecordingSource]) -> Vec<RecordingSource> {
    struct Ctx {
        out: Vec<RecordingSource>,
        displays: Vec<RecordingSource>,
    }
    unsafe extern "system" fn callback(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the `&mut Ctx` this call was made with.
        let ctx = unsafe { &mut *(data.0 as *mut Ctx) };
        if let Some(source) = describe_window(hwnd, &ctx.displays) {
            ctx.out.push(source);
        }
        BOOL(1)
    }

    let mut ctx = Box::new(Ctx {
        out: Vec::new(),
        displays: displays.to_vec(),
    });
    let _ = unsafe { EnumWindows(Some(callback), LPARAM(&mut *ctx as *mut Ctx as isize)) };
    let mut out = ctx.out;
    out.sort_by(|a, b| {
        let area = |s: &RecordingSource| i64::from(s.width) * i64::from(s.height);
        area(b).cmp(&area(a))
    });
    out.truncate(MAX_WINDOW_SOURCES);
    out
}

fn describe_window(hwnd: HWND, displays: &[RecordingSource]) -> Option<RecordingSource> {
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() || unsafe { IsIconic(hwnd) }.as_bool() {
        return None;
    }
    let title_length = unsafe { GetWindowTextLengthW(hwnd) };
    if title_length <= 0 {
        return None;
    }
    let mut title_buffer = vec![0u16; title_length as usize + 1];
    let copied = unsafe { GetWindowTextW(hwnd, &mut title_buffer) };
    if copied <= 0 {
        return None;
    }
    let title: String = String::from_utf16_lossy(&title_buffer[..copied as usize])
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }

    let mut rect = visible_bounds(hwnd)?;
    if let Some(screen) = virtual_screen(displays) {
        let frame = CaptureRect {
            x: rect.left,
            y: rect.top,
            width: (rect.right - rect.left).max(0) as u32,
            height: (rect.bottom - rect.top).max(0) as u32,
        };
        let clipped = frame.intersect_screen(screen)?;
        rect = RECT {
            left: clipped.x,
            top: clipped.y,
            right: clipped.x + clipped.width as i32,
            bottom: clipped.y + clipped.height as i32,
        };
    }
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width < MIN_WINDOW_WIDTH || height < MIN_WINDOW_HEIGHT {
        return None;
    }

    let center = (rect.left + width / 2, rect.top + height / 2);
    let display_id = displays
        .iter()
        .find(|display| {
            center.0 >= display.x
                && center.0 < display.x + display.width as i32
                && center.1 >= display.y
                && center.1 < display.y + display.height as i32
        })
        .map(|display| display.id.clone());

    let scale = {
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi > 0 {
            f64::from(dpi) / 96.0
        } else {
            1.0
        }
    };

    Some(RecordingSource {
        id: format!("window:{}", hwnd.0 as isize),
        kind: "window".to_string(),
        title: title.chars().take(120).collect(),
        app_name: process_name(hwnd),
        x: rect.left,
        y: rect.top,
        width: width as u32,
        height: height as u32,
        scale_factor: scale,
        display_id,
    })
}

/// The visible rectangle: DWM's extended frame bounds exclude the invisible
/// resize border that `GetWindowRect` includes on Windows 10/11.
fn visible_bounds(hwnd: HWND) -> Option<RECT> {
    let mut frame = RECT::default();
    let dwm = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut frame as *mut RECT as *mut c_void,
            size_of::<RECT>() as u32,
        )
    };
    if dwm.is_ok() && frame.right > frame.left && frame.bottom > frame.top {
        return Some(frame);
    }
    let mut fallback = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut fallback) }.is_ok()
        && fallback.right > fallback.left
        && fallback.bottom > fallback.top
    {
        return Some(fallback);
    }
    None
}

fn process_name(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid == 0 {
        return None;
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = vec![0u16; 1024];
    let mut length = buffer.len() as u32;
    let result = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buffer.as_mut_ptr()),
            &mut length,
        )
    };
    let _ = unsafe { CloseHandle(process) };
    result.ok()?;
    let path = String::from_utf16_lossy(&buffer[..length as usize]);
    let file = std::path::Path::new(&path)
        .file_name()?
        .to_string_lossy()
        .into_owned();
    Some(file)
}

// ─── Cursor + buttons ───────────────────────────────────────────────────────

pub fn cursor_sample(rect: CaptureRect) -> Option<(f64, f64)> {
    let mut point = POINT::default();
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut point) }.ok()?;
    Some(rect.normalize(point.x, point.y))
}

pub fn poll_buttons() -> Buttons {
    let pressed = |key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| -> bool {
        // Negative high bit = currently down.
        let state = unsafe { GetAsyncKeyState(i32::from(key.0)) };
        state < 0
    };
    Buttons {
        left: pressed(VK_LBUTTON),
        right: pressed(VK_RBUTTON),
        middle: pressed(VK_MBUTTON),
    }
}
