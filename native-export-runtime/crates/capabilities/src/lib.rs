use anyhow::Result;

pub struct Capabilities {
    pub gpu: GpuCapabilities,
    pub decoders: Vec<HardwareDecoderInfo>,
    pub encoders: Vec<HardwareEncoderInfo>,
    pub memory: MemoryCapabilities,
}

pub struct GpuCapabilities {
    pub adapter_name: String,
    pub vendor: String,
    pub max_texture_dimension: u32,
    pub max_compute_workgroup_size: u32,
    pub supported_texture_formats: Vec<wgpu::TextureFormat>,
}

pub struct MemoryCapabilities {
    pub dedicated_vram_bytes: Option<u64>,
    pub shared_memory_bytes: u64,
    pub recommended_texture_budget: u64,
}

pub struct HardwareDecoderInfo {
    pub name: String,
    pub codec: String,
}

pub struct HardwareEncoderInfo {
    pub name: String,
    pub codec: String,
}

impl Capabilities {
    pub async fn detect() -> Result<Self> {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await
            .ok_or_else(|| anyhow::anyhow!("No GPU adapter found"))?;

        let (device, _) = adapter
            .request_device(&Default::default(), None)
            .await?;

        let info = adapter.get_info();
        let gpu = GpuCapabilities {
            adapter_name: info.name.clone(),
            vendor: info.vendor.to_string(),
            max_texture_dimension: device.limits().max_texture_dimension_2d,
            max_compute_workgroup_size: device.limits().max_compute_workgroup_size_x,
            supported_texture_formats: vec![
                wgpu::TextureFormat::Rgba8Unorm,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                wgpu::TextureFormat::Bgra8Unorm,
            ],
        };

        let decoders = probe_hardware_decoders();
        let encoders = probe_hardware_encoders();
        let memory = MemoryCapabilities {
            dedicated_vram_bytes: None,
            shared_memory_bytes: 512 * 1024 * 1024,
            recommended_texture_budget: 256 * 1024 * 1024,
        };

        Ok(Self {
            gpu,
            decoders,
            encoders,
            memory,
        })
    }
}

fn probe_hardware_decoders() -> Vec<HardwareDecoderInfo> {
    vec![] // Probe via ffmpeg-next at runtime
}

fn probe_hardware_encoders() -> Vec<HardwareEncoderInfo> {
    vec![] // Probe via ffmpeg-next at runtime
}
