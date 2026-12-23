//! Scene transition execution, shader selection, and parity probing.

use super::*;

impl RenderGraphExecutor {
    /// G1: place one transition side's texture onto a transparent
    /// canvas-sized target at its own dest rect (single composite layer),
    /// so the blend that follows operates in canvas space and each side
    /// keeps its own position/scale/aspect.
    fn place_on_canvas(
        &mut self,
        input: &Port,
        rect: LayerRect,
        canvas_w: u32,
        canvas_h: u32,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
        frame_idx: u64,
        label: &str,
    ) -> Result<Arc<wgpu::Texture>> {
        let layer = CompositeLayer {
            input: input.clone(),
            blend_mode: BlendMode::Normal,
            opacity: 1.0,
            z_index: 0,
            source_rect: None,
            dest_rect: Some(rect),
            transform: None,
            source_has_alpha: true,
            blend_mode_param: None,
            order_rank: 0,
        };
        self.render_composite(
            label,
            &[layer],
            previous,
            canvas_w,
            canvas_h,
            frame_idx,
            [0.0, 0.0, 0.0, 0.0],
        )
    }

    /// Transition: two-input blend using the appropriate shader for the transition kind.
    pub(crate) fn render_transition(
        &mut self,
        node_id: &str,
        input_a: &Port,
        input_b: &Port,
        progress: f64,
        kind: &str,
        params: &HashMap<String, f64>,
        dest_rect_a: Option<LayerRect>,
        dest_rect_b: Option<LayerRect>,
        canvas_w: u32,
        canvas_h: u32,
        frame_idx: u64,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
    ) -> Result<Arc<wgpu::Texture>> {
        let tex_a = previous.get(&input_a.node_id).context(format!(
            "Transition '{}' input_a '{}' not found",
            node_id, input_a.node_id
        ))?;
        let tex_b = previous.get(&input_b.node_id).context(format!(
            "Transition '{}' input_b '{}' not found",
            node_id, input_b.node_id
        ))?;

        // G1 (PREV-001): when the sides' destination rects differ, place
        // each side onto a canvas-sized transparent target at its OWN rect
        // first, then blend in canvas space. The legacy max-target path
        // below conforms both sides to the outgoing rect and is kept only
        // for equal rects (the identical-pair case it was built for).
        let full = LayerRect {
            x: 0.0,
            y: 0.0,
            width: canvas_w as f64,
            height: canvas_h as f64,
        };
        let rect_a = dest_rect_a.unwrap_or(full);
        let rect_b = dest_rect_b.unwrap_or(full);
        let (placed_a, placed_b);
        let (tex_a, tex_b) = if rect_a != rect_b {
            placed_a = self.place_on_canvas(
                input_a,
                rect_a,
                canvas_w,
                canvas_h,
                previous,
                frame_idx,
                &format!("{node_id}_place_a"),
            )?;
            placed_b = self.place_on_canvas(
                input_b,
                rect_b,
                canvas_w,
                canvas_h,
                previous,
                frame_idx,
                &format!("{node_id}_place_b"),
            )?;
            (&placed_a, &placed_b)
        } else {
            (tex_a, tex_b)
        };

        let view_a = tex_a.create_view(&wgpu::TextureViewDescriptor::default());
        let view_b = tex_b.create_view(&wgpu::TextureViewDescriptor::default());

        let w = tex_a.size().width.max(tex_b.size().width);
        let h = tex_a.size().height.max(tex_b.size().height);

        let (target, target_view) =
            self.create_render_target(w, h, &format!("transition_out_{}", node_id));

        // An unknown transition kind is an EXPLICIT outcome, never a
        // cross-dissolve.
        //
        // The retired code degraded to `FALLBACK_TRANSITION_KIND` with a loud
        // log. That published a DIFFERENT transition than the user chose, and
        // it looked like it worked — the "silent wrong fallback" the contract
        // forbids. The render graph builder now rejects an unknown kind
        // before it reaches here; this is the second line of defence for a
        // kind that slips through (a corrupted or empty kind), and it fails
        // the frame so the caller holds its last complete frame.
        let kind = match ner_evaluation::types::resolve_transition_kind(kind) {
            Some(k) => k,
            None => {
                anyhow::bail!(
                    "[RENDERER_TRANSITION] unsupported transition kind '{kind}' on node '{node_id}' — \
                     the frame is not rendered (the caller holds its last complete frame)"
                );
            }
        };

        match kind {
            _ if CORE_WIPE_KINDS.contains(&kind) => {
                let (
                    variant,
                    mut softness,
                    mut direction,
                    mut angle,
                    mut bands,
                    mut blocks,
                    mut orientation,
                    mut blades,
                    mut feather,
                ) = mask_wipe_variant(kind);
                if let Some(v) = params.get("softness") {
                    softness = *v as f32;
                }
                if let Some(v) = params.get("direction") {
                    direction = *v as f32;
                }
                if let Some(v) = params.get("angle") {
                    angle = *v as f32;
                }
                if let Some(v) = params.get("startAngle") {
                    angle = *v as f32;
                }
                if let Some(v) = params.get("bands") {
                    bands = *v as f32;
                }
                if let Some(v) = params.get("u_blocks") {
                    blocks = *v as f32;
                }
                if let Some(v) = params.get("blocks") {
                    blocks = *v as f32;
                }
                if let Some(v) = params.get("orientation") {
                    orientation = *v as f32;
                }
                if let Some(v) = params.get("splitDir") {
                    orientation = *v as f32;
                }
                // The panel's control is `splitDirection` (a SELECT, encoded
                // as the option index); `splitDir` is the retired spelling.
                if let Some(v) = params.get("splitDirection") {
                    orientation = *v as f32;
                }
                if let Some(v) = params.get("blades") {
                    blades = *v as f32;
                }
                if let Some(v) = params.get("feather") {
                    feather = *v as f32;
                }
                if self.mask_wipe_pipeline.is_none() {
                    self.create_mask_wipe_pipeline()?;
                }
                let arc = self
                    .mask_wipe_pipeline
                    .as_ref()
                    .context("Mask wipe pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    variant as f32,
                    softness as f32,
                    direction as f32,
                    angle as f32,
                    bands as f32,
                    blocks as f32,
                    orientation as f32,
                    blades as f32,
                    (w as f32 / h as f32),
                    feather as f32,
                    w as f32,
                    h as f32,
                    0.0,
                    0.0,
                    0.0,
                ];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(64);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("mask_wipe_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "slide"
            | "ocx-whip"
            | "ocx-cross-zoom"
            | "ocx-block-motion"
            | "ocx-pop-motion"
            | "ocx-pull-motion"
            | "ocx-spring-motion"
            | "ocx-stretch-impact"
            | "ocx-motion-camera"
            | "ocx-motion-tween"
            | "ocx-film-roll"
            | "ocx-mirror-impact"
            | "ocx-slice"
            | "ocx-split-impact"
            | "ocx-stretch-wipe"
            | "ocx-panel-wipe"
            | "ocx-plateau-wipe"
            | "ocx-shape-flow"
            | "ocx-wave-impact"
            | "ocx-vr-gradient-wipe"
            | "ocx-vr-iris-wipe"
            | "ocx-burn-chroma"
            | "ocx-star-wipe-impact"
            | "ocx-typewriter-impact"
            | "ocx-chaos" => {
                if self.transform_pipelines.get(kind).is_none() {
                    self.get_or_create_transform_pipeline(kind)?;
                }
                let arc = self
                    .transform_pipelines
                    .get(kind)
                    .context("Transform pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let (p1, p2, p3) = match kind {
                    "slide" => (params.get("direction").copied().unwrap_or(1.0), 0.0, 0.0),
                    "ocx-whip" => (
                        params.get("direction").copied().unwrap_or(1.0),
                        0.0,
                        params
                            .get("blurAmount")
                            .or_else(|| params.get("blur"))
                            .copied()
                            .unwrap_or(30.0),
                    ),
                    "ocx-cross-zoom" => (0.0, 0.0, params.get("zoomAmount").copied().unwrap_or(200.0)),
                    "ocx-pop-motion" | "ocx-pull-motion" | "ocx-spring-motion" | "ocx-block-motion"
                    | "ocx-film-roll" | "ocx-mirror-impact" | "ocx-stretch-wipe"
                    | "ocx-plateau-wipe" => {
                        (params.get("intensity").copied().unwrap_or(50.0), 0.0, 0.0)
                    }
                    "ocx-panel-wipe" => (
                        params.get("intensity").copied().unwrap_or(50.0),
                        params.get("panels").copied().unwrap_or(4.0),
                        0.0,
                    ),
                    "ocx-shape-flow" => (0.0, params.get("shape").copied().unwrap_or(0.0), 0.0),
                    "ocx-wave-impact" => (
                        params.get("intensity").copied().unwrap_or(50.0),
                        params.get("amplitude").copied().unwrap_or(50.0),
                        0.0,
                    ),
                    "ocx-vr-gradient-wipe" | "ocx-vr-iris-wipe" => {
                        (params.get("intensity").copied().unwrap_or(50.0), 0.0, 0.0)
                    }
                    "ocx-motion-camera" => {
                        (0.0, params.get("cameraMove").copied().unwrap_or(0.0), 0.0)
                    }
                    "ocx-slice" => (
                        params.get("intensity").copied().unwrap_or(50.0),
                        params.get("slices").copied().unwrap_or(8.0),
                        0.0,
                    ),
                    "ocx-split-impact" => (
                        params.get("intensity").copied().unwrap_or(50.0),
                        params.get("orientation").copied().unwrap_or(0.0),
                        0.0,
                    ),
                    _ => (0.0, 0.0, 0.0),
                };
                let (p6, p7) = (0.0f32, 0.0f32);
                let pp: [f32; 8] = [
                    progress.clamp(0.0, 1.0) as f32,
                    p1 as f32,
                    p2 as f32,
                    p3 as f32,
                    w as f32,
                    h as f32,
                    p6 as f32,
                    p7 as f32,
                ];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(32);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("transform_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            _ if CORE_TRANSFORM_KINDS.contains(&kind) => {
                let (variant, mut softness, mut direction, mut angle, mut bands) =
                    transform_variant(kind);
                if let Some(v) = params.get("direction") {
                    direction = *v as f32;
                }
                if let Some(v) = params.get("blur") {
                    softness = *v as f32;
                }
                if let Some(v) = params.get("bands") {
                    bands = *v as f32;
                }
                if let Some(v) = params.get("zoomAmount") {
                    angle = *v as f32;
                }
                if let Some(v) = params.get("u_zoomAmount") {
                    angle = *v as f32;
                }
                if self.transform_core_pipeline.is_none() {
                    self.create_transform_core_pipeline()?;
                }
                let arc = self
                    .transform_core_pipeline
                    .as_ref()
                    .context("Transform core pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    variant as f32,
                    softness as f32,
                    direction as f32,
                    angle as f32,
                    bands as f32,
                    0.0,
                    0.0,
                    0.0,
                    (w as f32 / h as f32),
                    0.0,
                    w as f32,
                    h as f32,
                    0.0,
                    0.0,
                    0.0,
                ];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(64);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("transform_core_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            _ if DISTORTION_KINDS.contains(&kind) => {
                // Faithful, bespoke ports of the Preview GLSL â€” see
                // `shaders::DISTORTION_FRAGMENT`. These are preview-accurate
                // (verified), not parameterized approximations.
                let strength =
                    if let Some(v) = params.get("intensity").or(params.get("u_intensity")) {
                        (*v as f32) / 100.0
                    } else {
                        0.5
                    };
                let segments = params
                    .get("segments")
                    .or(params.get("u_segments"))
                    .copied()
                    .unwrap_or(6.0) as f32;
                let block_size = params
                    .get("blockSize")
                    .or(params.get("u_blockSize"))
                    .copied()
                    .unwrap_or(20.0) as f32;
                let flicker_speed = params
                    .get("flickerSpeed")
                    .or(params.get("u_flickerSpeed"))
                    .copied()
                    .unwrap_or(5.0) as f32;
                let zoom_amount = params
                    .get("zoomAmount")
                    .or(params.get("u_zoomAmount"))
                    .copied()
                    .unwrap_or(150.0) as f32;
                let arc = self.get_or_create_distortion_pipeline(kind)?;
                let (ref pipeline, ref layout) = *arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    strength,
                    w as f32,
                    h as f32,
                    segments,
                    block_size,
                    flicker_speed,
                    0.0,
                    0.0,
                    0.0, // dipR, dipG, dipB
                    0.0, // angle
                    zoom_amount,
                    0.0,
                    0.0,
                    0.0, // pad
                    0.0,
                ];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(64);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("distortion_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            _ if PERSPECTIVE_KINDS.contains(&kind) => {
                // Faithful, bespoke ports of the Preview GLSL â€” see
                // `shaders::PERSPECTIVE_FRAGMENT`. These are preview-accurate
                // (verified), not parameterized approximations.
                let strength =
                    if let Some(v) = params.get("intensity").or(params.get("u_intensity")) {
                        (*v as f32) / 100.0
                    } else {
                        0.5
                    };
                let panels = if let Some(v) = params.get("u_panels").or(params.get("panels")) {
                    *v as f32
                } else {
                    8.0
                };
                let arc = self.get_or_create_perspective_pipeline(kind)?;
                let (ref pipeline, ref layout) = *arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    strength,
                    panels,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                ];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(64);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("perspective_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            _ if OVERLAY_KINDS.contains(&kind) => {
                // Faithful, bespoke ports of the Preview GLSL â€” see
                // `shaders::OVERLAY_FRAGMENT`. These are preview-accurate
                // (verified), not parameterized approximations.
                //
                // In Preview the editor control keys (`intensity`, `flashColor`)
                // do NOT match the GLSL uniform names (`u_intensity`,
                // `u_flashColor_*`), so Preview always renders with its
                // `defaultUniforms` (intensity=50, white flash). We feed the same
                // default values so Preview == Native exactly.
                let intensity =
                    if let Some(v) = params.get("intensity").or(params.get("u_intensity")) {
                        *v as f32
                    } else {
                        50.0
                    };
                let arc = self.get_or_create_overlay_pipeline(kind)?;
                let (ref pipeline, ref layout) = *arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    intensity,
                    w as f32,
                    h as f32,
                    1.0,
                    1.0,
                    1.0,
                    1.0, // flashColor (white default, matches Preview)
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                ];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(64);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("overlay_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            _ if WIPE_KINDS.contains(&kind) => {
                // Faithful, bespoke ports of the Preview GLSL â€” see
                // `shaders::WIPE_FRAGMENT`. Previously rendered by the
                // parameterized Mask-Wipe Core (approximation).
                let (def_bands, def_softness, def_orientation, def_width, def_height) = match kind {
                    "ocx-checkerboard" => (0.0, 0.0, 0.0, 50.0, 50.0),
                    "ocx-random-blocks" => (0.0, 0.0, 0.0, 30.0, 30.0),
                    "ocx-vr-random-blocks" => (0.0, 0.0, 0.0, 30.0, 30.0),
                    "ocx-random-wipe" => (0.0, 0.0, 0.0, 0.0, 0.0),
                    _ => (4.0, 0.0, 0.0, 0.0, 0.0),
                };
                let bands = params
                    .get("u_bands")
                    .or_else(|| params.get("bands"))
                    .map(|v| *v as f32)
                    .unwrap_or(def_bands);
                let softness = params
                    .get("u_softness")
                    .or_else(|| params.get("softness"))
                    .map(|v| *v as f32)
                    .unwrap_or(def_softness);
                let orientation = params
                    .get("u_orientation")
                    .or_else(|| params.get("orientation"))
                    .map(|v| *v as f32)
                    .unwrap_or(def_orientation);
                let width = params
                    .get("u_width")
                    .or_else(|| params.get("width"))
                    .map(|v| *v as f32)
                    .unwrap_or(def_width);
                let height = params
                    .get("u_height")
                    .or_else(|| params.get("height"))
                    .map(|v| *v as f32)
                    .unwrap_or(def_height);
                let angle = params
                    .get("angle")
                    .or_else(|| params.get("u_angle"))
                    .map(|v| *v as f32)
                    .unwrap_or(90.0);
                let def_feather = match kind {
                    "ocx-soft-wipe" => 300.0,
                    _ => 0.0,
                };
                let feather = params
                    .get("feather")
                    .or_else(|| params.get("u_feather"))
                    .map(|v| *v as f32)
                    .unwrap_or(def_feather);
                let border_width = params
                    .get("border_width")
                    .or_else(|| params.get("borderWidth"))
                    .map(|v| *v as f32)
                    .unwrap_or(0.0);
                let (border_r, border_g, border_b) = if kind == "ocx-neon-wipe" {
                    let r = params.get("colorR").copied().unwrap_or(0.2) as f32;
                    let g = params.get("colorG").copied().unwrap_or(0.9) as f32;
                    let b = params.get("colorB").copied().unwrap_or(1.0) as f32;
                    (r, g, b)
                } else {
                    let r = params
                        .get("border_colorR")
                        .or_else(|| params.get("borderColorR"))
                        .copied()
                        .unwrap_or(0.0) as f32;
                    let g = params
                        .get("border_colorG")
                        .or_else(|| params.get("borderColorG"))
                        .copied()
                        .unwrap_or(0.0) as f32;
                    let b = params
                        .get("border_colorB")
                        .or_else(|| params.get("borderColorB"))
                        .copied()
                        .unwrap_or(0.0) as f32;
                    (r, g, b)
                };
                let glow = params.get("ocx-glow").map(|v| *v as f32).unwrap_or(40.0);
                let amount = params
                    .get("amount")
                    .map(|v| *v as f32 / 100.0)
                    .unwrap_or(1.0);
                let arc = self.get_or_create_wipe_pipeline(kind)?;
                let (ref pipeline, ref layout) = *arc;
                let pp: [f32; 16] = [
                    progress.clamp(0.0, 1.0) as f32,
                    bands,
                    softness,
                    orientation,
                    w as f32,
                    h as f32,
                    width,
                    height,
                    angle,
                    feather,
                    border_width,
                    border_r,
                    border_g,
                    border_b,
                    glow,
                    amount,
                ];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(64);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("wipe_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-additive-dissolve" => {
                if self.additive_dissolve_pipeline.is_none() {
                    self.create_dissolve_pipeline(true)?;
                }
                let arc = self
                    .additive_dissolve_pipeline
                    .as_ref()
                    .context("Additive dissolve pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let dp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(4);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&dp[..]),
                    );

                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("transition_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-push" => {
                if self.push_pipeline.is_none() {
                    self.create_push_pipeline()?;
                }
                let arc = self
                    .push_pipeline
                    .as_ref()
                    .context("Push pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;

                let direction = params.get("direction").copied().unwrap_or(0.0);
                let pp: [f32; 2] = [progress.clamp(0.0, 1.0) as f32, direction as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(8);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );

                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("push_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-cross-dissolve" => {
                if self.dissolve_pipeline.is_none() {
                    self.create_dissolve_pipeline(false)?;
                }
                let arc = self
                    .dissolve_pipeline
                    .as_ref()
                    .context("Dissolve pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let dp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(4);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&dp[..]),
                    );

                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("transition_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "wipe" => {
                if self.wipe_pipeline.is_none() {
                    self.create_wipe_pipeline()?;
                }
                let arc = self
                    .wipe_pipeline
                    .as_ref()
                    .context("Wipe pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let direction = params.get("direction").copied().unwrap_or(0.0);
                let softness = params.get("softness").copied().unwrap_or(0.0);
                let pp: [f32; 3] = [
                    progress.clamp(0.0, 1.0) as f32,
                    direction as f32,
                    softness as f32,
                ];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(12);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("wipe_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "circle" | "iris-round" => {
                if self.iris_circle_pipeline.is_none() {
                    self.create_iris_circle_pipeline()?;
                }
                let arc = self
                    .iris_circle_pipeline
                    .as_ref()
                    .context("Iris circle pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                // The aspect ratio, so the reveal is a CIRCLE and reaches the
                // farthest corner at progress 1 (the CPU renderer and the
                // GLSL reference use the same law).
                let aspect = if h > 0 { w as f32 / h as f32 } else { 1.0 };
                let pp: [f32; 2] = [progress.clamp(0.0, 1.0) as f32, aspect];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(8);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("iris_circle_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-iris-box" | "rectangle" => {
                if self.iris_box_pipeline.is_none() {
                    self.create_iris_box_pipeline()?;
                }
                let arc = self
                    .iris_box_pipeline
                    .as_ref()
                    .context("Iris box pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(4);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("iris_box_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "clockWipe" => {
                if self.clock_wipe_pipeline.is_none() {
                    self.create_clock_wipe_pipeline()?;
                }
                let arc = self
                    .clock_wipe_pipeline
                    .as_ref()
                    .context("Clock wipe pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let start_angle = params.get("startAngle").copied().unwrap_or(-90.0);
                // The aspect ratio, so the sweep is a true circle (the CPU
                // renderer and the GLSL reference use the same law).
                let aspect = if h > 0 { w as f32 / h as f32 } else { 1.0 };
                let pp: [f32; 3] = [progress.clamp(0.0, 1.0) as f32, start_angle as f32, aspect];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(12);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("clock_wipe_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-dip-to-black" => {
                if self.dip_to_black_pipeline.is_none() {
                    self.create_dip_to_black_pipeline()?;
                }
                let arc = self
                    .dip_to_black_pipeline
                    .as_ref()
                    .context("Dip to black pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(4);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("dip_to_black_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-dip-to-white" => {
                if self.dip_to_white_pipeline.is_none() {
                    self.create_dip_to_white_pipeline()?;
                }
                let arc = self
                    .dip_to_white_pipeline
                    .as_ref()
                    .context("Dip to white pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                // The dip COLOUR (0..1 channels — the canonical convention).
                // The retired shader always dipped through white, so the
                // `dipColor` control did nothing.
                let dip_r = params.get("dipColorR").copied().unwrap_or(1.0) as f32;
                let dip_g = params.get("dipColorG").copied().unwrap_or(1.0) as f32;
                let dip_b = params.get("dipColorB").copied().unwrap_or(1.0) as f32;
                let pp: [f32; 4] = [
                    progress.clamp(0.0, 1.0) as f32,
                    dip_r.clamp(0.0, 1.0),
                    dip_g.clamp(0.0, 1.0),
                    dip_b.clamp(0.0, 1.0),
                ];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(16);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("dip_to_white_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "star" => {
                if self.star_pipeline.is_none() {
                    self.create_star_pipeline()?;
                }
                let arc = self
                    .star_pipeline
                    .as_ref()
                    .context("Star pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(4);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("star_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-page-peel" => {
                if self.page_peel_pipeline.is_none() {
                    self.create_page_peel_pipeline()?;
                }
                let arc = self
                    .page_peel_pipeline
                    .as_ref()
                    .context("Page peel pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(4);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("page_peel_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-page-turn" => {
                if self.page_turn_pipeline.is_none() {
                    self.create_page_turn_pipeline()?;
                }
                let arc = self
                    .page_turn_pipeline
                    .as_ref()
                    .context("Page turn pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(4);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("page_turn_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-iris-diamond" => {
                if self.iris_diamond_pipeline.is_none() {
                    self.create_iris_diamond_pipeline()?;
                }
                let arc = self
                    .iris_diamond_pipeline
                    .as_ref()
                    .context("Iris diamond pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(4);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("iris_diamond_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-iris-cross" => {
                if self.iris_cross_pipeline.is_none() {
                    self.create_iris_cross_pipeline()?;
                }
                let arc = self
                    .iris_cross_pipeline
                    .as_ref()
                    .context("Iris cross pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let pp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(4);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&pp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("iris_cross_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "fade" => {
                if self.dissolve_pipeline.is_none() {
                    self.create_dissolve_pipeline(false)?;
                }
                let arc = self
                    .dissolve_pipeline
                    .as_ref()
                    .context("Dissolve pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let dp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(4);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&dp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("transition_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-non-additive-dissolve" => {
                if self.non_additive_dissolve_pipeline.is_none() {
                    self.create_non_additive_pipeline()?;
                }
                let arc = self
                    .non_additive_dissolve_pipeline
                    .as_ref()
                    .context("Non-additive dissolve pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let dp: [f32; 1] = [progress.clamp(0.0, 1.0) as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(4);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&dp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("non_additive_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-film-dissolve" => {
                if self.film_dissolve_pipeline.is_none() {
                    self.create_film_dissolve_pipeline()?;
                }
                let arc = self
                    .film_dissolve_pipeline
                    .as_ref()
                    .context("Film dissolve pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                // The panel's control is `u_exposure`; `exposure` is the
                // retired spelling, kept as an alias.
                let exposure = params
                    .get("u_exposure")
                    .or_else(|| params.get("exposure"))
                    .copied()
                    .unwrap_or(30.0);
                let dp: [f32; 2] = [progress.clamp(0.0, 1.0) as f32, exposure as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(8);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&dp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("film_dissolve_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            "ocx-mosaic-impact" => {
                if self.fi_mosaic_impact_pipeline.is_none() {
                    self.create_fi_mosaic_impact_pipeline()?;
                }
                let arc = self
                    .fi_mosaic_impact_pipeline
                    .as_ref()
                    .context("FI mosaic impact pipeline not created")?;
                let (ref pipeline, ref layout) = **arc;
                let block_size = params.get("blockSize").copied().unwrap_or(30.0);
                let dp: [f32; 2] = [progress.clamp(0.0, 1.0) as f32, block_size as f32];
                let (uniform_buf, uniform_offset, uniform_size) = self.next_uniform_slot(8);
                self.device
                    .queue
                    .write_buffer(
                    &uniform_buf,
                    uniform_offset,
                    bytemuck::cast_slice(&dp[..]),
                    );
                let bind_group = self
                    .device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("fi_mosaic_impact_bg_{}", node_id)),
                        layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view_a),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(&view_b),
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
                self.run_fullscreen_pass(pipeline, &target_view, &bind_group, w, h);
            }

            other_kind => {
                anyhow::bail!(
                    "[GPU] Transition '{}' has no WGSL shader; cannot render on GPU",
                    other_kind
                );
            }
        }

        // Stage 11: Transition validation (diag)
        if diag_enabled() {
            let out_size = target.size();
            tracing::info!(
                "[GPU] Transition: node={}\n  Kind: {}\n  Progress: {:.2}\n  Input A: {}x{}\n  Input B: {}x{}\n  Output: {}x{}\n  Status: SUCCESS",
                node_id, kind, progress,
                tex_a.size().width, tex_a.size().height,
                tex_b.size().width, tex_b.size().height,
                out_size.width, out_size.height,
            );
        }

        Ok(Arc::new(target))
    }

    /// Mask: alpha-clip the input texture using rectangle or oval shapes.
    /// For multiple masks, each mask is applied sequentially (chained).
    pub fn render_transition_probe(
        &mut self,
        kind: &str,
        progress: f64,
        params: &HashMap<String, f64>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>> {
        let w = width.max(1);
        let h = height.max(1);

        let make_src = |exec: &RenderGraphExecutor, r: u8, g: u8, b: u8| -> Result<Arc<wgpu::Texture>> {
            let tex = exec.device.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("parity_src"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            // Fallible allocation (see create_solid_color): never abort.
            let len = ner_protocol::resource_pressure::checked_rgba_bytes(
                "gpu_transition_parity_src",
                w,
                h,
            )
            .map_err(|p| {
                anyhow::anyhow!(
                    "allocation pressure allocating transition parity source ({} bytes)",
                    p.requested_bytes
                )
            })?;
            let mut data = ner_protocol::resource_pressure::try_zeroed_bytes(
                "gpu_transition_parity_src",
                len,
            )
            .map_err(|p| {
                anyhow::anyhow!(
                    "allocation pressure allocating transition parity source ({} bytes)",
                    p.requested_bytes
                )
            })?;
            for px in data.chunks_mut(4) {
                px[0] = r;
                px[1] = g;
                px[2] = b;
                px[3] = 255;
            }
            exec.write_texture_aligned(&tex, &data, w, h, "parity_src");
            Ok(Arc::new(tex))
        };

        let a = make_src(self, 255, 0, 0)?;
        let b = make_src(self, 0, 0, 255)?;
        let mut previous: HashMap<String, Arc<wgpu::Texture>> = HashMap::new();
        previous.insert("a".to_string(), a);
        previous.insert("b".to_string(), b);

        let tex = self.render_transition(
            "parity",
            &Port::new("a"),
            &Port::new("b"),
            progress,
            kind,
            params,
            None,
            None,
            w,
            h,
            0,
            &previous,
        )?;
        self.readback_texture(&tex, w, h, 0)
    }
}
