//! Multilayer compositing, mask shapes, adjustments, and global grading.

use super::*;

impl RenderGraphExecutor {
    pub(crate) fn render_mask(
        &mut self,
        node_id: &str,
        input: &Port,
        masks: &[MaskParams],
        // F-04: false = straight-alpha output for the clip-mask ->
        // fs_composite consumer; true = premultiplied output for the
        // effect-mask -> hardware over-blend consumer.
        premultiply: bool,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
        frame_width: u32,
        frame_height: u32,
    ) -> Result<Arc<wgpu::Texture>> {
        if masks.is_empty() {
            let t = previous.get(&input.node_id).context(format!(
                "MaskNode '{}' input '{}' not found",
                node_id, input.node_id
            ))?;
            return Ok(Arc::clone(t));
        }

        if self.mask_pipeline.is_none() {
            self.create_mask_pipeline()?;
        }

        // Resolve mattes before borrowing the pipeline: resolution can fail
        // (fail-policy missing frame) and uploads need &mut self.
        let matte_bindings = self.resolve_matte_bindings(masks)?;

        let arc = self
            .mask_pipeline
            .as_ref()
            .context("Mask pipeline not created")?;
        let (ref pipeline, ref layout) = **arc;

        // Start with the input texture; accumulate UNION (max) coverage across all
        // masks into a running coverage texture so the original color is preserved
        // (chaining premultiplied outputs would intersect instead of union).
        let original = previous
            .get(&input.node_id)
            .context(format!(
                "MaskNode '{}' input '{} not found",
                node_id, input.node_id
            ))?
            .clone();
        let mut current = self
            .mask_zero
            .clone()
            .context("Mask zero texture not created")?;

        for (i, mask) in masks.iter().enumerate() {
            let (target, target_view) = self.create_render_target(
                frame_width,
                frame_height,
                &format!("mask_out_{}_{}", node_id, i),
            );

            let shape_code: f32 = match mask.shape {
                MaskShape::Oval => 0.0,
                MaskShape::Rectangle => 1.0,
                MaskShape::Custom => 2.0,
            };
            let matte = &matte_bindings[i];
            let (matte_w, matte_h) = matte
                .texture
                .as_ref()
                .map(|t| {
                    let size = t.size();
                    (size.width as f32, size.height as f32)
                })
                .unwrap_or((1.0, 1.0));
            let mut uniform = shaders::MaskUniformParams::new(
                mask.x,
                mask.y,
                mask.width,
                mask.height,
                shape_code,
                mask.inverted,
                mask.feather_norm,
                mask.corner_radius,
                mask.opacity,
                mask.points.len() as u32,
                mask.expansion_norm,
                mask.combine.index() as f32,
                i == 0,
                [matte.mode, matte.alpha, matte_w, matte_h],
            );
            uniform.premultiply = if premultiply { 1.0 } else { 0.0 };
            let uniform_bytes = bytemuck::bytes_of(&uniform);

            let (uniform_buf, uniform_offset, uniform_size) =
                self.next_uniform_slot(uniform_bytes.len());
            self.device
                .queue
                .write_buffer(&uniform_buf, uniform_offset, uniform_bytes);

            // Polygon vertex storage buffer. Bound only when the mask is a
            // custom polygon (at least 3 points); otherwise a 1-point dummy is
            // bound so the shader's always-present binding stays valid.
            let (poly_buf, poly_bytes): (wgpu::Buffer, Vec<f32>) = if mask.points.len() >= 3 {
                let flat: Vec<f32> = mask
                    .points
                    .iter()
                    .flat_map(|(x, y)| vec![*x as f32, *y as f32])
                    .collect();
                let b = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("mask_poly_{}_{}", node_id, i)),
                    size: (flat.len() * 4) as u64,
                    usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                (b, flat)
            } else {
                let b = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("mask_poly_dummy_{}_{}", node_id, i)),
                    size: 8,
                    usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                (b, vec![0.0f32, 0.0])
            };
            self.device
                .queue
                .write_buffer(&poly_buf, 0, bytemuck::cast_slice(&poly_bytes[..]));

