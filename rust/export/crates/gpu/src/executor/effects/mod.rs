//! Effect processing subsystem, WGSL shader generation, and parameter packing.

pub mod coverage;
pub mod coverage_shaders;
pub mod params;
pub mod shader;

pub use coverage::supports_shader_kind;

use super::*;

/// True when the GPU executor can produce a fragment shader for the kind.
#[must_use]
pub fn has_shader_for(kind: &str) -> bool {
    shader::LEGACY_SHADER_KINDS.contains(&kind) || supports_shader_kind(kind)
}

impl RenderGraphExecutor {
    /// Effect stack: runs each effect as a separate fullscreen pass.
    pub(crate) fn render_effect_stack(
        &mut self,
        node_id: &str,
        input: &Port,
        effects: &[EffectOp],
        previous: &HashMap<String, Arc<wgpu::Texture>>,
    ) -> Result<Arc<wgpu::Texture>> {
        let src_texture = previous.get(&input.node_id).context(format!(
            "EffectStack '{}' input '{}' not found",
            node_id, input.node_id
        ))?;
        let src_w = src_texture.size().width;
        let src_h = src_texture.size().height;

        if effects.is_empty() {
            return Ok(Arc::clone(src_texture));
        }

        // Copy input to a mutable target for the effect chain
        let (t0, v0) =
            self.create_render_target(src_w, src_h, &format!("effect_input_{}", node_id));
        let mut current_tex: Arc<wgpu::Texture> = Arc::new(t0);
        let mut current_view = v0;
        // Copy source into the first target using a copy pass
        {
            let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());
            let pair = self.copy_pipeline()?;
            let bg = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("effect_copy_bg_{}", node_id)),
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
            // Mute state is NOT carried here: the evaluation layer filters
            // unmuted effects out before this point (single source of truth =
            // `ner_protocol::snapshot::Effect::is_enabled()`). `EffectParams`
            // has no mute field on purpose.
            tracing::info!("[FX_STACK] node={} i={} kind={} params_grayscale={:?} params_brightness={:?}", node_id, i, effect.kind, effect.params.grayscale, effect.params.brightness);

            let pair = self.effect_pipeline(effect)?;
            let (ref pipeline, ref layout) = *pair;

            let (nt, nv) =
                self.create_render_target(src_w, src_h, &format!("effect_{}_{}", node_id, i));
            let next_tex: Arc<wgpu::Texture> = Arc::new(nt);
            let next_view = nv;

            let params_vec = self.build_effect_params(effect);
            let uniform_buf = self.device.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("effect_ubo_{}_{}", node_id, i)),
                size: params_vec.len() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.device.queue.write_buffer(&uniform_buf, 0, &params_vec);

            let input_view = current_tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = self
                .device
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("effect_bg_{}_{}", node_id, i)),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&input_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: uniform_buf.as_entire_binding(),
                        },
                    ],
                });

            self.run_fullscreen_pass(pipeline, &next_view, &bind_group, src_w, src_h);

            // Effect masking (canonical mask system): mask = spatial selector
            // for the effect. Composite the masked effect contribution over
            // the un-masked input:
            //   output = input * (1 - cov) + effect(input) * cov
            // The masked texture comes back premultiplied by its coverage
            // (fs_mask), so a premultiplied source-over blend does the mix.
            let masked_composite = if !effect.masks.is_empty() {
                let mut prev = HashMap::new();
                prev.insert("__fx_masked_input".to_string(), Arc::clone(&next_tex));
                let effected_masked = self.render_mask(
                    &format!("{}_{}", node_id, i),
                    &Port::new("__fx_masked_input"),
                    &effect.masks,
                    // Effect-mask consumer over-blends with hardware
                    // One/OneMinusSrcAlpha: needs premultiplied source.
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

            // Stage 12: Effect chain step logging (diag)
            if diag_enabled() {
                tracing::info!(
                    "[GPU] Effect Chain: node={} [{}] {}\n  {}x{} â†’ {}x{}",
                    node_id,
                    i,
                    effect.kind,
                    src_w,
                    src_h,
                    src_w,
                    src_h,
                );
            }

            drop(current_view);
            match masked_composite {
                Some(composited) => {
                    let view = composited.create_view(&wgpu::TextureViewDescriptor::default());
                    current_tex = Arc::new(composited);
                    current_view = view;
                }
                None => {
                    current_tex = next_tex;
                    current_view = next_view;
                }
            }
        }

        // DIAGNOSTIC: Stage readback for EffectStack (INPUT + OUTPUT)
        if self.debug_first_frame {
            let (sw, sh) = (src_texture.size().width, src_texture.size().height);
            if let Ok(pixels) = self.readback_texture(src_texture, 4, 4, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[STAGE_READBACK] frame=0 node={} kind=EffectStack INPUT w={} h={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, sw, sh, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }
            if let Ok(pixels) = self.readback_texture(&current_tex, 4, 4, 0) {
                let (r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max) =
                    min_max_rgba(&pixels);
                tracing::info!(
                    "[STAGE_READBACK] frame=0 node={} kind=EffectStack OUTPUT w={} h={} R=[{},{}] G=[{},{}] B=[{},{}] A=[{},{}]",
                    node_id, sw, sh, r_min, r_max, g_min, g_max, b_min, b_max, a_min, a_max,
                );
            }
        }

        Ok(current_tex)
    }
}
