//! Native surface presentation of an already-rendered GPU texture.
//!
//! Terminology (review P0-1): this is **not** a zero-copy path. A GPU→GPU
//! fullscreen blit still runs. What is eliminated is:
//!
//! * the GPU→CPU readback (`copy_texture_to_buffer` + `map_async`),
//! * the CPU-mediated Tauri IPC frame transfer,
//! * the WebView texture upload.
//!
//! The presenter owns its own small blit pipeline but **shares the process's
//! one warm `GpuDevice`** (review P0-3): no second device, no second adapter,
//! and no mutable borrow of the renderer's `RenderGraphExecutor`.

use crate::device::GpuDevice;
use std::num::NonZeroIsize;
use wgpu::rwh::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};

mod blit;

/// Frame latency hint for the swapchain. `2` is the wgpu default and avoids
/// the documented CPU↔GPU serialization that some backends exhibit with `1`.
const FRAME_LATENCY: u32 = 2;

/// Fail-closed error surface. Every variant is recoverable by falling back to
/// the existing WebView/ORPV delivery path.
#[derive(Debug, thiserror::Error)]
pub enum SurfacePresentError {
    #[error("invalid window handle")]
    InvalidHandle,
    #[error("adapter cannot present to this window")]
    UnsupportedSurface,
    #[error("no surface configuration for {width}x{height}")]
    NoConfig { width: u32, height: u32 },
    #[error("frame has no GPU texture")]
    NoTexture,
    #[error("frame device generation {frame:?} differs from presenter {presenter}")]
    DeviceMismatch { frame: Option<u64>, presenter: u64 },
    #[error("device reported lost")]
    DeviceLost,
    #[error("surface was lost")]
    SurfaceLost,
    #[error("gpu error: {0}")]
    Gpu(String),
}

/// Whether a call actually put pixels on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentResult {
    /// The texture was blitted and presented.
    Presented,
    /// The swapchain had no frame ready; no error, nothing presented.
    Skipped,
}

/// Presents `RenderedFrame.texture` onto a Win32-child-window swapchain.
///
/// Drop this **before** destroying its HWND: the `wgpu::Surface` borrows the
/// window handle for its whole lifetime (review P0-6).
pub struct SurfacePresenter {
    device: GpuDevice,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    bind_group_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    /// Explicit FP16 → display blit for quality-profile frames.
    fp16_pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    generation: u64,
}

