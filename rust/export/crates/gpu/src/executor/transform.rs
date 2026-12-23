//! Spatial transforms, cropping, and texture padding.

use super::*;

impl RenderGraphExecutor {
    /// Transform: spatial transform (position, scale, rotation, anchor, flip).
    pub(crate) fn render_transform(
        &mut self,
        node_id: &str,
        input: &Port,
        x: f64,
        y: f64,
        scale_x: f64,
        scale_y: f64,
        rotate: f64,
        anchor_x: f64,
        anchor_y: f64,
        flip_x: bool,
        flip_y: bool,
        source_width: f32,
        source_height: f32,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
        frame_idx: u64,
    ) -> Result<Arc<wgpu::Texture>> {
        let src_texture = previous.get(&input.node_id).context(format!(
            "Transform '{}' input '{}' not found",
            node_id, input.node_id
        ))?;
        let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let fp16 = src_texture.format() == TextureFormat::Rgba16Float;

        // Create pipeline on first use
        if if fp16 { self.fp16_transform_pipeline.is_none() } else { self.transform_pipeline.is_none() } {
            let layout =
                self.device
                    .device
                    .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                        label: Some("transform_layout"),
                        entries: &[
                            wgpu::BindGroupLayoutEntry {
                                binding: 0,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Texture {
                                    sample_type: wgpu::TextureSampleType::Float {
                                        filterable: true,
                                    },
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
                            wgpu::BindGroupLayoutEntry {
                                binding: 2,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Buffer {
                                    ty: wgpu::BufferBindingType::Uniform,
                                    has_dynamic_offset: false,
                                    min_binding_size: None,
                                },
                                count: None,
                            },
                        ],
                    });
            let _ = self.shaders.get_or_compile(
                &self.device.device,
                "fullscreen_quad",
                shaders::FULLSCREEN_QUAD_VERT,
            );
            let _ = self.shaders.get_or_compile(
                &self.device.device,
                "transform_frag",
                shaders::TRANSFORM_FRAGMENT,
            );
            let vert = self.shader("fullscreen_quad")?;
            let frag = self.shader("transform_frag")?;
            let pipe = self.build_fullscreen_pipeline_for_format(
                "transform_pipeline",
                vert,
                frag,
                "fs_transform",
                &layout,
                src_texture.format(),
            );
            if fp16 { self.fp16_transform_pipeline = Some(Arc::new((pipe, layout))); }
            else { self.transform_pipeline = Some(Arc::new((pipe, layout))); }
        }

        let arc = (if fp16 { &self.fp16_transform_pipeline } else { &self.transform_pipeline })
            .as_ref()
            .context("Transform pipeline not created")?;
        let (ref pipeline, ref layout) = **arc;

        // Rotation over-extent: the output must be the rotated AABB of the
        // scaled source, not merely `source Ã— |scale|`. Without this expansion
        // the rotated styled text (box + border + shadow) is clipped to a
        // `source Ã— scale` rectangle â€” the "border doesn't match / layout
        // compressed" symptom. Mirrors `composite_rotated` + the render-graph
        // builder, which size the node the same way.
        let box_w = (source_width as f64 * scale_x.abs()).max(1.0);
        let box_h = (source_height as f64 * scale_y.abs()).max(1.0);
        let (out_w, out_h) = if rotate != 0.0 {
            let r = rotate.to_radians();
            let c = r.cos().abs();
            let s = r.sin().abs();
            let ex = box_w * 0.5;
            let ey = box_h * 0.5;
            (
                ((ex * c + ey * s) * 2.0).max(1.0) as u32,
                ((ex * s + ey * c) * 2.0).max(1.0) as u32,
            )
        } else {
            (box_w as u32, box_h as u32)
        };

        let (target, target_view) = self.create_render_target_for_format(
            out_w, out_h, &format!("transform_out_{}", node_id), src_texture.format(),
        );

        // Build the transform uniform via the shared typed struct. Its
        // #[repr(C)] layout matches the WGSL `TransformParams` struct
        // field-for-field; field offsets are asserted in shaders.rs tests.
        // `x`/`y` here is the builder-resolved box-local pivot
        // (`anchor * box_size`) â€” consumed verbatim as the transform's pivot,
        // never re-derived from the anchor (TRANSFORM_CONTRACT.md Â§2.1/Â§6).
        let params = shaders::TransformParams::new(
            out_w as f32,
            out_h as f32,
            [x as f32, y as f32],
            [scale_x as f32, scale_y as f32],
            [anchor_x as f32, anchor_y as f32],
            rotate.to_radians() as f32,
            source_width,
            source_height,
            flip_x,
            flip_y,
        );
        let param_data = bytemuck::bytes_of(&params);

        let (uniform_buf, uniform_offset, uniform_size) =
            self.next_uniform_slot(std::mem::size_of::<shaders::TransformParams>());
        self.device
            .queue
            .write_buffer(&uniform_buf, uniform_offset, param_data);

        let bind_group = self
            .device
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("transform_bg_{}", node_id)),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&src_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &uniform_buf,
                            offset: uniform_offset,
                            size: Some(uniform_size),
                        }),
                    },
                ],
            });

        // DIAGNOSTIC: Pre-draw bind group and texture binding verification
        if self.debug_first_frame {
            tracing::info!(
                "[TRANSFORM_DIAG] node={} src_texture.size={}x{} src_texture.format={:?} target.size={}x{} target.format={:?} sample_count=1 mip_level=1",
                node_id,
                src_texture.size().width,
                src_texture.size().height,
                src_texture.format(),
                target.size().width,
                target.size().height,
                target.format(),
            );
            tracing::info!(
                "[TRANSFORM_DIAG] node={} bind_group_layout_entries=3 (0=texture, 1=sampler, 2=uniform) bind_group_entries=3",
                node_id,
            );
            tracing::info!(
                "[TRANSFORM_DIAG] node={} sampler=FilteringClampToEdge uniform_buf_size={} bytes_per_row={}",
                node_id,
                std::mem::size_of::<shaders::TransformParams>(),
                out_w * 4,
            );
            tracing::info!(
                "[TRANSFORM_DIAG] node={} uniform_params={:?}",
                node_id,
                params,
            );
        }

        // Run the transform pass. Its output is the final result for this node.
        self.run_fullscreen_pass(pipeline, &target_view, &bind_group, out_w, out_h);

        // DIAGNOSTIC: Stage readback for Transform (INPUT + OUTPUT)
        if self.debug_first_frame {
            let (sw, sh) = (src_texture.size().width, src_texture.size().height);
            if let Ok(pixels) = self.readback_texture(src_texture, 4, 4, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[STAGE_READBACK] frame=0 node={} kind=Transform INPUT w={} h={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, sw, sh, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }
            if let Ok(pixels) = self.readback_texture(&target, out_w, out_h, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[STAGE_READBACK] frame=0 node={} kind=Transform OUTPUT(full) w={} h={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, out_w, out_h, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }

            // DIAGNOSTIC (per user request): CPU mirror of `fs_transform`'s
            // inverse mapping. A 4x4 top-left readback is misleading for a
            // transform whose top-left output pixel maps to the source's
            // transparent rounded corner â€” it reads zero even when the rest of
            // the output is valid. This reports the ACTUAL source UV each output
            // pixel samples and how many lie inside [0,1].
            let total = (out_w as u64).saturating_mul(out_h as u64);
            let mut inside = 0u64;
            for py in 0..out_h {
                for px in 0..out_w {
                    let frag_x = px as f64 + 0.5;
                    let frag_y = py as f64 + 0.5;
                    let rel_x = frag_x - x;
                    let rel_y = frag_y - y;
                    let src_x = rel_x / scale_x.max(1e-4) + anchor_x * source_width as f64;
                    let src_y = rel_y / scale_y.max(1e-4) + anchor_y * source_height as f64;
                    let u = src_x / source_width as f64;
                    let v = src_y / source_height as f64;
                    if u >= 0.0 && u <= 1.0 && v >= 0.0 && v <= 1.0 {
                        inside += 1;
                    }
                }
            }
            let uv_at = |px: f64, py: f64| -> (f64, f64) {
                let frag_x = px + 0.5;
                let frag_y = py + 0.5;
                let rel_x = frag_x - x;
                let rel_y = frag_y - y;
                let src_x = rel_x / scale_x.max(1e-4) + anchor_x * source_width as f64;
                let src_y = rel_y / scale_y.max(1e-4) + anchor_y * source_height as f64;
                (src_x / source_width as f64, src_y / source_height as f64)
            };
            let center = uv_at((out_w as f64 - 1.0) / 2.0, (out_h as f64 - 1.0) / 2.0);
            let tl = uv_at(0.0, 0.0);
            let br = uv_at((out_w - 1) as f64, (out_h - 1) as f64);
            let pct = if total > 0 {
                (inside as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            tracing::info!(
                "[TRANSFORM_UV] node={} out={}x{} src={}x{} pivot=({:.3},{:.3}) scale=({:.3},{:.3}) anchor=({:.3},{:.3}) center_uv=({:.3},{:.3}) tl_uv=({:.3},{:.3}) br_uv=({:.3},{:.3}) uv_inside_pct={:.2}% any_fragment_samples_source={}",
                node_id, out_w, out_h, source_width as u32, source_height as u32,
                x, y, scale_x, scale_y, anchor_x, anchor_y,
                center.0, center.1, tl.0, tl.1, br.0, br.1, pct, inside > 0,
            );
        }

        // EXPERIMENT: GPU test texture â€” 2x2 checkerboard through Copy â†’ Output
        // If Media upload is broken but the render pipeline is healthy,
        // this will produce visible (non-black) output.
        // If both Media and test texture produce black, the pipeline itself is broken.
        if self.debug_first_frame {
            let test_tex = self.create_test_texture(&format!("test_texture_{}", node_id));
            let test_src_view = test_tex.create_view(&wgpu::TextureViewDescriptor::default());

            let pair = self.copy_pipeline()?;
            let (test_target, test_target_view) =
                self.create_render_target(2, 2, &format!("test_copy_out_{}", node_id));

            let test_bind_group =
                self.device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("test_copy_bg_{}", node_id)),
                        layout: &pair.1,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&test_src_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Sampler(&self.sampler),
                            },
                        ],
                    });

            self.run_fullscreen_pass(&pair.0, &test_target_view, &test_bind_group, 2, 2);

            // Read back the test texture output
            if let Ok(pixels) = self.readback_texture(&test_target, 2, 2, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[TEST_TEXTURE] frame=0 node={} test_copy OUTPUT w=2 h=2 R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }

            // Also read back the raw test texture to verify upload worked
            if let Ok(pixels) = self.readback_texture(&test_tex, 2, 2, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[TEST_TEXTURE] frame=0 node={} test_texture RAW w=2 h=2 R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }

            // EXPERIMENT 2: GPU checkerboard through Transform (identity)
            // This isolates the Transform stage itself â€” if the checkerboard
            // comes through Transform with identity params and produces video,
            // the transform math is correct and the Media handoff is the bug.
            // If it's still black, the Transform pipeline (bindings, shader,
            // render pass) is broken regardless of the source texture.
            {
                let test_tex2 =
                    self.create_test_texture(&format!("test_transform_tex_{}", node_id));
                let test_src_view2 = test_tex2.create_view(&wgpu::TextureViewDescriptor::default());

                // Get or create the transform pipeline
                if self.transform_pipeline.is_none() {
                    let layout = self.device.device.create_bind_group_layout(
                        &wgpu::BindGroupLayoutDescriptor {
                            label: Some("test_transform_layout"),
                            entries: &[
                                wgpu::BindGroupLayoutEntry {
                                    binding: 0,
                                    visibility: wgpu::ShaderStages::FRAGMENT,
                                    ty: wgpu::BindingType::Texture {
                                        sample_type: wgpu::TextureSampleType::Float {
                                            filterable: true,
                                        },
                                        view_dimension: wgpu::TextureViewDimension::D2,
                                        multisampled: false,
                                    },
                                    count: None,
                                },
                                wgpu::BindGroupLayoutEntry {
                                    binding: 1,
                                    visibility: wgpu::ShaderStages::FRAGMENT,
                                    ty: wgpu::BindingType::Sampler(
                                        wgpu::SamplerBindingType::Filtering,
                                    ),
                                    count: None,
                                },
                                wgpu::BindGroupLayoutEntry {
                                    binding: 2,
                                    visibility: wgpu::ShaderStages::FRAGMENT,
                                    ty: wgpu::BindingType::Buffer {
                                        ty: wgpu::BufferBindingType::Uniform,
                                        has_dynamic_offset: false,
                                        min_binding_size: None,
                                    },
                                    count: None,
                                },
                                wgpu::BindGroupLayoutEntry {
                                    binding: 3,
                                    visibility: wgpu::ShaderStages::FRAGMENT,
                                    ty: wgpu::BindingType::Buffer {
                                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                                        has_dynamic_offset: false,
                                        min_binding_size: None,
                                    },
                                    count: None,
                                },
                            ],
                        },
                    );
                    let _ = self.shaders.get_or_compile(
                        &self.device.device,
                        "fullscreen_quad",
                        shaders::FULLSCREEN_QUAD_VERT,
                    );
                    let _ = self.shaders.get_or_compile(
                        &self.device.device,
                        "transform_frag",
                        shaders::TRANSFORM_FRAGMENT,
                    );
                    let vert = self.shader("fullscreen_quad")?;
                    let frag = self.shader("transform_frag")?;
                    let pipe = self.build_fullscreen_pipeline(
                        "test_transform_pipeline",
                        vert,
                        frag,
                        "fs_transform",
                        &layout,
                    );
                    self.transform_pipeline = Some(Arc::new((pipe, layout)));
                }
                let arc = self
                    .transform_pipeline
                    .as_ref()
                    .context("Test transform pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;

                // Identity uniform: scale=1, position=0, no rotation, no flip
                // Source size matches the 2x2 test texture.
                let identity_params = shaders::TransformParams::new(
                    2.0,
                    2.0,
                    [0.0, 0.0],
                    [1.0, 1.0],
                    [0.0, 0.0],
                    0.0,
                    2.0,
                    2.0,
                    false,
                    false,
                );
                let (identity_ubo, uniform_offset, uniform_size) =
                    self.next_uniform_slot(std::mem::size_of::<shaders::TransformParams>());
                self.device.queue.write_buffer(
                    &identity_ubo,
                    uniform_offset,
                    bytemuck::bytes_of(&identity_params),
                );

                let test_transform_bg =
                    self.device
                        .device
                        .create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some(&format!("test_transform_bg_{}", node_id)),
                            layout,
                            entries: &[
                                wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: wgpu::BindingResource::TextureView(&test_src_view2),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 1,
                                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 2,
                                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                        buffer: &identity_ubo,
                                        offset: uniform_offset,
                                        size: Some(uniform_size),
                                    }),
                                },
                            ],
                        });

                let (test_t_target, test_t_target_view) =
                    self.create_render_target(2, 2, &format!("test_transform_out_{}", node_id));
                self.run_fullscreen_pass(pipeline, &test_t_target_view, &test_transform_bg, 2, 2);

                if let Ok(pixels) = self.readback_texture(&test_t_target, 2, 2, 0) {
                    let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                        min_max_rgba(&pixels);
                    tracing::info!(
                        "[TEST_TEXTURE] frame=0 node={} test_transform OUTPUT w=2 h=2 R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                        node_id, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                    );
                }
            }
        }

        // Forensic bisection (WS-1): dump the transformed text texture so the
        // pre-upload raster (`text_<id>_f0.png`) can be diffed against the
        // post-transform result (Rotation/Scale resample lives in this pass).
        if diag_enabled() && should_log_frame(frame_idx) {
            if let Ok(pixels) = self.readback_texture(&target, out_w, out_h, frame_idx) {
                Self::dump_png_diag(
                    &format!("text_{}_f{}_transform", node_id, frame_idx),
                    &pixels,
                    out_w,
                    out_h,
                );
            }
        }

        Ok(Arc::new(target))
    }

    /// Create a tiny 2x2 checkerboard texture on the GPU for pipeline diagnostics.
    /// Red, Green, Blue, White â€” no CPU upload involved.
    pub(crate) fn create_test_texture(&self, label: &str) -> wgpu::Texture {
        let pixel_data: [u8; 16] = [
            255, 0, 0, 255, // Red
            0, 255, 0, 255, // Green
            0, 0, 255, 255, // Blue
            255, 255, 255, 255, // White
        ];
        let texture = self.device.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: 2,
                height: 2,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        self.device.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixel_data,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(8),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: 2,
                height: 2,
                depth_or_array_layers: 1,
            },
        );
        texture
    }

    /// Crop: crops the input texture to the given fractional rect.
    pub(crate) fn render_crop(
        &mut self,
        node_id: &str,
        input: &Port,
        top: f64,
        right: f64,
        bottom: f64,
        left: f64,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
    ) -> Result<Arc<wgpu::Texture>> {
        let src_texture = previous.get(&input.node_id).context(format!(
            "Crop '{}' input '{}' not found",
            node_id, input.node_id
        ))?;
        let fp16 = src_texture.format() == TextureFormat::Rgba16Float;

        if top <= 0.0 && right <= 0.0 && bottom <= 0.0 && left <= 0.0 {
            return Ok(Arc::clone(src_texture));
        }

        if if fp16 { self.fp16_crop_pipeline.is_none() } else { self.crop_pipeline.is_none() } {
            let layout =
                self.device
                    .device
                    .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                        label: Some("crop_layout"),
                        entries: &[
                            wgpu::BindGroupLayoutEntry {
                                binding: 0,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Texture {
                                    sample_type: wgpu::TextureSampleType::Float {
                                        filterable: true,
                                    },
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
                            wgpu::BindGroupLayoutEntry {
                                binding: 2,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Buffer {
                                    ty: wgpu::BufferBindingType::Uniform,
                                    has_dynamic_offset: false,
                                    min_binding_size: None,
                                },
                                count: None,
                            },
                        ],
                    });
            let _ = self.shaders.get_or_compile(
                &self.device.device,
                "fullscreen_quad",
                shaders::FULLSCREEN_QUAD_VERT,
            );
            let crop_frag = r"
@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;

struct CropParams { uv_min: vec2<f32>, uv_max: vec2<f32>, };
@group(0) @binding(2) var<uniform> params: CropParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@fragment
fn fs_crop(input: VertexOutput) -> @location(0) vec4<f32> {
    let src_uv = params.uv_min + input.uv * (params.uv_max - params.uv_min);
    return textureSample(input_texture, input_sampler, src_uv);
}
";
            let _ = self
                .shaders
                .get_or_compile(&self.device.device, "crop_frag", crop_frag);
            let vert = self.shader("fullscreen_quad")?;
            let frag = self.shader("crop_frag")?;
            let pipe = self.build_fullscreen_pipeline_for_format(
                "crop_pipeline", vert, frag, "fs_crop", &layout, src_texture.format(),
            );
            if fp16 { self.fp16_crop_pipeline = Some(Arc::new((pipe, layout))); }
            else { self.crop_pipeline = Some(Arc::new((pipe, layout))); }
        }

        let arc = (if fp16 { &self.fp16_crop_pipeline } else { &self.crop_pipeline })
            .as_ref()
            .context("Crop pipeline not created")?;
        let (ref pipeline, ref layout) = **arc;
        let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let src_size = src_texture.size();
        let src_w = src_size.width as f64;
        let src_h = src_size.height as f64;
        let uv_min_x = (left / src_w).clamp(0.0, 1.0) as f32;
        let uv_min_y = (top / src_h).clamp(0.0, 1.0) as f32;
        let uv_max_x = (1.0 - right / src_w).clamp(0.0, 1.0) as f32;
        let uv_max_y = (1.0 - bottom / src_h).clamp(0.0, 1.0) as f32;
        let out_w = ((uv_max_x - uv_min_x) as f64 * src_w).max(1.0) as u32;
        let out_h = ((uv_max_y - uv_min_y) as f64 * src_h).max(1.0) as u32;

        let (target, target_view) = self.create_render_target_for_format(
            out_w, out_h, &format!("crop_out_{}", node_id), src_texture.format(),
        );

        let params: [f32; 4] = [uv_min_x, uv_min_y, uv_max_x, uv_max_y];
        let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(16);
        self.device
            .queue
            .write_buffer(
            &uniform_buf,
            uniform_offset,
            bytemuck::cast_slice(&params[..]),
            );

        let bind_group = self
            .device
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("crop_bg_{}", node_id)),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&src_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &uniform_buf,
                            offset: uniform_offset,
                            size: Some(uniform_size),
                        }),
                    },
                ],
            });

        self.run_fullscreen_pass(pipeline, &target_view, &bind_group, out_w, out_h);
        Ok(Arc::new(target))
    }
}
