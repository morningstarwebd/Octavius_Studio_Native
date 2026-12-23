use crate::*;
use anyhow::Result;
use ner_decoder::FrameProvider;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::{debug, warn};

impl TimelineRenderer {
    pub(crate) fn render_media_clip(
        &self,
        canvas: &mut [u8],
        clip: &EvaluatedClip,
        providers: &HashMap<String, Arc<dyn FrameProvider>>,
        frame_idx: u64,
        is_representative: bool,
        timings: &mut RasterStageTimings,
    ) -> Result<()> {
        let media = match &clip.media {
            Some(m) => m,
            None => return Ok(()),
        };

        // Resolve the CLIP-SPECIFIC provider, not the bare `src`.
        //
        // `media.provider_key` names the decoder CURSOR for THIS clip
        // (`provider_key_for(src, clip_id)`). The bare `src` names the
        // PRIMARY cursor of the file. Resolving by `src` alone meant every
        // clip of the same file shared one cursor, so two overlapping
        // same-source clips ping-ponged on the CPU path: each fetch moved
        // the shared cursor, and the other clip then read the wrong source
        // timestamp.
        //
        // The bare-`src` alias is still accepted as a FALLBACK for callers
        // that only register one provider per file — but it is a fallback,
        // not the primary lookup, and it is logged.
        let provider = match providers.get(&media.provider_key) {
            Some(p) => p,
            None => match providers.get(&media.src) {
                Some(p) => {
                    // A debug-level note, matching the GPU executor's
                    // `media-provider-key-miss`: the fallback is expected
                    // while a caller registers only one provider per file,
                    // and it must not spam the log once per frame.
                    debug!(
                        "[DECODE] frame={} clip={} provider_key={} not registered — falling back to the bare-src alias src={}",
                        frame_idx, clip.clip_id, media.provider_key, media.src
                    );
                    p
                }
                None => {
                    warn!(
                        "[DECODE] frame={} clip={} NO_PROVIDER src={} provider_key={}",
                        frame_idx, clip.clip_id, media.src, media.provider_key
                    );
                    self.record_fetch_failure(
                        &clip.clip_id,
                        "",
                        &media.src,
                        media.local_time_ms,
                        FrameFetchFailureReason::NoProvider,
                    );
                    return Ok(());
                }
            },
        };

        // Diagnostic only: wall time of the provider fetch (cache hit or ffmpeg
        // decode inside `VideoProvider::get_frame`).
        if self.is_cancelled() {
            return self.cancelled();
        }
        // Frame acquisition: live playback is non-blocking (never wait on
        // FFmpeg seek/decode or end-of-stream recovery), paused stills keep
        // exact (blocking) behavior. A live miss records an underrun and
        // skips this clip; the live worker holds its last published frame
        // and the playback clock keeps moving. A live hit flows into the
        // SHARED validation/composite code below so live and still pixels
        // agree by construction.
        let fetch_t0 = std::time::Instant::now();
        let frame = if self.is_live_nonblocking() {
            match provider.try_get_frame_for(&media.provider_key, media.local_time_ms) {
                Some(f) => f,
                None => {
                    self.record_live_underrun();
                    // WHY the frame was missing — the provider knows, and the
                    // terminal must not have to guess (see the GPU executor's
                    // identical block).
                    let diag_summary = match provider.stream_diagnostics() {
                        Some(d) => format!(
                            "windows={} deferrals={} recycled={} restarts={} hits={} misses={} last_miss={}",
                            d.live_windows,
                            d.capacity_deferrals,
                            d.recycled_windows,
                            d.restarts,
                            d.try_hits,
                            d.try_misses,
                            if d.last_miss_reason.is_empty() {
                                "-"
                            } else {
                                d.last_miss_reason.as_str()
                            }
                        ),
                        None => "provider=diagnostics-unavailable".to_string(),
                    };
                    debug!(
                        target: "native_preview",
                        live_tick = self.live_tick(),
                        frame = frame_idx,
                        clip = clip.clip_id.as_str(),
                        src = media.src.as_str(),
                        provider_key = media.provider_key.as_str(),
                        local_time_ms = media.local_time_ms,
                        diag = diag_summary.as_str(),
                        "live underrun (frame not yet decoded; holding last frame, clock continues)",
                    );
                    return Ok(());
                }
            }
        } else {
            match provider.get_frame(media.local_time_ms) {
                Ok(f) => f,
                Err(e) => {
                    // A superseded request's provider abort is NOT a decode
                    // failure: propagate cancellation so upstream drops this
                    // render as superseded (info-level) instead of recording a
                    // DecodeError and failing loudly for a frame nobody will
                    // display. Genuine failures (flag clear, real error) keep
                    // the loud path below unchanged.
                    if self.is_cancelled() || ner_decoder::is_preview_cancel_error(&e) {
                        debug!(
                            target: "native_preview",
                            frame = frame_idx,
                            clip = clip.clip_id.as_str(),
                            src = media.src.as_str(),
                            local_time_ms = media.local_time_ms,
                            "fetch superseded (obsolete request exits, newest proceeds)",
                        );
                        return self.cancelled();
                    }
                    warn!(
                        "[DECODE] frame={} clip={} decode_error={:?} src={} local_time_ms={:.2}",
                        frame_idx, clip.clip_id, e, media.src, media.local_time_ms
                    );
                    self.record_fetch_failure(
                        &clip.clip_id,
                        "",
                        &media.src,
                        media.local_time_ms,
                        FrameFetchFailureReason::DecodeError,
                    );
                    return Ok(());
                }
            }
        };
        // Admission check for the frame as PIXELS. Two independent
        // transport-level facts decide it: the producer's explicit
        // synthetic flag, and the payload's agreement with its declared
        // shape. The pixel values are never inspected — a legitimately flat
        // frame is a valid frame.
        if let Some(problem) = ner_decoder::frame_payload_problem(&frame) {
            warn!(
                "[DECODE] frame={} clip={} invalid frame payload rejected ({}): src={} local_time_ms={:.2}",
                frame_idx,
                clip.clip_id,
                problem,
                media.src,
                media.local_time_ms
            );
            self.record_fetch_failure(
                &clip.clip_id,
                "",
                &media.src,
                media.local_time_ms,
                FrameFetchFailureReason::SizeMismatch,
            );
            return Ok(());
        }
        if frame.synthetic {
            warn!(
                "[DECODE] frame={} clip={} synthetic placeholder rejected src={} local_time_ms={:.2}",
                frame_idx, clip.clip_id, media.src, media.local_time_ms
            );
            self.record_fetch_failure(
                &clip.clip_id,
                "",
                &media.src,
                media.local_time_ms,
                FrameFetchFailureReason::DecodeError,
            );
            return Ok(());
        }
        let frame = ner_decoder::video_frame_for_renderer(frame, &provider.decoded_color())?;
        // Phase 0 frame-identity trace (diagnostic only): timeline frame →
        // requested source time → decoded frame identity. No behavior change.
        let fetch_us = fetch_t0.elapsed().as_micros() as u64;
        debug!(
            target: "native_preview",
            live_tick = self.live_tick(),
            timeline_frame = frame_idx,
            clip_id = clip.clip_id.as_str(),
            src = media.src.as_str(),
            requested_source_ms = media.local_time_ms,
            decoded_pts_ms = frame.pts_ms,
            decoded_w = frame.width,
            decoded_h = frame.height,
            fetch_elapsed_us = fetch_us,
            live_mode = self.is_live_nonblocking(),
            "video.frame",
        );
        // Slow-fetch attribution (Task 1): a live fetch that waited is the
        // blocking-contract violation this log exists to catch. Info-level
        // (not debug) so a production run shows it without opt-in tracing;
        // thresholded so healthy streams stay silent.
        if fetch_us > 50_000 {
            tracing::warn!(
                target: "native_preview",
                live_tick = self.live_tick(),
                timeline_frame = frame_idx,
                clip_id = clip.clip_id.as_str(),
                src = media.src.as_str(),
                requested_source_ms = media.local_time_ms,
                fetch_us = fetch_us,
                live_mode = self.is_live_nonblocking(),
                "[RENDER] slow media fetch (blocking-contract suspect)",
            );
        }
        timings.media_fetch_us += fetch_us;

        // Validate frame data size before any processing
        let expected_bytes = rgba8_len(frame.width, frame.height)?;
        if frame.data.len() < expected_bytes {
            warn!(
                "[DECODE] frame={} clip={} FRAME_SIZE_MISMATCH data_len={} expected={} src={} local_time_ms={:.2}",
                frame_idx, clip.clip_id, frame.data.len(), expected_bytes, media.src, media.local_time_ms
            );
            self.record_fetch_failure(
                &clip.clip_id,
                "",
                &media.src,
                media.local_time_ms,
                FrameFetchFailureReason::SizeMismatch,
            );
            return Ok(());
        }

        if is_representative {
            let checksum = pixel_checksum(&frame.data[..expected_bytes]);
            debug!(
                "[DECODE] frame={} clip={} src={} local_time_ms={:.2} src_size={}x{} data_bytes={} checksum={}",
                frame_idx, clip.clip_id, media.src, media.local_time_ms,
                frame.width, frame.height, frame.data.len(), checksum
            );
        }

        // Effect-free fast path: with no effects, no frame blend and nearest
        // frame sampling, both pixel passes below are proven no-ops (they
        // iterate `clip.effects` / gate on the blend modes), so composite samples the decoded frame
        // directly instead of a full-size scratch copy (one multi-MB memcpy
        // per media clip per frame at sequence resolution). A separate
        // branch (not a shared `&mut` alias) because the passes also take
        // `&frame`: the borrow checker — correctly — refuses a mutable pixel
        // borrow alongside it. Byte-identical: the skipped passes cannot
        // alter pixels they never touch, and every diagnostic below runs in
        // both branches.
        if clip.effects.is_empty()
            && media.frame_blend <= 0.0
            && media.time_interpolation == ner_evaluation::types::TimeInterpolation::FrameSampling
        {
            let pixels = &frame.data[..expected_bytes];
            if self.is_cancelled() {
                return self.cancelled();
            }
            diag_capture_rgba(
                pixels,
                frame.width,
                frame.height,
                "pre_native_effects_input",
                &format!("{}_f{}", clip.clip_id, frame_idx),
            );
            diag_capture_rgba(
                pixels,
                frame.width,
                frame.height,
                "post_native_effects_output",
                &format!("{}_f{}", clip.clip_id, frame_idx),
            );
            // Diagnostic only: composite leg of this media clip.
            if self.is_cancelled() {
                return self.cancelled();
            }
            let comp_t0 = std::time::Instant::now();
            self.composite_clip(
                canvas,
                pixels,
                frame.width,
                frame.height,
                clip,
                frame_idx,
                is_representative,
                &mut timings.composite_detail,
            )?;
            timings.composite_us += comp_t0.elapsed().as_micros() as u64;
            return Ok(());
        }
        let mut working = try_clone_bytes("cpu_clip_working", &frame.data[..expected_bytes])?;
        if self.is_cancelled() {
            return self.cancelled();
        }
        diag_capture_rgba(
            &working,
            frame.width,
            frame.height,
            "pre_native_effects_input",
            &format!("{}_f{}", clip.clip_id, frame_idx),
        );
        // Diagnostic only: effects leg of this media clip.
        let fx_t0 = std::time::Instant::now();
        // Temporal pre-pass (Phase 6): effects that look at OTHER frames —
        // posterize-time re-seeks the source, echo composites neighbours —
        // run through the shared temporal frame cache BEFORE the per-pixel
        // effect chain. This mirrors the donor's `is_temporal` skip in
        // `FxEnv::frame` (no recursion through temporal effects).
        self.apply_temporal_effects(
            &mut working,
            &frame,
            clip,
            providers,
            frame_idx,
            is_representative,
        )?;
        self.apply_effects(
            &mut working,
            frame.width,
            frame.height,
            &clip.effects,
            frame_idx,
            &clip.clip_id,
            is_representative,
        )?;
        timings.effects_us += fx_t0.elapsed().as_micros() as u64;
        diag_capture_rgba(
            &working,
            frame.width,
            frame.height,
            "post_native_effects_output",
            &format!("{}_f{}", clip.clip_id, frame_idx),
        );
        // Diagnostic only: composite leg of this media clip.
        if self.is_cancelled() {
            return self.cancelled();
        }
        let comp_t0 = std::time::Instant::now();
        self.composite_clip(
            canvas,
            &working,
            frame.width,
            frame.height,
            clip,
            frame_idx,
            is_representative,
            &mut timings.composite_detail,
        )?;
        timings.composite_us += comp_t0.elapsed().as_micros() as u64;

        Ok(())
    }

