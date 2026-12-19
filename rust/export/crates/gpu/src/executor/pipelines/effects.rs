//! Pipeline compilation for effect, distortion, overlay, and perspective passes.

use super::super::*;

impl RenderGraphExecutor {
    pub(crate) fn get_or_create_perspective_pipeline(
        &mut self,
        kind: &str,
    ) -> Result<Arc<PipelinePair>> {
        if let Some(arc) = self.perspective_pipelines.get(kind) {
            return Ok(Arc::clone(arc));
        }
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("perspective_layout_{}", kind)),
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
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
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
        let fs_source = shaders::PERSPECTIVE_FRAGMENT.to_string();
        let frag_name = format!("perspective_frag_{}", kind);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let entry = perspective_entry_point(kind);
        let pipe = self.build_fullscreen_pipeline(
            &format!("perspective_pipeline_{}", kind),
            vert,
            frag,
            entry,
            &layout,
        );
        let pair = Arc::new((pipe, layout));
        self.perspective_pipelines
            .insert(kind.to_string(), pair.clone());
        Ok(pair)
    }

    pub(crate) fn get_or_create_distortion_pipeline(
        &mut self,
        kind: &str,
    ) -> Result<Arc<PipelinePair>> {
        if let Some(arc) = self.distortion_pipelines.get(kind) {
            return Ok(Arc::clone(arc));
        }
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("distortion_layout_{}", kind)),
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
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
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
        let fs_source = shaders::DISTORTION_FRAGMENT.to_string();
        let frag_name = format!("distortion_frag_{}", kind);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let entry = distortion_entry_point(kind);
        let pipe = self.build_fullscreen_pipeline(
            &format!("distortion_pipeline_{}", kind),
            vert,
            frag,
            entry,
            &layout,
        );
        let pair = Arc::new((pipe, layout));
        self.distortion_pipelines
            .insert(kind.to_string(), pair.clone());
        Ok(pair)
    }

    pub(crate) fn get_or_create_overlay_pipeline(
        &mut self,
        kind: &str,
    ) -> Result<Arc<PipelinePair>> {
        if let Some(arc) = self.overlay_pipelines.get(kind) {
            return Ok(Arc::clone(arc));
        }
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("overlay_layout_{}", kind)),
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
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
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
        let fs_source = shaders::OVERLAY_FRAGMENT.to_string();
        let frag_name = format!("overlay_frag_{}", kind);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let entry = overlay_entry_point(kind);
        let pipe = self.build_fullscreen_pipeline(
            &format!("overlay_pipeline_{}", kind),
            vert,
            frag,
            entry,
            &layout,
        );
        let pair = Arc::new((pipe, layout));
        self.overlay_pipelines
            .insert(kind.to_string(), pair.clone());
        Ok(pair)
    }

    pub(crate) fn get_or_create_wipe_pipeline(&mut self, kind: &str) -> Result<Arc<PipelinePair>> {
        if let Some(arc) = self.wipe_pipelines.get(kind) {
            return Ok(Arc::clone(arc));
        }
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("wipe_layout_{}", kind)),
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
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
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
        let fs_source = shaders::WIPE_PORTS_FRAGMENT.to_string();
        let frag_name = format!("wipe_frag_{}", kind);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let entry = wipe_entry_point(kind);
        let pipe = self.build_fullscreen_pipeline(
            &format!("wipe_pipeline_{}", kind),
            vert,
            frag,
            entry,
            &layout,
        );
        let pair = Arc::new((pipe, layout));
        self.wipe_pipelines.insert(kind.to_string(), pair.clone());
        Ok(pair)
    }

    pub(crate) fn get_or_create_transform_pipeline(
        &mut self,
        kind: &str,
    ) -> Result<Arc<PipelinePair>> {
        if let Some(arc) = self.transform_pipelines.get(kind) {
            return Ok(Arc::clone(arc));
        }
        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("transform_layout_{}", kind)),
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
                            ty: wgpu::BindingType::Texture {
                                sample_type: wgpu::TextureSampleType::Float { filterable: true },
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
        let fs_source = shaders::TRANSFORM_TRANSITION_FRAGMENT.to_string();
        let frag_name = format!("transform_frag_{}", kind);
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let entry = transform_entry_point(kind);
        let pipe = self.build_fullscreen_pipeline(
            &format!("transform_pipeline_{}", kind),
            vert,
            frag,
            entry,
            &layout,
        );
        let pair = Arc::new((pipe, layout));
        self.transform_pipelines
            .insert(kind.to_string(), pair.clone());
        Ok(pair)
    }

    pub(crate) fn grading_pipeline(&mut self) -> Result<Arc<PipelinePair>> {
        self.grading_pipeline_for_format(wgpu::TextureFormat::Rgba8UnormSrgb)
    }

    /// Global grading pipeline for a specific working format. RGBA8 keeps the
    /// existing byte-space shader; FP16 compiles the linear-premultiplied
    /// helper variant into an `Rgba16Float` target.
    pub(crate) fn grading_pipeline_for_format(
        &mut self,
        target_format: wgpu::TextureFormat,
    ) -> Result<Arc<PipelinePair>> {
        let fp16 = target_format == wgpu::TextureFormat::Rgba16Float;
        let slot = if fp16 { &self.fp16_grading_pipeline } else { &self.grading_pipeline };
        if let Some(arc) = slot {
            return Ok(Arc::clone(arc));
        }

        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("grading_layout"),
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
        let frag_name = if fp16 { "global_grading_frag_fp16" } else { "global_grading_frag" };
        let frag_source = if fp16 {
            shaders::fp16_grading_fragment()
        } else {
            shaders::GLOBAL_GRADING_FRAG.to_string()
        };
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, frag_name, &frag_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(frag_name)?;
        let pipe = self.build_fullscreen_pipeline_for_format(
            if fp16 { "grading_pipeline_fp16" } else { "grading_pipeline" },
            vert,
            frag,
            "fs_grading",
            &layout,
            target_format,
        );

        let pair = Arc::new((pipe, layout));
        if fp16 {
            self.fp16_grading_pipeline = Some(pair.clone());
        } else {
            self.grading_pipeline = Some(pair.clone());
        }
        Ok(pair)
    }

    // â”€â”€ Effect pipeline helpers â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    pub(crate) fn effect_pipeline(&mut self, effect: &EffectOp) -> Result<Arc<PipelinePair>> {
        self.effect_pipeline_for_format(effect, wgpu::TextureFormat::Rgba8UnormSrgb)
    }

    /// Effect pipeline for a specific working format. The FP16 variant keeps
    /// the same effect body and uniform layout but swaps the byte-space
    /// sampling helpers and targets an `Rgba16Float` attachment.
    pub(crate) fn effect_pipeline_for_format(
        &mut self,
        effect: &EffectOp,
        target_format: wgpu::TextureFormat,
    ) -> Result<Arc<PipelinePair>> {
        let fp16 = target_format == wgpu::TextureFormat::Rgba16Float;
        let key = format!("{}::{:?}", effect.kind, target_format);
        if let Some(arc) = self.effect_pipelines.get(&key) {
            return Ok(Arc::clone(arc));
        }

        let layout =
            self.device
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(&format!("effect_layout_{}", key)),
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

        let fs_source = if fp16 {
            Self::fp16_effect_fragment_shader(effect)?
        } else {
            Self::effect_fragment_shader(effect)?
        };
        let frag_name = if fp16 {
            format!("effect_frag_fp16_{}", effect.kind)
        } else {
            format!("effect_frag_{}", &key)
        };
        let _ = self.shaders.get_or_compile(
            &self.device.device,
            "fullscreen_quad",
            shaders::FULLSCREEN_QUAD_VERT,
        );
        let _ = self
            .shaders
            .get_or_compile(&self.device.device, &frag_name, &fs_source);
        let vert = self.shader("fullscreen_quad")?;
        let frag = self.shader(&frag_name)?;
        let pipe = self.build_fullscreen_pipeline_for_format(
            &format!("effect_pipeline_{}", key),
            vert,
            frag,
            "fs_effect",
            &layout,
            target_format,
        );

        let pair = Arc::new((pipe, layout));
        self.effect_pipelines.insert(key, pair.clone());
        Ok(pair)
    }
}
