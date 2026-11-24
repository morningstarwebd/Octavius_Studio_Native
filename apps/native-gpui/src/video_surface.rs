//! Native video surface for the Program Monitor.
//!
//! GPUI 0.2.2 exposes no public GPU texture presentation API, so video pixels
//! are presented on a Win32 child HWND by the existing `ner_gpu::SurfacePresenter`.
//! Any failure is sticky-fail-closed: the GPUI placeholder remains visible.

use crate::video_frame::{place, FitMode, FramePlacement};
use ner_gpu::{GpuDevice, PresentResult, SurfacePresenter};
use std::ffi::c_void;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EnumWindows, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, MoveWindow, RegisterClassW, ShowWindow,
    WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW, SW_HIDE, SW_SHOW, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

const CLASS_NAME: &str = "OCTAVIUS_GPUI_VIDEO_SURFACE";
const WINDOW_NAME: &str = "Octavius GPUI video surface";

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Convert a logical rectangle to device pixels. `scale` comes from
/// `Window::scale_factor()`; GPUI layout values are logical, Win32 is physical.
pub fn physical_rect(x: f32, y: f32, width: f32, height: f32, scale: f32) -> (i32, i32, i32, i32) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    (
        (x * scale).round() as i32,
        (y * scale).round() as i32,
        (width * scale).round() as i32,
        (height * scale).round() as i32,
    )
}

struct FindContext {
    title: Vec<u16>,
    pid: u32,
    found: Option<isize>,
}

unsafe extern "system" fn find_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let context = unsafe { &mut *(lparam.0 as *mut FindContext) };
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return BOOL(1);
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != context.pid {
        return BOOL(1);
    }
    let mut buffer = vec![0u16; 512];
    let length = unsafe { GetWindowTextW(hwnd, &mut buffer) } as usize;
    let title = String::from_utf16_lossy(&buffer[..length]);
    if title.contains(&String::from_utf16_lossy(&context.title).trim_end_matches('\0')) {
        context.found = Some(hwnd.0 as isize);
        return BOOL(0);
    }
    BOOL(1)
}

/// Find the GPUI top-level HWND. gpui 0.2.2 exposes no public raw handle
/// (`PlatformWindow` is `pub(crate)`), so title + process id is the verified
/// integration seam (risk R1 in 09_RISKS_AND_OPEN_QUESTIONS.md).
pub fn find_gpui_window(title: &str, pid: u32) -> Option<isize> {
    let mut context = FindContext {
        title: wide(title),
        pid,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(find_window), LPARAM(&mut context as *mut _ as isize));
    }
    context.found
}

unsafe extern "system" fn surface_window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn create_child(parent: isize) -> Result<isize, String> {
    let instance = unsafe { GetModuleHandleW(None) }
        .map_err(|error| format!("video surface: GetModuleHandleW: {error:?}"))?;
    let class = wide(CLASS_NAME);
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(surface_window_proc),
            hInstance: HINSTANCE(instance.0),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        });
    }
    let name = wide(WINDOW_NAME);
    let child = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0),
            PCWSTR(class.as_ptr()),
            PCWSTR(name.as_ptr()),
            WINDOW_STYLE(WS_POPUP.0 | WS_CLIPCHILDREN.0 | WS_CLIPSIBLINGS.0),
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
    .map_err(|error| format!("video surface: CreateWindowExW: {error:?}"))?;
    Ok(child.0 as isize)
}

pub struct VideoSurfaceHost {
    parent: Option<isize>,
    /// GPUI window origin in the same coordinate space GPUI renders into.
    origin_override: Option<(i32, i32)>,
    hwnd: Option<isize>,
    device: Option<GpuDevice>,
    presenter: Option<SurfacePresenter>,
    visible: bool,
    failed: bool,
    last_error: Option<String>,
}