    pub(crate) fn render_text_clip(
        &self,
        canvas: &mut [u8],
        clip: &EvaluatedClip,
        frame_idx: u64,
        is_representative: bool,
    ) {
        let typography = match &clip.typography {
            Some(t) => t,
            None => {
                if is_representative {
                    warn!(
                        "[TEXT_RENDER] frame={} clip={} NO_TYPEGRAPHY",
                        frame_idx, clip.clip_id
                    );
                }
                return;
            }
        };

        if is_representative {
            let active_words: Vec<usize> = typography
                .words
                .iter()
                .enumerate()
                .filter(|(_, w)| w.is_active)
                .map(|(i, _)| i)
                .collect();
            debug!(
                "[TEXT_RENDER] frame={} clip={} total_words={} active_words={:?} font_size={:.0} weight={:.0} family={} fonts_loaded={}",
                frame_idx, clip.clip_id, typography.words.len(), active_words,
                typography.font_size, typography.font_weight, typography.font_family,
                self.font_store.font_count()
            );
        }

        // â”€â”€ Clip-level block transform (v4 TRANSFORM_CONTRACT.md Â§2.1) â”€â”€â”€â”€â”€â”€
        // Fast path: identity block transform (scale/rotate/flip) â†’ draw text
        // directly on the canvas (words are already canvas-positioned). When a
        // block transform is present, rasterize the block into a temp buffer
        // (the same raster bbox the render-graph builder sizes for the GPU
        // texture) and inverse-map composite it with the GPU TRANSFORM_FRAGMENT
        // mapping, so the CPU path paints pixels identical to the GPU Transform
        // node (which the builder emits for the same transformed text clip).
        let t = &clip.transform;
        let needs_block_transform = (t.scale_x - 1.0).abs() > 1e-6
            || (t.scale_y - 1.0).abs() > 1e-6
            || t.rotate.abs() > 1e-6
            || t.flip_x
            || t.flip_y;

        if !needs_block_transform {
            if clip.effects.is_empty() && clip.masks.is_empty() {
                ner_evaluation::text_renderer::render_text(
                    canvas,
                    self.width,
                    self.height,
                    typography,
                    clip.compositing.opacity,
                    &self.font_store,
                    frame_idx,
                    is_representative,
                    &clip.clip_id,
                );
            } else {
                // Approved semantics (R0-B1): rasterize in source space, run
                // clip effects on the raster, then composite in layer space
                // with clip opacity and mask coverage. (Previously the CPU
                // identity path ignored clip effects and masks entirely,
                // while the GPU graph applied them.)
                let Ok(len) = rgba8_len(self.width, self.height) else {
                    return;
                };
                let Ok(mut temp) = try_zeroed_rgba("cpu_text_effects_temp", len) else {
                    return;
                };
                ner_evaluation::text_renderer::render_text(
                    &mut temp,
                    self.width,
                    self.height,
                    typography,
                    1.0,
                    &self.font_store,
                    frame_idx,
                    is_representative,
                    &clip.clip_id,
                );
                if !clip.effects.is_empty()
                    && self
                        .apply_effects(
                            &mut temp,
                            self.width,
                            self.height,
                            &clip.effects,
                            frame_idx,
                            &clip.clip_id,
                            is_representative,
                        )
                        .is_err()
                {
                    return;
                }
                let mask_stack = match self.resolve_mask_stack(&clip.masks) {
                    Ok(s) => s,
                    Err(_) => return,
                };
                let opacity = clip.compositing.opacity;
                let w = self.width as usize;
                for y in 0..self.height as usize {
                    for x in 0..w {
                        let i = (y * w + x) * 4;
                        let mut src_a = (temp[i + 3] as f64 / 255.0) * opacity;
                        if src_a <= 0.0 {
                            continue;
                        }
                        if !mask_stack.is_empty() {
                            let coverage = mask_stack.coverage(
                                (x as f64 + 0.5) / self.width as f64,
                                (y as f64 + 0.5) / self.height as f64,
                                self.width as f64,
                                self.height as f64,
                            );
                            if coverage <= 0.0 {
                                continue;
                            }
                            src_a *= coverage;
                        }
                        let (out_r, out_g, out_b, out_a) = composite_blend(
                            canvas[i] as f64 / 255.0,
                            canvas[i + 1] as f64 / 255.0,
                            canvas[i + 2] as f64 / 255.0,
                            canvas[i + 3] as f64 / 255.0,
                            temp[i] as f64 / 255.0,
                            temp[i + 1] as f64 / 255.0,
                            temp[i + 2] as f64 / 255.0,
                            src_a,
                            BlendMode::Normal,
                            0.0,
                        );
                        canvas[i] = (out_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[i + 1] = (out_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[i + 2] = (out_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[i + 3] = (out_a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    }
                }
            }
        } else {
            self.render_text_clip_transformed(
                canvas,
                clip,
                typography,
                frame_idx,
                is_representative,
            );
        }

        // Property trace: Renderer stage (CPU path) â€” confirm the primitives
        // the evaluator resolved were executed by the software rasterizer.
        ner_evaluation::diag::trace_renderer(&clip.clip_id, typography, clip.compositing.opacity);
    }

    /// Render a text clip whose clip-level block transform (scale/rotate/flip)
    /// is non-identity. Mirrors the GPU path exactly: rasterize the block into
    /// a bbox-sized buffer (words offset to bbox-local coords â€” the same raster
    /// bounds the render-graph builder computes for the GPU texture), then
    /// inverse-map composite with the GPU `TRANSFORM_FRAGMENT` mapping so both
    /// backends paint the same pixels.
    pub(crate) fn render_text_clip_transformed(
        &self,
        canvas: &mut [u8],
        clip: &EvaluatedClip,
        typography: &EvaluatedTypography,
        frame_idx: u64,
        is_representative: bool,
    ) {
        // Raster bbox — union of per-word block bounds (incl. resolved
        // padding/border/effects). At the editor's "Top" position preset the
        // block is partially NEGATIVE-y (transform.y = -0.4·canvasH, and the
        // preview DOM simply clips it at the viewport edge), so this bbox can
        // start below 0 — that is the true content box and must NOT be clamped
        // to the canvas here.
        let (bx0, by0, bx1, by1) = typography.words.iter().fold(
            (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
            |(x0, y0, x1, y1), w| {
                let b = ner_evaluation::text_renderer::word_block_bounds_for_trace(w, typography);
                (x0.min(b.0), y0.min(b.1), x1.max(b.2), y1.max(b.3))
            },
        );
        if bx0 > bx1 || by0 > by1 {
            return;
        }
        // Rotation over-extent: the output box must be the rotated AABB of the
        // source (mirrors rotated_aabb). EXPANDING the raster box would change
        // the pivot/anchor mapping (the transform contract keys off the CONTENT
        // box), so instead the rotated margin is accounted for purely in the
        // OUTPUT AABB (composite_block_transform already does this) — the raster
        // buffer keeps content-box size, and off-box sampling of the rotated
        // corners resolves to transparent (samples outside the source are
        // zero-alpha, not clamped-to-edge).
        // CLAMP-FREE raster origin: the buffer covers the full content box,
        // including the negative-y region above the canvas. Only the size is
        // bounded so a pathological bbox cannot explode memory.
        let bx0f = bx0;
        let by0f = by0;
        let buf_w = ((bx1 - bx0).ceil() as u32).min(self.width.max(1) * 4);
        let buf_h = ((by1 - by0).ceil() as u32).min(self.height.max(1) * 4);
        if buf_w == 0 || buf_h == 0 {
            return;
        }

        // Fallible allocation: this fn returns (), so pressure skips the
        // text clip for this frame (helper already recorded it).
        let Ok(len) = rgba8_len(buf_w, buf_h) else {
            return;
        };
        let mut buf = match try_zeroed_rgba("cpu_text_raster", len) {
            Ok(b) => b,
            Err(_) => return,
        };
        let mut shifted = typography.clone();
        for w in &mut shifted.words {
            w.x -= bx0f;
            w.y -= by0f;
        }
        // The box shadow / box geometry lives in the shifted words; render the
        // content-sized buffer (rotation needs no extra source pixels: the
        // composite's inverse map only samples inside the source box, and the
        // rotated OUTPUT over-extent samples transparent where the source has
        // no content).
        ner_evaluation::text_renderer::render_text(
            &mut buf,
            buf_w,
            buf_h,
            &shifted,
            clip.compositing.opacity,
            &self.font_store,
            frame_idx,
            is_representative,
            &clip.clip_id,
        );

        // Approved semantics (R0-B1): clip effects run in source space on the
        // rasterized block, then the block transform composites it. Clip
        // masks apply afterwards in layer (canvas) space.
        if !clip.effects.is_empty()
            && self
                .apply_effects(
                    &mut buf,
                    buf_w,
                    buf_h,
                    &clip.effects,
                    frame_idx,
                    &clip.clip_id,
                    is_representative,
                )
                .is_err()
        {
            return;
        }
        let mask_stack = if clip.masks.is_empty() {
            None
        } else {
            match self.resolve_mask_stack(&clip.masks) {
                Ok(s) => Some(s),
                Err(_) => return,
            }
        };

        // Placement: the buffer's top-left is the TRUE content-box top-left
        // (bx0f, by0f) — possibly negative — and the pivot math keys off the
        // content box, so the transform is the same similarity transform the
        // DOM applies to the full (unclipped) text div.
        composite_block_transform_masked(
            canvas,
            self.width,
            self.height,
            &buf,
            buf_w,
            buf_h,
            bx0f,
            by0f,
            clip.transform.scale_x,
            clip.transform.scale_y,
            clip.transform.rotate,
            clip.transform.anchor_x,
            clip.transform.anchor_y,
            clip.transform.flip_x,
            clip.transform.flip_y,
            buf_w as f64,
            buf_h as f64,
            mask_stack.as_ref(),
        );
    }

    pub(crate) fn render_colormatte(
        &self,
        canvas: &mut [u8],
        clip: &EvaluatedClip,
        frame_idx: u64,
        is_representative: bool,
    ) -> Result<()> {
        let color = match clip.colormatte_color {
            Some(c) => c,
            None => return Ok(()),
        };

        // Dissolve-family transitions fade via transition_opacity (same
        // product as the media path in composite_clip); without this factor
        // colormattes paint opaque through the whole transition window.
        let opacity = clip.compositing.opacity * clip.transition_opacity;
        if opacity <= 0.0 {
            return Ok(());
        }

        let canvas_w = self.width as i64;
        let canvas_h = self.height as i64;

        // Resolve matte-backed entries once, before either pixel path.
        let mask_stack = self.resolve_mask_stack(&clip.masks)?;

        let t = &clip.transform;

        let matte_w = (canvas_w as f64 * t.scale_x) as i64;
        let matte_h = (canvas_h as f64 * t.scale_y) as i64;
        if matte_w == 0 || matte_h == 0 {
            return Ok(());
        }

        if clip.effects.is_empty() {
            // v4 transform contract: top-left at (t.x, t.y), anchor is pivot
            // for scale/rotate only.
            let canvas_origin_x = t.x;
            let canvas_origin_y = t.y;

            let canvas_w_f = canvas_w as f64;
            let canvas_h_f = canvas_h as f64;

            for dy in 0..matte_h {
                for dx in 0..matte_w {
                    let px = dx + canvas_origin_x as i64;
                    let py = dy + canvas_origin_y as i64;

                    if px < 0 || px >= canvas_w || py < 0 || py >= canvas_h {
                        continue;
                    }

                    // Mask test (Phase 8): union coverage over active masks,
                    // normalized to the canvas element.
                    let mut mask_coverage = 1.0;
                    if !mask_stack.is_empty() {
                        let nx = (px as f64 + 0.5) / canvas_w_f;
                        let ny = (py as f64 + 0.5) / canvas_h_f;
                        mask_coverage = mask_stack.coverage(nx, ny, canvas_w_f, canvas_h_f);
                        if mask_coverage <= 0.0 {
                            continue;
                        }
                    }

                    let idx = ((py as u32 * self.width + px as u32) * 4) as usize;
                    if idx + 3 < canvas.len() {
                        let blend_mode = clip.compositing.blend_mode;
                        let blend_param = match blend_mode {
                            BlendMode::Hue
                            | BlendMode::Saturation
                            | BlendMode::Color
                            | BlendMode::Luminosity => {
                                clip.compositing.blend_mode_param.unwrap_or(0.5)
                            }
                            BlendMode::Dissolve => clip.compositing.blend_mode_param.unwrap_or(0.5),
                            _ => 0.0,
                        };
                        let src_a = (color[3] as f64 / 255.0) * opacity * mask_coverage;
                        let dst_a = canvas[idx + 3] as f64 / 255.0;
                        if blend_mode == BlendMode::Dissolve {
                            let h = dissolve_hash(px, py, blend_param);
                            if h < src_a {
                                let out_a = src_a + dst_a * (1.0 - src_a);
                                if out_a > 0.0 {
                                    let src_r = color[0] as f64 / 255.0;
                                    let src_g = color[1] as f64 / 255.0;
                                    let src_b = color[2] as f64 / 255.0;
                                    let dst_r = canvas[idx] as f64 / 255.0;
                                    let dst_g = canvas[idx + 1] as f64 / 255.0;
                                    let dst_b = canvas[idx + 2] as f64 / 255.0;
                                    let (out_r, out_g, out_b, out_a) = composite_blend(
                                        dst_r, dst_g, dst_b, dst_a,
                                        src_r, src_g, src_b, src_a,
                                        BlendMode::Normal, 0.0,
                                    ); // F-03: linear source-over for dissolve winners
                                    canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                    canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                    canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                    canvas[idx + 3] = (out_a * 255.0 + 0.5) as u8;
                                }
                            }
                        } else {
                            let src_r = color[0] as f64 / 255.0;
                            let src_g = color[1] as f64 / 255.0;
                            let src_b = color[2] as f64 / 255.0;
                            let dst_r = canvas[idx] as f64 / 255.0;
                            let dst_g = canvas[idx + 1] as f64 / 255.0;
                            let dst_b = canvas[idx + 2] as f64 / 255.0;
                            let (out_r, out_g, out_b, out_a) = composite_blend(
                                dst_r,
                                dst_g,
                                dst_b,
                                dst_a,
                                src_r,
                                src_g,
                                src_b,
                                src_a,
                                blend_mode,
                                blend_param,
                            );
                            canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                            canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                            canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                            canvas[idx + 3] = (out_a * 255.0 + 0.5) as u8;
                        }
                    }
                }
            }
            return Ok(());
        }

        // Effect path: build a full-canvas solid, apply the effect stack, then
        // composite the transformed rectangle (mirrors the GPU colormatte path).
        let mut scratch = try_zeroed_rgba("cpu_colormatte_scratch", rgba8_len(self.width, self.height)?)?;
        for chunk in scratch.chunks_mut(4) {
            chunk[0] = color[0];
            chunk[1] = color[1];
            chunk[2] = color[2];
            // The matte's own alpha is part of the source the effects
            // see (mirrors a media frame's alpha); forcing 255 dropped
            // it and made effect-bearing mattes render opaque.
            chunk[3] = color[3];
        }
        self.apply_effects(
            &mut scratch,
            self.width,
            self.height,
            &clip.effects,
            frame_idx,
            &clip.clip_id,
            is_representative,
        )?;

        let canvas_origin_x = t.x;
        let canvas_origin_y = t.y;

        for dy in 0..matte_h {
            for dx in 0..matte_w {
                let px = dx + canvas_origin_x as i64;
                let py = dy + canvas_origin_y as i64;

                if px < 0 || px >= canvas_w || py < 0 || py >= canvas_h {
                    continue;
                }

                // Mask test (Phase 8): same union-coverage pass as the fast path.
                let mut mask_coverage = 1.0;
                if !mask_stack.is_empty() {
                    let nx = (px as f64 + 0.5) / canvas_w as f64;
                    let ny = (py as f64 + 0.5) / canvas_h as f64;
                    mask_coverage = mask_stack.coverage(nx, ny, canvas_w as f64, canvas_h as f64);
                    if mask_coverage <= 0.0 {
                        continue;
                    }
                }

                let sx = ((dx as f64 / matte_w as f64) * (self.width as f64 - 1.0)).round() as i64;
                let sy = ((dy as f64 / matte_h as f64) * (self.height as f64 - 1.0)).round() as i64;
                let sidx = ((sy as u32 * self.width + sx as u32) * 4) as usize;
                let idx = ((py as u32 * self.width + px as u32) * 4) as usize;
                if sidx + 3 < scratch.len() && idx + 3 < canvas.len() {
                    let blend_mode = clip.compositing.blend_mode;
                    let blend_param = match blend_mode {
                        BlendMode::Hue
                        | BlendMode::Saturation
                        | BlendMode::Color
                        | BlendMode::Luminosity => clip.compositing.blend_mode_param.unwrap_or(0.5),
                        BlendMode::Dissolve => clip.compositing.blend_mode_param.unwrap_or(0.5),
                        _ => 0.0,
                    };
                    let src_r = scratch[sidx] as f64 / 255.0;
                    let src_g = scratch[sidx + 1] as f64 / 255.0;
                    let src_b = scratch[sidx + 2] as f64 / 255.0;
                    // Mirror the media composite: effected source alpha
                    // (here the matte color's alpha, as possibly
                    // modified by the stack) × opacity × mask.
                    let src_a = (scratch[sidx + 3] as f64 / 255.0) * opacity * mask_coverage;
                    let dst_r = canvas[idx] as f64 / 255.0;
                    let dst_g = canvas[idx + 1] as f64 / 255.0;
                    let dst_b = canvas[idx + 2] as f64 / 255.0;
                    let dst_a = canvas[idx + 3] as f64 / 255.0;
                    if blend_mode == BlendMode::Dissolve {
                        let h = dissolve_hash(px, py, blend_param);
                        if h < src_a {
                            let out_a = src_a + dst_a * (1.0 - src_a);
                            if out_a > 0.0 {
                                let (out_r, out_g, out_b, out_a) = composite_blend(
                                    dst_r, dst_g, dst_b, dst_a,
                                    src_r, src_g, src_b, src_a,
                                    BlendMode::Normal, 0.0,
                                ); // F-03: linear source-over for dissolve winners
                                canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                canvas[idx + 3] = (out_a * 255.0 + 0.5) as u8;
                            }
                        }
                    } else {
                        let (out_r, out_g, out_b, out_a) = composite_blend(
                            dst_r,
                            dst_g,
                            dst_b,
                            dst_a,
                            src_r,
                            src_g,
                            src_b,
                            src_a,
                            blend_mode,
                            blend_param,
                        );
                        canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[idx + 3] = (out_a * 255.0 + 0.5) as u8;
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn render_shape(
        &self,
        canvas: &mut [u8],
        clip: &EvaluatedClip,
        frame_idx: u64,
        is_representative: bool,
    ) -> Result<()> {
        let shape = match &clip.shape {
            Some(s) => s,
            None => return Ok(()),
        };
        let color = shape.fill;

        // Same transition_opacity product as composite_clip (dissolves).
        let opacity = clip.compositing.opacity * clip.transition_opacity;
        if opacity <= 0.0 {
            return Ok(());
        }

        let canvas_w = self.width as i64;
        let canvas_h = self.height as i64;
        let t = &clip.transform;

        let shape_w = (canvas_w as f64 * t.scale_x) as i64;
        let shape_h = (canvas_h as f64 * t.scale_y) as i64;
        if shape_w == 0 || shape_h == 0 {
            return Ok(());
        }

        // Rounded-corner radius in rect-local px: the preview applies
        // border-radius to the element and lets the transform scale it.
        let radius_px = shape.border_radius_norm * (shape_w.min(shape_h) as f64) / 2.0;

        // Resolve matte-backed entries once, before either pixel path.
        let mask_stack = self.resolve_mask_stack(&clip.masks)?;

        // Effects path: apply the effect stack to a full-canvas solid then
        // composite (mirrors colormatte). Fast path writes the solid directly.
        if !clip.effects.is_empty() {
            let mut scratch = try_zeroed_rgba("cpu_shape_scratch", rgba8_len(self.width, self.height)?)?;
            for chunk in scratch.chunks_mut(4) {
                chunk[0] = color[0];
                chunk[1] = color[1];
                chunk[2] = color[2];
                // Fill alpha is part of the source (see colormatte).
                chunk[3] = color[3];
            }
            self.apply_effects(
                &mut scratch,
                self.width,
                self.height,
                &clip.effects,
                frame_idx,
                &clip.clip_id,
                is_representative,
            )?;

            // v4: transform.x/y = box top-left.
            let canvas_origin_x = t.x;
            let canvas_origin_y = t.y;

            for dy in 0..shape_h {
                for dx in 0..shape_w {
                    let px = dx + canvas_origin_x as i64;
                    let py = dy + canvas_origin_y as i64;
                    if px < 0 || px >= canvas_w || py < 0 || py >= canvas_h {
                        continue;
                    }
                    if !pixel_in_rounded_rect(
                        dx as f64,
                        dy as f64,
                        shape_w as f64,
                        shape_h as f64,
                        radius_px,
                    ) {
                        continue;
                    }
                    let mut mask_coverage = 1.0;
                    if !mask_stack.is_empty() {
                        let nx = (px as f64 + 0.5) / canvas_w as f64;
                        let ny = (py as f64 + 0.5) / canvas_h as f64;
                        mask_coverage =
                            mask_stack.coverage(nx, ny, canvas_w as f64, canvas_h as f64);
                        if mask_coverage <= 0.0 {
                            continue;
                        }
                    }
                    let sx =
                        ((dx as f64 / shape_w as f64) * (self.width as f64 - 1.0)).round() as i64;
                    let sy =
                        ((dy as f64 / shape_h as f64) * (self.height as f64 - 1.0)).round() as i64;
                    let sidx = ((sy as u32 * self.width + sx as u32) * 4) as usize;
                    let idx = ((py as u32 * self.width + px as u32) * 4) as usize;
                    if sidx + 3 < scratch.len() && idx + 3 < canvas.len() {
                        let blend_mode = clip.compositing.blend_mode;
                        let blend_param = match blend_mode {
                            BlendMode::Hue
                            | BlendMode::Saturation
                            | BlendMode::Color
                            | BlendMode::Luminosity => {
                                clip.compositing.blend_mode_param.unwrap_or(0.5)
                            }
                            BlendMode::Dissolve => clip.compositing.blend_mode_param.unwrap_or(0.5),
                            _ => 0.0,
                        };
                        let src_r = scratch[sidx] as f64 / 255.0;
                        let src_g = scratch[sidx + 1] as f64 / 255.0;
                        let src_b = scratch[sidx + 2] as f64 / 255.0;
                        // Effected fill alpha × opacity × mask (media mirror).
                        let src_a = (scratch[sidx + 3] as f64 / 255.0) * opacity * mask_coverage;
                        let dst_r = canvas[idx] as f64 / 255.0;
                        let dst_g = canvas[idx + 1] as f64 / 255.0;
                        let dst_b = canvas[idx + 2] as f64 / 255.0;
                        let dst_a = canvas[idx + 3] as f64 / 255.0;
                        if blend_mode == BlendMode::Dissolve {
                            let h = dissolve_hash(px, py, blend_param);
                            if h < src_a {
                                let out_a = src_a + dst_a * (1.0 - src_a);
                                if out_a > 0.0 {
                                    let (out_r, out_g, out_b, out_a) = composite_blend(
                                        dst_r, dst_g, dst_b, dst_a,
                                        src_r, src_g, src_b, src_a,
                                        BlendMode::Normal, 0.0,
                                    ); // F-03: linear source-over for dissolve winners
                                    canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                    canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                    canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                    canvas[idx + 3] = (out_a * 255.0 + 0.5) as u8;
                                }
                            }
                        } else {
                            let (out_r, out_g, out_b, out_a) = composite_blend(
                                dst_r,
                                dst_g,
                                dst_b,
                                dst_a,
                                src_r,
                                src_g,
                                src_b,
                                src_a,
                                blend_mode,
                                blend_param,
                            );
                            canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                            canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                            canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                            canvas[idx + 3] = (out_a * 255.0 + 0.5) as u8;
                        }
                    }
                }
            }
            return Ok(());
        }

        // v4: transform.x/y = box top-left.
        let canvas_origin_x = t.x;
        let canvas_origin_y = t.y;

        for dy in 0..shape_h {
            for dx in 0..shape_w {
                if !pixel_in_rounded_rect(
                    dx as f64,
                    dy as f64,
                    shape_w as f64,
                    shape_h as f64,
                    radius_px,
                ) {
                    continue;
                }
                let px = dx + canvas_origin_x as i64;
                let py = dy + canvas_origin_y as i64;
                if px < 0 || px >= canvas_w || py < 0 || py >= canvas_h {
                    continue;
                }
                let mut mask_coverage = 1.0;
                if !mask_stack.is_empty() {
                    let nx = (px as f64 + 0.5) / canvas_w as f64;
                    let ny = (py as f64 + 0.5) / canvas_h as f64;
                    mask_coverage = mask_stack.coverage(nx, ny, canvas_w as f64, canvas_h as f64);
                    if mask_coverage <= 0.0 {
                        continue;
                    }
                }
                let idx = ((py as u32 * self.width + px as u32) * 4) as usize;
                if idx + 3 < canvas.len() {
                    let blend_mode = clip.compositing.blend_mode;
                    let blend_param = match blend_mode {
                        BlendMode::Hue
                        | BlendMode::Saturation
                        | BlendMode::Color
                        | BlendMode::Luminosity => clip.compositing.blend_mode_param.unwrap_or(0.5),
                        BlendMode::Dissolve => clip.compositing.blend_mode_param.unwrap_or(0.5),
                        _ => 0.0,
                    };
                    let src_a = (color[3] as f64 / 255.0) * opacity * mask_coverage;
                    let dst_a = canvas[idx + 3] as f64 / 255.0;
                    if blend_mode == BlendMode::Dissolve {
                        let h = dissolve_hash(px, py, blend_param);
                        if h < src_a {
                            let out_a = src_a + dst_a * (1.0 - src_a);
                            if out_a > 0.0 {
                                let src_r = color[0] as f64 / 255.0;
                                let src_g = color[1] as f64 / 255.0;
                                let src_b = color[2] as f64 / 255.0;
                                let dst_r = canvas[idx] as f64 / 255.0;
                                let dst_g = canvas[idx + 1] as f64 / 255.0;
                                let dst_b = canvas[idx + 2] as f64 / 255.0;
                                let (out_r, out_g, out_b, out_a) = composite_blend(
                                    dst_r, dst_g, dst_b, dst_a,
                                    src_r, src_g, src_b, src_a,
                                    BlendMode::Normal, 0.0,
                                ); // F-03: linear source-over for dissolve winners
                                canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                canvas[idx + 3] = (out_a * 255.0 + 0.5) as u8;
                            }
                        }
                    } else {
                        let src_r = color[0] as f64 / 255.0;
                        let src_g = color[1] as f64 / 255.0;
                        let src_b = color[2] as f64 / 255.0;
                        let dst_r = canvas[idx] as f64 / 255.0;
                        let dst_g = canvas[idx + 1] as f64 / 255.0;
                        let dst_b = canvas[idx + 2] as f64 / 255.0;
                        let (out_r, out_g, out_b, out_a) = composite_blend(
                            dst_r,
                            dst_g,
                            dst_b,
                            dst_a,
                            src_r,
                            src_g,
                            src_b,
                            src_a,
                            blend_mode,
                            blend_param,
                        );
                        canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[idx + 3] = (out_a * 255.0 + 0.5) as u8;
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn render_adjustment_layer(
        &self,
        canvas: &mut [u8],
        clip: &EvaluatedClip,
        frame_idx: u64,
        is_representative: bool,
    ) -> Result<()> {
        // Same transition_opacity product as composite_clip (dissolves fade
        // the layer's contribution like every other clip kind).
        let opacity = (clip.compositing.opacity * clip.transition_opacity).clamp(0.0, 1.0);
        if opacity <= 0.0 || clip.effects.is_empty() {
            return Ok(());
        }

        let mut temp = try_clone_bytes("cpu_canvas_effect_temp", canvas)?;
        self.apply_effects(
            &mut temp,
            self.width,
            self.height,
            &clip.effects,
            frame_idx,
            &clip.clip_id,
            is_representative,
        )?;

        // Approved semantics (R0-B1): the adjustment clip's own masks gate
        // its contribution after its effects, in layer (canvas) space —
        // matching the GPU builder's MaskNode over the adjustment output.
        // (Previously ignored on CPU while GPU honored it.)
        let mask_stack = self.resolve_mask_stack(&clip.masks)?;

        let blend_mode = clip.compositing.blend_mode;
        let blend_param = match blend_mode {
            BlendMode::Hue | BlendMode::Saturation | BlendMode::Color | BlendMode::Luminosity => {
                clip.compositing.blend_mode_param.unwrap_or(0.5)
            }
            BlendMode::Dissolve => clip.compositing.blend_mode_param.unwrap_or(0.5),
            _ => 0.0,
        };
        let w = self.width as usize;
        for y in 0..self.height as usize {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let src_r = temp[i] as f64 / 255.0;
                let src_g = temp[i + 1] as f64 / 255.0;
                let src_b = temp[i + 2] as f64 / 255.0;
                let dst_r = canvas[i] as f64 / 255.0;
                let dst_g = canvas[i + 1] as f64 / 255.0;
                let dst_b = canvas[i + 2] as f64 / 255.0;
                let dst_a = canvas[i + 3] as f64 / 255.0;
                let mut src_a = opacity;
                if !mask_stack.is_empty() {
                    let coverage = mask_stack.coverage(
                        (x as f64 + 0.5) / self.width as f64,
                        (y as f64 + 0.5) / self.height as f64,
                        self.width as f64,
                        self.height as f64,
                    );
                    if coverage <= 0.0 {
                        continue;
                    }
                    src_a *= coverage;
                }
                if blend_mode == BlendMode::Dissolve {
                    let h = dissolve_hash(x as i64, y as i64, blend_param);
                    if h >= src_a {
                        continue;
                    }
                    let out_a = src_a + dst_a * (1.0 - src_a);
                    if out_a > 0.0 {
                        let (out_r, out_g, out_b, out_a) = composite_blend(
                            dst_r, dst_g, dst_b, dst_a,
                            src_r, src_g, src_b, src_a,
                            BlendMode::Normal, 0.0,
                        ); // F-03: linear source-over for dissolve winners
                        canvas[i] = (out_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[i + 1] = (out_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[i + 2] = (out_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        canvas[i + 3] = (out_a * 255.0 + 0.5) as u8;
                    }
                } else {
                    let (out_r, out_g, out_b, out_a) = composite_blend(
                        dst_r,
                        dst_g,
                        dst_b,
                        dst_a,
                        src_r,
                        src_g,
                        src_b,
                        src_a,
                        blend_mode,
                        blend_param,
                    );
                    canvas[i] = (out_r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    canvas[i + 1] = (out_g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    canvas[i + 2] = (out_b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    canvas[i + 3] = (out_a * 255.0 + 0.5) as u8;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn render_merged_clip(
        &self,
        canvas: &mut [u8],
        clip: &EvaluatedClip,
        providers: &HashMap<String, Arc<dyn FrameProvider>>,
        frame_idx: u64,
        is_representative: bool,
    ) -> Result<()> {
        if let Some(entries) = &clip.merged_clip_data {
            for entry in entries {
                if self.is_cancelled() {
                    return self.cancelled();
                }
                let local_time_ms = clip.media.as_ref().map(|m| m.local_time_ms).unwrap_or(0.0);
                if local_time_ms >= entry.display.from && local_time_ms < entry.display.to {
                    let media = entry
                        .details
                        .get("src")
                        .and_then(|v| v.as_str())
                        .and_then(|src| {
                            let local = local_time_ms - entry.display.from + entry.trim.from;
                            Some(MediaRef {
                                src: src.to_string(),
                                provider_key: src.to_string(),
                                local_time_ms: local,
                                width: entry
                                    .details
                                    .get("width")
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0),
                                height: entry
                                    .details
                                    .get("height")
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0),
                                frame_blend: 0.0,
                                time_interpolation: Default::default(),
                                speed_changed: false,
                                source_reversed: false,
                                trim_from_ms: 0.0,
                                trim_to_ms: 0.0,
                            })
                        });

                    if let Some(media) = media {
                        if let Some(provider) = providers.get(&media.src) {
                            // Live playback never blocks on a merged entry:
                            // peek only, skip tolerantly on a miss.
                            let consumer = media.provider_key.clone();
                            let frame = if self.is_live_nonblocking() {
                                match provider.try_get_frame_for(&consumer, media.local_time_ms) {
                                    Some(frame) if ner_decoder::is_usable_frame(&frame) => frame,
                                    _ => continue,
                                }
                            } else {
                                match provider.get_frame(media.local_time_ms) {
                                    Ok(frame) if ner_decoder::is_usable_frame(&frame) => frame,
                                    Ok(_) => {
                                        // A fabricated or malformed frame is
                                        // never a valid merged entry — skip it
                                        // exactly like a decode error (the
                                        // primary media path records the same
                                        // failure).
                                        warn!(
                                            "[DECODE] merged entry unusable frame rejected src={} local_time_ms={:.2}",
                                            media.src, media.local_time_ms
                                        );
                                        continue;
                                    }
                                    Err(_) => continue,
                                }
                            };
                            {
                                let frame = match ner_decoder::video_frame_for_renderer(
                                    frame,
                                    &provider.decoded_color(),
                                ) {
                                    Ok(frame) => frame,
                                    Err(error) => {
                                        warn!("[DECODE] merged entry colour/frame rejected: {error}");
                                        continue;
                                    }
                                };
                                let mut working = frame.data.clone();
                                let evaluated_effects: Vec<EvaluatedEffect> = entry
                                    .effects
                                    .iter()
                                    .enumerate()
                                    .map(|(i, e)| {
                                        let kind = e.kind.clone();
                                        // Merged-clip path mirrors `evaluate_effect`: authored
                                        // strings bypass the f64 map; generated texts come
                                        // from media-local time (donor `cx.timecode`).
                                        // Name burn-ins need the owning clip's name, which
                                        // merged interiors don't carry — they render
                                        // through the evaluated (clip_eval) path instead.
                                        let text = if kind == "timecode" {
                                            ner_evaluation::effect_eval::format_timecode(
                                                media.local_time_ms,
                                                ner_evaluation::effect_eval::sequence_fps(),
                                            )
                                        } else {
                                            e.params
                                                .get("text")
                                                .and_then(|v| v.as_str())
                                                .unwrap_or("")
                                                .to_string()
                                        };
                                        EvaluatedEffect {
                                            effect_id: e.id.clone(),
                                            kind: kind.clone(),
                                            params: EffectParams::from_browser(
                                                &kind,
                                                &e.params
                                                    .iter()
                                                    .filter_map(|(k, v)| {
                                                        v.as_f64().map(|f| (k.clone(), f))
                                                    })
                                                    .collect(),
                                            ),
                                            text,
                                            order: i as u32,
                                            technology_family: TechnologyFamily::classify(&kind),
                                            pipeline_stage: PipelineStage::for_effect(&kind),
                                            masks: Vec::new(),
                                        }
                                    })
                                    .collect();
                                self.apply_effects(
                                    &mut working,
                                    frame.width,
                                    frame.height,
                                    &evaluated_effects,
                                    frame_idx,
                                    &entry.id,
                                    is_representative,
                                )?;

                                let entry_clip = EvaluatedClip {
                                    clip_id: entry.id.clone(),
                                    clip_type: entry.clip_type.clone(),
                                    visible: true,
                                    z_index: 0,
                                    transform: EvaluatedTransform {
                                        x: entry.transform.x,
                                        y: entry.transform.y,
                                        scale_x: entry.transform.scale_x,
                                        scale_y: entry.transform.scale_y,
                                        rotate: entry.transform.rotate,
                                        anchor_x: entry.transform.anchor_x,
                                        anchor_y: entry.transform.anchor_y,
                                        width: media.width,
                                        height: media.height,
                                        flip_x: entry.transform.flip_x,
                                        flip_y: entry.transform.flip_y,
                                    },
                                    compositing: EvaluatedCompositing {
                                        opacity: entry.transform.opacity * clip.compositing.opacity,
                                        blend_mode: clip.compositing.blend_mode,
                                        blend_mode_param: clip.compositing.blend_mode_param,
                                    },
                                    effects: Vec::new(),
                                    crop: None,
                                    typography: None,
                                    shape: None,
                                    // Merged interiors re-enter as source-space
                                    // JSON by design (see `scale_merged_entry`),
                                    // so they carry no scaled layout box and
                                    // `media_raster_factor` stays 1.0 for them:
                                    // Half-raster merged compounds keep the
                                    // historical placement until entries carry
                                    // raster provenance of their own.
                                    media: None,
                                    transition_opacity: 1.0,
                                    additive_blend: false,
                                    is_adjustment: false,
                                    is_colormatte: false,
                                    colormatte_color: None,
                                    merged_clip_data: None,
                                    track_type: String::new(),
                                    track_order: 0,
                                    masks: Vec::new(),
                                    transition_kind: None,
                                    transition_params: std::collections::HashMap::new(),
                                    transition_pair_clip_id: None,
                                    transition_progress: 0.0,
                                    transition_is_incoming: false,
                                };

                                // Diagnostic only: merged interiors have no
                                // timings accumulator in scope; their composite
                                // work is unattributed remainder by design
                                // (documented on `RasterStageTimings`).
                                self.composite_clip(
                                    canvas,
                                    &working,
                                    frame.width,
                                    frame.height,
                                    &entry_clip,
                                    frame_idx,
                                    is_representative,
                                    &mut CompositeDetail::default(),
                                )?;
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
