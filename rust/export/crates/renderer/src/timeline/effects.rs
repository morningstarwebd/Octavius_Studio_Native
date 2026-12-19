use crate::*;
use anyhow::Result;
use ner_decoder::FrameProvider;
use ner_effects::color_matrix;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::debug;


/// Resolve the temporal neighbour blend for a media clip.
///
/// This is the single source of truth shared by the CPU temporal pre-pass and
/// the GPU render-graph attachment (`RenderNode::Media::temporal_blend`), so
/// both renderers blend the same neighbour at the same weight:
///
/// * Time Interpolation (Frame Blending / Optical Flow): cross-fade the two
///   source frames around the exact media time when the playback speed
///   changed (`vendor::temporal::interpolation_blend`).
/// * Legacy Frame Blend %: for Frame Sampling clips, a fixed cross-fade with
///   the direction-aware neighbour clamped to the valid trim interval.
///
/// Returns `(neighbour_time_ms, weight)` or `None` when no blend applies.
pub(crate) fn temporal_neighbour(
    media: &ner_evaluation::types::MediaRef,
    source_fps: f64,
) -> Option<(f64, f32)> {
    use ner_evaluation::types::TimeInterpolation;
    // Time Interpolation (FilmCraft parity): Frame Blending and Optical
    // Flow cross-fade the two source frames around the exact media time.
    // FilmCraft's Optical Flow is still this blend (no motion estimation);
    // the weight comes from the fractional position of the media time in
    // the source frame, never from a fixed percentage.
    if let Some(blend) = vendor::temporal::interpolation_blend(
        media.local_time_ms,
        source_fps,
        media.time_interpolation,
        media.speed_changed,
    ) {
        return Some(blend);
    }
    // Legacy Frame Blend % (Phase 6): a fixed cross-fade with the
    // direction-aware neighbour. It only applies to Frame Sampling clips so a
    // Time Interpolation mode can never blend twice.
    //
    // PREVIEW_FIX 5.2: neighbour selection is direction-aware. Reverse
    // playback looks *forward* in source time (the previously displayed frame
    // is at a larger source time); forward playback looks back. The neighbour
    // is clamped to the valid trim interval `[trim_from_ms, trim_to_ms)`; at a
    // boundary with no valid neighbour the primary frame is left untouched.
    if media.time_interpolation != TimeInterpolation::FrameSampling || media.frame_blend <= 0.0 {
        return None;
    }
    let step_ms = if source_fps > 0.0 {
        1000.0 / source_fps
    } else {
        1000.0 / 30.0
    };
    let neighbour_time = if media.source_reversed {
        media.local_time_ms + step_ms
    } else if media.local_time_ms > 0.0 {
        media.local_time_ms - step_ms
    } else {
        media.local_time_ms + step_ms
    };
    let in_trim = neighbour_time >= media.trim_from_ms
        && (media.trim_to_ms <= media.trim_from_ms || neighbour_time < media.trim_to_ms);
    if in_trim {
        Some((neighbour_time, (media.frame_blend / 100.0) as f32))
    } else {
        None
    }
}

