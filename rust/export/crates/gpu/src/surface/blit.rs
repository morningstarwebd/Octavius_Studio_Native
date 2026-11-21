//! Fullscreen copy pipeline used by native surface presentation.
//!
//! It owns no device: everything is built from the caller's shared `GpuDevice`.

use crate::device::GpuDevice;
use crate::shaders::common::{COPY_FRAGMENT, FULLSCREEN_QUAD_VERT};
use wgpu::TextureFormat;

/// Build the bind-group layout, render pipeline and sampler for the blit.
///
/// The replace blend matches `build_fullscreen_pipeline` in the renderer: the
/// shader writes the complete straight-alpha pixel, so source-over would
/// premultiply it a second time.
pub(crate) fn build_blit(
    device: &GpuDevice,
    format: TextureFormat,
) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline, wgpu::Sampler) {
    let vert = device
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("preview_surface_vert"),
            source: wgpu::ShaderSource::Wgsl(FULLSCREEN_QUAD_VERT.into()),
        });
    let frag = device
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("preview_surface_frag"),
            source: wgpu::ShaderSource::Wgsl(COPY_FRAGMENT.into()),
        });
    let bind_group_layout = device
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
        });
    let pipeline_layout = device
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("preview_surface_pipeline_layout"),
            bind_group_layouts: &[&bind_group_layout],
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
            label: Some("preview_surface_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &vert,
                entry_point: "vs_fullscreen_quad",
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &frag,
                entry_point: "fs_copy",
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
    (bind_group_layout, pipeline, sampler)
}