impl VideoSurfaceHost {
    pub fn new() -> Self {
        Self {
            parent: None,
            origin_override: None,
            hwnd: None,
            device: None,
            presenter: None,
            visible: false,
            failed: false,
            last_error: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.presenter.is_some() && !self.failed
    }

    pub fn device(&self) -> Option<GpuDevice> {
        self.device.clone()
    }

    pub fn status(&self) -> (bool, Option<String>) {
        (self.is_active(), self.last_error.clone())
    }

    /// Override the screen origin used when placing the owned popup surface.
    /// GPUI's `Window::window_bounds()` origin, in device pixels, is expected.
    pub fn set_screen_origin(&mut self, origin: (i32, i32)) {
        self.origin_override = Some(origin);
    }

    pub fn attach(&mut self, parent: isize) -> Result<(), String> {
        if self.failed || self.hwnd.is_some() {
            return Ok(());
        }
        let hwnd = create_child(parent)?;
        self.parent = Some(parent);
        self.hwnd = Some(hwnd);
        Ok(())
    }

    /// Create the presenter lazily on the first real physical extent, then keep
    /// its swapchain in sync with the GPUI-measured rectangle.
    pub fn set_bounds(&mut self, x: i32, y: i32, width: i32, height: i32) -> Result<(), String> {
        if self.failed {
            return Ok(());
        }
        let hwnd = self.hwnd.ok_or_else(|| "video surface: not attached".to_string())?;
        let parent = self.parent.ok_or_else(|| "video surface: no parent".to_string())?;
        let width = width.max(1);
        let height = height.max(1);

        // Owned popup coordinates are screen-relative; GPUI geometry is
        // relative to the parent's client area. Win32's ClientToScreen is a
        // fallback; GPUI's own window_bounds() origin (already in device
        // pixels) is the authority when available via the override.
        let mut origin = POINT { x: 0, y: 0 };
        unsafe {
            if !ClientToScreen(HWND(parent as *mut c_void), &mut origin).as_bool() {
                return Err("video surface: ClientToScreen failed".to_string());
            }
        }
        let surface_origin = self.origin_override.unwrap_or((origin.x, origin.y));

        unsafe {
            MoveWindow(
                HWND(hwnd as *mut c_void),
                surface_origin.0 + x,
                surface_origin.1 + y,
                width,
                height,
                true,
            )
            .map_err(|error| format!("video surface: MoveWindow: {error:?}"))?;
            let _ = ShowWindow(
                HWND(hwnd as *mut c_void),
                if self.visible { SW_SHOW } else { SW_HIDE },
            );
        }

        if self.presenter.is_none() {
            let device = match self.device.clone() {
                Some(device) => device,
                None => match futures::executor::block_on(GpuDevice::new()) {
                    Ok(Some(device)) => {
                        self.device = Some(device.clone());
                        device
                    }
                    Ok(None) => return self.fail("video surface: no GPU adapter available"),
                    Err(error) => return self.fail(&format!("video surface: GPU init: {error}")),
                },
            };
            // SAFETY: `hwnd` is live and is destroyed only in `detach`, after
            // the presenter (which owns the wgpu surface) has been dropped.
            let presenter = unsafe { SurfacePresenter::new(hwnd, device, width as u32, height as u32) }
                .map_err(|error| error.to_string());
            match presenter {
                Ok(presenter) => self.presenter = Some(presenter),
                Err(error) => return self.fail(&error),
            }
        } else if let Some(presenter) = self.presenter.as_mut() {
            if let Err(error) = presenter.resize(width as u32, height as u32) {
                return self.fail(&error.to_string());
            }
        }
        Ok(())
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        if let Some(hwnd) = self.hwnd {
            unsafe {
                let _ = ShowWindow(HWND(hwnd as *mut c_void), if visible { SW_SHOW } else { SW_HIDE });
            }
        }
    }

    /// Present one engine frame. A generation mismatch or device loss deactivates
    /// the surface instead of risking an invalid GPU operation.
    pub fn present(&mut self, texture: &wgpu::Texture, generation: Option<u64>) -> Result<PresentResult, String> {
        if self.failed {
            return Ok(PresentResult::Skipped);
        }
        match self.presenter.as_mut() {
            None => Ok(PresentResult::Skipped),
            Some(presenter) => match presenter.present(texture, generation) {
                Ok(result) => Ok(result),
                Err(error) => {
                    let message = error.to_string();
                    self.fail(&message)?;
                    Ok(PresentResult::Skipped)
                }
            },
        }
    }

    fn fail(&mut self, message: &str) -> Result<(), String> {
        self.failed = true;
        self.last_error = Some(message.to_string());
        self.presenter.take();
        Err(message.to_string())
    }

    pub fn detach(&mut self) {
        self.presenter.take();
        if let Some(hwnd) = self.hwnd.take() {
            unsafe {
                let _ = DestroyWindow(HWND(hwnd as *mut c_void));
            }
        }
        self.visible = false;
    }
}

impl Drop for VideoSurfaceHost {
    fn drop(&mut self) {
        self.detach();
    }
}

/// GPUI-owned entity holding the native surface. It is intentionally opt-in:
/// until a real engine frame is supplied, activating it would only show an
/// empty swapchain over the placeholder.
pub struct VideoSurface {
    host: VideoSurfaceHost,
}

impl VideoSurface {
    pub fn new() -> Self {
        Self {
            host: VideoSurfaceHost::new(),
        }
    }

