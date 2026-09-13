use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::Result;

/// Wraps a wgpu device and queue with adapter info for diagnostics.
pub struct GpuDevice {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_info: wgpu::AdapterInfo,
    pub limits: wgpu::Limits,
    /// Set to true when the device is suspected lost (recovery not yet implemented)
    pub device_lost: Arc<AtomicBool>,
}

impl GpuDevice {
    /// Initialize a GPU device, requesting the high-performance adapter.
    /// Returns Ok(None) if no GPU adapter is available (caller should fall back to CPU).
    pub async fn new() -> Result<Option<Self>> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await;

        let adapter = match adapter {
            Some(a) => a,
            None => {
                tracing::warn!("[GPU] No GPU adapter found");
                return Ok(None);
            }
        };

        let adapter_info = adapter.get_info();
        tracing::info!(
            "[GPU] Adapter: {} ({:?}) backend={:?}",
            adapter_info.name,
            adapter_info.device_type,
            adapter_info.backend,
        );

        let device_lost = Arc::new(AtomicBool::new(false));

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("Native Export GPU Renderer"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                },
                None,
            )
            .await?;

        let limits = device.limits();

        tracing::info!(
            "[GPU] Device initialized: max_texture_dimension_2d={}",
            limits.max_texture_dimension_2d,
        );

        Ok(Some(Self {
            device,
            queue,
            adapter_info,
            limits,
            device_lost,
        }))
    }

    /// Mark the device as lost (called when an unrecoverable GPU error is detected).
    pub fn mark_lost(&self) {
        self.device_lost.store(true, Ordering::SeqCst);
    }

    /// Check whether the device has been marked as lost.
    pub fn is_lost(&self) -> bool {
        self.device_lost.load(Ordering::SeqCst)
    }

    /// Whether the device can handle a texture of the given dimensions.
    pub fn can_support_texture(&self, width: u32, height: u32) -> bool {
        width <= self.limits.max_texture_dimension_2d
            && height <= self.limits.max_texture_dimension_2d
    }
}