            let src_view = original.create_view(&wgpu::TextureViewDescriptor::default());
            let cov_view = current.create_view(&wgpu::TextureViewDescriptor::default());
            // Binding 5 is always present; a 1x1 opaque-white texture stands in
            // when the entry is geometry-only (matte_mode 0 never samples it).
            let matte_tex = matte
                .texture
                .as_deref()
                .or(self.mask_zero.as_deref())
                .context("Mask zero texture not created")?;
            let matte_view = matte_tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("mask_bg_{}_{}", node_id, i)),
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
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: poly_buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::TextureView(&cov_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: wgpu::BindingResource::TextureView(&matte_view),
                        },
                    ],
                });

            self.run_fullscreen_pass(
                pipeline,
                &target_view,
                &bind_group,
                frame_width,
                frame_height,
            );
            current = Arc::new(target);
        }

        Ok(current)
    }

    /// Composite: accumulate multiple layers with source-over alpha blending.
    pub(crate) fn render_composite(
        &mut self,
        node_id: &str,
        layers: &[CompositeLayer],
        previous: &HashMap<String, Arc<wgpu::Texture>>,
        frame_width: u32,
        frame_height: u32,
        frame_idx: u64,
        background_color: [f32; 4],
    ) -> Result<Arc<wgpu::Texture>> {
        if layers.is_empty() {
            let (tex, _) = self.create_render_target(
                frame_width,
                frame_height,
                &format!("composite_empty_{}", node_id),
            );
            return Ok(Arc::new(tex));
        }

        // One env lookup per frame, shared by every diagnostic below.
        let diag_on = std::env::var("NATIVE_DIAG").is_ok();

        // Create composite pipeline on first use
        if self.composite_pipeline.is_none() {
            let layout =
                self.device
                    .device
                    .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                        label: Some("composite_layout"),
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
                                binding: 2,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                                count: None,
                            },
                            wgpu::BindGroupLayoutEntry {
                                binding: 3,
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
                "composite_frag",
                shaders::COMPOSITE_FRAGMENT,
            );
            let vert = self.shader("fullscreen_quad")?;
            let frag = self.shader("composite_frag")?;
            let pipe = self.build_fullscreen_pipeline(
                "composite_pipeline",
                vert,
                frag,
                "fs_composite",
                &layout,
            );
            self.composite_pipeline = Some(Arc::new((pipe, layout)));
        }

        // Compositor: placement-aware, while preserving the legacy behavior of
        // full-canvas stacks exactly. A bottom layer WITHOUT placement is
        // copied into the accumulator as an opaque seed â€” the dissolve opacity
        // semantics depend on this (the bottom full-canvas layer must act as an
        // opaque backdrop so a fade-out layer beneath a fade-in layer yields the
        // correct opaque mix). A bottom layer WITH placement (a text bbox
        // texture) cannot seed via a straight copy, so the accumulator starts
        // transparent and that layer composites with its source/destination
        // rect. Every layer after the seed runs through the same placement-aware
        // composite pass.
        let src0 = previous.get(&layers[0].input.node_id).context(format!(
            "Composite '{}' layer '{}' not found",
            node_id, layers[0].input.node_id
        ))?;
        let seed_w = src0.size().width;
        let seed_h = src0.size().height;
        // Invariant: any texture smaller than the canvas MUST specify its
        // placement. Without a dest_rect the shader samples at fullscreen UV
        // and would stretch the texture across the whole frame (the original
        // bbox-text distortion). This guards against future regressions.
        debug_assert!(
            layers[0].dest_rect.is_some()
                || (seed_w == frame_width && seed_h == frame_height),
            "composite layer '{}' source texture {}x{} is smaller than canvas {}x{} but has no dest_rect",
            layers[0].input.node_id, seed_w, seed_h, frame_width, frame_height,
        );
        let placed_seed = layers[0].dest_rect.is_some()
            || layers[0].source_rect.is_some()
            || layers[0].source_has_alpha;

        // Phase 1.3 diagnostic (gated by NATIVE_DIAG): state the composite
        // CONTRACT per layer — which layer is the opaque/bg SEED and which are
        // blended — alongside its z_index, opacity and blend_mode. A dissolve
        // pair must present the OUTGOING clip as the seed (idx 0, opacity 1.0,
        // Normal) and the INCOMING clip as a blended layer (opacity=progress,
        // LinearDodge). If the incoming ever shows up as the seed, or the
        // outgoing as the blend, this line names it. Emitted on frame 0 and on
        // any frame whose stack actually blends, so a 30 fps transition does
        // not flood the log once it settles.
        if diag_on {
            let any_blend = layers
                .iter()
                .skip(1)
                .any(|l| l.opacity < 0.999 || l.blend_mode != BlendMode::Normal);
            if frame_idx == 0 || any_blend {
                for (idx, layer) in layers.iter().enumerate() {
                    let role = if idx == 0 {
                        if placed_seed {
                            "seed-cleared-bg"
                        } else {
                            "seed-opaque-copy"
                        }
                    } else {
                        "blend"
                    };
                    tracing::info!(
                        target: "native_preview",
                        "[COMPOSITE_CONTRACT_DIAG] node={} frame={} idx={} role={} input_node={} z_index={} opacity={:.3} blend={:?} blend_param={:?} src_has_alpha={}",
                        node_id,
                        frame_idx,
                        idx,
                        role,
                        layer.input.node_id,
                        layer.z_index,
                        layer.opacity,
                        layer.blend_mode,
                        layer.blend_mode_param,
                        layer.source_has_alpha,
                    );
                }
            }
        }

        let (mut accum, mut accum_view) = self.create_render_target(
            frame_width,
            frame_height,
            &format!("composite_acc_{}", node_id),
        );
        let mut seeded_cpu = false;
        if placed_seed {
            // Seed the accumulator with the SCENE BACKGROUND (not transparent
            // black): uncovered regions and glyph-edge matting must composite
            // against the project's background color, matching the CPU path.
            // Bytes are written raw into an Rgba8UnormSrgb texture, so convert
            // the graph's linear [0..1] back to encoded u8 here.
            match ner_protocol::resource_pressure::checked_rgba_bytes(
                "composite_seed_clear",
                frame_width,
                frame_height,
            )
            .and_then(|len| {
                ner_protocol::resource_pressure::try_zeroed_bytes("composite_seed_clear", len)
            }) {
                Ok(mut clear) => {
                    let bg_bytes = [
                        (background_color[0] * 255.0).round() as u8,
                        (background_color[1] * 255.0).round() as u8,
                        (background_color[2] * 255.0).round() as u8,
                        (background_color[3] * 255.0).round() as u8,
                    ];
                    for chunk in clear.chunks_exact_mut(4) {
                        chunk.copy_from_slice(&bg_bytes);
                    }
                    self.write_texture_aligned(
                        &accum,
                        &clear,
                        frame_width,
                        frame_height,
                        &format!("composite_clear_{}", node_id),
                    );
                    seeded_cpu = true;
                }
                Err(pressure) => {
                    tracing::error!(
                        target: "native_preview",
                        subsystem = "gpu_composite",
                        tag = pressure.tag,
                        requested_bytes = pressure.requested_bytes,
                        width = frame_width,
                        height = frame_height,
                        "allocation pressure on composite seed buffer; falling back to GPU copy"
                    );
                }
            }
        }
        if !seeded_cpu {
            let src_view = src0.create_view(&wgpu::TextureViewDescriptor::default());
            let pair = self.copy_pipeline()?;
            let bg = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("composite_copy_bg_{}", node_id)),
                    layout: &pair.1,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&src_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                });
            self.run_fullscreen_pass(&pair.0, &accum_view, &bg, frame_width, frame_height);
        }

        // DIAGNOSTIC (gated by NATIVE_DIAG): readback after the seed. A full
        // texture readback is a GPU sync, so it only happens when diagnosing.
        if frame_idx == 0 && diag_on {
            if let Ok(pixels) = self.readback_texture(&accum, 4, 4, frame_idx) {
                let (mut r_min, mut r_max) = (255u8, 0u8);
                let (mut g_min, mut g_max) = (255u8, 0u8);
                let (mut b_min, mut b_max) = (255u8, 0u8);
                let (mut a_min, mut a_max) = (255u8, 0u8);
                for chunk in pixels.chunks(4) {
                    r_min = r_min.min(chunk[0]);
                    r_max = r_max.max(chunk[0]);
                    g_min = g_min.min(chunk[1]);
                    g_max = g_max.max(chunk[1]);
                    b_min = b_min.min(chunk[2]);
                    b_max = b_max.max(chunk[2]);
                    a_min = a_min.min(chunk[3]);
                    a_max = a_max.max(chunk[3]);
                }
                tracing::info!(
                    target: "native_preview",
                    "[COMPOSITE_READBACK] frame=0 after_seed src={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    layers[0].input.node_id, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }
        }

        let (tex_b, view_b) = self.create_render_target(
            frame_width,
            frame_height,
            &format!("composite_buf_b_{}", node_id),
        );
        let mut accum2 = tex_b;
        let mut accum2_view = view_b;

        let arc = self
            .composite_pipeline
            .as_ref()
            .context("Composite pipeline not created")?;
        let (ref pipeline, ref layout) = **arc;

        // A placed seed layer composites first (starting from the transparent
        // accumulator); an unplaced seed was already copied, so start at layer 1.
        let start_idx = if placed_seed { 0 } else { 1 };
        for (loop_idx, layer) in layers[start_idx..].iter().enumerate() {
            let idx = start_idx + loop_idx;
            let src_tex = previous.get(&layer.input.node_id).context(format!(
                "Composite '{}' layer '{}' not found",
                node_id, layer.input.node_id
            ))?;
            let src_w = src_tex.size().width;
            let src_h = src_tex.size().height;

            debug_assert!(
                layer.dest_rect.is_some()
                    || (src_w == frame_width && src_h == frame_height),
                "composite layer '{}' source texture {}x{} is smaller than canvas {}x{} but has no dest_rect",
                layer.input.node_id, src_w, src_h, frame_width, frame_height,
            );

            let src_rect = match layer.source_rect {
                Some(r) => [r.x as f32, r.y as f32, r.width as f32, r.height as f32],
                None => [0.0, 0.0, src_w as f32, src_h as f32],
            };
            let dst_rect = match layer.dest_rect {
                Some(r) => [r.x as f32, r.y as f32, r.width as f32, r.height as f32],
                None => [0.0, 0.0, frame_width as f32, frame_height as f32],
            };

            let src_view = src_tex.create_view(&wgpu::TextureViewDescriptor::default());
            let dst_view = accum.create_view(&wgpu::TextureViewDescriptor::default());

            let blend_num = blend_mode_to_f32(&layer.blend_mode);
            // Dissolve carries per-clip hash seed (0..1); HSL previously used 0.5 (now W3C, unused).
            let blend_param: f32 = if let Some(p) = layer.blend_mode_param {
                p as f32
            } else {
                match layer.blend_mode {
                    BlendMode::Dissolve => 0.5,
                    BlendMode::Hue
                    | BlendMode::Saturation
                    | BlendMode::Color
                    | BlendMode::Luminosity => 0.5,
                    _ => 0.0,
                }
            };
            let params = shaders::CompositeParams::new(
                frame_width as f32,
                frame_height as f32,
                src_rect,
                dst_rect,
                layer.opacity.clamp(0.0, 1.0) as f32,
                blend_num,
                blend_param,
            );
            let (uniform_buf, uniform_offset, uniform_size) =
                self.next_uniform_slot(std::mem::size_of::<shaders::CompositeParams>());
            self.device.queue.write_buffer(
                &uniform_buf,
                uniform_offset,
                bytemuck::bytes_of(&params),
            );

            let bind_group = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("composite_bg_{}", node_id)),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&dst_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&src_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &uniform_buf,
                                offset: uniform_offset,
                                size: Some(uniform_size),
                            }),
                        },
                    ],
                });

            self.run_fullscreen_pass(
                pipeline,
                &accum2_view,
                &bind_group,
                frame_width,
                frame_height,
            );
            std::mem::swap(&mut accum, &mut accum2);
            std::mem::swap(&mut accum_view, &mut accum2_view);

            // DIAGNOSTIC (gated by NATIVE_DIAG): readback after each blend pass.
            if frame_idx == 0 && diag_on {
                if let Ok(pixels) = self.readback_texture(&accum, 4, 4, frame_idx) {
                    let (mut r_min, mut r_max) = (255u8, 0u8);
                    let (mut g_min, mut g_max) = (255u8, 0u8);
                    let (mut b_min, mut b_max) = (255u8, 0u8);
                    let (mut a_min, mut a_max) = (255u8, 0u8);
                    for chunk in pixels.chunks(4) {
                        r_min = r_min.min(chunk[0]);
                        r_max = r_max.max(chunk[0]);
                        g_min = g_min.min(chunk[1]);
                        g_max = g_max.max(chunk[1]);
                        b_min = b_min.min(chunk[2]);
                        b_max = b_max.max(chunk[2]);
                        a_min = a_min.min(chunk[3]);
                        a_max = a_max.max(chunk[3]);
                    }
                    tracing::info!(
                        target: "native_preview",
                        "[COMPOSITE_READBACK] frame=0 after_layer{} src={} dst=({:.0},{:.0},{:.0},{:.0}) R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                        idx + 1, layer.input.node_id, dst_rect[0], dst_rect[1], dst_rect[2], dst_rect[3],
                        r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                    );
                }
            }
        }

        Ok(Arc::new(accum))
    }

    /// Adjustment layer: run effects over the accumulated frame.
    pub(crate) fn render_adjustment(
        &mut self,
        node_id: &str,
        input: &Port,
        effects: &[EffectOp],
        _opacity: f64,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
        frame_width: u32,
        frame_height: u32,
    ) -> Result<Arc<wgpu::Texture>> {
        if effects.is_empty() {
            return self.render_copy(node_id, input, previous);
        }
        // Create a copy of the input and apply effects (same pattern as effect_stack)
        let src_texture = previous.get(&input.node_id).context(format!(
            "Adjustment '{}' input '{}' not found",
            node_id, input.node_id
        ))?;
        let src_w = frame_width;
        let src_h = frame_height;

        let (initial_tex, initial_view) =
            self.create_render_target(src_w, src_h, &format!("adj_input_{}", node_id));
        let mut current_tex: Arc<wgpu::Texture> = Arc::new(initial_tex);
        let mut current_view = initial_view;
        {
            let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());
            let pair = self.copy_pipeline()?;
            let bg = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("adj_copy_bg_{}", node_id)),
                    layout: &pair.1,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&src_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                });
            self.run_fullscreen_pass(&pair.0, &current_view, &bg, src_w, src_h);
        }

        for (i, effect) in effects.iter().enumerate() {
            let pair = self.effect_pipeline(effect)?;
            let (ref pipeline, ref layout) = *pair;

            let next_tex = self.run_effect_passes(
                effect,
                pipeline,
                layout,
                Arc::clone(&current_tex),
                src_w,
                src_h,
                &format!("adj_effect_{}_{}", node_id, i),
                wgpu::TextureFormat::Rgba8UnormSrgb,
            )?;
            let next_view = next_tex.create_view(&wgpu::TextureViewDescriptor::default());

            // Per-effect masks (R0-B1): an effect inside an Adjustment honors
            // its masks exactly like EffectStack does — composite the masked
            // contribution over the un-masked input. (Previously ignored here
            // while CPU `apply_effects` honored them.)
            let masked_composite = if !effect.masks.is_empty() {
                let mut prev = HashMap::new();
                prev.insert(
                    "__fx_masked_input".to_string(),
                    Arc::clone(&next_tex),
                );
                let effected_masked = self.render_mask(
                    &format!("{}_{}", node_id, i),
                    &Port::new("__fx_masked_input"),
                    &effect.masks,
                    true,
                    &prev,
                    src_w,
                    src_h,
                )?;
                Some(self.over_blend_composite(
                    node_id,
                    i,
                    &current_tex,
                    &effected_masked,
                    src_w,
                    src_h,
                )?)
            } else {
                None
            };

            drop(current_view);
            match masked_composite {
                Some(composited) => {
                    current_view = composited.create_view(&wgpu::TextureViewDescriptor::default());
                    current_tex = Arc::new(composited);
                }
                None => {
                    current_tex = next_tex;
                    current_view = next_view;
                }
            }
        }

        Ok(current_tex)
    }

    // â”€â”€ Global grading pass â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    pub(crate) fn render_global_grading(
        &mut self,
        node_id: &str,
        input: &Port,
        params: &GlobalGradingParams,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
    ) -> Result<Arc<wgpu::Texture>> {
        let src_texture = previous.get(&input.node_id).context(format!(
            "GlobalGrading '{}' input '{}' not found",
            node_id, input.node_id
        ))?;
        let src_w = src_texture.size().width;
        let src_h = src_texture.size().height;

        // A disabled grading block is a no-op pass-through (the builder also
        // skips inserting the node entirely, this guards manual graphs).
        if !params.enabled {
            return Ok(Arc::clone(src_texture));
        }

        let (target, target_view) =
            self.create_render_target(src_w, src_h, &format!("grading_out_{}", node_id));

        let pair = self.grading_pipeline()?;
        let (ref pipeline, ref layout) = *pair;

        let uniform_vec = params.to_uniform_vec();
        let (uniform_buf, uniform_offset, uniform_size) =
            self.next_uniform_slot(uniform_vec.len() * 4);
        self.device.queue.write_buffer(
            &uniform_buf,
            uniform_offset,
            bytemuck::cast_slice(&uniform_vec[..]),
        );

        let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self
            .device
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("grading_bg_{}", node_id)),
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

        self.run_fullscreen_pass(pipeline, &target_view, &bind_group, src_w, src_h);
        Ok(Arc::new(target))
    }

    // â”€â”€ Perspective pipeline helpers (faithful, one-shader-per-kind ports) â”€â”€â”€â”€â”€â”€â”€
}
