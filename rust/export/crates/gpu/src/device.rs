use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use anyhow::Result;

/// Wraps a wgpu device and queue with adapter info for diagnostics.
///
/// Cloning shares the SAME underlying device: the inner handle block is
/// reference-counted (wgpu 0.19's `Device`/`Queue` are not `Clone`, so the
/// sharing lives one level up). A clone therefore never creates a second
/// device — it is how preview contexts share one warm device instead of each
/// paying acquisition. Field reads (`device.device`, `.queue`,
/// `.adapter_info`, `.limits`, `.device_lost`) keep working through the
/// [`Deref`](std::ops::Deref) impl below.
#[derive(Clone)]
pub struct GpuDevice {
    inner: Arc<GpuDeviceInner>,
}

/// Shared handle block behind [`GpuDevice`]. Public only because it names
/// the `Deref` target; construct devices via `GpuDevice::new`, never
/// directly. `adapter_info` stays public (cross-crate diagnostics read it);
/// everything else is crate-internal.
pub struct GpuDeviceInner {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub adapter_info: wgpu::AdapterInfo,
    pub(crate) limits: wgpu::Limits,
    /// Set to true when the device is suspected lost (recovery not yet implemented)
    pub(crate) device_lost: Arc<AtomicBool>,
}

impl std::ops::Deref for GpuDevice {
    type Target = GpuDeviceInner;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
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
            inner: Arc::new(GpuDeviceInner {
                device,
                queue,
                adapter_info,
                limits,
                device_lost,
            }),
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
