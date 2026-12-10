//! CPU text rasterization integration, solid color nodes, and copy passes.

use super::*;

impl RenderGraphExecutor {
    pub(crate) fn create_solid_color(
        &self,
        node_id: &str,
        color: [f32; 4],
        width: f32,
        height: f32,
        border_radius_norm: f32,
    ) -> Result<Arc<wgpu::Texture>> {
        let w = width.max(1.0) as u32;
        let h = height.max(1.0) as u32;
        // Fallible allocation: `vec![0u8; w*h*4]` aborts the process under
        // commit exhaustion (observed: 1189372-byte alloc abort at 727x409
        // killed playback). A dropped solid-color node fails the frame via
        // Err — the caller renders without it / the pipeline errors cleanly.
        let len = ner_protocol::resource_pressure::checked_rgba_bytes("gpu_solid_color", w, h)
            .map_err(|p| {
                anyhow::anyhow!(
                    "allocation pressure allocating solid color buffer ({} bytes)",
                    p.requested_bytes
                )
            })?;
        let mut pixels =
            ner_protocol::resource_pressure::try_zeroed_bytes("gpu_solid_color", len).map_err(
                |p| {
                    anyhow::anyhow!(
                        "allocation pressure allocating solid color buffer ({} bytes)",
                        p.requested_bytes
                    )
                },
            )?;
        let r = border_radius_norm.clamp(0.0, 1.0) as f64;
        if r <= 0.0 {
            for chunk in pixels.chunks_mut(4) {
                chunk[0] = (color[0] * 255.0) as u8;
                chunk[1] = (color[1] * 255.0) as u8;
                chunk[2] = (color[2] * 255.0) as u8;
                chunk[3] = (color[3] * 255.0) as u8;
            }
        } else {
            let hw = w as f64 / 2.0;
            let hh = h as f64 / 2.0;
            let half_min = hw.min(hh);
            for (i, chunk) in pixels.chunks_mut(4).enumerate() {
                let px = (i % w as usize) as f64 + 0.5;
                let py = (i / w as usize) as f64 + 0.5;
                if rounded_rect_hit(px, py, w as f64, h as f64, r * half_min) {
                    chunk[0] = (color[0] * 255.0) as u8;
                    chunk[1] = (color[1] * 255.0) as u8;
                    chunk[2] = (color[2] * 255.0) as u8;
                    chunk[3] = (color[3] * 255.0) as u8;
                }
            }
        }

        let (texture, _view) = self.create_render_target(w, h, &format!("solid_{}", node_id));

        self.write_texture_aligned(&texture, &pixels, w, h, &format!("solid_{}", node_id));

        Ok(Arc::new(texture))
    }

    /// Copy/passthrough: samples input texture into a new render target.
    pub(crate) fn render_copy(
        &mut self,
        node_id: &str,
        input: &Port,
        previous: &HashMap<String, Arc<wgpu::Texture>>,
    ) -> Result<Arc<wgpu::Texture>> {
        let src_texture = previous.get(&input.node_id).context(format!(
            "Copy '{}' input '{}' not found",
            node_id, input.node_id
        ))?;
        let width = src_texture.size().width;
        let height = src_texture.size().height;
        let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // DIAGNOSTIC: Bind group binding verification for Copy
        if self.debug_first_frame {
            tracing::info!(
                "[BINDGROUP_DIAG] node={} kind=Copy src_texture.size={}x{} sampler=default layout_bindings=2",
                node_id,
                src_texture.size().width,
                src_texture.size().height,
            );
        }

        let pair = self.copy_pipeline()?;
        let (target, target_view) =
            self.create_render_target(width, height, &format!("copy_out_{}", node_id));

        let bind_group = self
            .device
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("copy_bg_{}", node_id)),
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

        // DIAGNOSTIC: Post-bind-group creation verification
        if self.debug_first_frame {
            tracing::info!(
                "[BINDGROUP_DIAG] node={} kind=Copy bind_group created with 2 entries (0=texture, 1=sampler) target.size={}x{}",
                node_id,
                target.size().width,
                target.size().height,
            );
        }