    pub fn attach(&mut self, parent: isize) -> Result<(), String> {
        self.host.attach(parent)?;
        self.host.set_visible(true);
        Ok(())
    }

    pub fn place(&mut self, x: f32, y: f32, width: f32, height: f32, scale: f32) -> Result<(), String> {
        let (px, py, pw, ph) = physical_rect(x, y, width, height, scale);
        self.host.set_bounds(px, py, pw, ph)
    }

    /// Size the child surface to a real frame under a presentation mode.
    /// Fill is fail-closed: it needs a compose pass with UV cropping, which is
    /// deferred so it can never be faked by stretching the swapchain.
    pub fn place_frame(
        &mut self,
        frame: (u32, u32),
        monitor_origin: (f32, f32),
        monitor_size: (f32, f32),
        scale: f32,
        mode: FitMode,
        zoom: f32,
        pan: (f32, f32),
    ) -> Result<FramePlacement, String> {
        if mode == FitMode::Fill {
            return Err("video surface: Fill mode requires the deferred compose pass".to_string());
        }
        let placement = place(frame, monitor_size, mode, zoom, pan);
        let (x, y, width, height) = physical_rect(
            monitor_origin.0 + placement.x,
            monitor_origin.1 + placement.y,
            placement.width,
            placement.height,
            scale,
        );
        self.host.set_bounds(x, y, width, height)?;
        Ok(placement)
    }

    pub fn is_active(&self) -> bool {
        self.host.is_active()
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.host.set_visible(visible);
    }

    /// Verification-only frame source: writes a deterministic test pattern to a
    /// wgpu texture and presents it through the real presenter. This proves the
    /// frame → texture → child-surface path; it is NOT the product video path.
    pub fn present_debug_frame(&mut self) -> Result<(), String> {
        let device = self.host.device().ok_or_else(|| "video surface: no device".to_string())?;
        let (width, height) = (640u32, 360u32);
        let texture = device.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Octavius GPUI verification frame"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let bytes_per_row = width * 4;
        let mut data = vec![0u8; (bytes_per_row * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let offset = (y * bytes_per_row + x * 4) as usize;
                data[offset] = (x * 255 / width) as u8;
                data[offset + 1] = (y * 255 / height) as u8;
                data[offset + 2] = 180;
                data[offset + 3] = 255;
            }
        }
        device.queue.write_texture(
            wgpu::ImageCopyTexture { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &data,
            wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(bytes_per_row), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.host.present(&texture, Some(device.generation()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_rect_scales_logical_geometry() {
        assert_eq!(physical_rect(10.0, 20.0, 100.0, 50.0, 1.0), (10, 20, 100, 50));
        assert_eq!(physical_rect(10.0, 20.0, 100.0, 50.0, 1.25), (13, 25, 125, 63));
    }

    #[test]
    fn fresh_host_is_fail_closed_and_inactive() {
        let host = VideoSurfaceHost::new();
        assert!(!host.is_active());
        assert_eq!(host.status().0, false);
        assert!(host.status().1.is_none());
    }
}
