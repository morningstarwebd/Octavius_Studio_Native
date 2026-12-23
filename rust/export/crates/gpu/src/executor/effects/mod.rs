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
    /// Axis passes for one effect.
    ///
    /// A Gaussian blur that asks for BOTH axes is split into two single-axis
    /// passes: the 2D kernel is mathematically separable, so this produces the
    /// same convolution with O(2·taps) samples instead of O(taps²). Other
    /// effects, and blurs already restricted to one axis, stay one pass.
    pub(crate) fn effect_axis_passes(effect: &EffectOp) -> Vec<f32> {
        let is_blur = matches!(effect.kind.as_str(), "blur" | "gaussian-blur");
        if is_blur && effect.params.blur_radius >= 0.001 && effect.params.gaussian_dimensions == 0.0
        {
            vec![1.0, 2.0]
        } else {
            vec![effect.params.gaussian_dimensions]
        }
    }

    /// Run one effect as one or more fullscreen passes over pooled targets.
    ///
    /// `format` selects the working profile (RGBA8 or FP16). The returned
    /// texture is the last pass's output; intermediate textures return to the
    /// texture pool when the next pass replaces them.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_effect_passes(
        &mut self,
        effect: &EffectOp,
        pipeline: &wgpu::RenderPipeline,
        layout: &wgpu::BindGroupLayout,
        mut input: Arc<wgpu::Texture>,
        width: u32,
        height: u32,
        label: &str,
        format: wgpu::TextureFormat,
    ) -> Result<Arc<wgpu::Texture>> {
        for (index, dims) in Self::effect_axis_passes(effect).iter().enumerate() {
            let (target, target_view) = self.create_render_target_for_format(
                width,
                height,
                &format!("{label}_pass{index}"),
                format,
            );
            let params_vec = self.build_effect_params_with_dims(effect, *dims);
            let (uniform_buf, uniform_offset, uniform_size) =
                self.next_uniform_slot(params_vec.len());
            self.device
                .queue
                .write_buffer(&uniform_buf, uniform_offset, &params_vec);
            let input_view = input.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group =
                self.device
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some(&format!("{label}_bg{index}")),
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
                                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &uniform_buf,
                                offset: uniform_offset,
                                size: Some(uniform_size),
                                }),
                            },
                        ],
                    });
            self.run_fullscreen_pass(pipeline, &target_view, &bind_group, width, height);
            input = Arc::new(target);
        }
        Ok(input)
    }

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

            let next_tex = self.run_effect_passes(
                effect,
                pipeline,
                layout,
                Arc::clone(&current_tex),
                src_w,
                src_h,
                &format!("effect_{}_{}", node_id, i),
                wgpu::TextureFormat::Rgba8UnormSrgb,
            )?;
            let next_view = next_tex.create_view(&wgpu::TextureViewDescriptor::default());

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

#[cfg(test)]
mod tests {
    use super::*;

    fn effect(kind: &str, radius: f32, dims: f32) -> EffectOp {
        EffectOp {
            effect_id: "fx".into(),
            kind: kind.into(),
            params: EffectParams {
                blur_radius: radius,
                gaussian_dimensions: dims,
                ..Default::default()
            },
            pipeline_stage: PipelineStage::PreCrop,
            masks: Vec::new(),
        }
    }

    #[test]
    fn both_axes_blur_is_split_into_horizontal_then_vertical() {
        assert_eq!(RenderGraphExecutor::effect_axis_passes(&effect("blur", 4.0, 0.0)), vec![1.0, 2.0]);
        assert_eq!(
            RenderGraphExecutor::effect_axis_passes(&effect("gaussian-blur", 4.0, 0.0)),
            vec![1.0, 2.0]
        );
    }

    #[test]
    fn single_axis_blur_and_other_effects_stay_one_pass() {
        assert_eq!(RenderGraphExecutor::effect_axis_passes(&effect("blur", 4.0, 1.0)), vec![1.0]);
        assert_eq!(RenderGraphExecutor::effect_axis_passes(&effect("blur", 4.0, 2.0)), vec![2.0]);
        // A zero radius is a no-op in the shader: no reason to split it.
        assert_eq!(RenderGraphExecutor::effect_axis_passes(&effect("blur", 0.0, 0.0)), vec![0.0]);
        assert_eq!(RenderGraphExecutor::effect_axis_passes(&effect("invert", 4.0, 0.0)), vec![0.0]);
    }
}
