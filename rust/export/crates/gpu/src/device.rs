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
    /// Set to true when the device is suspected lost
    /// (`set_device_lost_callback` below writes it; [`GpuDevice::is_lost`]
    /// reads it; the recovery boundary in the preview context consumes it)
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

        // Device-loss signal (the executor's `is_lost` gate reads this flag):
        // wgpu-core invokes the callback exactly once when the underlying HAL
        // device dies (driver reset, adapter removal), on the thread that
        // detected it — hence `Send`. Capturing a flag clone (not `self`) is
        // what keeps the callback alive independently of the wrapper that
        // registered it.
        let lost_flag = device_lost.clone();
        device.set_device_lost_callback(move |reason, message| {
            tracing::error!(
                target: "native_preview",
                reason = ?reason,
                message = message,
                "[GPU] device LOST (flag set; preview recovery boundary will retire it)"
            );
            lost_flag.store(true, Ordering::SeqCst);
        });

        // wgpu 0.19's DEFAULT uncaptured-error handler panics. After a real
        // loss the device is invalid, so every remaining create/submit on it
        // becomes a validation error — without this handler each one would
        // panic the calling worker (the live render worker runs under
        // `run_guarded`, which records and RE-RAISES: a dead worker, not a
        // recovery). Logging instead degrades a lost or buggy device to
        // per-frame executor failures and the existing per-frame CPU
        // fallback, while the loss flag above drives the one-time
        // retirement. Errors still surface per frame in logs; nothing is
        // silently swallowed.
        device.on_uncaptured_error(Box::new(|error| {
            tracing::error!("[GPU] uncaptured wgpu error: {error}");
        }));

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
