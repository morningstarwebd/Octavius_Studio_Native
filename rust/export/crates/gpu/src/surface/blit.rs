//! Fullscreen blit pipelines used by native surface presentation.
//!
//! It owns no device: everything is built from the caller's shared `GpuDevice`.
//!
//! Two source representations are qualified:
//!
//! * RGBA8 sRGB straight-alpha working textures — copied verbatim into the
//!   swapchain (the sRGB attachment performs the transfer encode).
//! * FP16 linear-premultiplied quality textures — explicitly unpremultiplied
//!   here, then written for the swapchain format. This is the presentation
//!   boundary that requires display-encoded bytes; no RGBA8 texture is
//!   manufactured on the render side.

use crate::device::GpuDevice;
use crate::shaders::common::{COPY_FRAGMENT, FULLSCREEN_QUAD_VERT};
use wgpu::{BindGroupLayout, RenderPipeline, Sampler, TextureFormat};

const FP16_TO_DISPLAY_FRAGMENT: &str = r"
@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_fp16_to_display(input: VertexOutput) -> @location(0) vec4<f32> {
    // FP16 working textures are linear premultiplied. The swapchain expects
    // straight alpha; an sRGB attachment applies the transfer encode, so the
    // shader only un-premultiplies here.
    let premul = textureSample(input_texture, input_sampler, input.uv);
    let a = clamp(premul.a, 0.0, 1.0);
    let straight = select(vec3<f32>(0.0), premul.rgb / max(a, 0.000001), a > 0.000001);
    return vec4<f32>(straight, a);
}
";

const FP16_TO_UNORM_FRAGMENT: &str = r"
@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn lin_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) { return 12.92 * c; }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}

@fragment
fn fs_fp16_to_display(input: VertexOutput) -> @location(0) vec4<f32> {
    // A UNORM swapchain has no automatic transfer encode: apply it here.
    let premul = textureSample(input_texture, input_sampler, input.uv);
    let a = clamp(premul.a, 0.0, 1.0);
    let straight = select(vec3<f32>(0.0), premul.rgb / max(a, 0.000001), a > 0.000001);
    return vec4<f32>(
        vec3<f32>(lin_to_srgb(straight.r), lin_to_srgb(straight.g), lin_to_srgb(straight.b)),
        a,
    );
}
";

fn is_srgb_attachment(format: TextureFormat) -> bool {
    matches!(
        format,
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Bgra8UnormSrgb
    )
}

/// Build the RGBA8 copy blit used by the default fast profile.
pub(crate) fn build_blit(
    device: &GpuDevice,
    format: TextureFormat,
    layout: &BindGroupLayout,
) -> (RenderPipeline, Sampler) {
    build_blit_for_source(device, format, false, layout)
}

/// Build the FP16 → display blit for quality-profile frames.
///
/// Reuses the caller's existing bind-group layout so the same bind group and
/// sampler work with both pipelines.
pub(crate) fn build_fp16_blit(
    device: &GpuDevice,
    format: TextureFormat,
    layout: &BindGroupLayout,
) -> (RenderPipeline, Sampler) {
    build_blit_for_source(device, format, true, layout)
}

/// Build a fullscreen blit pipeline. The replace blend matches
/// `build_fullscreen_pipeline` in the renderer: the shader writes the complete
/// pixel, so source-over would premultiply it a second time.
pub(crate) fn create_blit_layout(device: &GpuDevice) -> BindGroupLayout {
    device
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("preview_surface_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        })
}

fn build_blit_for_source(
    device: &GpuDevice,
    format: TextureFormat,
    fp16: bool,
    layout: &BindGroupLayout,
) -> (RenderPipeline, Sampler) {
    let vert = device
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("preview_surface_vert"),
            source: wgpu::ShaderSource::Wgsl(FULLSCREEN_QUAD_VERT.into()),
        });
    let fragment_source = if fp16 {
        if is_srgb_attachment(format) {
            FP16_TO_DISPLAY_FRAGMENT
        } else {
            FP16_TO_UNORM_FRAGMENT
        }
    } else {
        COPY_FRAGMENT
    };
    let frag = device
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("preview_surface_frag"),
            source: wgpu::ShaderSource::Wgsl(fragment_source.into()),
        });
    let pipeline_layout = device
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("preview_surface_pipeline_layout"),
            bind_group_layouts: &[layout],
            push_constant_ranges: &[],
        });
    let replace = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::Zero,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::Zero,
            operation: wgpu::BlendOperation::Add,
        },
    };
    let pipeline = device
        .device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(if fp16 {
                "preview_surface_fp16_pipeline"
            } else {
                "preview_surface_pipeline"
            }),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &vert,
                entry_point: "vs_fullscreen_quad",
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &frag,
                entry_point: if fp16 {
                    "fs_fp16_to_display"
                } else {
                    "fs_copy"
                },
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(replace),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });
    let sampler = device.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("preview_surface_sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    });
    (pipeline, sampler)
}