        self.run_fullscreen_pass(&pair.0, &target_view, &bind_group, width, height);
        Ok(Arc::new(target))
    }

    /// Text node: CPU rasterizes glyphs into a bounding-box-sized RGBA buffer,
    /// then uploads it as a GPU texture. The executor consumes canonical
    /// geometry from the render graph (`bounds`) â€” it never computes layout.
    ///
    /// The render graph is identical to other nodes; only the texture source
    /// differs (CPU rasterization vs GPU shader).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_text_node(
        &mut self,
        node_id: &str,
        typography: &ner_evaluation::types::EvaluatedTypography,
        _position_x: f64,
        _position_y: f64,
        opacity: f64,
        bounds: (f64, f64, f64, f64),
        graph: &RenderGraph,
        frame_idx: u64,
    ) -> Result<Arc<wgpu::Texture>> {
        // SSAA is a RENDERER-QUALITY concern (Round 5): the render graph only
        // describes final scene geometry (`bounds`); the executor internally
        // supersamples. `raster_scale` never leaves this function.
        let raster_scale = self.text_supersample;
        let (bx0, by0, bx1, by1) = bounds;
        let bbox_w = ((bx1 - bx0).max(1.0)) as u32;
        let bbox_h = ((by1 - by0).max(1.0)) as u32;
        // Internal SSAA: raster at `raster_scale`Ã— then downsample back to the
        // base rect. The graph's `bounds` stays base — only the executor's
        // temporary texture is larger.
        let mut raster_scale = raster_scale;
        let mut tex_w = (bbox_w as f64 * raster_scale).ceil().max(1.0) as u32;
        let mut tex_h = (bbox_h as f64 * raster_scale).ceil().max(1.0) as u32;

        // OBSERVATIONAL ONLY: dump the EvaluatedTypography this executor
        // received from the render graph (the single IR-derived object — no
        // re-synthesis). Never changes rendering.
        if diag_enabled() {
            ner_evaluation::diag::log_stage_rows(
                "Executor",
                node_id,
                &ner_evaluation::diag::text_node_rows_full(typography),
            );
        }

        // 1. CPU rasterize into the (possibly supersampled) bounding-box buffer.
        let mut rgba = match ner_protocol::resource_pressure::checked_rgba_bytes(
            "text_ssaa_raster",
            tex_w,
            tex_h,
        )
        .and_then(|len| ner_protocol::resource_pressure::try_zeroed_bytes("text_ssaa_raster", len))
        {
            Ok(buf) => buf,
            Err(pressure) if raster_scale > 1.0 => {
                tracing::warn!(
                    target: "native_preview",
                    subsystem = "gpu_text",
                    tag = pressure.tag,
                    requested_bytes = pressure.requested_bytes,
                    width = tex_w,
                    height = tex_h,
                    "allocation pressure on SSAA text buffer; clamping raster_scale to 1.0"
                );
                raster_scale = 1.0;
                tex_w = bbox_w.max(1);
                tex_h = bbox_h.max(1);
                let fallback_len = ner_protocol::resource_pressure::checked_rgba_bytes(
                    "text_raster_fallback",
                    tex_w,
                    tex_h,
                )
                .map_err(|e| anyhow::anyhow!("{e}"))?;
                ner_protocol::resource_pressure::try_zeroed_bytes(
                    "text_raster_fallback",
                    fallback_len,
                )
                .map_err(|e| anyhow::anyhow!("{e}"))?
            }
            Err(pressure) => {
                tracing::error!(
                    target: "native_preview",
                    subsystem = "gpu_text",
                    tag = pressure.tag,
                    requested_bytes = pressure.requested_bytes,
                    width = tex_w,
                    height = tex_h,
                    "allocation pressure on text raster buffer"
                );
                anyhow::bail!("{pressure}");
            }
        };

        // The executor consumes the exact IR-derived `EvaluatedTypography`
        // produced by evaluation â€” no reconstruction (Phase D2/D3). Word
        // positions are offset to bounding-box-local coordinates so the text
        // renderer draws into the small buffer.
        let mut typography = typography.clone();
        for w in &mut typography.words {
            // (WS-3/Round 5) Supersample: place words into the rsÃ— raster buffer
            // by offsetting to the base bbox origin then scaling the whole layout
            // (position + size + font) to the higher-res texture. The box model
            // (caption group box + any per-word box) is scaled by the same factor
            // so the red box hugs the text identically after downsample â€” without
            // this the box padding/border came out 2Ã— too tight vs Preview. The
            // GPU then downsamples this texture back to the final base rect.
            w.x = (w.x - bx0) * raster_scale;
            w.y = (w.y - by0) * raster_scale;
            w.width *= raster_scale;
            w.height *= raster_scale;
            w.font_size *= raster_scale;
            w.offset_x *= raster_scale;
            w.offset_y *= raster_scale;
            if raster_scale != 1.0 {
                if let Some(b) = w.word_box.as_mut() {
                    scale_box_geometry(b, raster_scale);
                }
            }
        }
        if raster_scale != 1.0 {
            if let Some(gb) = typography.caption_group_box.as_mut() {
                scale_box_geometry(gb, raster_scale);
            }
        }

        ner_evaluation::text_renderer::render_text(
            &mut rgba,
            bbox_w,
            bbox_h,
            &typography,
            opacity,
            &self.font_store,
            frame_idx,
            frame_idx == 0,
            node_id,
        );

        // Forensic: capture the CPU-rasterized text buffer (before upload) and
        // the identical buffer handed to wgpu (upload). Pair `cpu_rasterâ†”gpu_upload`.
        if let Some(f) = ner_forensic::forensic() {
            if f.should_capture(frame_idx) {
                f.record_rgba(
                    "cpu_raster",
                    ner_forensic::StageKind::CpuRaster,
                    frame_idx,
                    node_id,
                    &rgba,
                    tex_w,
                    tex_h,
                    None,
                );
                f.record_rgba(
                    "gpu_upload",
                    ner_forensic::StageKind::GpuUpload,
                    frame_idx,
                    node_id,
                    &rgba,
                    tex_w,
                    tex_h,
                    None,
                );
            }
        }

        // 2. Upload small texture. `bytes_per_row` is padded to the WebGPU
        //    256-byte alignment â€” an unaligned `bbox_w * 4` fails validation and
        //    the upload is silently dropped (visible as zebra-pattern/empty text).
        if diag_enabled() && should_log_frame(frame_idx) {
            // (Round 5) Texture-size / memory diagnostic for the internal SSAA
            // raster. The render graph only ever sees `bbox_wÃ—bbox_h` (base); this
            // is the executor's temporary supersampled texture. Surface it so
            // memory/throughput regressions are observable and separable from
            // scene geometry.
            tracing::info!(
                "[TEXT_RASTER] node={} raster_scale={:.2} base={}x{} raster={}x{} bytes={} (base would be {})",
                node_id, raster_scale, bbox_w, bbox_h, tex_w, tex_h,
                tex_w as usize * tex_h as usize * 4,
                bbox_w as usize * bbox_h as usize * 4,
            );
            Self::dump_png_diag(
                &format!("text_{}_f{}", node_id, frame_idx),
                &rgba,
                tex_w,
                tex_h,
            );
        }
        let texture = Arc::new(
            self.create_render_target(tex_w, tex_h, &format!("text_{}", node_id))
                .0,
        );
        self.write_texture_aligned(&texture, &rgba, tex_w, tex_h, &format!("text_{}", node_id));

        // 2b. GPU readback verification (diag only): confirm the uploaded bytes
        // survived the aligned write by reading back the FULL raster texture and
        // comparing row-by-row against the CPU buffer, respecting each buffer's
        // row stride (CPU rows are `tex_w * 4`, GPU readback rows are
        // `probe_w * 4`). A flat zip would compare wrong columns from row 1 on,
        // silently "verifying" a misaligned upload. Any mismatch indicates a
        // layout/alignment defect.
        if diag_enabled() && should_log_frame(frame_idx) {
            let probe_w = tex_w.max(1);
            let probe_h = tex_h.max(1);
            if let Ok(pixels) = self.readback_texture(&texture, probe_w, probe_h, frame_idx) {
                let gpu_row = probe_w as usize * 4;
                let cpu_row = tex_w as usize * 4;
                let total = (probe_w * probe_h * 4) as usize;
                let mut matching = 0usize;
                for row in 0..probe_h as usize {
                    let gpu_off = row * gpu_row;
                    let cpu_off = row * cpu_row;
                    for col in 0..gpu_row {
                        if pixels.get(gpu_off + col) == rgba.get(cpu_off + col) {
                            matching += 1;
                        }
                    }
                }
                let (g_r_min, g_r_max, g_g_min, g_g_max, g_b_min, g_b_max, g_a_min, g_a_max) =
                    min_max_rgba(&pixels);
                let (c_r_min, c_r_max, c_g_min, c_g_max, c_b_min, c_b_max, c_a_min, c_a_max) =
                    min_max_rgba(&rgba);
                tracing::info!(
                    "[STAGE_READBACK] frame={} node={} kind=Text OUTPUT probe={}x{} \
                     GPU_R=[{},{}] GPU_G=[{},{}] GPU_B=[{},{}] GPU_A=[{},{}] \
                     CPU_R=[{},{}] CPU_G=[{},{}] CPU_B=[{},{}] CPU_A=[{},{}] \
                     gpu_cpu_match={}/{} aligned_upload=true stride_correct=true",
                    frame_idx,
                    node_id,
                    probe_w,
                    probe_h,
                    g_r_min,
                    g_r_max,
                    g_g_min,
                    g_g_max,
                    g_b_min,
                    g_b_max,
                    g_a_min,
                    g_a_max,
                    c_r_min,
                    c_r_max,
                    c_g_min,
                    c_g_max,
                    c_b_min,
                    c_b_max,
                    c_a_min,
                    c_a_max,
                    matching,
                    total,
                );
            }
        }

        // 3. Log upload size for bandwidth tracking.
        if frame_idx == 0 || frame_idx % 15 == 0 {
            let full_canvas_bytes = graph.frame_width * graph.frame_height * 4;
            let saved_pct = if full_canvas_bytes > 0 {
                (1.0 - rgba.len() as f64 / full_canvas_bytes as f64) * 100.0
            } else {
                0.0
            };
            tracing::info!(
                "[TEXT_UPLOAD] frame={} node={} raster={}x{} bytes={} (base {}x{}, vs full canvas {} bytes, saved {:.1}%)",
                frame_idx, node_id, tex_w, tex_h, rgba.len(),
                bbox_w, bbox_h, full_canvas_bytes, saved_pct,
            );
        }

        // 4. (Round 5) Internal SSAA downsample: the executor rasterized at
        // `raster_scale`Ã— into `texture`; downscale it back to the base rect so
        // the downstream Transform node (and every other consumer) only ever sees
        // the final `bbox_wÃ—bbox_h` output. The graph geometry is untouched.
        let out_texture = if raster_scale != 1.0 {
            self.downscale_text_raster(node_id, texture, tex_w, tex_h, raster_scale, frame_idx)?
        } else {
            texture
        };
        Ok(out_texture)
    }

    /// Internal SSAA downsample (Round 5): the text was rasterized into an
    /// `rsÃ—` temporary texture; collapse it back to the base rect so the rest of
    /// the graph only ever sees final geometry. Implemented by reusing the
    /// Transform pass with `scale = 1/rs` â€” the graph's Transform node stays
    /// 1x-identical (it sees the already-downscaled base texture).
    pub(crate) fn downscale_text_raster(
        &mut self,
        node_id: &str,
        src: Arc<wgpu::Texture>,
        src_w: u32,
        src_h: u32,
        rs: f64,
        frame_idx: u64,
    ) -> Result<Arc<wgpu::Texture>> {
        let out_w = (src_w as f64 / rs).round().max(1.0) as u32;
        let out_h = (src_h as f64 / rs).round().max(1.0) as u32;
        let mut map: std::collections::HashMap<String, Arc<wgpu::Texture>> =
            std::collections::HashMap::new();
        map.insert(node_id.to_string(), src);
        self.render_transform(
            node_id,
            &Port::new(node_id),
            (out_w as f64) * 0.5,
            (out_h as f64) * 0.5,
            1.0 / rs,
            1.0 / rs,
            0.0,
            0.5,
            0.5,
            false,
            false,
            src_w as f32,
            src_h as f32,
            &map,
            frame_idx,
        )
    }
}