impl SurfacePresenter {
    /// Present a validated GPU canonical frame without readback or upload.
    pub fn present_canonical(
        &mut self,
        frame: &crate::canonical::GpuCanonicalFrame,
    ) -> Result<PresentResult, SurfacePresentError> {
        frame
            .validate_consumer_generation(self.generation)
            .map_err(|_| SurfacePresentError::DeviceMismatch {
                frame: Some(frame.device_generation),
                presenter: self.generation,
            })?;
        let fp16 = frame.descriptor.format == ner_color::frame::PixelFormat::Rgba16Float;
        self.present_with_pipeline(&frame.texture, Some(frame.device_generation), fp16)
    }
    /// Create a presenter for `hwnd` using the process's existing warm device.
    ///
    /// # Safety
    ///
    /// `hwnd` must be a live Win32 window handle and must remain valid until
    /// this presenter (and the `wgpu::Surface` it owns) has been dropped.
    pub unsafe fn new(
        hwnd: isize,
        device: GpuDevice,
        width: u32,
        height: u32,
    ) -> Result<Self, SurfacePresentError> {
        let raw = NonZeroIsize::new(hwnd).ok_or(SurfacePresentError::InvalidHandle)?;
        // SAFETY: the caller guarantees a live HWND that outlives `self`. The
        // raw handles are copied into the surface and retained until drop.
        let surface = unsafe {
            device.instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
                raw_window_handle: RawWindowHandle::Win32(Win32WindowHandle::new(raw)),
            })
        }
        .map_err(|e| SurfacePresentError::Gpu(e.to_string()))?;

        if !device.adapter().is_surface_supported(&surface) {
            return Err(SurfacePresentError::UnsupportedSurface);
        }

        let config = Self::build_config(&surface, &device, width, height)?;
        let bind_group_layout = blit::create_blit_layout(&device);
        let (pipeline, sampler) = blit::build_blit(&device, config.format, &bind_group_layout);
        let (fp16_pipeline, _) = blit::build_fp16_blit(&device, config.format, &bind_group_layout);
        // Configure BEFORE handing the presenter out: `get_current_texture()`
        // panics ("Surface was not configured?") on an unconfigured surface.
        surface.configure(&device.device, &config);
        let generation = device.generation();

        Ok(Self {
            device,
            surface,
            config,
            bind_group_layout,
            pipeline,
            fp16_pipeline,
            sampler,
            generation,
        })
    }

    /// Process-unique identity of the device that owns this presenter.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// True when the shared device has reported a genuine mid-session loss.
    pub fn is_lost(&self) -> bool {
        self.device.is_lost()
    }

    /// Current swapchain extent, in device pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Reconfigure for a new device-pixel extent. No-op when unchanged.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), SurfacePresentError> {
        let width = width.max(1);
        let height = height.max(1);
        if width == self.config.width && height == self.config.height {
            return Ok(());
        }
        let previous_format = self.config.format;
        self.config = Self::build_config(&self.surface, &self.device, width, height)?;
        if self.config.format != previous_format {
            let (pipeline, sampler) =
                blit::build_blit(&self.device, self.config.format, &self.bind_group_layout);
            let (fp16_pipeline, _) =
                blit::build_fp16_blit(&self.device, self.config.format, &self.bind_group_layout);
            self.pipeline = pipeline;
            self.fp16_pipeline = fp16_pipeline;
            self.sampler = sampler;
        }
        self.surface.configure(&self.device.device, &self.config);
        Ok(())
    }

    /// Blit one rendered texture to the swapchain.
    ///
    /// The `device_generation` guard is mandatory: a texture created by a
    /// different device cannot legally be sampled here.
    pub fn present(
        &mut self,
        texture: &wgpu::Texture,
        device_generation: Option<u64>,
    ) -> Result<PresentResult, SurfacePresentError> {
        self.present_with_pipeline(texture, device_generation, false)
    }

    fn present_with_pipeline(
        &mut self,
        texture: &wgpu::Texture,
        device_generation: Option<u64>,
        fp16: bool,
    ) -> Result<PresentResult, SurfacePresentError> {
        if self.device.is_lost() {
            return Err(SurfacePresentError::DeviceLost);
        }
        match device_generation {
            Some(generation) if generation == self.generation => {}
            other => return Err(SurfacePresentError::DeviceMismatch {
                frame: other,
                presenter: self.generation,
            }),
        }

        let (width, height) = (self.config.width, self.config.height);
        // wgpu 0.19 reports "should be reconfigured" as `SurfaceTexture.suboptimal`,
        // NOT as a `SurfaceError` variant (review P0-2).
        let surface_texture = match self.surface.get_current_texture() {
            Ok(texture) => texture,
            Err(wgpu::SurfaceError::Timeout) => return Ok(PresentResult::Skipped),
            Err(wgpu::SurfaceError::Outdated) => {
                self.resize(width.max(1), height.max(1))?;
                self.surface
                    .get_current_texture()
                    .map_err(|e| SurfacePresentError::Gpu(e.to_string()))?
            }
            Err(wgpu::SurfaceError::Lost) => return Err(SurfacePresentError::SurfaceLost),
            Err(e) => return Err(SurfacePresentError::Gpu(e.to_string())),
        };
        let suboptimal = surface_texture.suboptimal;

        let source_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("preview_surface_bind_group"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&source_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let target_view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("preview_surface_present"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("preview_surface_blit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(if fp16 {
                &self.fp16_pipeline
            } else {
                &self.pipeline
            });
            pass.set_bind_group(0, &bind_group, &[]);
            pass.draw(0..6, 0..1);
        }
        self.device.queue.submit(Some(encoder.finish()));
        surface_texture.present();

        if suboptimal {
            self.resize(width, height)?;
        }
        Ok(PresentResult::Presented)
    }

    fn build_config(
        surface: &wgpu::Surface<'_>,
        device: &GpuDevice,
        width: u32,
        height: u32,
    ) -> Result<wgpu::SurfaceConfiguration, SurfacePresentError> {
        let width = width.max(1);
        let height = height.max(1);
        let mut config = surface
            .get_default_config(device.adapter(), width, height)
            .ok_or(SurfacePresentError::NoConfig { width, height })?;
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        // `get_default_config` takes `caps.present_modes[0]`, which on the
        // Vulkan backend here is a mode wgpu cannot translate (it logs
        // "Unrecognized present mode" and swapchain acquisition stalls).
        // Fifo is the one mode guaranteed by the WebGPU spec.
        config.present_mode = wgpu::PresentMode::Fifo;
        config.desired_maximum_frame_latency = FRAME_LATENCY;
        Ok(config)
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fp16_and_rgba8_blit_pipelines_build_on_real_device() {
        let Ok(Some(dev)) = GpuDevice::new().await else {
            eprintln!("SKIP fp16 blit pipeline build: no GPU adapter");
            return;
        };
        for format in [
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureFormat::Bgra8UnormSrgb,
            wgpu::TextureFormat::Rgba8Unorm,
        ] {
            let layout = blit::create_blit_layout(&dev);
            let (rgba_pipeline, _) = blit::build_blit(&dev, format, &layout);
            let (fp16_pipeline, _) = blit::build_fp16_blit(&dev, format, &layout);
            let _ = rgba_pipeline.get_bind_group_layout(0);
            let _ = fp16_pipeline.get_bind_group_layout(0);
        }
        eprintln!("[2C_PREVIEW] FP16/RGBA8 blit pipelines built on {}", dev.adapter_info.name);
    }

    #[test]
    fn present_result_is_copy_eq() {
        let a = PresentResult::Presented;
        let b = a;
        assert_eq!(a, b);
        assert_ne!(a, PresentResult::Skipped);
    }

    #[test]
    fn error_messages_are_lowercase_without_trailing_punctuation() {
        let err = SurfacePresentError::InvalidHandle;
        let message = err.to_string();
        assert!(message.chars().next().is_some_and(|c| c.is_lowercase()));
        assert!(!message.ends_with('.'));
    }
}