impl TimelineRenderer {
    /// Temporal pre-pass (Phase 6, donor `vfx/temporal.rs`): effects that
    /// look at other frames, driven through the shared `TemporalFrameCache`.
    ///
    /// * `posterize-time` — replaces the frame with the source frame at the
    ///   donor-quantized clip-local time (`posterize_seek_delta_ms`, resolved
    ///   per-frame in evaluation).
    /// * `echo` — composites `count` neighbour frames (each `echo_op_time`
    ///   seconds away, weighted `start · decay^k`) over the current frame
    ///   with the donor's seven Echo Operators.
    ///
    /// Runs BEFORE the per-pixel effect chain; the chain then still applies
    /// its non-temporal effects to the (possibly replaced) frame, mirroring
    /// the donor's ordering (temporal effects skip their own recursion).
    pub(crate) fn apply_temporal_effects(
        &self,
        pixels: &mut [u8],
        frame: &ner_decoder::VideoFrame,
        clip: &EvaluatedClip,
        providers: &HashMap<String, Arc<dyn FrameProvider>>,
        frame_idx: u64,
        is_representative: bool,
    ) -> Result<()> {
        let _ = (frame_idx, is_representative);
        let media = match &clip.media {
            Some(m) => m,
            None => return Ok(()),
        };
        // Time Interpolation / legacy Frame Blend %: resolve the neighbour
        // with the shared helper so the CPU pre-pass and the GPU graph
        // attachment blend the same frame at the same weight. Runs before the
        // effect chain so effects see the blended frame. A failed optional
        // neighbour leaves the primary untouched.
        // A provider that does not report a rate falls back to 30 fps, the
        // same convention the legacy Frame Blend neighbour uses.
        let source_fps = providers
            .get(&media.src)
            .map(|p| p.fps())
            .filter(|fps| *fps > 0.0)
            .unwrap_or(30.0);
        if let Some((neighbour_time, weight)) = temporal_neighbour(media, source_fps) {
            if let Some(neighbour) = self.temporal_frame(providers, &media.src, neighbour_time) {
                if neighbour.width == frame.width
                    && neighbour.height == frame.height
                    && neighbour.data.len() >= pixels.len()
                {
                    vendor::temporal::blend_frames(pixels, &neighbour.data[..pixels.len()], weight);
                }
            }
        }
        for effect in &clip.effects {
            match effect.kind.as_str() {
                "posterize-time" => {
                    let delta = effect.params.posterize_seek_delta_ms;
                    if delta.abs() < 1e-6 {
                        continue; // already on a quantized boundary
                    }
                    if let Some(quantized) =
                        self.temporal_frame(providers, &media.src, media.local_time_ms + delta)
                    {
                        // Donor `*img = f`: full-frame replace. Only valid
                        // when the decoded frame matches the working size
                        // (same provider, same stream — always true here).
                        if quantized.width == frame.width
                            && quantized.height == frame.height
                            && quantized.data.len() >= pixels.len()
                        {
                            pixels.copy_from_slice(&quantized.data[..pixels.len()]);
                        }
                    }
                }
                "echo" => {
                    let p = &effect.params;
                    let dt = p.echo_op_time;
                    let count = p.echo_op_count.clamp(0.0, 30.0) as usize;
                    if count == 0 || dt.abs() < 1e-6 {
                        continue;
                    }
                    let start = p.echo_op_start.clamp(0.0, 1.0);
                    let decay = p.echo_op_decay.max(0.0);
                    let op = p.echo_op_operator as u32;
                    // Layer 0 = current frame at full `start` weight (donor
                    // `layers = [(img, start)]`), then k-th neighbour at
                    // `start · decay^k`.
                    let mut layers: Vec<(Vec<u8>, f32)> =
                        vec![(try_clone_bytes("cpu_echo_layer", pixels)?, start)];
                    for k in 1..=count {
                        if let Some(f) = self.temporal_frame(
                            providers,
                            &media.src,
                            media.local_time_ms + dt * 1000.0 * k as f64,
                        ) {
                            if f.width == frame.width
                                && f.height == frame.height
                                && f.data.len() >= pixels.len()
                            {
                                layers.push((
                                    try_clone_bytes(
                                        "cpu_echo_neighbor",
                                        &f.data[..pixels.len()],
                                    )?,
                                    start * decay.powi(k as i32),
                                ));
                            }
                        }
                    }
                    let refs: Vec<vendor::temporal::EchoLayer<'_>> = layers
                        .iter()
                        .map(|(px, w)| vendor::temporal::EchoLayer {
                            pixels: px,
                            weight: *w,
                        })
                        .collect();
                    vendor::temporal::combine_echoes(pixels, &refs, op);
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub(crate) fn apply_effects(
        &self,
        pixels: &mut [u8],
        width: u32,
        height: u32,
        effects: &[EvaluatedEffect],
        frame_idx: u64,
        clip_id: &str,
        is_representative: bool,
    ) -> Result<()> {
        for effect in effects {
            let fx_t0 = std::time::Instant::now();
            let checksum_before = if is_representative {
                pixel_checksum(pixels)
            } else {
                0
            };
            let applied = true;

            // Effect masking (canonical mask system): mask = spatial selector
            // for the effect. output = input * (1 - cov) + effect(input) * cov.
            // Empty masks -> pipeline exactly as before (zero regression).
            let pre_mask_pixels = if effect.masks.is_empty() {
                None
            } else {
                // Resolve before running the effect: a missing matte frame must
                // fail the render, not apply an unmasked effect.
                let stack = self.resolve_mask_stack(&effect.masks)?;
                Some((try_clone_bytes("cpu_effect_pre_mask", pixels)?, stack))
            };

            match effect.kind.as_str() {
                // TEMPORAL EFFECTS ARE HANDLED BY THE PRE-PASS - SKIP THEM HERE.
                //
                // `posterize-time` re-seeks the source and `echo` composites
                // neighbour frames, so both need OTHER frames and are applied
                // by `apply_temporal_effects` BEFORE this chain runs. This
                // arm exists so they are not applied twice.
                //
                // WITHOUT IT, a project carrying an `echo` effect failed to
                // render AT ALL: the temporal pre-pass handled the effect,
                // then this chain saw the same effect again, fell through to
                // the catch-all and returned
                // "[CPU] Unsupported effect 'echo'. Preflight bug." - which
                // blamed the preflight for a bug that was in the dispatch.
                //
                // The donor's equivalent is `is_temporal` in `FxEnv::frame`
                // (no recursion through temporal effects).
                "posterize-time" | "echo" => {}
                "blur" | "gaussian-blur" => {
                    // Donor `gpufx.rs:292-297`:
                    //   let r = f(e, "blurriness", cx) * cx.px_scale * 0.5;
                    //   let dims = choice(e, "dimensions");
                    //   gaussian_boxes(w, h, if dims == 2 { 0.0 } else { r },
                    //                               if dims == 1 { 0.0 } else { r })
                    //   FxOp::Gaussian { rx, ry, repeat: b(e, "repeat_edge") }
                    //
                    // `blur_radius` carries the panel's `bluriness` (the donor's
                    // parameter name). Host px_scale = 1 (the kernels run at
                    // the clip's own raster resolution).
                    let sigma = effect.params.blur_radius * 0.5;
                    if sigma > 0.0 {
                        // dims: 0 = both, 1 = horizontal only, 2 = vertical only.
                        let (sx, sy) = match effect.params.gaussian_dimensions as u32 {
                            1 => (sigma, 0.0),
                            2 => (0.0, sigma),
                            _ => (sigma, sigma),
                        };
                        ner_effects::blur::gaussian_blur_sigma(
                            pixels,
                            width,
                            height,
                            sx,
                            sy,
                            effect.params.gaussian_repeat_edge,
                        );
                    }
                }
                "brightness" => {
                    // color_matrix uses offset convention (0 = identity); canonical is factor.
                    color_matrix::apply_brightness(pixels, effect.params.brightness - 1.0);
                }
                "contrast" => {
                    // color_matrix's formula is (1+a)/(1.001-a); solve for a so the
                    // resulting factor equals the canonical factor (GPU uses a plain
                    // linear gain around the midpoint, so outputs must match).
                    let f = effect.params.contrast as f64;
                    let amount = ((1.001 * f - 1.0) / (f + 1.0)) as f32;
                    color_matrix::apply_contrast(pixels, amount);
                }
                "saturate" | "saturation" => {
                    color_matrix::apply_saturate(pixels, effect.params.saturation - 1.0);
                }
                "hue-rotate" => {
                    color_matrix::apply_hue_rotate(pixels, effect.params.hue_rotate_deg);
                }
                "sepia" => {
                    color_matrix::apply_sepia(pixels, effect.params.sepia);
                }
                "grayscale" => {
                    color_matrix::apply_grayscale(pixels, effect.params.grayscale);
                }
                "invert" => {
                    color_matrix::apply_invert(pixels, effect.params.invert);
                }
                "sharpen" => {
                    color_matrix::apply_sharpen(pixels, width, height, effect.params.sharpen);
                }
                "tint" => {
                    color_matrix::apply_tint(
                        pixels,
                        effect.params.tint_amount,
                        effect.params.tint_black,
                        effect.params.tint_white,
                    );
                }
                "color-balance" => {
                    color_matrix::apply_color_balance(
                        pixels,
                        effect.params.shadows[0],
                        effect.params.shadows[1],
                        effect.params.shadows[2],
                        effect.params.midtones[0],
                        effect.params.midtones[1],
                        effect.params.midtones[2],
                        effect.params.highlights[0],
                        effect.params.highlights[1],
                        effect.params.highlights[2],
                    );
                }
                "extract" => {
                    // Diagnostic-only copy: allocation pressure skips the
                    // capture, never the effect (and never aborts).
                    if let Ok(pre_extract) = try_clone_bytes("cpu_extract_diag", pixels) {
                        diag_capture_rgba(
                            &pre_extract,
                            width,
                            height,
                            "pre_native_extract_input",
                            &format!("{}_f{}", clip_id, frame_idx),
                        );
                    }
                    color_matrix::apply_extract(
                        pixels,
                        effect.params.extract_black,
                        effect.params.extract_white,
                        effect.params.extract_softness,
                        effect.params.extract_invert,
                    );
                    diag_capture_rgba(
                        pixels,
                        width,
                        height,
                        "post_native_extract_output",
                        &format!("{}_f{}", clip_id, frame_idx),
                    );
                }
                "ocx-color-grade" => {
                    lumetri::apply_lumetri_full(pixels, width, height, &effect.params);
                }
                "asc-cdl" => {
                    color_matrix::apply_asc_cdl(
                        pixels,
                        effect.params.asc_cdl[0],
                        effect.params.asc_cdl[1],
                        effect.params.asc_cdl[2],
                        effect.params.asc_cdl[3],
                        effect.params.asc_cdl[4],
                        effect.params.asc_cdl[5],
                        effect.params.asc_cdl[6],
                        effect.params.asc_cdl[7],
                        effect.params.asc_cdl[8],
                        effect.params.asc_cdl[9],
                    );
                }
                "brightness-contrast" => {
                    color_matrix::apply_brightness_contrast(
                        pixels,
                        effect.params.brightness,
                        effect.params.contrast,
                    );
                }
                "levels" => {
                    color_matrix::apply_levels(
                        pixels,
                        effect.params.levels_input_black,
                        effect.params.levels_input_white,
                        effect.params.levels_gamma,
                        effect.params.levels_output_black,
                        effect.params.levels_output_white,
                    );
                }
                "procamp" => {
                    color_matrix::apply_procamp(
                        pixels,
                        effect.params.procamp_brightness,
                        effect.params.procamp_contrast,
                        effect.params.procamp_saturation,
                        effect.params.procamp_hue,
                    );
                }
                "posterize" => {
                    color_matrix::apply_posterize(pixels, effect.params.posterize_levels);
                }
                "video-limiter" => {
                    color_matrix::apply_video_limiter(
                        pixels,
                        effect.params.video_limiter_max_luma,
                        effect.params.video_limiter_min_luma,
                    );
                }
                "lighting-effects" => {
                    color_matrix::apply_lighting_effects(
                        pixels,
                        width,
                        height,
                        effect.params.lighting_intensity,
                        effect.params.lighting_ambient,
                        effect.params.lighting_light_type,
                        effect.params.lighting_light_color,
                    );
                }
                "glow" => {
                    color_matrix::apply_glow(
                        pixels,
                        effect.params.glow_amount,
                        effect.params.glow_radius,
                        self.width,
                        self.height,
                    );
                }
                "camera-blur" => {
                    // Donor `gpufx.rs:298-302`:
                    //   let r = f(e, "percent", cx) * cx.px_scale * 0.3;
                    //   gaussian_boxes(w, h, r, r); FxOp::Gaussian { repeat: true }
                    //
                    // The camera blur is always edge-repeating in the donor.
                    let sigma = (effect.params.camera_blur_percent * 0.3).max(0.0);
                    if sigma > 0.0 {
                        ner_effects::blur::gaussian_blur_sigma(
                            pixels,
                            self.width,
                            self.height,
                            sigma,
                            sigma,
                            true,
                        );
                    }
                }
                "directional-blur" => {
                    color_matrix::apply_directional_blur(
                        pixels,
                        effect.params.directional_blur_angle,
                        effect.params.directional_blur_length,
                        self.width,
                        self.height,
                    );
                }
                "unsharp-mask" => {
                    color_matrix::apply_unsharp_mask(
                        pixels,
                        effect.params.unsharp_amount,
                        effect.params.unsharp_radius,
                        effect.params.unsharp_threshold,
                        self.width,
                        self.height,
                    );
                }
                "reduce-interlace-flicker" => {
                    color_matrix::apply_reduce_interlace_flicker(
                        pixels,
                        effect.params.reduce_flicker_softness,
                        self.width,
                        self.height,
                    );
                }
                // ── Batch B/C donor ports (vendor/blur.rs, vendor/keying.rs) ──
                "bokeh-blur" => {
                    apply_bokeh_blur(
                        pixels,
                        width,
                        height,
                        effect.params.bokeh_amount,
                        effect.params.bokeh_shape,
                        effect.params.bokeh_rotation_deg,
                        effect.params.bokeh_highlight,
                        effect.params.bokeh_threshold,
                    );
                }
                "channel-blur" => {
                    apply_channel_blur(
                        pixels,
                        width,
                        height,
                        effect.params.channel_blur,
                        effect.params.channel_repeat_edge,
                        effect.params.channel_dimensions,
                    );
                }
                "compound-blur" => {
                    apply_compound_blur(
                        pixels,
                        width,
                        height,
                        effect.params.compound_max,
                        effect.params.compound_invert,
                    );
                }
                "focus-blur" => {
                    apply_focus_blur(
                        pixels,
                        width,
                        height,
                        effect.params.focus_amount,
                        effect.params.focus_cx_pct,
                        effect.params.focus_cy_pct,
                        effect.params.focus_shape,
                        effect.params.focus_angle_deg,
                        effect.params.focus_size_px,
                        effect.params.focus_feather_px,
                        effect.params.focus_show,
                    );
                }
                "ultra-key" => {
                    apply_ultra_key(
                        pixels,
                        width,
                        height,
                        effect.params.ultra_key_color,
                        effect.params.ultra_output,
                        effect.params.ultra_setting,
                        effect.params.ultra_transparency,
                        effect.params.ultra_highlight,
                        effect.params.ultra_shadow,
                        effect.params.ultra_tolerance,
                        effect.params.ultra_pedestal,
                        effect.params.ultra_choke,
                        effect.params.ultra_soften,
                        effect.params.ultra_spill,
                        effect.params.ultra_contrast,
                        effect.params.ultra_mid_point,
                        effect.params.ultra_desaturate,
                        effect.params.ultra_spill_range,
                        effect.params.ultra_spill_luma,
                        effect.params.ultra_cc_saturation,
                        effect.params.ultra_cc_hue,
                        effect.params.ultra_cc_luminance,
                    );
                }
                "color-key" => {
                    apply_color_key(
                        pixels,
                        effect.params.color_key_color,
                        effect.params.color_tolerance,
                        effect.params.color_feather,
                    );
                }
                "luma-key" => {
                    apply_luma_key(
                        pixels,
                        effect.params.luma_threshold,
                        effect.params.luma_cutoff,
                    );
                }
                // ── Wave 1 donor ports (vendor/color.rs) ──
                "black-white" => {
                    apply_black_white(pixels);
                }
                "color-pass" => {
                    apply_color_pass(
                        pixels,
                        effect.params.pass_key_color,
                        effect.params.pass_similarity,
                        effect.params.pass_reverse,
                    );
                }
                "gamma-correction" => {
                    apply_gamma_correction(pixels, effect.params.gamma_value);
                }
                "channel-mix" => {
                    apply_channel_mix(pixels, effect.params.mix_matrix, effect.params.mix_mono);
                }
                "color-replace" => {
                    apply_color_replace(
                        pixels,
                        effect.params.replace_similarity,
                        effect.params.replace_solid,
                        effect.params.replace_target,
                        effect.params.replace_color,
                    );
                }
                "alpha-adjust" => {
                    apply_alpha_adjust(
                        pixels,
                        effect.params.alpha_opacity,
                        effect.params.alpha_ignore,
                        effect.params.alpha_invert,
                        effect.params.alpha_mask_only,
                    );
                }
                "horizontal-flip" => {
                    apply_hflip(pixels, width, height);
                }
                "vertical-flip" => {
                    apply_vflip(pixels, width, height);
                }
                "logo-cutout" => {
                    apply_logo_cutout(
                        pixels,
                        effect.params.logo_bg,
                        effect.params.logo_color,
                        effect.params.logo_threshold,
                        effect.params.logo_softness,
                        effect.params.logo_unmult,
                        effect.params.logo_invert,
                    );
                }
                // ── Wave 3 donor ports (vendor/color.rs: vignette/cineon/noise) ──
                "vignette" => {
                    apply_vignette(
                        pixels,
                        width,
                        height,
                        effect.params.vignette_amount,
                        effect.params.vignette_midpoint,
                        effect.params.vignette_roundness,
                        effect.params.vignette_feather,
                        effect.params.vignette_color,
                    );
                }
                "cineon-converter" => {
                    apply_cineon(
                        pixels,
                        effect.params.cineon_mode,
                        effect.params.cineon_black10,
                        effect.params.cineon_white10,
                        effect.params.cineon_black_internal,
                        effect.params.cineon_white_internal,
                        effect.params.cineon_gamma,
                        effect.params.cineon_rolloff,
                    );
                }
                "noise" => {
                    apply_noise(
                        pixels,
                        width,
                        height,
                        effect.params.noise_amount,
                        effect.params.noise_colored,
                        effect.params.noise_clip,
                        effect.params.noise_grain_size,
                        effect.params.noise_t,
                    );
                }
                // ── Wave 3 donor ports (vendor/rounded_crop.rs, vendor/clone.rs,
                // vendor/auto_align.rs) ──
                "rounded-crop" => {
                    vendor::rounded_crop::rounded_crop(
                        pixels,
                        width,
                        height,
                        effect.params.rp_left,
                        effect.params.rp_top,
                        effect.params.rp_right,
                        effect.params.rp_bottom,
                        effect.params.rp_radius,
                        effect.params.rp_feather,
                        effect.params.rp_border,
                        effect.params.rp_border_color,
                    );
                }
                "clone" => {
                    vendor::clone::clone_fx(
                        pixels,
                        width,
                        height,
                        effect.params.clone_columns as u32,
                        effect.params.clone_rows as u32,
                        effect.params.clone_gap,
                        effect.params.clone_mirror,
                    );
                }
                "auto-align" => {
                    vendor::auto_align::auto_align(
                        pixels,
                        width,
                        height,
                        effect.params.aa_horizontal as u32,
                        effect.params.aa_vertical as u32,
                        effect.params.aa_margin_x,
                        effect.params.aa_margin_y,
                    );
                }
                // ── Batch 5 donor ports (vendor/adopted.rs) ──
                "grid" => {
                    vendor::adopted::grid(
                        pixels,
                        width,
                        height,
                        effect.params.grid_size_px,
                        effect.params.grid_border_px,
                        effect.params.grid_color,
                        effect.params.grid_opacity_pct,
                    );
                }
                "circle" => {
                    vendor::adopted::circle(
                        pixels,
                        width,
                        height,
                        effect.params.circle_cx_pct / 100.0 * width as f32,
                        effect.params.circle_cy_pct / 100.0 * height as f32,
                        effect.params.circle_radius_px,
                        effect.params.circle_color,
                        effect.params.circle_opacity_pct,
                    );
                }
                "replicate" => {
                    vendor::adopted::replicate(
                        pixels,
                        width,
                        height,
                        effect.params.replicate_count as usize,
                        sample_bilinear,
                    );
                }
                "median" => {
                    vendor::adopted::median(
                        pixels,
                        width,
                        height,
                        effect.params.median_radius.round() as isize,
                    );
                }
                "ramp" => {
                    vendor::adopted::ramp(
                        pixels,
                        width,
                        height,
                        effect.params.ramp_start_x_pct / 100.0 * width as f32,
                        effect.params.ramp_start_y_pct / 100.0 * height as f32,
                        effect.params.ramp_start_color,
                        effect.params.ramp_end_x_pct / 100.0 * width as f32,
                        effect.params.ramp_end_y_pct / 100.0 * height as f32,
                        effect.params.ramp_end_color,
                        effect.params.ramp_radial,
                        effect.params.ramp_blend_pct,
                    );
                }
                // ── Batch 6 donor ports (vendor/adopted.rs: crop/edge-feather,
                // leave/change-color, transform) ──
                "crop" => {
                    apply_crop(
                        pixels,
                        width,
                        height,
                        effect.params.crop_left_pct,
                        effect.params.crop_top_pct,
                        effect.params.crop_right_pct,
                        effect.params.crop_bottom_pct,
                        effect.params.crop_zoom,
                        effect.params.crop_feather_px,
                    );
                }
                "edge-feather" => {
                    apply_edge_feather(pixels, width, height, effect.params.edge_feather_amount);
                }
                "leave-color" => {
                    vendor::adopted::leave_color(
                        pixels,
                        width,
                        height,
                        effect.params.leave_color,
                        effect.params.leave_amount_pct,
                        effect.params.leave_tolerance_pct,
                        effect.params.leave_softness,
                    );
                }
                "change-to-color" => {
                    vendor::adopted::change_to_color(
                        pixels,
                        width,
                        height,
                        effect.params.change_from_color,
                        effect.params.change_to_color,
                        effect.params.change_hue_tol_pct,
                        effect.params.change_softness_pct,
                    );
                }
                "transform" => {
                    apply_transform(
                        pixels,
                        width,
                        height,
                        effect.params.transform_anchor_x_pct,
                        effect.params.transform_anchor_y_pct,
                        effect.params.transform_pos_x_pct,
                        effect.params.transform_pos_y_pct,
                        effect.params.transform_uniform,
                        effect.params.transform_scale_w_pct as f64,
                        effect.params.transform_scale_h_pct as f64,
                        effect.params.transform_skew_deg as f64,
                        effect.params.transform_skew_axis_deg as f64,
                        effect.params.transform_rotation_deg as f64,
                        effect.params.transform_opacity_pct,
                    );
                }
                // ── Batch 7 donor ports (vendor/adopted.rs: ellipse,
                // checkerboard, cell-pattern, paint-bucket, bevel-alpha,
                // alpha-glow, block-dissolve) ──
                "ellipse" => {
                    apply_ellipse(
                        pixels,
                        width,
                        height,
                        effect.params.ellipse_cx_pct,
                        effect.params.ellipse_cy_pct,
                        effect.params.ellipse_width_px,
                        effect.params.ellipse_height_px,
                        effect.params.ellipse_thickness_px,
                        effect.params.ellipse_softness_pct,
                        effect.params.ellipse_inside,
                        effect.params.ellipse_outside,
                        effect.params.ellipse_composite,
                    );
                }
                "checkerboard" => {
                    apply_checkerboard(
                        pixels,
                        width,
                        height,
                        effect.params.checker_anchor_x_pct,
                        effect.params.checker_anchor_y_pct,
                        effect.params.checker_width_px,
                        effect.params.checker_height_px,
                        effect.params.checker_square,
                        effect.params.checker_feather_px,
                        effect.params.checker_color,
                        effect.params.checker_opacity_pct,
                        effect.params.checker_mode,
                    );
                }
                "cell-pattern" => {
                    apply_cell_pattern(
                        pixels,
                        width,
                        height,
                        effect.params.cell_pattern,
                        effect.params.cell_invert,
                        effect.params.cell_contrast_pct,
                        effect.params.cell_overflow,
                        effect.params.cell_disperse,
                        effect.params.cell_size_px,
                        effect.params.cell_offset_x_px,
                        effect.params.cell_offset_y_px,
                        effect.params.cell_evolution_deg,
                        effect.params.cell_seed,
                    );
                }
                "paint-bucket" => {
                    apply_paint_bucket(
                        pixels,
                        width,
                        height,
                        effect.params.paint_point_x_pct,
                        effect.params.paint_point_y_pct,
                        effect.params.paint_selector,
                        effect.params.paint_tolerance,
                        effect.params.paint_invert,
                        effect.params.paint_color,
                        effect.params.paint_opacity_pct,
                        effect.params.paint_mode,
                    );
                }
                "bevel-alpha" => {
                    vendor::adopted::bevel_alpha(
                        pixels,
                        width,
                        height,
                        effect.params.bevel_thickness_px,
                        effect.params.bevel_angle_deg,
                        effect.params.bevel_intensity_pct,
                    );
                }
                "alpha-glow" => {
                    apply_alpha_glow(
                        pixels,
                        width,
                        height,
                        effect.params.aglow_radius,
                        effect.params.aglow_brightness,
                        effect.params.aglow_start,
                        effect.params.aglow_end,
                        effect.params.aglow_use_end,
                        effect.params.aglow_fade_out,
                    );
                }
                "block-dissolve" => {
                    vendor::adopted::block_dissolve(
                        pixels,
                        width,
                        height,
                        effect.params.block_completion_pct,
                        effect.params.block_w_px,
                        effect.params.block_h_px,
                        effect.params.block_feather_pct,
                        effect.params.block_soft,
                    );
                }
                // ── Batch 8 text burn-in (vendor/adopted.rs `burn_text`) ──
                "simple-text" => {
                    vendor::adopted::burn_text(
                        pixels,
                        width,
                        height,
                        &effect.text,
                        effect.params.simple_pos_x_pct / 100.0 * width as f32,
                        effect.params.simple_pos_y_pct / 100.0 * height as f32,
                        effect.params.simple_size_px,
                        effect.params.simple_align as u32,
                        effect.params.simple_color,
                        effect.params.simple_bg_opacity_pct,
                        ner_evaluation::text_renderer::fallback_font_bytes(),
                    );
                }
                "timecode" => {
                    // Donor `effects.rs:462-468`: centered white text, box
                    // alpha = opacity·0.8, size = size%·h·0.5 (min 6).
                    vendor::adopted::burn_text(
                        pixels,
                        width,
                        height,
                        &effect.text,
                        effect.params.timecode_pos_x_pct / 100.0 * width as f32,
                        effect.params.timecode_pos_y_pct / 100.0 * height as f32,
                        (effect.params.timecode_size_pct / 100.0 * height as f32 * 0.5).max(6.0),
                        1,
                        [255.0, 255.0, 255.0],
                        effect.params.timecode_opacity_pct * 0.8,
                        ner_evaluation::text_renderer::fallback_font_bytes(),
                    );
                }
                "clip-name" => {
                    // Donor `effects.rs:462-468`: centered Inter, box 80%.
                    vendor::adopted::burn_text(
                        pixels,
                        width,
                        height,
                        &effect.text,
                        effect.params.clipname_pos_x_pct / 100.0 * width as f32,
                        effect.params.clipname_pos_y_pct / 100.0 * height as f32,
                        (effect.params.clipname_size_pct / 100.0 * height as f32 * 0.5).max(6.0),
                        1,
                        [255.0, 255.0, 255.0],
                        80.0,
                        ner_evaluation::text_renderer::fallback_font_bytes(),
                    );
                }
                "metadata-burnin" => {
                    // Donor `vfx/text.rs:74-90`: alignment presets + custom.
                    let (w, h) = (width as f32, height as f32);
                    let size_px = (effect.params.burnin_size_pct / 100.0 * h * 0.5).max(6.0);
                    let margin = size_px * 1.2;
                    let (px, py, al) = match effect.params.burnin_align as u32 {
                        1 => (margin, h - margin, 0),
                        2 => (w - margin, h - margin, 2),
                        3 => (w / 2.0, margin, 1),
                        4 => (margin, margin, 0),
                        5 => (w - margin, margin, 2),
                        7 => (
                            effect.params.burnin_pos_x_pct / 100.0 * w,
                            effect.params.burnin_pos_y_pct / 100.0 * h,
                            1,
                        ),
                        _ => (w / 2.0, h - margin, 1),
                    };
                    vendor::adopted::burn_text(
                        pixels,
                        width,
                        height,
                        &effect.text,
                        px,
                        py,
                        size_px,
                        al,
                        effect.params.burnin_color,
                        effect.params.burnin_opacity_pct,
                        ner_evaluation::text_renderer::fallback_font_bytes(),
                    );
                }
                "lightning" => {
                    vendor::adopted::lightning(
                        pixels,
                        width,
                        height,
                        effect.params.lightning_start_x_pct / 100.0 * width as f32,
                        effect.params.lightning_start_y_pct / 100.0 * height as f32,
                        effect.params.lightning_end_x_pct / 100.0 * width as f32,
                        effect.params.lightning_end_y_pct / 100.0 * height as f32,
                        effect.params.lightning_segments as usize,
                        effect.params.lightning_amplitude_pct,
                        effect.params.lightning_detail as usize,
                        effect.params.lightning_detail_amp,
                        effect.params.lightning_branching,
                        effect.params.lightning_width_px,
                        effect.params.lightning_core,
                        effect.params.lightning_outside,
                        effect.params.lightning_inside,
                        effect.params.lightning_seed.max(0.0) as u64,
                        effect.params.lightning_strike.max(0.0) as u64,
                        effect.params.lightning_mode as u32,
                    );
                }
                "linear-wipe" => {
                    vendor::adopted::linear_wipe(
                        pixels,
                        width,
                        height,
                        effect.params.linear_wipe_completion_pct,
                        effect.params.linear_wipe_angle_deg,
                        effect.params.linear_wipe_feather_px,
                    );
                }
                // ── Wave 3 donor ports (vendor/stylize.rs) ──
                "brush-strokes" => {
                    apply_brush_strokes(
                        pixels,
                        width,
                        height,
                        effect.params.brush_angle_deg,
                        effect.params.brush_size,
                        effect.params.brush_length,
                        effect.params.brush_density,
                        effect.params.brush_randomness,
                        effect.params.brush_surface,
                        effect.params.brush_blend,
                    );
                }
                "color-emboss" => {
                    apply_color_emboss(
                        pixels,
                        width,
                        height,
                        effect.params.emboss_dir_deg,
                        effect.params.emboss_relief,
                        effect.params.emboss_contrast,
                        effect.params.emboss_blend,
                    );
                }
                "roughen-edges" => {
                    apply_roughen_edges(
                        pixels,
                        width,
                        height,
                        effect.params.rough_edge_type,
                        effect.params.rough_edge_color,
                        effect.params.rough_border_px,
                        effect.params.rough_sharp,
                        effect.params.rough_influence,
                        effect.params.rough_scale_pct,
                        effect.params.rough_stretch,
                        effect.params.rough_off_x,
                        effect.params.rough_off_y,
                        effect.params.rough_complexity,
                        effect.params.rough_evolution_deg,
                        effect.params.rough_seed,
                    );
                }
                "mosaic" => {
                    apply_mosaic(
                        pixels,
                        width,
                        height,
                        effect.params.mosaic_bx,
                        effect.params.mosaic_by,
                        effect.params.mosaic_soft,
                    );
                }
                "find-edges" => {
                    apply_find_edges(
                        pixels,
                        width,
                        height,
                        effect.params.edge_invert,
                        effect.params.edge_blend,
                    );
                }
                "strobe" => {
                    apply_strobe(
                        pixels,
                        effect.params.strobe_on,
                        effect.params.strobe_color,
                        effect.params.strobe_blend,
                    );
                }
                "stroke" => {
                    apply_stroke(
                        pixels,
                        width,
                        height,
                        effect.params.stroke_color,
                        effect.params.stroke_width_px,
                        effect.params.stroke_position,
                        effect.params.stroke_opacity,
                        effect.params.stroke_only,
                    );
                }
                // ── Wave 3 Batch 2 donor ports (vendor/lights.rs) ──
                "echo-glow" => {
                    apply_echo_glow(
                        pixels,
                        width,
                        height,
                        effect.params.echo_threshold,
                        effect.params.echo_count,
                        effect.params.echo_radius_px,
                        effect.params.echo_spread,
                        effect.params.echo_intensity,
                        effect.params.echo_decay,
                        effect.params.echo_color,
                    );
                }
                "edge-glow" => {
                    apply_edge_glow(
                        pixels,
                        width,
                        height,
                        effect.params.edge_threshold,
                        effect.params.edge_width_px,
                        effect.params.edge_radius_px,
                        effect.params.edge_intensity,
                        effect.params.edge_color,
                        effect.params.edge_only,
                    );
                }
                "glint" => {
                    apply_glint(
                        pixels,
                        width,
                        height,
                        effect.params.glint_threshold,
                        effect.params.glint_rays,
                        effect.params.glint_length_px,
                        effect.params.glint_rotation_deg,
                        effect.params.glint_intensity,
                        effect.params.glint_color,
                        effect.params.glint_colorize,
                    );
                }
                "light-leaks" => {
                    apply_light_leaks(
                        pixels,
                        width,
                        height,
                        effect.params.leaks_c1,
                        effect.params.leaks_c2,
                        effect.params.leaks_intensity,
                        effect.params.leaks_scale_pct,
                        effect.params.leaks_direction_deg,
                        effect.params.leaks_t,
                        effect.params.leaks_seed,
                        effect.params.leaks_mode,
                    );
                }
                "rgb-split" => {
                    apply_rgb_split(
                        pixels,
                        width,
                        height,
                        effect.params.rgb_radial,
                        effect.params.rgb_amount_px,
                        effect.params.rgb_angle_deg,
                        effect.params.rgb_cx_pct,
                        effect.params.rgb_cy_pct,
                        effect.params.rgb_blend,
                    );
                }
                "volumetric-rays" => {
                    apply_volumetric_rays(
                        pixels,
                        width,
                        height,
                        effect.params.vol_cx_pct,
                        effect.params.vol_cy_pct,
                        effect.params.vol_threshold,
                        effect.params.vol_length_pct,
                        effect.params.vol_intensity,
                        effect.params.vol_color,
                        effect.params.vol_only,
                    );
                }
                "wonder-glow" => {
                    apply_wonder_glow(
                        pixels,
                        width,
                        height,
                        effect.params.wonder_threshold,
                        effect.params.wonder_radius_px,
                        effect.params.wonder_intensity,
                        effect.params.wonder_saturation,
                        effect.params.wonder_use_color,
                        effect.params.wonder_color,
                        effect.params.wonder_screen,
                    );
                }
                "lens-flare" => {
                    apply_lens_flare(
                        pixels,
                        width,
                        height,
                        effect.params.flare_cx_pct,
                        effect.params.flare_cy_pct,
                        effect.params.flare_brightness,
                        effect.params.flare_blend,
                        effect.params.flare_lens_type,
                        effect.params.flare_color,
                        effect.params.flare_size_pct,
                        effect.params.flare_ghosts,
                    );
                }
                // ── Wave 3 Batch 3 donor ports (vendor/generate.rs,
                // vendor/perspective.rs) ──
                "gradient" => {
                    apply_gradient(
                        pixels,
                        width,
                        height,
                        effect.params.grad_start_x_pct,
                        effect.params.grad_start_y_pct,
                        effect.params.grad_start_color,
                        effect.params.grad_end_x_pct,
                        effect.params.grad_end_y_pct,
                        effect.params.grad_end_color,
                        effect.params.grad_shape,
                        effect.params.grad_scatter,
                        effect.params.grad_midpoint,
                        effect.params.grad_blend,
                    );
                }
                "four-color-gradient" => {
                    apply_four_color_gradient(
                        pixels,
                        width,
                        height,
                        effect.params.four_c1,
                        effect.params.four_c2,
                        effect.params.four_c3,
                        effect.params.four_c4,
                        effect.params.four_blend,
                        effect.params.four_opacity,
                    );
                }
                "long-shadow" => {
                    apply_long_shadow(
                        pixels,
                        width,
                        height,
                        effect.params.long_angle_deg,
                        effect.params.long_length_px,
                        effect.params.long_color,
                        effect.params.long_opacity,
                        effect.params.long_fade,
                        effect.params.long_only,
                    );
                }
                "drop-shadow" => {
                    apply_drop_shadow(
                        pixels,
                        width,
                        height,
                        effect.params.drop_color,
                        effect.params.drop_opacity,
                        effect.params.drop_direction_deg,
                        effect.params.drop_distance_px,
                        effect.params.drop_softness,
                        effect.params.drop_only,
                    );
                }
                "basic-3d" => {
                    apply_basic_3d(
                        pixels,
                        width,
                        height,
                        effect.params.basic_swivel_deg,
                        effect.params.basic_tilt_deg,
                        effect.params.basic_distance,
                    );
                }
                // ── Transform presets (vendor/transform.rs) ──
                "grow" => {
                    apply_grow_shrink(
                        pixels,
                        width,
                        height,
                        effect.params.grow_scale_pct,
                        effect.params.grow_cx_pct,
                        effect.params.grow_cy_pct,
                    );
                }
                "shrink" => {
                    apply_grow_shrink(
                        pixels,
                        width,
                        height,
                        effect.params.shrink_scale_pct,
                        effect.params.shrink_cx_pct,
                        effect.params.shrink_cy_pct,
                    );
                }
                "move" => {
                    apply_move_fx(
                        pixels,
                        width,
                        height,
                        effect.params.move_from_x,
                        effect.params.move_from_y,
                        effect.params.move_to_x,
                        effect.params.move_to_y,
                        effect.params.move_easing,
                        effect.params.move_progress,
                        effect.params.move_blur,
                        effect.params.move_span,
                    );
                }
                "spin" => {
                    apply_spin(
                        pixels,
                        width,
                        height,
                        effect.params.spin_angle_deg,
                        effect.params.spin_cx_pct,
                        effect.params.spin_cy_pct,
                        effect.params.spin_scale_pct,
                    );
                }
                "wiggle" => {
                    apply_wiggle(
                        pixels,
                        width,
                        height,
                        effect.params.wiggle_t,
                        effect.params.wiggle_seed,
                        effect.params.wiggle_amount_px,
                        effect.params.wiggle_rotation_deg,
                        effect.params.wiggle_scale_pct,
                        effect.params.wiggle_dims,
                    );
                }
                "camera-shake" => {
                    apply_camera_shake(
                        pixels,
                        width,
                        height,
                        effect.params.shake_t0,
                        effect.params.shake_freq,
                        effect.params.shake_seed,
                        effect.params.shake_amount_px,
                        effect.params.shake_rotation_deg,
                        effect.params.shake_zoom_pct,
                        effect.params.shake_octaves,
                        effect.params.shake_blur,
                        effect.params.shake_fps,
                    );
                }
                "rotate-3d" => {
                    apply_rotate_3d(
                        pixels,
                        width,
                        height,
                        effect.params.rot3d_ax_deg,
                        effect.params.rot3d_ay_deg,
                        effect.params.rot3d_az_deg,
                        effect.params.rot3d_z,
                        effect.params.rot3d_persp,
                        effect.params.rot3d_hide_back,
                    );
                }
                "spacer" => {
                    apply_spacer(
                        pixels,
                        width,
                        height,
                        effect.params.spacer_left,
                        effect.params.spacer_top,
                        effect.params.spacer_right,
                        effect.params.spacer_bottom,
                        effect.params.spacer_uniform,
                        effect.params.spacer_radius,
                        effect.params.spacer_fill,
                        effect.params.spacer_color,
                    );
                }
                // ── True warp kernels (Batch A donor ports; see vendor/*) ──
                "twirl" => {
                    apply_twirl(
                        pixels,
                        width,
                        height,
                        effect.params.twirl_angle_deg,
                        effect.params.twirl_radius_px,
                        effect.params.twirl_cx_pct,
                        effect.params.twirl_cy_pct,
                    );
                }
                "lens-distortion" => {
                    apply_lens_distortion(
                        pixels,
                        width,
                        height,
                        effect.params.lens_curvature,
                        effect.params.lens_h_dec,
                        effect.params.lens_v_dec,
                    );
                }
                "magnify" => {
                    apply_magnify(
                        pixels,
                        width,
                        height,
                        effect.params.mag_pct,
                        effect.params.mag_cx_pct,
                        effect.params.mag_cy_pct,
                        effect.params.mag_size_px,
                        effect.params.mag_square,
                        effect.params.mag_feather_px,
                        effect.params.mag_opacity_pct,
                        effect.params.mag_mode,
                    );
                }
                "mirror" => {
                    apply_mirror(
                        pixels,
                        width,
                        height,
                        effect.params.mirror_angle_deg,
                        effect.params.mirror_cx_pct,
                        effect.params.mirror_cy_pct,
                    );
                }
                "offset" => {
                    apply_offset(
                        pixels,
                        width,
                        height,
                        effect.params.offset_shift_x,
                        effect.params.offset_shift_y,
                        effect.params.offset_blend_pct,
                    );
                }
                "spherize" => {
                    apply_spherize(
                        pixels,
                        width,
                        height,
                        effect.params.spherize_radius_pct,
                        effect.params.spherize_axis,
                        effect.params.spherize_cx_pct,
                        effect.params.spherize_cy_pct,
                    );
                }
                "turbulent-displace" => {
                    use vendor::turbulent::TurbulentOffset;
                    let turb_offset = if effect.params.turb_offset_point {
                        TurbulentOffset::Point(
                            effect.params.turb_offset_x_pct,
                            effect.params.turb_offset_y_pct,
                        )
                    } else {
                        TurbulentOffset::LegacyScalar(effect.params.turb_offset)
                    };
                    apply_turbulent_displace(
                        pixels,
                        width,
                        height,
                        effect.params.turb_kind as u32,
                        effect.params.turb_amount,
                        effect.params.turb_size,
                        turb_offset,
                        effect.params.turb_complexity,
                        effect.params.turb_evolution_deg,
                        effect.params.turb_cycle,
                        effect.params.turb_cycle_revs,
                        effect.params.turb_seed,
                        effect.params.turb_pinning as u32,
                    );
                }
                "wave-warp" => {
                    apply_wave_warp(
                        pixels,
                        width,
                        height,
                        effect.params.wave_height_px,
                        effect.params.wave_width_px,
                        effect.params.wave_dir_deg,
                        effect.params.wave_phase_rad,
                        effect.params.wave_shape,
                    );
                }
                "corner-pin" => {
                    apply_corner_pin(pixels, width, height, effect.params.corner_pin);
                }
                // ── CSS-FX family (Octavius looks; distort now has real kernels) ──
                // All rendered by one canonical stage chain matching the GPU
                // generic shader and the browser's CSS buildFilter semantics.
                "ocx-fx-tempest-shake"
                | "ocx-fx-alpha-regal"
                | "ocx-fx-velvet-blur"
                | "ocx-fx-noir-vignette"
                | "ocx-fx-marble-mosaic"
                | "ocx-fx-arched-crop"
                | "ocx-fx-gilded-stroke"
                | "ocx-fx-halo-edge"
                | "ocx-fx-prism-split"
                | "ocx-fx-bokeh-velvet"
                | "ocx-fx-velvet-focus"
                | "ocx-fx-diamond-glint"
                | "ocx-fx-aurora-leaks"
                | "ocx-fx-celestial-rays"
                | "ocx-fx-stardust-glow" => {
                    apply_css_fx(pixels, width, height, &effect.params);
                }
                // `FI: Long Shadow FX` is the donor's long shadow under a
                // Film Impact name: angle, length, colour, opacity. The CSS
                // original drew a `drop-shadow` BEHIND the opaque full-frame
                // element, so it was invisible in the browser too; the
                // native version casts the donor's long shadow from the
                // subject matte (see `subject_matte`).
                "ocx-fx-regal-shadow" => {
                    apply_long_shadow(
                        pixels,
                        width,
                        height,
                        effect.params.long_angle_deg,
                        effect.params.long_length_px,
                        effect.params.long_color,
                        effect.params.long_opacity,
                        false,
                        false,
                    );
                }
                // `FI: Echo Glow FX` is the donor's echo glow under a Film
                // Impact name: layers, glow size, colour, falloff. The CSS
                // original drew the glow OUTSIDE the opaque element, so it
                // was invisible; the native version runs the donor's echo
                // glow kernel.
                "ocx-fx-echo-halo" => {
                    apply_echo_glow(
                        pixels,
                        width,
                        height,
                        effect.params.echo_threshold,
                        effect.params.echo_count,
                        effect.params.echo_radius_px,
                        effect.params.echo_spread,
                        effect.params.echo_intensity,
                        effect.params.echo_decay,
                        effect.params.echo_color,
                    );
                }
                _ => {
                    return Err(anyhow::anyhow!(
                        "[CPU] Unsupported effect '{}'. Preflight bug.",
                        effect.kind
                    ));
                }
            }

            // Blend the masked effect contribution back over the untouched
            // input, using the canonical union-max coverage evaluator shared
            // with clip opacity masks.
            if let Some((pre, stack)) = pre_mask_pixels {
                let w = width as f64;
                let h = height as f64;
                for y in 0..height as usize {
                    let ny = (y as f64 + 0.5) / h;
                    for x in 0..width as usize {
                        let nx = (x as f64 + 0.5) / w;
                        let cov = stack.coverage(nx, ny, w, h);
                        if cov >= 1.0 {
                            continue;
                        }
                        let idx = (y * width as usize + x) * 4;
                        for c in 0..4 {
                            pixels[idx + c] =
                                (pre[idx + c] as f64 * (1.0 - cov) + pixels[idx + c] as f64 * cov)
                                    .round()
                                    .clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }

            if is_representative && applied {
                let checksum_after = pixel_checksum(pixels);
                if checksum_before != checksum_after {
                    debug!(
                        "[EFFECT] frame={} clip={} effect={} before=0x{:016x} after=0x{:016x} changed=true",
                        frame_idx, clip_id, effect.kind, checksum_before, checksum_after
                    );
                } else {
                    debug!(
                        "[EFFECT_NO_CHANGE] frame={} clip={} effect={} amount={:?}",
                        frame_idx, clip_id, effect.kind, effect.params
                    );
                }
            }
            // Per-kind wall time for the manual "which effect is slow" question.
            // Debug-gated (`RUST_LOG=native_preview=debug`); the aggregate
            // lands in `effects_us` either way.
            tracing::debug!(
                target: "native_preview",
                "[NATIVE-PREVIEW][FX] frame={} clip={} kind={} took={:.1}ms masks={}",
                frame_idx,
                clip_id,
                effect.kind,
                fx_t0.elapsed().as_micros() as f64 / 1000.0,
                effect.masks.len(),
            );
        }
        Ok(())
    }
}
