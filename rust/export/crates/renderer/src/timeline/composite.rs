use std::collections::HashMap;
use std::sync::Arc;
use anyhow::Result;
use ner_decoder::FrameProvider;
use ner_evaluation::types::*;
use tracing::{debug, warn};
use crate::*;

impl TimelineRenderer {
pub(crate) fn composite_clip(
        &self,
        canvas: &mut [u8],
        src_pixels: &[u8],
        src_w: u32,
        src_h: u32,
        clip: &EvaluatedClip,
        frame_idx: u64,
        is_representative: bool,
        detail: &mut CompositeDetail,
    ) -> Result<()> {
        let canvas_w = self.width as i64;
        let canvas_h = self.height as i64;

        let t = &clip.transform;
        let opacity = clip.compositing.opacity * clip.transition_opacity;
        if opacity <= 0.0 {
            return Ok(());
        }
        if src_w == 0 || src_h == 0 {
            return Ok(());
        }

        // Diagnostic only: geometry + checksum setup vs pixel loop split
        // (see `CompositeDetail`). Timer starts after the no-work early outs.
        let setup_t0 = std::time::Instant::now();
        // ── Transform geometry (mirrors composite_block_transform) ─────────
        // The video frame is the content box. Its unscaled size is src_w×src_h,
        // placed at (t.x, t.y) as the box top-left. Scale and rotate are about
        // the pivot `anchor * src_box`; the output is the rotated AABB of the
        // scaled box positioned so the pivot stays at `dst + anchor*box`.
        // This matches the CSS `translate(x,y) rotate(θ) scale(s)` with
        // `transformOrigin = anchor` and fixes the fixed-box clipping that
        // caused rotation jumps (each frame clipped differently).
        //
        // ── Raster-space contract (Half preview) ──
        // `t.x/y` arrive in raster space (`apply_raster_scale`), but the
        // decoded pixels (`src_w/h`) and the unitless factors (`scale_x/y`)
        // stay in source space. The destination box is therefore the source
        // box times the raster factor the layout box already carries — never
        // the raw source box, which would paint a full-resolution image onto
        // a half canvas (the 1/4-frame crop: only the top-left quarter fits).
        // Sampling below still addresses the FULL source (`px_pivot` stays in
        // source px); only placement and extents shrink. At Full the factor
        // is exactly 1.0 and every line below reduces to the historical math.
        let raster_s = ner_evaluation::raster_scale::media_raster_factor(clip);
        let src_box_w = src_w as f64;
        let src_box_h = src_h as f64;
        let abs_sx = t.scale_x.abs().max(0.0001);
        let abs_sy = t.scale_y.abs().max(0.0001);
        if abs_sx < 1e-6 || abs_sy < 1e-6 {
            return Ok(());
        }
        let eff_sx = abs_sx * raster_s;
        let eff_sy = abs_sy * raster_s;

        let px_pivot = t.anchor_x * src_box_w;
        let py_pivot = t.anchor_y * src_box_h;
        let pivot_cx = t.x + px_pivot * raster_s;
        let pivot_cy = t.y + py_pivot * raster_s;

        let rad = t.rotate * std::f64::consts::PI / 180.0;
        let cos = rad.cos();
        let sin = rad.sin();
        let inv_sx = 1.0 / eff_sx;
        let inv_sy = 1.0 / eff_sy;

        let crop_left = clip.crop.as_ref().map(|c| c.left).unwrap_or(0.0);
        let crop_top = clip.crop.as_ref().map(|c| c.top).unwrap_or(0.0);
        let crop_right = clip.crop.as_ref().map(|c| c.right).unwrap_or(0.0);
        let crop_bottom = clip.crop.as_ref().map(|c| c.bottom).unwrap_or(0.0);

        // Output box: rotated AABB of the scaled content box about the pivot.
        let corners = [
            (0.0f64, 0.0f64),
            (src_box_w, 0.0),
            (0.0, src_box_h),
            (src_box_w, src_box_h),
        ];
        let mut min_x = f64::MAX;
        let mut min_y = f64::MAX;
        let mut max_x = f64::MIN;
        let mut max_y = f64::MIN;
        for (cx_, cy_) in corners {
            let rx_ = (cx_ - px_pivot) * eff_sx;
            let ry_ = (cy_ - py_pivot) * eff_sy;
            let qx = rx_ * cos - ry_ * sin;
            let qy = rx_ * sin + ry_ * cos;
            min_x = min_x.min(qx);
            max_x = max_x.max(qx);
            min_y = min_y.min(qy);
            max_y = max_y.max(qy);
        }
        let out_w = (max_x - min_x).max(1.0);
        let out_h = (max_y - min_y).max(1.0);
        let org_x = pivot_cx + min_x;
        let org_y = pivot_cy + min_y;
        let pos_x = -min_x;
        let pos_y = -min_y;

        let dst_w_i = out_w as i64;
        let dst_h_i = out_h as i64;

        let crop_left_f = crop_left * src_w as f64;
        let crop_right_f = crop_right * src_w as f64;
        let crop_top_f = crop_top * src_h as f64;
        let crop_bottom_f = crop_bottom * src_h as f64;

        // Diagnostic only: full-canvas checksum for the `[GEOMETRY]` line below.
        //
        // THIS WAS THE SINGLE MOST EXPENSIVE DIAGNOSTIC ON THE PLAYBACK PATH.
        // It sat here — one full-canvas pass PER VISIBLE CLIP, per frame — and
        // its only consumer is the `is_representative` log at the end of this
        // function. At a 1920x1080 sequence with 5 visible clips that is 5
        // x 8.3 MB of extra memory traffic every frame, and it executed between
        // the composite loops, evicting the very buffers the next clip's pixel
        // loop was about to read. `checksum_after` here was already gated; only
        // the `before` side was not.
        let checksum_before = is_representative.then(|| pixel_checksum(canvas));
        // Side effect worth noting: `setup_us` below closes its span here, so
        // it was previously reporting the checksum as "composite setup" work.
        // With the checksum gone, `setup_us` is finally the real setup cost.
        detail.setup_us += setup_t0.elapsed().as_micros() as u64;

        // Diagnostic only: pixel-loop nest span.
        let loop_t0 = std::time::Instant::now();
        // Gated section timing (one branch per pixel when off; see
        // `CompositeDetail`). Enabled only by the timing harness.
        let diagnose = DIAGNOSE_SECTIONS.load(std::sync::atomic::Ordering::Relaxed);
        for dy in 0..dst_h_i {
            for dx in 0..dst_w_i {
                detail.visited += 1;
                let mut sections = SectionTimer::start(diagnose);
                // Output-local pivot + inverse map (bilinear, zero-pad).
                // Forward is R(+θ) (clockwise in y-down), so inverse is R(-θ):
                // [[c, s],[-s, c]] -- matches GPU fs_transform.
                let rel_x = (dx as f64 + 0.5) - pos_x;
                let rel_y = (dy as f64 + 0.5) - pos_y;
                let rx = rel_x * cos + rel_y * sin;
                let ry = -rel_x * sin + rel_y * cos;
                let mut sx = rx * inv_sx + px_pivot;
                let mut sy = ry * inv_sy + py_pivot;
                if t.flip_x {
                    sx = src_w as f64 - 1.0 - sx;
                }
                if t.flip_y {
                    sy = src_h as f64 - 1.0 - sy;
                }
                sections.split(diagnose, &mut detail.xform_ns);

                // Crop test in source space (fractional, zero-pad semantics).
                if sx < crop_left_f
                    || sx >= src_w as f64 - crop_right_f
                    || sy < crop_top_f
                    || sy >= src_h as f64 - crop_bottom_f
                {
                    detail.crop_reject += 1;
                    sections.split(diagnose, &mut detail.clip_ns);
                    continue;
                }

                // Mask coverage (uses fractional source coords for smoothness).
                let mut mask_coverage = 1.0;
                if !clip.masks.is_empty() {
                    let nx = (sx / src_w as f64).clamp(0.0, 1.0);
                    let ny = (sy / src_h as f64).clamp(0.0, 1.0);
                    mask_coverage =
                        Mask::combined_coverage(&clip.masks, nx, ny, src_w as f64, src_h as f64);
                    if mask_coverage <= 0.0 {
                        detail.mask_reject += 1;
                        sections.split(diagnose, &mut detail.clip_ns);
                        continue;
                    }
                }
                sections.split(diagnose, &mut detail.clip_ns);

                // Bilinear sample with zero-pad beyond source rect (AABB corners
                // are empty, not edge-repeat — matches composite_block_transform).
                let (r, g, b, a) = sample_bilinear_zero_pad(src_pixels, src_w, src_h, sx, sy);
                if a == 0 {
                    detail.alpha0 += 1;
                    sections.split(diagnose, &mut detail.sample_ns);
                    continue;
                }
                sections.split(diagnose, &mut detail.sample_ns);

                let canvas_px_x = org_x as i64 + dx;
                let canvas_px_y = org_y as i64 + dy;

                if canvas_px_x < 0
                    || canvas_px_x >= canvas_w
                    || canvas_px_y < 0
                    || canvas_px_y >= canvas_h
                {
                    detail.oob_reject += 1;
                    sections.split(diagnose, &mut detail.bounds_ns);
                    continue;
                }

                let dst_idx = ((canvas_px_y as u32 * self.width + canvas_px_x as u32) * 4) as usize;
                if dst_idx + 3 >= canvas.len() {
                    detail.oob_reject += 1;
                    sections.split(diagnose, &mut detail.bounds_ns);
                    continue;
                }
                sections.split(diagnose, &mut detail.bounds_ns);

                let eff_opacity = opacity * mask_coverage;

                if clip.additive_blend {
                    detail.blend_additive += 1;
                    // Byte-derived inputs, so the forward LUT is bit-identical
                    // to the scalar `srgb_to_linear(x as f64 / 255.0)` calls
                    // (same construction argument as `SRGB_TO_LINEAR_LUT`);
                    // the encodes go through `linear_to_srgb_lut` (≤1 LSB).
                    // This removes all 9 per-pixel `powf`s on this path.
                    let src_r = srgb_byte_to_linear(r);
                    let src_g = srgb_byte_to_linear(g);
                    let src_b = srgb_byte_to_linear(b);

                    let dst_r = srgb_byte_to_linear(canvas[dst_idx]);
                    let dst_g = srgb_byte_to_linear(canvas[dst_idx + 1]);
                    let dst_b = srgb_byte_to_linear(canvas[dst_idx + 2]);

                    let lr = dst_r + src_r * eff_opacity;
                    let lg = dst_g + src_g * eff_opacity;
                    let lb = dst_b + src_b * eff_opacity;

                    canvas[dst_idx] = (linear_to_srgb_lut(lr.clamp(0.0, 1.0)) * 255.0) as u8;
                    canvas[dst_idx + 1] = (linear_to_srgb_lut(lg.clamp(0.0, 1.0)) * 255.0) as u8;
                    canvas[dst_idx + 2] = (linear_to_srgb_lut(lb.clamp(0.0, 1.0)) * 255.0) as u8;
                    // Additive accumulates light but must still publish
                    // coverage: without an alpha write a transition whose
                    // outgoing side failed to decode (dead-zone seek, evicted
                    // cache) leaves the canvas transparent (alpha 0) even
                    // though RGB carries the incoming image — the monitor
                    // shows black and the transition reads as "not working".
                    // Source-over alpha matches the normal branch below (and
                    // the GPU shader's opaque output when both sides are
                    // present: video frames are alpha 255, so out_a stays 1).
                    let src_a = a as f64 / 255.0 * eff_opacity;
                    let dst_a = canvas[dst_idx + 3] as f64 / 255.0;
                    canvas[dst_idx + 3] =
                        ((src_a + dst_a * (1.0 - src_a)).clamp(0.0, 1.0) * 255.0) as u8;
                } else {
                    let src_r = r as f64 / 255.0;
                    let src_g = g as f64 / 255.0;
                    let src_b = b as f64 / 255.0;
                    let src_a = a as f64 / 255.0 * eff_opacity;

                    let dst_r = canvas[dst_idx] as f64 / 255.0;
                    let dst_g = canvas[dst_idx + 1] as f64 / 255.0;
                    let dst_b = canvas[dst_idx + 2] as f64 / 255.0;
                    let dst_a = canvas[dst_idx + 3] as f64 / 255.0;

                    let blend_mode = clip.compositing.blend_mode;
                    let blend_param = match blend_mode {
                        BlendMode::Hue
                        | BlendMode::Saturation
                        | BlendMode::Color
                        | BlendMode::Luminosity => clip.compositing.blend_mode_param.unwrap_or(0.5),
                        BlendMode::Dissolve => clip.compositing.blend_mode_param.unwrap_or(0.5),
                        _ => 0.0,
                    };
                    // Dissolve: probabilistic per-pixel selection based on src alpha
                    if blend_mode == BlendMode::Dissolve {
                        detail.blend_dissolve += 1;
                        let h = dissolve_hash(canvas_px_x, canvas_px_y, blend_param);
                        if h < src_a {
                            // source wins — normal source-over composite at full src_a
                            let out_a = src_a + dst_a * (1.0 - src_a);
                            if out_a > 0.0 {
                                let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                                let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                                let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                                canvas[dst_idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[dst_idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[dst_idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[dst_idx + 3] = (out_a * 255.0) as u8;
                            }
                        } else {
                            // backdrop wins — leave canvas unchanged
                        }
                    } else {
                        detail.blend_normal += 1;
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
                        canvas[dst_idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[dst_idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[dst_idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[dst_idx + 3] = (out_a * 255.0) as u8;
                    }
                }
                sections.split(diagnose, &mut detail.blend_ns);
            }
        }
        detail.loop_us += loop_t0.elapsed().as_micros() as u64;

        if is_representative {
            let checksum_after = Some(pixel_checksum(canvas));
            debug!(
                "[GEOMETRY] frame={} clip={} src={}x{} out={}x{} org=({:.1},{:.1}) pos=({:.1},{:.1}) scale=({:.3},{:.3}) anchor=({:.3},{:.3}) rot={:.1} crop=({:.2},{:.2},{:.2},{:.2}) flip=({},{}) opacity={:.2} checksum_before={:?} checksum_after={:?} changed={}",
                frame_idx, clip.clip_id, src_w, src_h, out_w as u32, out_h as u32, org_x, org_y,
                t.x, t.y, t.scale_x, t.scale_y, t.anchor_x, t.anchor_y,
                t.rotate, crop_left, crop_top, crop_right, crop_bottom,
                t.flip_x, t.flip_y, opacity,
                checksum_before, checksum_after, checksum_before != checksum_after
            );
        }
        Ok(())
    }

    /// Non-blocking stream positioning for one transition side (see the
    /// dual-side warm in `render_transition_clip`). No-op for clips without
    /// media, non-video clips, unknown sources, and providers without a peek
    /// leg — the authoritative fetch below owns all failure accounting.
    pub(crate) fn warm_transition_side(
        providers: &HashMap<String, Arc<dyn FrameProvider>>,
        clip: &EvaluatedClip,
    ) {
        if !matches!(clip.clip_type, ClipType::Video | ClipType::Image) {
            return;
        }
        let Some(media) = clip.media.as_ref() else {
            return;
        };
        if let Some(provider) = providers.get(&media.src) {
            // Non-blocking by trait contract (spawn-if-uncovered, never
            // wait); any returned frame is intentionally dropped.
            let _ = provider.try_get_frame(media.local_time_ms);
        }
    }

    pub(crate) fn render_transition_clip(
        &self,
        canvas: &mut [u8],
        outgoing: &EvaluatedClip,
        incoming: Option<&EvaluatedClip>,
        providers: &HashMap<String, Arc<dyn FrameProvider>>,
        frame_idx: u64,
        is_representative: bool,
        timings: &mut RasterStageTimings,
    ) -> Result<()> {
        let progress = outgoing.transition_progress;
        let kind = outgoing.transition_kind.as_ref().unwrap();
        let params = &outgoing.transition_params;

        // Transition dual-side warm (transition-stall fix): the outgoing
        // tail and the incoming head are fetched SEQUENTIALLY below on the
        // render-critical path, and the second side's stream is typically
        // cold — first touched at the overlap — so its spawn+wait lands
        // inside the frame budget serially after the first side's fetch.
        // Position both streams NOW via the non-blocking peek (spawn if
        // uncovered, never wait): the blocking fetches below then find live
        // covering streams. The frames themselves are still fetched below;
        // this only removes the cold-stream penalty from the critical path.
        Self::warm_transition_side(providers, outgoing);
        if let Some(incoming) = incoming {
            Self::warm_transition_side(providers, incoming);
        }

        // Render outgoing clip into a temp buffer (full canvas size)
        if self.is_cancelled() {
            return self.cancelled();
        }
        let mut buf_a = vec![0u8; rgba8_len(self.width, self.height)?];
        self.render_clip_to_buffer(
            &mut buf_a,
            outgoing,
            providers,
            frame_idx,
            is_representative,
            timings,
        )?;

        // Render incoming clip into a temp buffer (or blank if no incoming)
        let mut buf_b = vec![0u8; rgba8_len(self.width, self.height)?];
        if let Some(incoming) = incoming {
            self.render_clip_to_buffer(
                &mut buf_b,
                incoming,
                providers,
                frame_idx,
                is_representative,
                timings,
            )?;
        } else {
            // Edge placement (IN / OUT): the second side is OPAQUE BLACK,
            // mirroring the preview's WebGL compositor -- never transparent.
            for px in buf_b.chunks_exact_mut(4) {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
                px[3] = 255;
            }
        }

        // Edge IN: the clip is the INCOMING side (black -> clip). Swap so
        // input_a = black, input_b = clip before the shader runs.
        if outgoing.transition_is_incoming {
            std::mem::swap(&mut buf_a, &mut buf_b);
        }

        // Apply the transition effect to produce the composited result.
        // Kinds needing buffer-wide sampling (whip/cross-zoom/
        // band-slide) render via the frame-level port; the rest per-pixel.
        if self.is_cancelled() {
            return self.cancelled();
        }
        let w = self.width as usize;
        let h = self.height as usize;
        if is_frame_level_transition(kind) {
            if !apply_transition_frame(kind, progress, params, &buf_a, &buf_b, canvas, w, h) {
                // Unreachable (is_frame_level_transition gates the same set),
                // but keep the never-fail contract: per-pixel fallback.
                for y in 0..h {
                    for x in 0..w {
                        let idx = ((y * w + x) * 4) as usize;
                        let (r, g, b, a) = apply_transition_pixel(
                            kind,
                            progress,
                            params,
                            buf_a[idx],
                            buf_a[idx + 1],
                            buf_a[idx + 2],
                            buf_a[idx + 3],
                            buf_b[idx],
                            buf_b[idx + 1],
                            buf_b[idx + 2],
                            buf_b[idx + 3],
                            x,
                            y,
                            w,
                            h,
                        );
                        canvas[idx] = r;
                        canvas[idx + 1] = g;
                        canvas[idx + 2] = b;
                        canvas[idx + 3] = a;
                    }
                }
            }
        } else {
            for y in 0..h {
                for x in 0..w {
                    let idx = ((y * w + x) * 4) as usize;
                    if idx + 3 >= buf_a.len() || idx + 3 >= buf_b.len() || idx + 3 >= canvas.len() {
                        continue;
                    }
                    let (r, g, b, a) = apply_transition_pixel(
                        kind,
                        progress,
                        params,
                        buf_a[idx],
                        buf_a[idx + 1],
                        buf_a[idx + 2],
                        buf_a[idx + 3],
                        buf_b[idx],
                        buf_b[idx + 1],
                        buf_b[idx + 2],
                        buf_b[idx + 3],
                        x,
                        y,
                        w,
                        h,
                    );
                    canvas[idx] = r;
                    canvas[idx + 1] = g;
                    canvas[idx + 2] = b;
                    canvas[idx + 3] = a;
                }
            }
        }

        if is_representative {
            debug!(
                "[TRANSITION_CPU] frame={} kind={} progress={:.2} outgoing={} incoming={}",
                frame_idx,
                kind,
                progress,
                outgoing.clip_id,
                incoming.map(|c| c.clip_id.as_str()).unwrap_or("none"),
            );
        }

        Ok(())
    }

    /// Render a single clip into an isolated buffer (used by transitions).
    pub(crate) fn render_clip_to_buffer(
        &self,
        buffer: &mut [u8],
        clip: &EvaluatedClip,
        providers: &HashMap<String, Arc<dyn FrameProvider>>,
        frame_idx: u64,
        is_representative: bool,
        timings: &mut RasterStageTimings,
    ) -> Result<()> {
        match clip.clip_type {
            ClipType::Video | ClipType::Image => {
                self.render_media_clip(
                    buffer,
                    clip,
                    providers,
                    frame_idx,
                    is_representative,
                    timings,
                )?;
            }
            ClipType::ColorMatte => {
                self.render_colormatte(buffer, clip, frame_idx, is_representative)?;
            }
            ClipType::Shape => {
                self.render_shape(buffer, clip, frame_idx, is_representative)?;
            }
            ClipType::Text | ClipType::Caption => {
                self.render_text_clip(buffer, clip, frame_idx, is_representative);
            }
            _ => {}
        }
        Ok(())
    }
}
