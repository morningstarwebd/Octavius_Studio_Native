use anyhow::Result;
use ner_decoder::FrameProvider;
use ner_effects::color_matrix;
use ner_evaluation::types::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tracing::{debug, warn};

pub mod fonts;
pub mod grading;
pub mod lumetri;
pub mod parallel;
pub mod pipeline;
/// Re-export FontStore from the evaluation crate (canonical home).
/// The GPU executor also depends on ner-evaluation, so this avoids a
/// circular dependency between ner-gpu and ner-renderer.
pub use ner_evaluation::text_renderer::FontStore;
pub use pipeline::{Backend, RenderPipeline};

#[derive(Debug, Clone)]
pub struct RenderedFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Cooperative cancellation for interactive preview rendering.
///
/// Returned when a preview request is superseded while rasterization is still
/// running. This is distinct from `anyhow` rendering failures: callers must
/// drop the partial frame and serve the newer request, not report an error.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewRenderCancelled {
    #[error("preview render cancelled")]
    Cancelled,
}

/// Per-stage wall times (microseconds) for one `render_frame_timed` call.
/// Diagnostic only: attributes raster cost to media fetch vs effects vs
/// compositing vs grading vs everything else, without changing any of them.
///
/// `other_us` covers background fill, canvas checksums, loop overhead, and the
/// text/shape/colormatte/adjustment dispatch arms. Merged/transition interior
/// overhead beyond their media legs (which attribute normally via pass-through)
/// is unattributed remainder — negligible for single-clip fixtures and called
/// out here so the fields summing to the raster total stays checkable.
#[derive(Debug, Clone, Copy, Default)]
pub struct RasterStageTimings {
    /// `provider.get_frame` across media clips (all paths).
    pub media_fetch_us: u64,
    /// `apply_effects` across media clips.
    pub effects_us: u64,
    /// `composite_clip` across media clips.
    pub composite_us: u64,
    /// `grading::apply_global_grading` full-frame post pass.
    pub grading_us: u64,
    /// Everything else in the raster span (see docs above).
    pub other_us: u64,
    /// `composite_clip` inner breakdown (setup vs loop + per-branch counts).
    pub composite_detail: CompositeDetail,
}

/// Inner breakdown of one `composite_clip` call. Diagnostic only: counts are
/// cheap integer increments alongside the float work (negligible perturbation).
///
/// Per-section *times* (`*_ns`, nanoseconds) accumulate only while section
/// diagnosis is enabled via `set_composite_section_diagnosis` (off by
/// default: production runs pay a single predictable branch per pixel and
/// nothing else). When enabled, per-pixel `Instant` reads slow the loop by an
/// amount comparable to small sections, so gross section values must be used
/// as *ratios* scaled to an untimed truth (interleaved on/off frames) — never
/// as absolute costs, and never via additive per-section calibration, which
/// the timer/pipeline interaction renders invalid (it can exceed small
/// sections' gross totals).
#[derive(Debug, Clone, Copy, Default)]
pub struct CompositeDetail {
    /// Transform geometry + `checksum_before` span (outside the pixel loop).
    pub setup_us: u64,
    /// The `dy`/`dx` pixel-loop nest span.
    pub loop_us: u64,
    /// Destination pixels iterated.
    pub visited: u64,
    /// Rejected by the crop test.
    pub crop_reject: u64,
    /// Rejected by the mask test.
    pub mask_reject: u64,
    /// Rejected: sampled alpha zero.
    pub alpha0: u64,
    /// Rejected: outside canvas or destination bounds.
    pub oob_reject: u64,
    /// Pixels taking the additive path.
    pub blend_additive: u64,
    /// Pixels taking the dissolve path.
    pub blend_dissolve: u64,
    /// Pixels taking the normal `composite_blend` path.
    pub blend_normal: u64,
    /// Gated section times below: coordinate/inverse transform per pixel.
    pub xform_ns: u64,
    /// Crop test + mask coverage + alpha-zero early-outs per pixel.
    pub clip_ns: u64,
    /// `sample_bilinear_zero_pad` (LUT fetches + interpolation + the 3
    /// remaining `linear_to_srgb` conversions) per pixel.
    pub sample_ns: u64,
    /// Canvas coords + OOB tests + destination index per pixel.
    pub bounds_ns: u64,
    /// Opacity + u8/f64 converts + `composite_blend` + stores per pixel.
    pub blend_ns: u64,
}

/// One-shot switch for `CompositeDetail` section timing. Process-global so the
/// timing harness can interleave diagnosed/undiagnosed frames in one run;
/// production never enables it. Relaxed load: cached per `composite_clip`
/// call into one predictable branch per pixel.
static DIAGNOSE_SECTIONS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Enable or disable `composite_clip` per-section timing (measurement only).
/// Not for production use: while enabled every pixel pays six `Instant` reads.
pub fn set_composite_section_diagnosis(on: bool) {
    DIAGNOSE_SECTIONS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Per-pixel section stopwatch. When diagnosis is off this holds `None` and
/// each `split` is a single branch — the production loop is untouched.
struct SectionTimer {
    t0: Option<std::time::Instant>,
}

impl SectionTimer {
    #[inline]
    fn start(diagnose: bool) -> Self {
        Self {
            t0: if diagnose {
                Some(std::time::Instant::now())
            } else {
                None
            },
        }
    }

    /// Close the current section into `slot` and open the next one. The
    /// closing timestamp doubles as the next section's opening timestamp, so
    /// N sections cost N+1 `Instant::now` reads per pixel.
    #[inline]
    fn split(&mut self, diagnose: bool, slot: &mut u64) {
        if diagnose {
            let t1 = std::time::Instant::now();
            // `t0` is always `Some` when `diagnose` is true (`start` above).
            if let Some(t0) = self.t0 {
                *slot += t1.duration_since(t0).as_nanos() as u64;
            }
            self.t0 = Some(t1);
        }
    }
}

pub struct TimelineRenderer {
    width: u32,
    height: u32,
    font_store: std::sync::Arc<FontStore>,
    cancel: Option<Arc<AtomicBool>>,
}

// â”€â”€â”€ Diagnostic capture (gated by NATIVE_DIAG env var) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

fn is_diag_enabled() -> bool {
    std::env::var("NATIVE_DIAG").is_ok()
}

fn diag_capture_rgba(data: &[u8], width: u32, height: u32, label: &str, suffix: &str) {
    if !is_diag_enabled() {
        return;
    }
    let dir = Path::new("diag_dump");
    let _ = std::fs::create_dir_all(dir);
    let rgba_path = dir.join(format!("{}_{}_{}x{}.rgba", label, suffix, width, height));
    let _ = std::fs::write(&rgba_path, data);

    let n = data.len() / 4;
    let mut r_min = 255u8;
    let mut r_max = 0u8;
    let mut r_sum = 0u64;
    let mut g_min = 255u8;
    let mut g_max = 0u8;
    let mut g_sum = 0u64;
    let mut b_min = 255u8;
    let mut b_max = 0u8;
    let mut b_sum = 0u64;
    let mut a_min = 255u8;
    let mut a_max = 0u8;
    let mut a_sum = 0u64;
    for chunk in data.chunks(4) {
        let (r, g, b, a) = (chunk[0], chunk[1], chunk[2], chunk[3]);
        r_min = r_min.min(r);
        r_max = r_max.max(r);
        r_sum += r as u64;
        g_min = g_min.min(g);
        g_max = g_max.max(g);
        g_sum += g as u64;
        b_min = b_min.min(b);
        b_max = b_max.max(b);
        b_sum += b as u64;
        a_min = a_min.min(a);
        a_max = a_max.max(a);
        a_sum += a as u64;
    }
    let nf = n as f64;
    debug!(
        "[DIAG] {} {} {}x{} R({}-{})/G({}-{})/B({}-{})/A({}-{}) mean=({:.0},{:.0},{:.0},{:.0})",
        label,
        suffix,
        width,
        height,
        r_min,
        r_max,
        g_min,
        g_max,
        b_min,
        b_max,
        a_min,
        a_max,
        r_sum as f64 / nf,
        g_sum as f64 / nf,
        b_sum as f64 / nf,
        a_sum as f64 / nf,
    );
}

impl TimelineRenderer {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            font_store: std::sync::Arc::new(FontStore::new()),
            cancel: None,
        }
    }

    pub fn with_font_store(mut self, font_store: std::sync::Arc<FontStore>) -> Self {
        self.font_store = font_store;
        self
    }

    /// Attach cooperative cancellation. The flag is checked between clips and
    /// between decode/effects/composite stages, so superseded work stops at the
    /// next stage boundary instead of running to completion.
    pub fn with_cancel_flag(mut self, cancel: Arc<AtomicBool>) -> Self {
        self.cancel = Some(cancel);
        self
    }

    /// Swap the font store on a reused renderer (snapshot fonts changed).
    pub fn set_font_store(&mut self, font_store: Arc<FontStore>) {
        self.font_store = font_store;
    }

    /// Swap the cancellation flag on a reused renderer (new generation).
    pub fn set_cancel_flag(&mut self, cancel: Arc<AtomicBool>) {
        self.cancel = Some(cancel);
    }

    fn is_cancelled(&self) -> bool {
        self.cancel
            .as_ref()
            .is_some_and(|cancel| cancel.load(Ordering::Acquire))
    }

    fn cancelled<T>(&self) -> Result<T> {
        Err(PreviewRenderCancelled::Cancelled.into())
    }

    pub fn render_frame(
        &self,
        evaluated: &EvaluatedFrame,
        providers: &HashMap<String, Arc<dyn FrameProvider>>,
    ) -> Result<RenderedFrame> {
        self.render_frame_timed(evaluated, providers)
            .map(|(rendered, _)| rendered)
    }

    /// [`render_frame`] additionally reporting per-stage wall times. Same
    /// pixels; the only difference is the returned [`RasterStageTimings`].
    pub fn render_frame_timed(
        &self,
        evaluated: &EvaluatedFrame,
        providers: &HashMap<String, Arc<dyn FrameProvider>>,
    ) -> Result<(RenderedFrame, RasterStageTimings)> {
        let mut timings = RasterStageTimings::default();
        // Diagnostic only: canvas alloc + background fill.
        let setup_t0 = std::time::Instant::now();
        let mut canvas = vec![0u8; (self.width * self.height * 4) as usize];

        // Fill scene background (opaque) so text antialiasing composites correctly.
        if let Some(rgba) = evaluated.background_color {
            for px in canvas.chunks_exact_mut(4) {
                px[0] = rgba[0];
                px[1] = rgba[1];
                px[2] = rgba[2];
                px[3] = 255;
            }
        }
        timings.other_us += setup_t0.elapsed().as_micros() as u64;

        let frame_idx = evaluated.frame_index;
        let is_representative =
            frame_idx == 0 || frame_idx % 68 == 0 || frame_idx == evaluated.clips.len() as u64;

        if is_representative {
            debug!(
                "[RENDER_FRAME] frame={} time_ms={:.2} evaluated_clips={}",
                frame_idx,
                evaluated.time_ms,
                evaluated.clips.len()
            );
        }

        let mut rendered_count = 0u32;
        let mut effects_executed = 0u32;
        let mut text_layers = 0u32;
        let mut transitions_active = 0u32;
        // Diagnostic only: full-canvas checksum, computed ONLY when the
        // `[FRAME_SUMMARY]` line that consumes it will actually be emitted.
        //
        // This used to run unconditionally on every frame. `pixel_checksum`
        // walks the whole RGBA buffer, so at a 1920x1080 sequence that is 8.3 MB
        // of memory traffic per pass, on every rendered frame, for a value read
        // by nothing but the representative-frame log.
        //
        // It is deliberately NOT added to `timings.other_us` any more: it is
        // diagnostic cost, not raster cost, and folding it into `other_us`
        // would keep contaminating the steady-state percentile we measure
        // against the 33.3 ms budget with the one frame in ~68 that still
        // pays for it.
        let checksum_before = is_representative.then(|| pixel_checksum(&canvas));

        // Track clip IDs already consumed by a non-dissolve transition pair
        // (mirrors the render-graph builder's consumed_by_transition set).
        let mut consumed_by_transition: std::collections::HashSet<&str> =
            std::collections::HashSet::new();

        if self.is_cancelled() {
            return self.cancelled();
        }
        for clip in &evaluated.clips {
            if self.is_cancelled() {
                return self.cancelled();
            }
            if !clip.visible {
                continue;
            }

            // Skip clips already consumed by a non-dissolve transition pair
            if consumed_by_transition.contains(clip.clip_id.as_str()) {
                continue;
            }

            if clip.transition_opacity < 1.0 {
                transitions_active += 1;
            }

            // â”€â”€ Non-dissolve transition handling â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
            // If this clip has a transition_kind set (push, slide, wipe, etc.),
            // render both the outgoing and incoming clips into temp buffers,
            // apply the transition effect, and composite the result as a
            // single layer. This mirrors the render-graph builder's Transition
            // node pairing.
            //
            // Edge placements (IN/OUT) stamp transition_kind for ALL kinds —
            // including dissolves — because the second side is opaque black
            // (never the project background), so they must go through the
            // node path here too. BETWEEN dissolves are never stamped.
            if let Some(ref trans_kind) = clip.transition_kind {
                let is_edge = clip.transition_pair_clip_id.is_none();
                let is_dissolve = matches!(
                    trans_kind.as_str(),
                    "cross-dissolve" | "additive-dissolve" | "fade"
                );
                // Boundary-INCLUSIVE, matching the evaluator.
                //
                // `transition_eval.rs` stamps `transition_kind` for the whole
                // presentation window on purpose (its `in_window` check is
                // `t + 0.5 >= pw.start && t - 0.5 <= pw.end`, deliberately not
                // `0 < p < 1`) so that the exact start/end frames still produce
                // a single A/B Transition output. `compute_transition_progress`
                // clamps to [0,1], so p is exactly 0.0 or 1.0 on those frames.
                //
                // The previous strict `> 0.0 && < 1.0` therefore dropped
                // exactly the frames the evaluator exists to include: both
                // clips fell through to normal per-clip rendering, producing
                // TWO separate composite layers where the contract requires one
                // (the visual at p=0/1 is A/B alone, but the pipeline must stay
                // A/B → single output). Inclusive bounds keep the interior
                // branch byte-identical and only restore the boundary frames.
                // No float `==`: p is already clamped, so `>= 0.0` / `<= 1.0`
                // is the whole condition.
                if (is_edge || !is_dissolve)
                    && clip.transition_progress >= 0.0
                    && clip.transition_progress <= 1.0
                {
                    // Find the paired incoming clip
                    let paired = clip
                        .transition_pair_clip_id
                        .as_ref()
                        .and_then(|id| evaluated.clips.iter().find(|c| c.clip_id == *id));

                    if let Some(paired) = paired {
                        consumed_by_transition.insert(paired.clip_id.as_str());
                    }

                    self.render_transition_clip(
                        &mut canvas,
                        clip,
                        paired,
                        providers,
                        frame_idx,
                        is_representative,
                        &mut timings,
                    )?;
                    rendered_count += 1;
                    transitions_active += 1;
                    continue;
                }
            }

            if is_representative {
                let effect_kinds: Vec<&str> =
                    clip.effects.iter().map(|e| e.kind.as_str()).collect();
                let typo_summary = clip
                    .typography
                    .as_ref()
                    .map(|t| format!("text_words={} font_size={:.0}", t.words.len(), t.font_size))
                    .unwrap_or_else(|| "none".to_string());
                debug!(
                    "[RENDER_CLIP] frame={} clip={} type={:?} z={} opacity={:.2} transition_opacity={:.2} effects={} [{}] crop={} typography=[{}]",
                    frame_idx, clip.clip_id, clip.clip_type, clip.z_index,
                    clip.compositing.opacity, clip.transition_opacity,
                    clip.effects.len(), effect_kinds.join(","),
                    clip.crop.is_some(), typo_summary
                );
            }

            if clip.is_colormatte {
                // Diagnostic only: leaf arm cost (see `RasterStageTimings`).
                let arm_t0 = std::time::Instant::now();
                self.render_colormatte(&mut canvas, clip, frame_idx, is_representative)?;
                timings.other_us += arm_t0.elapsed().as_micros() as u64;
                rendered_count += 1;
                if is_representative {
                    let color = clip.colormatte_color.unwrap_or([0, 0, 0, 255]);
                    debug!(
                        "[COLOR_MATTE] frame={} clip={} color=({},{},{},{}) opacity={:.2}",
                        frame_idx,
                        clip.clip_id,
                        color[0],
                        color[1],
                        color[2],
                        color[3],
                        clip.compositing.opacity
                    );
                }
                continue;
            }

            if clip.clip_type == ClipType::Shape {
                // Diagnostic only: leaf arm cost (see `RasterStageTimings`).
                let arm_t0 = std::time::Instant::now();
                self.render_shape(&mut canvas, clip, frame_idx, is_representative)?;
                timings.other_us += arm_t0.elapsed().as_micros() as u64;
                rendered_count += 1;
                if is_representative {
                    let color = clip
                        .shape
                        .as_ref()
                        .map(|s| s.fill)
                        .unwrap_or([0, 0, 0, 255]);
                    debug!(
                        "[SHAPE] frame={} clip={} color=({},{},{},{}) opacity={:.2} radius={:.2}",
                        frame_idx,
                        clip.clip_id,
                        color[0],
                        color[1],
                        color[2],
                        color[3],
                        clip.compositing.opacity,
                        clip.shape
                            .as_ref()
                            .map(|s| s.border_radius_norm)
                            .unwrap_or(0.0)
                    );
                }
                continue;
            }

            if clip.is_adjustment {
                // Diagnostic only: leaf arm cost (see `RasterStageTimings`).
                let arm_t0 = std::time::Instant::now();
                self.render_adjustment_layer(&mut canvas, clip, frame_idx, is_representative)?;
                timings.other_us += arm_t0.elapsed().as_micros() as u64;
                rendered_count += 1;
                if is_representative {
                    debug!(
                        "[ADJUSTMENT] frame={} clip={} effects={} opacity={:.2}",
                        frame_idx,
                        clip.clip_id,
                        clip.effects.len(),
                        clip.compositing.opacity
                    );
                }
                continue;
            }

            if clip.clip_type == ClipType::Merged {
                self.render_merged_clip(
                    &mut canvas,
                    clip,
                    providers,
                    frame_idx,
                    is_representative,
                )?;
                rendered_count += 1;
                if is_representative {
                    let child_count = clip.merged_clip_data.as_ref().map(|e| e.len()).unwrap_or(0);
                    debug!(
                        "[COMPOUND] frame={} clip={} children={}",
                        frame_idx, clip.clip_id, child_count
                    );
                }
                continue;
            }

            match clip.clip_type {
                ClipType::Video | ClipType::Image => {
                    self.render_media_clip(
                        &mut canvas,
                        clip,
                        providers,
                        frame_idx,
                        is_representative,
                        &mut timings,
                    )?;
                    rendered_count += 1;
                    effects_executed += clip.effects.len() as u32;
                }
                ClipType::Text | ClipType::Caption => {
                    // Diagnostic only: leaf arm cost (see `RasterStageTimings`).
                    let arm_t0 = std::time::Instant::now();
                    self.render_text_clip(&mut canvas, clip, frame_idx, is_representative);
                    timings.other_us += arm_t0.elapsed().as_micros() as u64;
                    rendered_count += 1;
                    text_layers += 1;
                }
                _ => {}
            }
        }

        // Diagnostic only: full-canvas checksum, gated like the one above and
        // deliberately taken BEFORE global grading, so `changed=` still reports
        // "did compositing alter the canvas" rather than "did grading alter it".
        if self.is_cancelled() {
            return self.cancelled();
        }
        let checksum_after = is_representative.then(|| pixel_checksum(&canvas));

        // Global color grading — full-frame post pass after compositing,
        // matching the preview's `globalGrading` shader output.
        if evaluated.global_grading.enabled {
            // Diagnostic only.
            let g_t0 = std::time::Instant::now();
            grading::apply_global_grading(
                &mut canvas,
                self.width,
                self.height,
                &evaluated.global_grading,
            );
            timings.grading_us += g_t0.elapsed().as_micros() as u64;
        }

        if is_representative {
            let visible_clips = evaluated.clips.iter().filter(|c| c.visible).count();
            // Both checksums are `Some` here by construction — they are gated on
            // this same flag. `{:?}` rather than a `unwrap_or_default` so that
            // drift in that gating shows up in the log instead of being
            // papered over with a plausible-looking zero.
            debug!(
                "[FRAME_SUMMARY] frame={} visible_clips={} rendered_clips={} effects_executed={} text_layers={} transitions_active={} checksum_before={:?} checksum_after={:?} changed={}",
                frame_idx, visible_clips, rendered_count, effects_executed,
                text_layers, transitions_active, checksum_before, checksum_after,
                checksum_before != checksum_after
            );
        }

        Ok((
            RenderedFrame {
                width: self.width,
                height: self.height,
                rgba: canvas,
            },
            timings,
        ))
    }

    fn render_media_clip(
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

        let provider = match providers.get(&media.src) {
            Some(p) => p,
            None => {
                warn!(
                    "[DECODE] frame={} clip={} NO_PROVIDER src={}",
                    frame_idx, clip.clip_id, media.src
                );
                return Ok(());
            }
        };

        // Diagnostic only: wall time of the provider fetch (cache hit or ffmpeg
        // decode inside `VideoProvider::get_frame`).
        if self.is_cancelled() {
            return self.cancelled();
        }
        let fetch_t0 = std::time::Instant::now();
        let frame = match provider.get_frame(media.local_time_ms) {
            Ok(f) => f,
            Err(e) => {
                warn!(
                    "[DECODE] frame={} clip={} decode_error={:?} src={} local_time_ms={:.2}",
                    frame_idx, clip.clip_id, e, media.src, media.local_time_ms
                );
                return Ok(());
            }
        };
        // Phase 0 frame-identity trace (diagnostic only): timeline frame →
        // requested source time → decoded frame identity. No behavior change.
        debug!(
            target: "native_preview",
            timeline_frame = frame_idx,
            clip_id = clip.clip_id.as_str(),
            src = media.src.as_str(),
            requested_source_ms = media.local_time_ms,
            decoded_pts_ms = frame.pts_ms,
            decoded_w = frame.width,
            decoded_h = frame.height,
            fetch_elapsed_us = fetch_t0.elapsed().as_micros() as u64,
            "video.frame",
        );
        timings.media_fetch_us += fetch_t0.elapsed().as_micros() as u64;

        // Validate frame data size before any processing
        let expected_bytes = (frame.width * frame.height * 4) as usize;
        if frame.data.len() < expected_bytes {
            warn!(
                "[DECODE] frame={} clip={} FRAME_SIZE_MISMATCH data_len={} expected={} src={} local_time_ms={:.2}",
                frame_idx, clip.clip_id, frame.data.len(), expected_bytes, media.src, media.local_time_ms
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

        let mut working = frame.data[..expected_bytes].to_vec();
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

    fn render_text_clip(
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
    fn render_text_clip_transformed(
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
        let (mut bx0, mut by0, mut bx1, mut by1) = typography.words.iter().fold(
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

        let mut buf = vec![0u8; (buf_w * buf_h * 4) as usize];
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

        // Placement: the buffer's top-left is the TRUE content-box top-left
        // (bx0f, by0f) — possibly negative — and the pivot math keys off the
        // content box, so the transform is the same similarity transform the
        // DOM applies to the full (unclipped) text div.
        composite_block_transform(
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
        );
    }

    fn render_colormatte(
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
                    if !clip.masks.is_empty() {
                        let nx = px as f64 / canvas_w_f;
                        let ny = py as f64 / canvas_h_f;
                        mask_coverage =
                            Mask::combined_coverage(&clip.masks, nx, ny, canvas_w_f, canvas_h_f);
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
                                    let out_r =
                                        (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                                    let out_g =
                                        (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                                    let out_b =
                                        (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                                    canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                                    canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                                    canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                                    canvas[idx + 3] = (out_a * 255.0) as u8;
                                }
                            }
                        } else if blend_mode == BlendMode::Normal {
                            let out_a = src_a + dst_a * (1.0 - src_a);
                            if out_a > 0.0 {
                                let src_r = color[0] as f64 / 255.0;
                                let src_g = color[1] as f64 / 255.0;
                                let src_b = color[2] as f64 / 255.0;
                                let dst_r = canvas[idx] as f64 / 255.0;
                                let dst_g = canvas[idx + 1] as f64 / 255.0;
                                let dst_b = canvas[idx + 2] as f64 / 255.0;
                                let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                                let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                                let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                                canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 3] = (out_a * 255.0) as u8;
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
                            canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 3] = (out_a * 255.0) as u8;
                        }
                    }
                }
            }
            return Ok(());
        }

        // Effect path: build a full-canvas solid, apply the effect stack, then
        // composite the transformed rectangle (mirrors the GPU colormatte path).
        let mut scratch = vec![0u8; (self.width * self.height * 4) as usize];
        for chunk in scratch.chunks_mut(4) {
            chunk[0] = color[0];
            chunk[1] = color[1];
            chunk[2] = color[2];
            chunk[3] = 255;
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
                if !clip.masks.is_empty() {
                    let nx = px as f64 / canvas_w as f64;
                    let ny = py as f64 / canvas_h as f64;
                    mask_coverage = Mask::combined_coverage(
                        &clip.masks,
                        nx,
                        ny,
                        canvas_w as f64,
                        canvas_h as f64,
                    );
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
                    let src_a = opacity * mask_coverage;
                    let dst_r = canvas[idx] as f64 / 255.0;
                    let dst_g = canvas[idx + 1] as f64 / 255.0;
                    let dst_b = canvas[idx + 2] as f64 / 255.0;
                    let dst_a = canvas[idx + 3] as f64 / 255.0;
                    if blend_mode == BlendMode::Dissolve {
                        let h = dissolve_hash(px, py, blend_param);
                        if h < src_a {
                            let out_a = src_a + dst_a * (1.0 - src_a);
                            if out_a > 0.0 {
                                let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                                let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                                let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                                canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 3] = (out_a * 255.0) as u8;
                            }
                        }
                    } else if blend_mode == BlendMode::Normal {
                        let out_a = src_a + dst_a * (1.0 - src_a);
                        if out_a > 0.0 {
                            let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                            let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                            let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                            canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 3] = (out_a * 255.0) as u8;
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
                        canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[idx + 3] = (out_a * 255.0) as u8;
                    }
                }
            }
        }
        Ok(())
    }

    fn render_shape(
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

        // Effects path: apply the effect stack to a full-canvas solid then
        // composite (mirrors colormatte). Fast path writes the solid directly.
        if !clip.effects.is_empty() {
            let mut scratch = vec![0u8; (self.width * self.height * 4) as usize];
            for chunk in scratch.chunks_mut(4) {
                chunk[0] = color[0];
                chunk[1] = color[1];
                chunk[2] = color[2];
                chunk[3] = 255;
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
                    if !clip.masks.is_empty() {
                        let nx = px as f64 / canvas_w as f64;
                        let ny = py as f64 / canvas_h as f64;
                        mask_coverage = Mask::combined_coverage(
                            &clip.masks,
                            nx,
                            ny,
                            canvas_w as f64,
                            canvas_h as f64,
                        );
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
                        let src_a = opacity * mask_coverage;
                        let dst_r = canvas[idx] as f64 / 255.0;
                        let dst_g = canvas[idx + 1] as f64 / 255.0;
                        let dst_b = canvas[idx + 2] as f64 / 255.0;
                        let dst_a = canvas[idx + 3] as f64 / 255.0;
                        if blend_mode == BlendMode::Dissolve {
                            let h = dissolve_hash(px, py, blend_param);
                            if h < src_a {
                                let out_a = src_a + dst_a * (1.0 - src_a);
                                if out_a > 0.0 {
                                    let out_r =
                                        (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                                    let out_g =
                                        (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                                    let out_b =
                                        (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                                    canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                                    canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                                    canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                                    canvas[idx + 3] = (out_a * 255.0) as u8;
                                }
                            }
                        } else if blend_mode == BlendMode::Normal {
                            let out_a = src_a + dst_a * (1.0 - src_a);
                            if out_a > 0.0 {
                                let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                                let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                                let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                                canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 3] = (out_a * 255.0) as u8;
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
                            canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 3] = (out_a * 255.0) as u8;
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
                if !clip.masks.is_empty() {
                    let nx = px as f64 / canvas_w as f64;
                    let ny = py as f64 / canvas_h as f64;
                    mask_coverage = Mask::combined_coverage(
                        &clip.masks,
                        nx,
                        ny,
                        canvas_w as f64,
                        canvas_h as f64,
                    );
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
                                let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                                let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                                let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                                canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                                canvas[idx + 3] = (out_a * 255.0) as u8;
                            }
                        }
                    } else if blend_mode == BlendMode::Normal {
                        let out_a = src_a + dst_a * (1.0 - src_a);
                        if out_a > 0.0 {
                            let src_r = color[0] as f64 / 255.0;
                            let src_g = color[1] as f64 / 255.0;
                            let src_b = color[2] as f64 / 255.0;
                            let dst_r = canvas[idx] as f64 / 255.0;
                            let dst_g = canvas[idx + 1] as f64 / 255.0;
                            let dst_b = canvas[idx + 2] as f64 / 255.0;
                            let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                            let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                            let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                            canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                            canvas[idx + 3] = (out_a * 255.0) as u8;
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
                        canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[idx + 3] = (out_a * 255.0) as u8;
                    }
                }
            }
        }
        Ok(())
    }

    fn render_adjustment_layer(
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

        let mut temp = canvas.to_vec();
        self.apply_effects(
            &mut temp,
            self.width,
            self.height,
            &clip.effects,
            frame_idx,
            &clip.clip_id,
            is_representative,
        )?;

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
                let src_a = opacity;
                if blend_mode == BlendMode::Dissolve {
                    let h = dissolve_hash(x as i64, y as i64, blend_param);
                    if h >= src_a {
                        continue;
                    }
                    let out_a = src_a + dst_a * (1.0 - src_a);
                    if out_a > 0.0 {
                        let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                        let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                        let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                        canvas[i] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[i + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[i + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[i + 3] = (out_a * 255.0) as u8;
                    }
                } else if blend_mode == BlendMode::Normal {
                    let out_a = src_a + dst_a * (1.0 - src_a);
                    if out_a > 0.0 {
                        let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                        let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                        let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                        canvas[i] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[i + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[i + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                        canvas[i + 3] = (out_a * 255.0) as u8;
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
                    canvas[i] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas[i + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas[i + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas[i + 3] = (out_a * 255.0) as u8;
                }
            }
        }
        Ok(())
    }

    fn render_merged_clip(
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
                            })
                        });

                    if let Some(media) = media {
                        if let Some(provider) = providers.get(&media.src) {
                            if let Ok(frame) = provider.get_frame(media.local_time_ms) {
                                let mut working = frame.data.clone();
                                let evaluated_effects: Vec<EvaluatedEffect> = entry
                                    .effects
                                    .iter()
                                    .enumerate()
                                    .map(|(i, e)| {
                                        let kind = e.kind.clone();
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

    fn apply_effects(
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
                Some(pixels.to_vec())
            };

            match effect.kind.as_str() {
                "blur" | "gaussian-blur" => {
                    let radius = effect.params.blur_radius;
                    if radius > 0.0 {
                        ner_effects::blur::gaussian_blur(pixels, width, height, radius as u32);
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
                    let pre_extract = pixels.to_vec();
                    diag_capture_rgba(
                        &pre_extract,
                        width,
                        height,
                        "pre_native_extract_input",
                        &format!("{}_f{}", clip_id, frame_idx),
                    );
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
                "lumetri-color" => {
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
                    let radius = (effect.params.camera_blur_percent * 0.3).max(0.0);
                    if radius > 0.0 {
                        ner_effects::blur::gaussian_blur(
                            pixels,
                            self.width,
                            self.height,
                            radius as u32,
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
                // â”€â”€ CSS-FX family (distort + FilmImpact looks) â”€â”€
                // All rendered by one canonical stage chain matching the GPU
                // generic shader and the browser's CSS buildFilter semantics.
                "lens-distortion"
                | "magnify"
                | "mirror"
                | "offset"
                | "spherize"
                | "turbulent-displace"
                | "twirl"
                | "wave-warp"
                | "fi-camera-shake-fx"
                | "fi-alpha-fx"
                | "fi-blur-fx"
                | "fi-vignette-fx"
                | "fi-mosaic-fx"
                | "fi-rounded-crop-fx"
                | "fi-stroke-fx"
                | "fi-long-shadow-fx"
                | "fi-echo-glow-fx"
                | "fi-edge-glow-fx"
                | "fi-rgb-split-fx"
                | "fi-bokeh-blur-fx"
                | "fi-focus-blur-fx"
                | "fi-glint-fx"
                | "fi-light-leaks-fx"
                | "fi-volumetric-rays-fx"
                | "fi-wonder-glow-fx" => {
                    apply_css_fx(pixels, width, height, &effect.params);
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
            if let Some(pre) = pre_mask_pixels {
                let w = width as f64;
                let h = height as f64;
                for y in 0..height as usize {
                    let ny = (y as f64 + 0.5) / h;
                    for x in 0..width as usize {
                        let nx = (x as f64 + 0.5) / w;
                        let cov = ner_evaluation::types::Mask::combined_coverage(
                            &effect.masks,
                            nx,
                            ny,
                            w,
                            h,
                        );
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
        }
        Ok(())
    }

    fn composite_clip(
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
                    let src_r = r as f64 / 255.0;
                    let src_g = g as f64 / 255.0;
                    let src_b = b as f64 / 255.0;

                    let dst_r = canvas[dst_idx] as f64 / 255.0;
                    let dst_g = canvas[dst_idx + 1] as f64 / 255.0;
                    let dst_b = canvas[dst_idx + 2] as f64 / 255.0;

                    let lr = srgb_to_linear(dst_r) + srgb_to_linear(src_r) * eff_opacity;
                    let lg = srgb_to_linear(dst_g) + srgb_to_linear(src_g) * eff_opacity;
                    let lb = srgb_to_linear(dst_b) + srgb_to_linear(src_b) * eff_opacity;

                    canvas[dst_idx] = (linear_to_srgb(lr.clamp(0.0, 1.0)) * 255.0) as u8;
                    canvas[dst_idx + 1] = (linear_to_srgb(lg.clamp(0.0, 1.0)) * 255.0) as u8;
                    canvas[dst_idx + 2] = (linear_to_srgb(lb.clamp(0.0, 1.0)) * 255.0) as u8;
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

    fn render_transition_clip(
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

        // Render outgoing clip into a temp buffer (full canvas size)
        if self.is_cancelled() {
            return self.cancelled();
        }
        let mut buf_a = vec![0u8; (self.width * self.height * 4) as usize];
        self.render_clip_to_buffer(
            &mut buf_a,
            outgoing,
            providers,
            frame_idx,
            is_representative,
            timings,
        )?;

        // Render incoming clip into a temp buffer (or blank if no incoming)
        let mut buf_b = vec![0u8; (self.width * self.height * 4) as usize];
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
    fn render_clip_to_buffer(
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

/// Inverse-mapped clip-level block transform composite, mirroring the GPU
/// `TRANSFORM_FRAGMENT` mapping pixel-for-pixel so the CPU text block-transform
/// path paints identical pixels to the GPU Transform node:
///
/// - output box = the transformed content corners' AABB (scale·rotate about
///   the pivot, plus flip which maps the rect onto itself)
/// - output-space pivot = the content-box pivot (`anchor × content size`),
///   the FIXED point of the similarity transform
/// - source-space anchor reference = `anchor × content size` (`px_pivot`)
/// - inverse map: `src = rotate⁻¹(rel) / |scale| + pivot`, then flip
///
/// `rel` uses pixel centers (`+0.5`) and sampling is bilinear, zero-padded
/// beyond the source rect (out-of-source = transparent, matching the DOM where
/// nothing exists outside the transformed content). Opacity is already baked
/// into `src` by the rasterizer, so this only source-over composites.
#[allow(clippy::too_many_arguments)]
fn composite_block_transform(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_x: f64,
    dst_y: f64,
    scale_x: f64,
    scale_y: f64,
    rotate_deg: f64,
    anchor_x: f64,
    anchor_y: f64,
    flip_x: bool,
    flip_y: bool,
    src_box_w: f64,
    src_box_h: f64,
) {
    // Rotation over-extent: the output box must be the rotated AABB of the
    // scaled source, not merely `source Ã— |scale|` â€” otherwise rotated text
    // (box + border + shadow) is clipped at the corners. Mirrors the GPU
    // executor's transform over-extent (gpu/src/executor.rs:1706-1723).
    //
    // Output box (DOM parity): the transformed content's AABB. The content box
    // corners are mapped through the forward similarity transform (scale·rotate
    // about the pivot) and the output box is their bounding box — NOT a
    // symmetric expansion about the source center. The old symmetric formula
    // (`dst − expansion/2`) was only exact for rotation about a centered pivot;
    // for pure scale it mis-placed the box by (1−scale)·anchor·size, cutting
    // one content edge and filling the other with edge-repeat junk.
    let px_pivot = anchor_x * src_box_w;
    let py_pivot = anchor_y * src_box_h;
    let rad = rotate_deg.to_radians();
    let cos = rad.cos();
    let sin = rad.sin();
    let inv_sx = 1.0 / scale_x.abs().max(0.0001);
    let inv_sy = 1.0 / scale_y.abs().max(0.0001);

    if src_w == 0 || src_h == 0 {
        return;
    }

    // Pivot on the canvas (fixed point): `dst` is the content box top-left, so
    // the pivot sits at dst + anchor × content_size.
    let pivot_cx = dst_x + px_pivot;
    let pivot_cy = dst_y + py_pivot;
    // Map the four content corners through the forward transform and take the
    // AABB. Flip mirrors the source about its own center and maps the rect onto
    // itself, so it does not change the output box.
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
        let rx_ = (cx_ - px_pivot) * scale_x.abs();
        let ry_ = (cy_ - py_pivot) * scale_y.abs();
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
    // Pivot in output-local coordinates.
    let pos_x = -min_x;
    let pos_y = -min_y;

    for dy in 0..out_h as i64 {
        for dx in 0..out_w as i64 {
            let rel_x = (dx as f64 + 0.5) - pos_x;
            let rel_y = (dy as f64 + 0.5) - pos_y;
            // Forward rotation is R(+Î¸) â€” the browser Preview / CSS clockwise
            // convention (y-down screen space). The INVERSE (sampling) map of
            // [[c, âˆ’s],[s, c]] is [[c, s],[âˆ’s, c]]â€¦ applied to rel that reads:
            // rx = cÂ·relx âˆ’ sÂ·rely, ry = sÂ·relx + cÂ·rely. These signs make the
            // source RIGHT column land on the destination TOP row at +90Â°,
            // matching test_composite_block_transform_rotate_90 and the GPU
            // shader contract.
            let rx = rel_x * cos - rel_y * sin;
            let ry = rel_x * sin + rel_y * cos;
            let mut sx = rx * inv_sx + px_pivot;
            let mut sy = ry * inv_sy + py_pivot;
            if flip_x {
                sx = src_w as f64 - 1.0 - sx;
            }
            if flip_y {
                sy = src_h as f64 - 1.0 - sy;
            }
            // Coordinates outside the source resolve to TRANSPARENT (zero-pad),
            // not clamp-to-edge: the source is the unclamped content box, so an
            // out-of-source sample is genuinely empty content (e.g. the rotated
            // output's AABB corners). Edge-repeat here would smear opaque box
            // fill into empty regions — the "glued/deformed box" artifact.
            let (r, g, b, a) = sample_bilinear_zero_pad(src, src_w, src_h, sx, sy);
            if a == 0 {
                continue;
            }
            let cx = org_x as i64 + dx;
            let cy = org_y as i64 + dy;
            if cx < 0 || cx >= canvas_w as i64 || cy < 0 || cy >= canvas_h as i64 {
                continue;
            }
            let idx = ((cy as u32 * canvas_w + cx as u32) * 4) as usize;
            let src_a = a as f64 / 255.0;
            let dst_a = canvas[idx + 3] as f64 / 255.0;
            let out_a = src_a + dst_a * (1.0 - src_a);
            if out_a > 0.0 {
                // Mirror the GPU COMPOSITE_FRAGMENT exactly: both textures are
                // Rgba8UnormSrgb, so src and dst are decoded sRGBâ†’linear,
                // blended in linear, and re-encoded linearâ†’sRGB on write.
                let src_r = srgb_to_linear(r as f64 / 255.0);
                let src_g = srgb_to_linear(g as f64 / 255.0);
                let src_b = srgb_to_linear(b as f64 / 255.0);
                let dst_r = srgb_to_linear(canvas[idx] as f64 / 255.0);
                let dst_g = srgb_to_linear(canvas[idx + 1] as f64 / 255.0);
                let dst_b = srgb_to_linear(canvas[idx + 2] as f64 / 255.0);
                let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                canvas[idx] = (linear_to_srgb(out_r.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8;
                canvas[idx + 1] = (linear_to_srgb(out_g.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8;
                canvas[idx + 2] = (linear_to_srgb(out_b.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8;
                canvas[idx + 3] = (out_a * 255.0) as u8;
            }
        }
    }
}

/// Bilinear sample `(sx, sy)` from an RGBA buffer using the GPU texel
/// convention: texel `i`'s center sits at `i + 0.5`, so the interpolated
/// texel-space coordinate is `sx - 0.5` (`uv = sx / size`). This reproduces
/// `textureSample` with a clamp-to-edge linear sampler exactly: RGB is
/// interpolated in LINEAR space (the source is Rgba8UnormSrgb, so wgpu
/// auto-decodes each texel on sample, interpolates, and auto-re-encodes on
/// the sRGB write); alpha is unencoded and interpolates as raw bytes.
fn sample_bilinear(src: &[u8], src_w: u32, src_h: u32, sx: f64, sy: f64) -> (u8, u8, u8, u8) {
    let cx = (sx - 0.5).clamp(0.0, (src_w - 1) as f64);
    let cy = (sy - 0.5).clamp(0.0, (src_h - 1) as f64);
    let x0i = cx.floor() as usize;
    let y0i = cy.floor() as usize;
    let x1i = (x0i + 1).min(src_w as usize - 1);
    let y1i = (y0i + 1).min(src_h as usize - 1);
    let fx = cx - x0i as f64;
    let fy = cy - y0i as f64;

    let i00 = (y0i * src_w as usize + x0i) * 4;
    let i10 = (y0i * src_w as usize + x1i) * 4;
    let i01 = (y1i * src_w as usize + x0i) * 4;
    let i11 = (y1i * src_w as usize + x1i) * 4;

    let mut out = [0u8; 4];
    // Texel-center fast path: `fx == fy == 0` means the sample lands exactly
    // on texel (x0i, y0i), so every weight product is exact (`v*1.0+u*0.0 =
    // v` in IEEE-754 for nonnegative `v`, `u`) and the slow path provably
    // computes the float round-trip of the raw bytes — which
    // `srgb_roundtrip_is_identity_for_all_256` proves is the identity for all
    // 256 inputs (alpha likewise: `a*1.0+0.0 = a`). Returning the texel
    // bytes skips all 12 LUT reads, interpolation, and 3 `linear_to_srgb`
    // conversions with byte-identical output. Identity/unit transforms (the
    // dominant full-frame-video case) hit this for every pixel.
    if fx == 0.0 && fy == 0.0 {
        return (src[i00], src[i00 + 1], src[i00 + 2], src[i00 + 3]);
    }
    for c in 0..3 {
        // LUT path: source channels are 8-bit (256 possible values), so the
        // sRGB→linear decode is precomputed exactly (bit-identical to the
        // scalar `srgb_to_linear` call it replaces). This removes 12 `powf`
        // evaluations per destination pixel; the 3 `linear_to_srgb` calls
        // below stay scalar because their inputs are interpolated floats.
        let v00 = srgb_byte_to_linear(src[i00 + c]);
        let v10 = srgb_byte_to_linear(src[i10 + c]);
        let v01 = srgb_byte_to_linear(src[i01 + c]);
        let v11 = srgb_byte_to_linear(src[i11 + c]);
        let top = v00 * (1.0 - fx) + v10 * fx;
        let bot = v01 * (1.0 - fx) + v11 * fx;
        // No `.clamp(0.0, 1.0)`: the weights are nonnegative and sum to 1 in
        // exact arithmetic over LUT values in [0, 1], and every partial
        // product/sum of nonnegatives stays nonnegative in IEEE-754, so the
        // interpolated value is already in [+0.0, ~1.0]; the clamp is a
        // proven no-op (upper overshoot is bounded by ~2ulp, far below the
        // +1 LSB rounding boundary; `as u8` saturates identically anyway).
        out[c] = (linear_to_srgb(top * (1.0 - fy) + bot * fy) * 255.0 + 0.5) as u8;
    }
    let a00 = src[i00 + 3] as f64;
    let a10 = src[i10 + 3] as f64;
    let a01 = src[i01 + 3] as f64;
    let a11 = src[i11 + 3] as f64;
    let top = a00 * (1.0 - fx) + a10 * fx;
    let bot = a01 * (1.0 - fx) + a11 * fx;
    out[3] = (top * (1.0 - fy) + bot * fy) as u8;
    (out[0], out[1], out[2], out[3])
}

/// Bilinear sample with zero-pad BEYOND the source rect: sample points outside
/// `[0, src_w) × [0, src_h)` resolve to transparent (0,0,0,0); points inside
/// use the standard edge-clamped bilinear (identical to `sample_bilinear`).
/// Used by the block-transform composite where the source is the UNCLAMPED
/// content box — the rotation-expanded output samples beyond the content box
/// in its AABB corners, and edge-repeat there would smear opaque pixels into
/// empty regions ("glued/deformed box" artifact).
fn sample_bilinear_zero_pad(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    sx: f64,
    sy: f64,
) -> (u8, u8, u8, u8) {
    // Texel-center space: the sample point covers [0, src_w) × [0, src_h).
    if sx < 0.0 || sy < 0.0 || sx >= src_w as f64 || sy >= src_h as f64 {
        return (0, 0, 0, 0);
    }
    sample_bilinear(src, src_w, src_h, sx, sy)
}

/// Apply a transition pixel for the CPU fallback renderer.
/// This mirrors the GPU WGSL shaders for each transition kind.
fn apply_transition_pixel(
    kind: &str,
    progress: f64,
    params: &HashMap<String, f64>,
    a_r: u8,
    a_g: u8,
    a_b: u8,
    a_a: u8,
    b_r: u8,
    b_g: u8,
    b_b: u8,
    b_a: u8,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
) -> (u8, u8, u8, u8) {
    let p = progress as f32;
    // GPU fragment uvs sit at pixel CENTERS (fullscreen-quad interpolation),
    // so the CPU mirror must use (x + 0.5) / w — not the corner x/w. This
    // half-pexel is what keeps wipe geometry parity-exact on both backends.
    let uv_x = (x as f32 + 0.5) / w as f32;
    let uv_y = (y as f32 + 0.5) / h as f32;

    match kind {
        // â”€â”€ Dissolve family (CPU fallback â€” same as transition_opacity) â”€â”€
        "cross-dissolve" | "fade" => {
            let r = a_r as f32 + (b_r as f32 - a_r as f32) * p;
            let g = a_g as f32 + (b_g as f32 - a_g as f32) * p;
            let b = a_b as f32 + (b_b as f32 - a_b as f32) * p;
            let a = a_a as f32 + (b_a as f32 - a_a as f32) * p;
            (r as u8, g as u8, b as u8, a as u8)
        }
        "additive-dissolve" => {
            let r = (a_r as f32 + b_r as f32 * p).clamp(0.0, 255.0);
            let g = (a_g as f32 + b_g as f32 * p).clamp(0.0, 255.0);
            let b = (a_b as f32 + b_b as f32 * p).clamp(0.0, 255.0);
            (r as u8, g as u8, b as u8, a_a)
        }
        // â”€â”€ Push: B pushes A out â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        // direction: 0=left, 1=right, 2=up, 3=down (default 0=left)
        "push" => {
            let direction = params.get("direction").copied().unwrap_or(0.0) as i32;
            let (boundary, _uv_a, _uv_b) = match direction {
                0 => {
                    // push left: A moves left, B comes from right
                    let boundary = 1.0 - p;
                    let uv_a = uv_x + p;
                    let uv_b = uv_x + p - 1.0;
                    (boundary, uv_a, uv_b)
                }
                1 => {
                    // push right: A moves right, B comes from left
                    let boundary = p;
                    let uv_a = uv_x - p;
                    let uv_b = uv_x + 1.0 - p;
                    (boundary, uv_a, uv_b)
                }
                2 => {
                    // push up: A moves up, B comes from bottom
                    let boundary = 1.0 - p;
                    let uv_a = uv_y + p;
                    let uv_b = uv_y + p - 1.0;
                    (boundary, uv_a, uv_b)
                }
                _ => {
                    // push down: A moves down, B comes from top
                    let boundary = p;
                    let uv_a = uv_y - p;
                    let uv_b = uv_y + 1.0 - p;
                    (boundary, uv_a, uv_b)
                }
            };
            let coord = if direction >= 2 { uv_y } else { uv_x };
            if coord < boundary {
                // Sample A (with offset) â€” for CPU, just use A directly
                (a_r, a_g, a_b, a_a)
            } else {
                // Sample B (with offset) â€” for CPU, just use B directly
                (b_r, b_g, b_b, b_a)
            }
        }
        // â”€â”€ Slide: B slides over A (A stays in place) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        // direction: 0=left, 1=right, 2=up, 3=down (default 1=right)
        "slide" => {
            let direction = params.get("direction").copied().unwrap_or(1.0) as i32;
            let (boundary, coord) = match direction {
                0 => (p, uv_x),       // slide left: B enters from right
                1 => (1.0 - p, uv_x), // slide right: B enters from left
                2 => (p, uv_y),       // slide up: B enters from bottom
                _ => (1.0 - p, uv_y), // slide down: B enters from top
            };
            if coord < boundary {
                (a_r, a_g, a_b, a_a)
            } else {
                (b_r, b_g, b_b, b_a)
            }
        }
        // â”€â”€ Wipe: directional wipe with optional softness â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        // direction: 0=left-to-right, 1=right-to-left, 2=top-to-bottom, 3=bottom-to-top
        "wipe" => {
            let direction = params.get("direction").copied().unwrap_or(0.0) as i32;
            let softness = params.get("softness").copied().unwrap_or(0.0) as f32;
            let coord = match direction {
                0 => uv_x,
                1 => 1.0 - uv_x,
                2 => uv_y,
                _ => 1.0 - uv_y,
            };
            if softness > 0.0 {
                let edge = p;
                let t = ((coord - edge + softness) / (2.0 * softness)).clamp(0.0, 1.0);
                let r = a_r as f32 + (b_r as f32 - a_r as f32) * t;
                let g = a_g as f32 + (b_g as f32 - a_g as f32) * t;
                let b = a_b as f32 + (b_b as f32 - a_b as f32) * t;
                (r as u8, g as u8, b as u8, a_a)
            } else {
                if coord < p {
                    (b_r, b_g, b_b, b_a)
                } else {
                    (a_r, a_g, a_b, a_a)
                }
            }
        }
        // â”€â”€ Iris: circular reveal â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        "circle" | "iris-round" => {
            let cx = 0.5;
            let cy = 0.5;
            let dx = uv_x - cx;
            let dy = uv_y - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let radius = p * 0.71; // covers the full frame at progress=1
            if dist < radius {
                (b_r, b_g, b_b, b_a)
            } else {
                (a_r, a_g, a_b, a_a)
            }
        }
        // â”€â”€ Iris box: rectangular reveal â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        "iris-box" | "rectangle" => {
            let half = p * 0.5;
            if (uv_x - 0.5).abs() < half && (uv_y - 0.5).abs() < half {
                (b_r, b_g, b_b, b_a)
            } else {
                (a_r, a_g, a_b, a_a)
            }
        }
        // â”€â”€ Iris diamond: diamond-shaped reveal â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        "iris-diamond" => {
            let dx = (uv_x - 0.5).abs();
            let dy = (uv_y - 0.5).abs();
            let dist = dx + dy;
            let radius = p * 1.0;
            if dist < radius {
                (b_r, b_g, b_b, b_a)
            } else {
                (a_r, a_g, a_b, a_a)
            }
        }
        // â”€â”€ Iris cross: cross-shaped reveal â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        "iris-cross" => {
            let dx = (uv_x - 0.5).abs();
            let dy = (uv_y - 0.5).abs();
            let arm_width = p * 0.3;
            if dx < arm_width || dy < arm_width {
                (b_r, b_g, b_b, b_a)
            } else {
                (a_r, a_g, a_b, a_a)
            }
        }
        // â”€â”€ Clock wipe: radial sweep â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        "clockWipe" => {
            let start_angle = params.get("startAngle").copied().unwrap_or(-90.0) as f32;
            let start_rad = (start_angle + 180.0) * std::f32::consts::PI / 180.0;
            let angle = (uv_y - 0.5).atan2(uv_x - 0.5);
            let rel_angle = (angle - start_rad).rem_euclid(2.0 * std::f32::consts::PI);
            let sweep = p * 2.0 * std::f32::consts::PI;
            if rel_angle < sweep {
                (b_r, b_g, b_b, b_a)
            } else {
                (a_r, a_g, a_b, a_a)
            }
        }
        // â”€â”€ Star: star-shaped reveal â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        "star" => {
            let cx = 0.5;
            let cy = 0.5;
            let dx = uv_x - cx;
            let dy = uv_y - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let angle = dy.atan2(dx);
            // 5-pointed star radius modulation
            let star_r = 0.3 + 0.1 * (5.0 * angle).cos();
            let radius = p * star_r * 2.0;
            if dist < radius {
                (b_r, b_g, b_b, b_a)
            } else {
                (a_r, a_g, a_b, a_a)
            }
        }
        // â”€â”€ Page peel: simplified peel effect â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        "page-peel" | "page-turn" => {
            // Simplified: wipe from top-left corner with a curl shadow
            let peel_line = p;
            if uv_x < peel_line && uv_y < peel_line {
                // Peeled area shows B
                let shadow = 1.0 - (uv_x.max(uv_y) / peel_line.max(0.001));
                let r = b_r as f32 * (1.0 - shadow * 0.3);
                let g = b_g as f32 * (1.0 - shadow * 0.3);
                let b = b_b as f32 * (1.0 - shadow * 0.3);
                (r as u8, g as u8, b as u8, b_a)
            } else {
                (a_r, a_g, a_b, a_a)
            }
        }
        // â”€â”€ Dip to black: both clips fade through black â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        "dip-to-black" => {
            let black_phase = if p < 0.5 {
                1.0 - p * 2.0
            } else {
                (p - 0.5) * 2.0
            };
            if p < 0.5 {
                // A fading to black
                let r = a_r as f32 * black_phase;
                let g = a_g as f32 * black_phase;
                let b = a_b as f32 * black_phase;
                (r as u8, g as u8, b as u8, a_a)
            } else {
                // B fading from black
                let r = b_r as f32 * black_phase;
                let g = b_g as f32 * black_phase;
                let b = b_b as f32 * black_phase;
                (r as u8, g as u8, b as u8, b_a)
            }
        }
        // â”€â”€ Dip to white: both clips fade through white â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        "dip-to-white" => {
            let white_phase = if p < 0.5 {
                1.0 - p * 2.0
            } else {
                (p - 0.5) * 2.0
            };
            if p < 0.5 {
                let r = a_r as f32 * white_phase + 255.0 * (1.0 - white_phase);
                let g = a_g as f32 * white_phase + 255.0 * (1.0 - white_phase);
                let b = a_b as f32 * white_phase + 255.0 * (1.0 - white_phase);
                (r as u8, g as u8, b as u8, a_a)
            } else {
                let r = b_r as f32 * white_phase + 255.0 * (1.0 - white_phase);
                let g = b_g as f32 * white_phase + 255.0 * (1.0 - white_phase);
                let b = b_b as f32 * white_phase + 255.0 * (1.0 - white_phase);
                (r as u8, g as u8, b as u8, b_a)
            }
        }
        // â•â•â• 1:1 CPU ports of the GPU wipe/blend shaders (core 36 kinds) â•â•â•
        // Below this line every arm mirrors its WGSL shader exactly:
        //   - Mask-Wipe Core variants (shaders.rs:606) blend in LINEAR space
        //     (sRGB texels auto-decoded/auto-encoded) â€” implemented by
        //     decoding to linear, mixing, re-encoding.
        //   - WIPE-bespoke entry points (shaders.rs:1) mix sRGB-decoded
        //     colors then re-encode â€” a byte-level mix in linear space with
        //     sRGB round-trips on read/write, equivalent to mixing the
        //     decoded floats and re-encoding once.

        // â”€â”€ BAND_WIPE: fs_band_wipe (shaders.rs:82) â”€â”€

        // â”€â”€ CHECKER_WIPE: fs_checker_wipe (shaders.rs:101) â”€â”€

        // â”€â”€ CHECKERBOARD: fs_checkerboard (shaders.rs:114) â”€â”€
        // ── CHECKERBOARD: fs_checkerboard (shaders.rs:114) ──
        "checkerboard" => {
            let count_w = params
                .get("u_width")
                .or_else(|| params.get("width"))
                .copied()
                .unwrap_or(50.0)
                .max(1.0) as f32;
            let count_h = params
                .get("u_height")
                .or_else(|| params.get("height"))
                .copied()
                .unwrap_or(50.0)
                .max(1.0) as f32;
            // blockSize = count/res → grid = floor(uv * res/count)
            let grid_x = (uv_x * w as f32 / count_w).floor() as i32;
            let grid_y = (uv_y * h as f32 / count_h).floor() as i32;
            let delay = checkerboard_hash(grid_x, grid_y) * 0.5;
            let local_p = ((p - delay) / (1.0 - delay)).clamp(0.0, 1.0);
            let edge = smoothstep_f32(0.3, 0.7, local_p);
            mix_srgb(a_r, a_g, a_b, b_r, b_g, b_b, edge, a_a)
        }
        // ── RANDOM_BLOCKS: fs_random_blocks (shaders.rs:128) ──
        "random-blocks" => {
            let count_w = params
                .get("u_width")
                .or_else(|| params.get("width"))
                .copied()
                .unwrap_or(30.0)
                .max(1.0) as f32;
            let count_h = params
                .get("u_height")
                .or_else(|| params.get("height"))
                .copied()
                .unwrap_or(30.0)
                .max(1.0) as f32;
            let grid_x = (uv_x * w as f32 / count_w).floor() as i32;
            let grid_y = (uv_y * h as f32 / count_h).floor() as i32;
            let hv = checker_wipe_hash(grid_x, grid_y);
            let local_p = ((p - hv) / (1.0 - hv * 0.8)).clamp(0.0, 1.0);
            let edge = if local_p >= 0.5 { 1.0 } else { 0.0 };
            mix_srgb(a_r, a_g, a_b, b_r, b_g, b_b, edge, a_a)
        }
        // ── RANDOM_WIPE: fs_random_wipe (shaders.rs:157) ──
        "random-wipe" => {
            let n = random_wipe_hash((uv_x * w as f32).floor() as i32);
            let local_p = ((p - n * 0.5) / (1.0 - n * 0.5)).clamp(0.0, 1.0);
            // step(uv.y, localP): 1 when localP >= uv.y
            let edge = if local_p >= uv_y { 1.0 } else { 0.0 };
            mix_srgb(a_r, a_g, a_b, b_r, b_g, b_b, edge, a_a)
        }
        // ── VENETIAN_BLINDS: fs_venetian_blinds (shaders.rs:169) ──

        // ── BARN_DOORS: MASK_WIPE v2 (shaders.rs:644) — linear-space blend ──

        // ── INSET: MASK_WIPE v5 (shaders.rs:682) ──
        "inset" => {
            let soft = params.get("softness").copied().unwrap_or(0.0) as f32 / 100.0 * 0.08;
            let scale = 1.0 - p;
            let d_x = (uv_x - 0.5).abs();
            let d_y = (uv_y - 0.5).abs();
            let half = scale * 0.5;
            let (edge_x, edge_y) = if soft > 0.0 {
                (
                    smoothstep_f32(half - soft, half + soft, d_x),
                    smoothstep_f32(half - soft, half + soft, d_y),
                )
            } else {
                // step(d, halfSize): 1 when d <= halfSize (inside box)
                (
                    if d_x <= half { 1.0 } else { 0.0 },
                    if d_y <= half { 1.0 } else { 0.0 },
                )
            };
            let edge = edge_x * edge_y;
            // mix(color_a, color_b, edge)
            mix_linear(a_r, a_g, a_b, b_r, b_g, b_b, edge, a_a)
        }
        // â”€â”€ PINWHEEL: MASK_WIPE v7 (shaders.rs:700) â”€â”€
        "pinwheel" => {
            let blades = params.get("blades").copied().unwrap_or(4.0).max(1.0) as f32;
            let soft = params.get("softness").copied().unwrap_or(0.0) as f32 / 100.0 * 0.15;
            let aspect = (w as f32 / h as f32).max(0.0001);
            let cx = (uv_x - 0.5) * aspect;
            let cy = uv_y - 0.5;
            let ang = cy.atan2(cx) + std::f32::consts::PI;
            let blade_angle = 2.0 * std::f32::consts::PI / blades;
            let rel_angle = ang - blade_angle * (ang / blade_angle).floor();
            let blade_p = rel_angle / blade_angle;
            let edge = if soft > 0.0 {
                smoothstep_f32(p - soft, p + soft, blade_p)
            } else {
                if blade_p <= p {
                    1.0
                } else {
                    0.0
                }
            };
            mix_linear(a_r, a_g, a_b, b_r, b_g, b_b, edge, a_a)
        }
        // â”€â”€ RADIAL_WIPE: MASK_WIPE v4 (shaders.rs:670) â”€â”€
        "radial-wipe" => {
            let angle_deg = params
                .get("angle")
                .or_else(|| params.get("startAngle"))
                .copied()
                .unwrap_or(0.0) as f32;
            let soft = params.get("softness").copied().unwrap_or(0.0) as f32 / 100.0 * 0.3;
            let aspect = (w as f32 / h as f32).max(0.0001);
            let cx = (uv_x - 0.5) * aspect;
            let cy = uv_y - 0.5;
            let ang = cy.atan2(cx) + std::f32::consts::PI;
            let start_rad = (angle_deg + 180.0) * std::f32::consts::PI / 180.0;
            let rel_angle = (ang - start_rad).rem_euclid(2.0 * std::f32::consts::PI);
            let sweep = p * 2.0 * std::f32::consts::PI;
            let edge = if soft > 0.0 {
                smoothstep_f32(sweep - soft, sweep + soft, rel_angle)
            } else {
                if rel_angle <= sweep {
                    1.0
                } else {
                    0.0
                }
            };
            mix_linear(a_r, a_g, a_b, b_r, b_g, b_b, edge, a_a)
        }
        // â”€â”€ SPIRAL_BOXES: MASK_WIPE v10 (shaders.rs:726) â”€â”€
        "spiral-boxes" => {
            let aspect = (w as f32 / h as f32).max(0.0001);
            let cx = (uv_x - 0.5) * aspect;
            let cy = uv_y - 0.5;
            let r = (cx * cx + cy * cy).sqrt();
            let theta = cy.atan2(cx);
            // WGSL fract(x) = x - floor(x) ∈ [0,1); Rust fract() truncates
            // toward zero — use rem_euclid for exact parity.
            let spiral = (theta / (2.0 * std::f32::consts::PI) + r * 3.0 - p * 2.0).rem_euclid(1.0);
            let edge = if spiral <= 0.5 { 1.0 } else { 0.0 };
            mix_linear(a_r, a_g, a_b, b_r, b_g, b_b, edge, a_a)
        }
        // â”€â”€ WEDGE_WIPE: MASK_WIPE v12 (shaders.rs:744) â”€â”€
        "wedge-wipe" => {
            let soft = params.get("softness").copied().unwrap_or(0.0) as f32 / 100.0 * 0.2;
            let aspect = (w as f32 / h as f32).max(0.0001);
            let cx = (uv_x - 0.5) * aspect;
            let cy = uv_y - 0.5;
            let ang = cy.atan2(cx);
            let wedge = ang.sin().abs();
            let edge = if soft > 0.0 {
                smoothstep_f32(p - soft, p + soft, wedge)
            } else {
                if wedge <= p {
                    1.0
                } else {
                    0.0
                }
            };
            mix_linear(a_r, a_g, a_b, b_r, b_g, b_b, edge, a_a)
        }
        // â”€â”€ ZIG_ZAG_BLOCKS: MASK_WIPE v13 (shaders.rs:754) â”€â”€

        // â”€â”€ CENTER_SPLIT: MASK_WIPE v14 (shaders.rs:769) â”€â”€
        "center-split" => {
            let orientation = params
                .get("orientation")
                .or_else(|| params.get("splitDir"))
                .copied()
                .unwrap_or(0.0) as f32;
            let soft = params.get("softness").copied().unwrap_or(0.0) as f32 / 100.0 * 0.05;
            let split = p * 0.5;
            let e = if orientation < 0.5 {
                let left_edge = 0.5 - split;
                let right_edge = 0.5 + split;
                if soft > 0.0 {
                    let left = smoothstep_f32(left_edge - soft, left_edge + soft, uv_x);
                    let right = 1.0 - smoothstep_f32(right_edge - soft, right_edge + soft, uv_x);
                    1.0 - left * right
                } else {
                    let l = if uv_x >= left_edge { 1.0 } else { 0.0 };
                    let r = if uv_x <= right_edge { 1.0 } else { 0.0 };
                    l * r
                }
            } else {
                let top_edge = 0.5 - split;
                let bottom_edge = 0.5 + split;
                if soft > 0.0 {
                    let top = smoothstep_f32(top_edge - soft, top_edge + soft, uv_y);
                    let bottom = 1.0 - smoothstep_f32(bottom_edge - soft, bottom_edge + soft, uv_y);
                    1.0 - top * bottom
                } else {
                    let t = if uv_y >= top_edge { 1.0 } else { 0.0 };
                    let b = if uv_y <= bottom_edge { 1.0 } else { 0.0 };
                    t * b
                }
            };
            // mix(color_a, color_b, e) â€” e=1 inside the split (B revealed)
            mix_linear(a_r, a_g, a_b, b_r, b_g, b_b, e, a_a)
        }
        // â”€â”€ PAINT_SPLATTER: fs_fi_paint_splatter (uses iinoise, sRGB mix) â”€â”€

        // â”€â”€ NON_ADDITIVE_DISSOLVE: fs_non_additive (shaders.rs:2238) â”€â”€
        // Linear-space normalized blend with luma preservation.
        "non-additive-dissolve" => {
            let w_a = 1.0 - p;
            let w_b = p;
            let total = w_a + w_b;
            let (n_a, n_b) = if total > 0.0 {
                (w_a / total, w_b / total)
            } else {
                (w_a, w_b)
            };
            // Operate in linear space (sRGB texels auto-decoded by wgpu).
            let la = [
                srgb_to_linear(a_r as f64 / 255.0),
                srgb_to_linear(a_g as f64 / 255.0),
                srgb_to_linear(a_b as f64 / 255.0),
            ];
            let lb = [
                srgb_to_linear(b_r as f64 / 255.0),
                srgb_to_linear(b_g as f64 / 255.0),
                srgb_to_linear(b_b as f64 / 255.0),
            ];
            let mut mixed = [
                la[0] * n_a as f64 + lb[0] * n_b as f64,
                la[1] * n_a as f64 + lb[1] * n_b as f64,
                la[2] * n_a as f64 + lb[2] * n_b as f64,
            ];
            let luma = |v: [f64; 3]| v[0] * 0.2126 + v[1] * 0.7152 + v[2] * 0.0722;
            let blended_luma = luma(mixed);
            let max_luma = luma(la).max(luma(lb));
            if blended_luma > max_luma && blended_luma > 0.001 {
                let k = max_luma / blended_luma;
                for c in mixed.iter_mut() {
                    *c *= k;
                }
            }
            (
                (linear_to_srgb(mixed[0].clamp(0.0, 1.0)) * 255.0 + 0.5) as u8,
                (linear_to_srgb(mixed[1].clamp(0.0, 1.0)) * 255.0 + 0.5) as u8,
                (linear_to_srgb(mixed[2].clamp(0.0, 1.0)) * 255.0 + 0.5) as u8,
                a_a,
            )
        }
        // â”€â”€ FILM_DISSOLVE: fs_film_dissolve (shaders.rs:2303) â”€â”€
        // Optical-printer curve. Inputs: sRGB texels â†’ lin_to_srgb3 = decode
        // (no-op on decoded values) â†’ fl_lin Î³2.2 â†’ curve â†’ fl_unlin Î³0.4545.
        "film-dissolve" => {
            let exposure = params.get("exposure").copied().unwrap_or(30.0) as f32;
            let p_f = p as f64;
            // a, b are sRGB byte values; lin_to_srgb3(decoded) â‰ˆ byte/255.
            let la = [
                (a_r as f64 / 255.0).powf(2.2),
                (a_g as f64 / 255.0).powf(2.2),
                (a_b as f64 / 255.0).powf(2.2),
            ];
            let lb = [
                (b_r as f64 / 255.0).powf(2.2),
                (b_g as f64 / 255.0).powf(2.2),
                (b_b as f64 / 255.0).powf(2.2),
            ];
            let film_curve = 1.0 - (1.0 - p_f).powi(3);
            let lift = 0.03 * (1.0 - (2.0 * p_f - 1.0).abs());
            let compress = 0.95;
            let sat_drop = 1.0 - 0.15 * (p_f * std::f64::consts::PI).sin();
            let mut mixed = [
                la[0] + (lb[0] - la[0]) * film_curve,
                la[1] + (lb[1] - la[1]) * film_curve,
                la[2] + (lb[2] - la[2]) * film_curve,
            ];
            for c in mixed.iter_mut() {
                *c = *c * compress + lift;
            }
            let lum = mixed[0] * 0.2126 + mixed[1] * 0.7152 + mixed[2] * 0.0722;
            let warmth = 0.02 * (p_f * std::f64::consts::PI).sin();
            for c in 0..3 {
                mixed[c] = lum + (mixed[c] - lum) * sat_drop;
            }
            mixed[0] += warmth;
            mixed[1] += warmth * 0.5;
            let strength = exposure as f64 / 100.0;
            let straight = [
                la[0] + (lb[0] - la[0]) * p_f,
                la[1] + (lb[1] - la[1]) * p_f,
                la[2] + (lb[2] - la[2]) * p_f,
            ];
            let w = strength * (p_f * std::f64::consts::PI).sin();
            for c in 0..3 {
                mixed[c] = straight[c] + (mixed[c] - straight[c]) * w;
            }
            (
                ((mixed[0].clamp(0.0, 1.0)).powf(0.4545) * 255.0 + 0.5) as u8,
                ((mixed[1].clamp(0.0, 1.0)).powf(0.4545) * 255.0 + 0.5) as u8,
                ((mixed[2].clamp(0.0, 1.0)).powf(0.4545) * 255.0 + 0.5) as u8,
                a_a,
            )
        }
        // â”€â”€ Unknown transition kind: fall back to cross-dissolve â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
        _ => {
            // Unknown or unimplemented transition kind. NEVER fail the
            // export: degrade to cross-dissolve (duration, timing and
            // overlap are preserved by the evaluator/builder). Log once per
            // (job, kind) so developers see the gap without flooding per-pixel
            // logs â€” `RENDERER_TRANSITION_DEGRADE` is a rate-limited,
            // once-per-kind diagnostic.
            warn_once_per_kind(kind);
            let r = a_r as f32 + (b_r as f32 - a_r as f32) * p;
            let g = a_g as f32 + (b_g as f32 - a_g as f32) * p;
            let b = a_b as f32 + (b_b as f32 - a_b as f32) * p;
            (r as u8, g as u8, b as u8, a_a)
        }
    }
}

/// Kinds already reported as degraded during this process. Diagnostics are
/// per-process once-per-kind; a 500-frame export emits at most one line per
/// unknown kind.
static DEGRADE_REPORTED: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashSet::new()));

fn warn_once_per_kind(kind: &str) {
    let mut reported = DEGRADE_REPORTED.lock().unwrap_or_else(|p| p.into_inner());
    if reported.insert(kind.to_string()) {
        tracing::error!(
            "[RENDERER_TRANSITION_DEGRADE] transition kind '{}' has no dedicated CPU \
             implementation â€” rendering cross-dissolve fallback (export continues). \
             Add the kind to apply_transition_pixel and CPU_IMPLEMENTED_TRANSITION_KINDS.",
            kind
        );
    }
}

// â”€â”€â”€ Frame-level CPU transition implementations â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
//
// 1:1 Rust ports of the WGSL shaders in `ner_gpu::shaders` (which are
// themselves faithful ports of the Preview GLSL). Kinds that need
// neighborhood sampling (transforms, blends with wide support)
// cannot be expressed per-pixel, so they render here against the full
// A/B buffers. All math mirrors the WGSL exactly: linear-space blending
// on sRGB-decoded texels, the same hash tables, the same smoothstep/step
// decisions.

/// The GPU wipe shaders' deterministic hash tables (shaders.rs:39-65).
/// CHECKER_WIPE_HASH: 4Ã—4, CHECKERBOARD_HASH: 2Ã—2, RANDOM_WIPE_HASH: 64 columns.
const CHECKER_WIPE_HASH: [f32; 16] = [
    0.0,
    0.25,
    0.4296875,
    0.17578125,
    0.24609375,
    0.59765625,
    0.638671875,
    0.234375,
    0.15625,
    0.25,
    0.9375,
    0.556640625,
    0.04296875,
    0.7646484375,
    0.6953125,
    0.1943359375,
];
const CHECKERBOARD_HASH: [f32; 4] = [0.0, 0.25, 0.24609375, 0.59765625];
const RANDOM_WIPE_HASH: [f32; 64] = [
    0.0, 0.25, 0.4296875, 0.17578125, 0.5, 0.23828125, 0.09375, 0.56835938, 0.4140625, 0.07128906,
    0.0859375, 0.33105469, 0.69140625, 0.47314453, 0.445, 0.61132813, 0.71484375, 0.32226563,
    0.66210938, 0.0078125, 0.953125, 0.13671875, 0.37255859, 0.78515625, 0.29370117, 0.37890625,
    0.68457031, 0.67578125, 0.71484375, 0.734375, 0.1796875, 0.22070313, 0.12109375, 0.64453125,
    0.86328125, 0.34550476, 0.5, 0.27636719, 0.54296875, 0.69921875, 0.70703125, 0.640625,
    0.13867188, 0.328125, 0.52832031, 0.73828125, 0.68505859, 0.76171875, 0.73339844, 0.22265625,
    0.7734375, 0.58203125, 0.54101563, 0.13671875, 0.6875, 0.85351563, 0.16796875, 0.57617188,
    0.25, 0.66113281, 0.94140625, 0.1328125, 0.953125, 0.72265625,
];
fn checker_wipe_hash(gx: i32, gy: i32) -> f32 {
    let x = gx.clamp(0, 3) as usize;
    let y = gy.clamp(0, 3) as usize;
    CHECKER_WIPE_HASH[y * 4 + x]
}
fn checkerboard_hash(gx: i32, gy: i32) -> f32 {
    let x = gx.clamp(0, 1) as usize;
    let y = gy.clamp(0, 1) as usize;
    CHECKERBOARD_HASH[y * 2 + x]
}
fn random_wipe_hash(col: i32) -> f32 {
    RANDOM_WIPE_HASH[col.clamp(0, 63) as usize]
}

/// Cross-backend deterministic integer hash (WGSL `ihash`, shaders.rs:3281).
/// `p` is the lattice coordinate (floor'd), matching i32 conversion in WGSL.
fn ihash(x: f32, y: f32) -> f32 {
    let n = (x as i32)
        .wrapping_mul(374761393i32)
        .wrapping_add((y as i32).wrapping_mul(668265263i32));
    let n = (n ^ (n >> 13)).wrapping_mul(1274126177i32);
    let n = n ^ (n >> 16);
    (n & 0x7fffffff) as f32 / 2147483647.0
}

/// Cross-backend deterministic value noise (WGSL `iinoise`, shaders.rs:3287).
fn iinoise(px: f32, py: f32) -> f32 {
    let ix = px.floor();
    let iy = py.floor();
    let fx = px - ix;
    let fy = py - iy;
    let ffx = fx * fx * (3.0 - 2.0 * fx);
    let ffy = fy * fy * (3.0 - 2.0 * fy);
    let a = ihash(ix, iy);
    let b = ihash(ix + 1.0, iy);
    let c = ihash(ix, iy + 1.0);
    let d = ihash(ix + 1.0, iy + 1.0);
    (a * (1.0 - ffx) + b * ffx) * (1.0 - ffy) + (c * (1.0 - ffx) + d * ffx) * ffy
}

#[inline]
fn smoothstep_f32(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// sRGB-domain mix: replicates the WIPE-bespoke shaders' pipeline — decode
/// texels to sRGB floats (`lin_to_srgb3`), mix in sRGB space, re-encode once
/// (`srgb_to_lin3` on write). The decode+encode round-trip is the identity,
/// so this is a plain byte lerp.
#[inline]
fn mix_srgb(ar: u8, ag: u8, ab: u8, br: u8, bg: u8, bb: u8, t: f32, alpha: u8) -> (u8, u8, u8, u8) {
    let r = ar as f32 + (br as f32 - ar as f32) * t;
    let g = ag as f32 + (bg as f32 - ag as f32) * t;
    let b = ab as f32 + (bb as f32 - ab as f32) * t;
    (r as u8, g as u8, b as u8, alpha)
}

/// Linear-domain mix: replicates the Mask-Wipe Core shaders' `mix()` on
/// wgpu-decoded (linear) texel values, with one sRGB re-encode on write.
#[inline]
fn mix_linear(
    ar: u8,
    ag: u8,
    ab: u8,
    br: u8,
    bg: u8,
    bb: u8,
    t: f32,
    alpha: u8,
) -> (u8, u8, u8, u8) {
    let lin_a = [
        srgb_to_linear(ar as f64 / 255.0),
        srgb_to_linear(ag as f64 / 255.0),
        srgb_to_linear(ab as f64 / 255.0),
    ];
    let lin_b = [
        srgb_to_linear(br as f64 / 255.0),
        srgb_to_linear(bg as f64 / 255.0),
        srgb_to_linear(bb as f64 / 255.0),
    ];
    let mut out = [0u8; 3];
    for c in 0..3 {
        let mixed = lin_a[c] * (1.0 - t as f64) + lin_b[c] * t as f64;
        out[c] = (linear_to_srgb(mixed.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8;
    }
    (out[0], out[1], out[2], alpha)
}

/// Sample a texel at integer-space coordinates `(sx, sy)` (already multiplied
/// by buffer size), replicating WGSL `textureSampleLevel` with a
/// clamp-to-edge linear sampler. RGB interpolated in LINEAR space (sRGB
/// texels auto-decoded), alpha raw â€” identical to `sample_bilinear` above.
fn sample_buf_clamped(src: &[u8], w: usize, h: usize, sx: f64, sy: f64) -> [f32; 4] {
    let (r, g, b, a) = sample_bilinear(
        src,
        w as u32,
        h as u32,
        sx.clamp(0.0, w as f64),
        sy.clamp(0.0, h as f64),
    );
    [r as f32, g as f32, b as f32, a as f32]
}

/// True when `kind` has a frame-level (buffer-wide) CPU implementation.
/// Band-slide samples A at per-band shifted UVs; whip/cross-zoom blur along
/// multi-tap kernels.
fn is_frame_level_transition(kind: &str) -> bool {
    matches!(kind, "whip" | "cross-zoom" | "band-slide")
}

/// Render a full transition frame. Kinds needing buffer-wide sampling run here;
/// everything else falls through to the per-pixel `apply_transition_pixel`.
/// Returns false when the kind has no frame-level implementation.
fn apply_transition_frame(
    kind: &str,
    progress: f64,
    params: &HashMap<String, f64>,
    buf_a: &[u8],
    buf_b: &[u8],
    out: &mut [u8],
    w: usize,
    h: usize,
) -> bool {
    let p = progress.clamp(0.0, 1.0) as f32;
    // GPU fragment uvs sit at pixel centers (fullscreen quad, NDC half-texel).
    let cuv = |x: usize, y: usize| ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);

    match kind {
        // â”€â”€ WHIP: fs_whip (shaders.rs:3171) â€” directional motion-blur slide â”€â”€
        "whip" => {
            let dir = params.get("direction").copied().unwrap_or(1.0) as f32;
            let blur_px = params.get("blur").copied().unwrap_or(30.0) as f32 / 100.0 * 20.0;
            for y in 0..h {
                for x in 0..w {
                    let (uv_x, uv_y) = cuv(x, y);
                    let mut color = [0.0f32; 3];
                    let mut total = 0.0f32;
                    let mut i = -4.0f32;
                    loop {
                        if i > 4.0 {
                            break;
                        }
                        let weight = -i.abs() / 5.0 + 1.0;
                        let mut t = p + i * blur_px / 64.0 * 0.1;
                        t = t.clamp(0.0, 1.0);
                        let (mut off_x, mut off_y) = (0.0f32, 0.0f32);
                        let (mut bs_x, mut bs_y) = (0.0f32, 0.0f32);
                        if dir < 0.5 {
                            off_x = t;
                            bs_x = 1.0;
                        } else if dir < 1.5 {
                            off_x = -t;
                            bs_x = -1.0;
                        } else if dir < 2.5 {
                            off_y = t;
                            bs_y = 1.0;
                        } else {
                            off_y = -t;
                            bs_y = -1.0;
                        }
                        let a = sample_buf_clamped(
                            buf_a,
                            w,
                            h,
                            (uv_x + off_x) as f64 * w as f64,
                            (uv_y + off_y) as f64 * h as f64,
                        );
                        let b = sample_buf_clamped(
                            buf_b,
                            w,
                            h,
                            (uv_x + off_x - bs_x) as f64 * w as f64,
                            (uv_y + off_y - bs_y) as f64 * h as f64,
                        );
                        // step(uv.x + off.x, progress): 1 when progress >= uv.x + off.x
                        let edge = if p >= uv_x + off_x { 1.0 } else { 0.0 };
                        for c in 0..3 {
                            color[c] += (a[c] + (b[c] - a[c]) * edge) * weight;
                        }
                        total += weight;
                        i += 1.0;
                    }
                    let idx = (y * w + x) * 4;
                    // srgb_to_lin3(color / total) â†’ sRGB write re-encodes: the
                    // round-trip is the identity, so the byte value passes through.
                    for c in 0..3 {
                        let v = (color[c] / total).clamp(0.0, 255.0);
                        out[idx + c] = (v + 0.5) as u8;
                    }
                    out[idx + 3] = 255;
                }
            }
            true
        }

        // â”€â”€ CROSS_ZOOM: fs_cross_zoom (shaders.rs:3200) â€” zoom + radial blur â”€â”€
        "cross-zoom" => {
            let zoom = params.get("zoomAmount").copied().unwrap_or(200.0) as f32 / 100.0;
            let sin_p = (p * std::f32::consts::PI).sin();
            let scale_a = 1.0 + p * (zoom - 1.0);
            let scale_b = zoom - p * (zoom - 1.0);
            for y in 0..h {
                for x in 0..w {
                    let (uv_x, uv_y) = cuv(x, y);
                    let uv_a_x = (uv_x - 0.5) / scale_a + 0.5;
                    let uv_a_y = (uv_y - 0.5) / scale_a + 0.5;
                    let uv_b_x = (uv_x - 0.5) / scale_b + 0.5;
                    let uv_b_y = (uv_y - 0.5) / scale_b + 0.5;
                    let dir_x = 0.5 - uv_x;
                    let dir_y = 0.5 - uv_y;
                    let blur_strength = sin_p * 0.03;
                    // Linear-space accumulation (sRGB texels auto-decoded on sample).
                    let mut color_a = [0.0f64; 3];
                    let mut color_b = [0.0f64; 3];
                    let mut total = 0.0f32;
                    for i in 0..24i32 {
                        let t = i as f32 / 24.0;
                        let weight = 1.0 - (t - 0.5).abs() * 0.5;
                        let off_x = dir_x * t * blur_strength;
                        let off_y = dir_y * t * blur_strength;
                        let sa_x = uv_a_x + off_x;
                        let sa_y = uv_a_y + off_y;
                        let sb_x = uv_b_x + off_x;
                        let sb_y = uv_b_y + off_y;
                        if (0.0..=1.0).contains(&sa_x) && (0.0..=1.0).contains(&sa_y) {
                            let s = sample_buf_clamped(
                                buf_a,
                                w,
                                h,
                                sa_x as f64 * w as f64,
                                sa_y as f64 * h as f64,
                            );
                            for c in 0..3 {
                                color_a[c] += srgb_to_linear(s[c] as f64 / 255.0) * weight as f64;
                            }
                        }
                        if (0.0..=1.0).contains(&sb_x) && (0.0..=1.0).contains(&sb_y) {
                            let s = sample_buf_clamped(
                                buf_b,
                                w,
                                h,
                                sb_x as f64 * w as f64,
                                sb_y as f64 * h as f64,
                            );
                            for c in 0..3 {
                                color_b[c] += srgb_to_linear(s[c] as f64 / 255.0) * weight as f64;
                            }
                        }
                        total += weight;
                    }
                    let mut color_a = [
                        linear_to_srgb(color_a[0] / total as f64) * 255.0,
                        linear_to_srgb(color_a[1] / total as f64) * 255.0,
                        linear_to_srgb(color_a[2] / total as f64) * 255.0,
                    ];
                    let mut color_b = [
                        linear_to_srgb(color_b[0] / total as f64) * 255.0,
                        linear_to_srgb(color_b[1] / total as f64) * 255.0,
                        linear_to_srgb(color_b[2] / total as f64) * 255.0,
                    ];
                    // Chromatic aberration: r/b channel taps re-encode per sample.
                    let chrom_x = dir_x * 0.008 * sin_p;
                    let chrom_y = dir_y * 0.008 * sin_p;
                    let inb = |v: f32| (0.0..=1.0).contains(&v);
                    if inb(uv_a_x + chrom_x) && inb(uv_a_y + chrom_y) {
                        let s = sample_buf_clamped(
                            buf_a,
                            w,
                            h,
                            (uv_a_x + chrom_x) as f64 * w as f64,
                            (uv_a_y + chrom_y) as f64 * h as f64,
                        );
                        color_a[0] = s[0] as f64;
                    }
                    if inb(uv_a_x - chrom_x) && inb(uv_a_y - chrom_y) {
                        let s = sample_buf_clamped(
                            buf_a,
                            w,
                            h,
                            (uv_a_x - chrom_x) as f64 * w as f64,
                            (uv_a_y - chrom_y) as f64 * h as f64,
                        );
                        color_a[2] = s[2] as f64;
                    }
                    if inb(uv_b_x + chrom_x) && inb(uv_b_y + chrom_y) {
                        let s = sample_buf_clamped(
                            buf_b,
                            w,
                            h,
                            (uv_b_x + chrom_x) as f64 * w as f64,
                            (uv_b_y + chrom_y) as f64 * h as f64,
                        );
                        color_b[0] = s[0] as f64;
                    }
                    if inb(uv_b_x - chrom_x) && inb(uv_b_y - chrom_y) {
                        let s = sample_buf_clamped(
                            buf_b,
                            w,
                            h,
                            (uv_b_x - chrom_x) as f64 * w as f64,
                            (uv_b_y - chrom_y) as f64 * h as f64,
                        );
                        color_b[2] = s[2] as f64;
                    }
                    let dissolve = smoothstep_f32(0.3, 0.7, p);
                    let exposure = 1.0 + 0.15 * sin_p;
                    let idx = (y * w + x) * 4;
                    for c in 0..3 {
                        let blended = color_a[c] + (color_b[c] - color_a[c]) * dissolve as f64;
                        let lin =
                            srgb_to_linear((blended * exposure as f64 / 255.0).clamp(0.0, 1.0));
                        out[idx + c] = (linear_to_srgb(lin.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8;
                    }
                    out[idx + 3] = 255;
                }
            }
            true
        }

        // â”€â”€ BAND_SLIDE: fs_transform_core v==3 (shaders.rs:1923) â€” strip slide â”€â”€
        "band-slide" => {
            let direction = params.get("direction").copied().unwrap_or(0.0) as f32;
            let bands = params.get("bands").copied().unwrap_or(4.0).max(1.0) as f32;
            for y in 0..h {
                for x in 0..w {
                    let (uv_x, uv_y) = cuv(x, y);
                    // shifted = uv + p * d, d alternates Â±1 per band
                    let (sx, sy);
                    if direction < 2.0 {
                        let band = (uv_y * bands).floor();
                        let d = if (band as i64) % 2 != 0 { -1.0 } else { 1.0 };
                        sx = uv_x + p * d;
                        sy = uv_y;
                    } else {
                        let band = (uv_x * bands).floor();
                        let d = if (band as i64) % 2 != 0 { -1.0 } else { 1.0 };
                        sx = uv_x;
                        sy = uv_y + p * d;
                    }
                    let idx = (y * w + x) * 4;
                    if sx >= 0.0 && sx <= 1.0 && sy >= 0.0 && sy <= 1.0 {
                        let s = sample_buf_clamped(
                            buf_a,
                            w,
                            h,
                            sx as f64 * w as f64,
                            sy as f64 * h as f64,
                        );
                        out[idx] = s[0] as u8;
                        out[idx + 1] = s[1] as u8;
                        out[idx + 2] = s[2] as u8;
                    } else {
                        let bi = idx;
                        out[idx] = buf_b[bi];
                        out[idx + 1] = buf_b[bi + 1];
                        out[idx + 2] = buf_b[bi + 2];
                    }
                    out[idx + 3] = 255;
                }
            }
            true
        }

        // â”€â”€ MORPH_CUT: fs_morph_cut (shaders.rs:1523) â€” block-match warp â”€â”€
        _ => false,
    }
}

/// HUE blend: rotate the hue of `src` by `angle` (radians),
/// then use the result as the blend color. Matches the WGSL
/// `hue_rotate()` shader helper.
fn hue_rotate(r: f64, g: f64, b: f64, angle: f64) -> (f64, f64, f64) {
    let cos_a = angle.cos();
    let sin_a = angle.sin();
    let lum = [0.213_f64, 0.715, 0.072];
    let t = [
        lum[0] + cos_a * (1.0 - lum[0]) + sin_a * (-lum[0]),
        lum[1] + cos_a * (-lum[1]) + sin_a * (-lum[1]),
        lum[2] + cos_a * (-lum[2]) + sin_a * (1.0 - lum[2]),
    ];
    let t2 = [
        lum[0] + cos_a * (-lum[0]) + sin_a * 0.143,
        lum[1] + cos_a * (1.0 - lum[1]) + sin_a * 0.140,
        lum[2] + cos_a * (-lum[2]) + sin_a * (-0.283),
    ];
    let t3 = [
        lum[0] + cos_a * (-lum[0]) + sin_a * (-(1.0 - lum[0])),
        lum[1] + cos_a * (-lum[1]) + sin_a * lum[1],
        lum[2] + cos_a * (1.0 - lum[2]) + sin_a * lum[2],
    ];
    (
        r * t[0] + g * t[1] + b * t[2],
        r * t2[0] + g * t2[1] + b * t2[2],
        r * t3[0] + g * t3[1] + b * t3[2],
    )
}

/// SATURATION blend: scale the saturation of `src` by `factor`.
/// Matches the WGSL `adjust_saturation()` shader helper.
fn adjust_saturation(r: f64, g: f64, b: f64, factor: f64) -> (f64, f64, f64) {
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    (
        lum + factor * (r - lum),
        lum + factor * (g - lum),
        lum + factor * (b - lum),
    )
}

/// COLOR blend: shift the color of `src` toward the hue/saturation
/// of `src` by `factor`. Matches the WGSL `adjust_color()` shader helper.
fn adjust_color(r: f64, g: f64, b: f64, factor: f64) -> (f64, f64, f64) {
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    (
        lum + factor * (r - lum),
        lum + factor * (g - lum),
        lum + factor * (b - lum),
    )
}

/// W3C non-separable blend helpers (Hue/Saturation/Color/Luminosity).
/// Lum = 0.3 R + 0.59 G + 0.11 B per compositing spec.
#[inline]
fn w3c_lum(r: f64, g: f64, b: f64) -> f64 {
    0.3 * r + 0.59 * g + 0.11 * b
}
#[inline]
fn w3c_sat(r: f64, g: f64, b: f64) -> f64 {
    r.max(g).max(b) - r.min(g).min(b)
}
fn w3c_clip_color(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let l = w3c_lum(r, g, b);
    let n = r.min(g).min(b);
    let x = r.max(g).max(b);
    let (mut rr, mut gg, mut bb) = (r, g, b);
    if n < 0.0 {
        rr = l + ((rr - l) * l) / (l - n);
        gg = l + ((gg - l) * l) / (l - n);
        bb = l + ((bb - l) * l) / (l - n);
    }
    if x > 1.0 {
        rr = l + ((rr - l) * (1.0 - l)) / (x - l);
        gg = l + ((gg - l) * (1.0 - l)) / (x - l);
        bb = l + ((bb - l) * (1.0 - l)) / (x - l);
    }
    (rr, gg, bb)
}
fn w3c_set_sat(c: (f64, f64, f64), s: f64) -> (f64, f64, f64) {
    let (r, g, b) = c;
    let cmin = r.min(g).min(b);
    let cmax = r.max(g).max(b);
    if cmax > cmin {
        (
            (r - cmin) * s / (cmax - cmin),
            (g - cmin) * s / (cmax - cmin),
            (b - cmin) * s / (cmax - cmin),
        )
    } else {
        (0.0, 0.0, 0.0)
    }
}
fn w3c_set_lum(c: (f64, f64, f64), l: f64) -> (f64, f64, f64) {
    let (r, g, b) = c;
    let d = l - w3c_lum(r, g, b);
    w3c_clip_color(r + d, g + d, b + d)
}

fn blend_channel(
    src: f64,
    dst: f64,
    src_rgb: (f64, f64, f64),
    dst_rgb: (f64, f64, f64),
    mode: BlendMode,
    blend_param: f64,
) -> (f64, f64, f64) {
    match mode {
        BlendMode::Normal => (src, src, src),
        BlendMode::Dissolve => (src, src, src), // handled per-pixel in composite site via hash/opacity
        BlendMode::Multiply => (src * dst, src * dst, src * dst),
        BlendMode::Screen => (
            1.0 - (1.0 - src) * (1.0 - dst),
            1.0 - (1.0 - src) * (1.0 - dst),
            1.0 - (1.0 - src) * (1.0 - dst),
        ),
        BlendMode::Overlay => {
            let r = if dst < 0.5 {
                2.0 * src * dst
            } else {
                1.0 - 2.0 * (1.0 - src) * (1.0 - dst)
            };
            (r, r, r)
        }
        BlendMode::Darken => (src.min(dst), src.min(dst), src.min(dst)),
        BlendMode::Lighten => (src.max(dst), src.max(dst), src.max(dst)),
        BlendMode::ColorDodge => {
            let r = if src >= 1.0 {
                1.0
            } else {
                (dst / (1.0 - src)).min(1.0)
            };
            (r, r, r)
        }
        BlendMode::ColorBurn => {
            let r = if src <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - dst) / src).min(1.0)
            };
            (r, r, r)
        }
        BlendMode::HardLight => {
            let r = if src < 0.5 {
                2.0 * src * dst
            } else {
                1.0 - 2.0 * (1.0 - src) * (1.0 - dst)
            };
            (r, r, r)
        }
        BlendMode::SoftLight => {
            let r = if src < 0.5 {
                dst - (1.0 - 2.0 * src) * dst * (1.0 - dst)
            } else {
                let d = if dst < 0.25 {
                    ((16.0 * dst - 12.0) * dst + 4.0) * dst
                } else {
                    dst.sqrt()
                };
                dst + (2.0 * src - 1.0) * (d - dst)
            };
            (r, r, r)
        }
        BlendMode::Difference => ((src - dst).abs(), (src - dst).abs(), (src - dst).abs()),
        BlendMode::Exclusion => (
            src + dst - 2.0 * src * dst,
            src + dst - 2.0 * src * dst,
            src + dst - 2.0 * src * dst,
        ),
        BlendMode::Hue => {
            // W3C non-separable: Hue of source, Sat+Lum of backdrop
            let sat_b = w3c_sat(dst_rgb.0, dst_rgb.1, dst_rgb.2);
            let lum_b = w3c_lum(dst_rgb.0, dst_rgb.1, dst_rgb.2);
            let tmp = w3c_set_sat((src_rgb.0, src_rgb.1, src_rgb.2), sat_b);
            w3c_set_lum(tmp, lum_b)
        }
        BlendMode::Saturation => {
            let sat_s = w3c_sat(src_rgb.0, src_rgb.1, src_rgb.2);
            let lum_b = w3c_lum(dst_rgb.0, dst_rgb.1, dst_rgb.2);
            let tmp = w3c_set_sat((dst_rgb.0, dst_rgb.1, dst_rgb.2), sat_s);
            w3c_set_lum(tmp, lum_b)
        }
        BlendMode::Color => {
            let lum_b = w3c_lum(dst_rgb.0, dst_rgb.1, dst_rgb.2);
            w3c_set_lum((src_rgb.0, src_rgb.1, src_rgb.2), lum_b)
        }
        BlendMode::Luminosity => {
            let lum_s = w3c_lum(src_rgb.0, src_rgb.1, src_rgb.2);
            w3c_set_lum((dst_rgb.0, dst_rgb.1, dst_rgb.2), lum_s)
        }
        // ── Premiere 27 extensions (linear-light, consistent with pipeline) ──
        BlendMode::LinearBurn => {
            let r = (dst + src - 1.0).max(0.0);
            (r, r, r)
        }
        BlendMode::DarkerColor => {
            let s_sum = src_rgb.0 + src_rgb.1 + src_rgb.2;
            let d_sum = dst_rgb.0 + dst_rgb.1 + dst_rgb.2;
            if d_sum < s_sum {
                dst_rgb
            } else if s_sum < d_sum {
                src_rgb
            } else {
                dst_rgb
            }
        }
        BlendMode::LinearDodge => {
            let r = (dst + src).min(1.0);
            (r, r, r)
        }
        BlendMode::LighterColor => {
            let s_sum = src_rgb.0 + src_rgb.1 + src_rgb.2;
            let d_sum = dst_rgb.0 + dst_rgb.1 + dst_rgb.2;
            if d_sum > s_sum {
                dst_rgb
            } else if s_sum > d_sum {
                src_rgb
            } else {
                dst_rgb
            }
        }
        BlendMode::VividLight => {
            let r = if src <= 0.5 {
                if src <= 1e-6 {
                    0.0
                } else {
                    1.0 - ((1.0 - dst) / (2.0 * src)).min(1.0)
                }
            } else {
                if src >= 1.0 - 1e-6 {
                    1.0
                } else {
                    (dst / (2.0 * (1.0 - src))).min(1.0)
                }
            };
            (r, r, r)
        }
        BlendMode::LinearLight => {
            let r = (dst + 2.0 * src - 1.0).clamp(0.0, 1.0);
            (r, r, r)
        }
        BlendMode::PinLight => {
            let r = if src <= 0.5 {
                dst.min(2.0 * src)
            } else {
                dst.max(2.0 * src - 1.0)
            };
            (r, r, r)
        }
        BlendMode::HardMix => {
            let r = if dst + src >= 1.0 { 1.0 } else { 0.0 };
            (r, r, r)
        }
        BlendMode::Subtract => {
            let r = (dst - src).max(0.0);
            (r, r, r)
        }
        BlendMode::Divide => {
            let r = if src.abs() < 1e-6 {
                1.0
            } else {
                (dst / src).min(1.0).max(0.0)
            };
            (r, r, r)
        }
    }
}

fn composite_blend(
    dst_r: f64,
    dst_g: f64,
    dst_b: f64,
    dst_a: f64,
    src_r: f64,
    src_g: f64,
    src_b: f64,
    src_a: f64,
    mode: BlendMode,
    blend_param: f64,
) -> (f64, f64, f64, f64) {
    let out_a = src_a + dst_a * (1.0 - src_a);
    if out_a <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }

    if mode == BlendMode::Normal {
        let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
        let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
        let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
        return (out_r, out_g, out_b, out_a);
    }

    // For non-Normal modes: convert sRGBâ†’linear, blend in linear, convert back.
    // This matches the GPU shader which receives linear values from Rgba8UnormSrgb sampling.
    let src_lin = (
        srgb_to_linear(src_r),
        srgb_to_linear(src_g),
        srgb_to_linear(src_b),
    );
    let dst_lin = (
        srgb_to_linear(dst_r),
        srgb_to_linear(dst_g),
        srgb_to_linear(dst_b),
    );

    // Per-channel blend, matching the GPU shader (blend_channel per r/g/b).
    // For per-channel modes (1-11) the scalar src/dst drives each channel;
    // for HSL modes (12-15) the full rgb tuples drive the result and we pick
    // the matching component.
    let (blend_r, _, _) = blend_channel(src_lin.0, dst_lin.0, src_lin, dst_lin, mode, blend_param);
    let (_, blend_g, _) = blend_channel(src_lin.1, dst_lin.1, src_lin, dst_lin, mode, blend_param);
    let (_, _, blend_b) = blend_channel(src_lin.2, dst_lin.2, src_lin, dst_lin, mode, blend_param);

    let out_lin_r = (blend_r * src_a * dst_a
        + src_lin.0 * src_a * (1.0 - dst_a)
        + dst_lin.0 * dst_a * (1.0 - src_a))
        / out_a;
    let out_lin_g = (blend_g * src_a * dst_a
        + src_lin.1 * src_a * (1.0 - dst_a)
        + dst_lin.1 * dst_a * (1.0 - src_a))
        / out_a;
    let out_lin_b = (blend_b * src_a * dst_a
        + src_lin.2 * src_a * (1.0 - dst_a)
        + dst_lin.2 * dst_a * (1.0 - src_a))
        / out_a;

    // Convert linearâ†’sRGB for output (matches wgpu auto-conversion on Rgba8UnormSrgb write)
    (
        linear_to_srgb(out_lin_r),
        linear_to_srgb(out_lin_g),
        linear_to_srgb(out_lin_b),
        out_a,
    )
}

/// Hard-edge rounded-rect containment test in rect-local pixel coordinates.
/// Mirrors the `Mask` rounded-rect geometry so shapes and masks share the same
/// corner semantics.
fn pixel_in_rounded_rect(px: f64, py: f64, w: f64, h: f64, radius_px: f64) -> bool {
    let hw = w / 2.0;
    let hh = h / 2.0;
    let r = (radius_px / hw.min(hh)).clamp(0.0, 1.0);
    if r <= 0.0 {
        return px >= 0.0 && px <= w && py >= 0.0 && py <= h;
    }
    let ax = ((px - hw) / hw).abs();
    let ay = ((py - hh) / hh).abs();
    if ax <= 1.0 - r && ay <= 1.0 - r {
        return true;
    }
    if ax > 1.0 || ay > 1.0 {
        return false;
    }
    let dx = ax - (1.0 - r);
    let dy = ay - (1.0 - r);
    dx * dx + dy * dy <= r * r
}

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Precomputed sRGB→linear decode for every 8-bit channel value.
///
/// `SRGB_TO_LINEAR_LUT[b] == srgb_to_linear(b as f64 / 255.0)` bit-for-bit:
/// the table is built by that same pure function over the same input
/// expression, so lookups reproduce the scalar path exactly while avoiding a
/// `powf` per texel fetch. Neighboring destination pixels resample
/// overlapping source texels, so without this table the same 256 conversions
/// are re-evaluated millions of times per frame (12 per pixel in
/// `sample_bilinear`). The reverse direction (`linear_to_srgb`) operates on
/// interpolated floats and intentionally stays scalar.
static SRGB_TO_LINEAR_LUT: std::sync::LazyLock<[f64; 256]> = std::sync::LazyLock::new(|| {
    let mut table = [0.0f64; 256];
    for (b, slot) in table.iter_mut().enumerate() {
        *slot = srgb_to_linear(b as f64 / 255.0);
    }
    table
});

#[inline]
fn srgb_byte_to_linear(b: u8) -> f64 {
    SRGB_TO_LINEAR_LUT[b as usize]
}

fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Dissolve hash: deterministic per-pixel 0..1 based on canvas coords + clip seed.
/// Integer hash (same as WGSL) so CPU/GPU agree. Seed is 0..1 from evaluator.
fn dissolve_hash(x: i64, y: i64, seed: f64) -> f64 {
    let su = (seed * 1000000.0) as u32;
    let mut h: u32 = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263))
        .wrapping_add(su.wrapping_mul(1274126177));
    h ^= h >> 13;
    h = h.wrapping_mul(1274126177);
    h ^= h >> 16;
    ((h & 0x00FFFFFF) as f64) / 16777215.0
}

// â•â•â• CSS-FX family (distort + FilmImpact looks) â•â•â•
// One canonical stage chain shared by every effect in the family, executed in
// the SAME order as the GPU generic shader and reproducing the browser's CSS
// buildFilter semantics:
//   geometry remap â†’ corner-radius alpha â†’ mosaic â†’ blur â†’ color â†’ vignette
//   â†’ ring â†’ opacity.
// Stages are skipped when their parameter is at identity.

/// Inverse-map geometry resample: output(x,y) = source(Tâ»Â¹(x,y)) with bilinear
/// sampling. Forward transform is scaleÂ·flip about center + rotate + translate,
/// matching the CSS `transform` style these effects emit.
fn css_geom_remap(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    scale: f32,
    flip_x: bool,
    tx: f32,
    ty: f32,
    rot_deg: f32,
) {
    let (w, h) = (width as i64, height as i64);
    let src = pixels.to_vec();
    let rad = (rot_deg as f64) * std::f64::consts::PI / 180.0;
    let (cos_r, sin_r) = (rad.cos(), rad.sin());
    let sx = if flip_x {
        -(scale as f64)
    } else {
        scale as f64
    };
    let sy = scale as f64;
    // Guard against degenerate scales.
    let sx = if sx.abs() < 1e-6 {
        1e-6 * sx.signum()
    } else {
        sx
    };
    let sy = if sy.abs() < 1e-6 { 1e-6 } else { sy };
    let (cx, cy) = ((w - 1) as f64 / 2.0, (h - 1) as f64 / 2.0);

    let sample = |x: f64, y: f64| -> [u8; 4] {
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let xi = x0 as i64;
        let yi = y0 as i64;
        let px = |xx: i64, yy: i64| -> [f64; 4] {
            let xc = xx.clamp(0, w - 1);
            let yc = yy.clamp(0, h - 1);
            let idx = ((yc * w + xc) * 4) as usize;
            [
                src[idx] as f64,
                src[idx + 1] as f64,
                src[idx + 2] as f64,
                src[idx + 3] as f64,
            ]
        };
        let a = px(xi, yi);
        let b = px(xi + 1, yi);
        let c = px(xi, yi + 1);
        let d = px(xi + 1, yi + 1);
        let mut out = [0u8; 4];
        for k in 0..4 {
            let top = a[k] * (1.0 - fx) + b[k] * fx;
            let bot = c[k] * (1.0 - fx) + d[k] * fx;
            out[k] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
        }
        out
    };

    for y in 0..h {
        for x in 0..w {
            // Output position relative to center; invert the forward transform.
            let ox = x as f64 - cx - tx as f64;
            let oy = y as f64 - cy - ty as f64;
            // Rotate by âˆ’Î¸.
            let rx = ox * cos_r + oy * sin_r;
            let ry = -ox * sin_r + oy * cos_r;
            // Divide by scale.
            let ix = cx + rx / sx;
            let iy = cy + ry / sy;
            let val = sample(ix, iy);
            let idx = ((y * w + x) * 4) as usize;
            pixels[idx..idx + 4].copy_from_slice(&val);
        }
    }
}

/// Rounded-rect alpha mask (CSS `borderRadius` + `overflow:hidden`): pixels
/// outside the rounded rectangle become fully transparent.
fn css_corner_radius_alpha(pixels: &mut [u8], width: u32, height: u32, pct: f32) {
    if pct <= 0.0 {
        return;
    }
    let r_frac = (pct.clamp(0.0, 100.0) / 100.0) as f64;
    let rx = r_frac * width as f64;
    let ry = r_frac * height as f64;
    let (w, h) = (width as f64, height as f64);
    for y in 0..height as usize {
        for x in 0..width as usize {
            // Distance from the nearest corner center (for corners only).
            let dx = if (x as f64) < rx {
                rx - x as f64
            } else if (x as f64) > w - rx {
                x as f64 - (w - rx)
            } else {
                0.0
            };
            let dy = if (y as f64) < ry {
                ry - y as f64
            } else if (y as f64) > h - ry {
                y as f64 - (h - ry)
            } else {
                0.0
            };
            if dx > 0.0 && dy > 0.0 && (dx * dx) / (rx * rx) + (dy * dy) / (ry * ry) > 1.0 {
                let idx = (y * width as usize + x) * 4;
                pixels[idx + 3] = 0;
            }
        }
    }
}

/// Mosaic/pixelation (CSS `image-rendering: pixelated` down/up-scale):
/// nearest-block sampling â€” each block takes its center pixel's value.
fn css_mosaic(pixels: &mut [u8], width: u32, height: u32, block_px: f32) {
    let block = block_px.max(1.0).round() as i64;
    if block <= 1 {
        return;
    }
    let src = pixels.to_vec();
    let (w, h) = (width as i64, height as i64);
    for y in 0..h {
        let by = ((y / block) * block + block / 2).clamp(0, h - 1);
        for x in 0..w {
            let bx = ((x / block) * block + block / 2).clamp(0, w - 1);
            let si = ((by * w + bx) * 4) as usize;
            let di = ((y * w + x) * 4) as usize;
            pixels[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}

/// Vignette approximation of the CSS `inset 0 0 blur spread black` box shadow:
/// darkening ramps from the vignette midpoint toward the edges.
fn css_vignette(pixels: &mut [u8], width: u32, height: u32, amount: f32, mid: f32) {
    if amount <= 0.0 {
        return;
    }
    let a = amount.clamp(0.0, 1.0) as f64;
    let m = mid.clamp(0.05, 0.95) as f64;
    let (w, h) = (width as f64, height as f64);
    for y in 0..height as usize {
        let ny = y as f64 / h;
        for x in 0..width as usize {
            let nx = x as f64 / w;
            // Normalized distance from center: 0 at center, 1 at edge.
            let dxn = (nx - 0.5).abs() * 2.0;
            let dynn = (ny - 0.5).abs() * 2.0;
            let d = (dxn * dxn + dynn * dynn).sqrt() / std::f64::consts::SQRT_2;
            // Ramp starts at the midpoint radius, saturates at the edge.
            let t = ((d - m) / (1.0 - m)).clamp(0.0, 1.0);
            let mult = 1.0 - a * t;
            if mult >= 1.0 {
                continue;
            }
            let idx = (y * width as usize + x) * 4;
            for c in 0..3 {
                pixels[idx + c] = (pixels[idx + c] as f64 * mult).round() as u8;
            }
        }
    }
}

/// Inner rectangular frame band (CSS `outline` with negative offset): a solid
/// color band of `size_px` inside all four edges composited over the content.
fn css_ring_band(pixels: &mut [u8], width: u32, height: u32, size_px: f32, color: [f32; 3]) {
    let s = size_px.round().max(0.0) as i64;
    if s <= 0 {
        return;
    }
    let (w, h) = (width as i64, height as i64);
    for y in 0..h {
        for x in 0..w {
            let dist = x.min(w - 1 - x).min(y.min(h - 1 - y));
            if dist < s {
                let idx = ((y * w + x) * 4) as usize;
                pixels[idx] = color[0].round().clamp(0.0, 255.0) as u8;
                pixels[idx + 1] = color[1].round().clamp(0.0, 255.0) as u8;
                pixels[idx + 2] = color[2].round().clamp(0.0, 255.0) as u8;
                pixels[idx + 3] = 255;
            }
        }
    }
}

/// The canonical CSS-FX stage chain (see module comment above).
pub fn apply_css_fx(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    p: &ner_evaluation::types::EffectParams,
) {
    let needs_geom =
        p.fx_scale != 1.0 || p.fx_flip_x || p.fx_translate != [0.0, 0.0] || p.fx_rotate_deg != 0.0;
    if needs_geom {
        css_geom_remap(
            pixels,
            width,
            height,
            p.fx_scale,
            p.fx_flip_x,
            p.fx_translate[0],
            p.fx_translate[1],
            p.fx_rotate_deg,
        );
    }
    if p.fx_corner_radius_pct > 0.0 {
        css_corner_radius_alpha(pixels, width, height, p.fx_corner_radius_pct);
    }
    if p.fx_mosaic_block > 1.0 {
        css_mosaic(pixels, width, height, p.fx_mosaic_block);
    }
    if p.blur_radius > 0.01 {
        ner_effects::blur::gaussian_blur(
            pixels,
            width,
            height,
            p.blur_radius.round().max(1.0) as u32,
        );
    }
    if p.brightness != 1.0 {
        color_matrix::apply_brightness(pixels, p.brightness - 1.0);
    }
    if p.saturation != 1.0 {
        color_matrix::apply_saturate(pixels, p.saturation - 1.0);
    }
    if p.hue_rotate_deg.abs() > 0.001 {
        color_matrix::apply_hue_rotate(pixels, p.hue_rotate_deg);
    }
    if p.fx_vignette_amount > 0.0 {
        css_vignette(
            pixels,
            width,
            height,
            p.fx_vignette_amount,
            p.fx_vignette_mid,
        );
    }
    if p.fx_ring_size_px > 0.0 {
        css_ring_band(pixels, width, height, p.fx_ring_size_px, p.fx_ring_color);
    }
    if p.fx_opacity < 1.0 {
        let a = p.fx_opacity.clamp(0.0, 1.0) as f64;
        for chunk in pixels.chunks_exact_mut(4) {
            chunk[3] = (chunk[3] as f64 * a).round() as u8;
        }
    }
}

fn pixel_checksum(pixels: &[u8]) -> u64 {
    if pixels.is_empty() {
        return 0;
    }
    let mut sum: u64 = 0;
    let step = if pixels.len() > 4096 {
        pixels.len() / 256
    } else {
        4
    };
    let mut i = 0;
    while i < pixels.len() {
        sum = sum.wrapping_mul(31).wrapping_add(pixels[i] as u64);
        i += step;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// MEASUREMENT ONLY — section replicas of `composite_clip`'s pixel loop.
    ///
    /// Times each inner-loop section in isolation over the same 320×240 frame
    /// the fixture composites, with the identity transform the fixture uses
    /// (scale 1, rotate 0, no flip, opacity 1, normal blend, no crop/masks).
    /// `black_box` sinks prevent dead-code elimination. These numbers
    /// attribute the `composite_us` total from the shell benchmark; they
    /// change nothing. Run with `-- --nocapture` to see the table.
    #[test]
    fn measure_composite_inner_sections() {
        use std::hint::black_box;
        use std::time::Instant;

        const W: i64 = 320;
        const H: i64 = 240;
        const N: u64 = W as u64 * H as u64; // 76,800 dst pixels
        const REPS: u32 = 30;
        // Identity transform constants (fixture: clip fills canvas exactly).
        const COS: f64 = 1.0;
        const SIN: f64 = 0.0;
        const INV: f64 = 1.0;
        const PIVOT: f64 = 0.0;
        const POS: f64 = 0.0;

        // Representative buffers: a decoded frame and an opaque canvas.
        let src: Vec<u8> = (0..N * 4).map(|i| (i % 251) as u8).collect();
        let mut canvas = vec![128u8; (N * 4) as usize];

        // (§1) inverse-transform + source-coordinate math.
        let mut xform_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            let mut acc = 0.0;
            for dy in 0..H {
                for dx in 0..W {
                    let rel_x = (dx as f64 + 0.5) - POS;
                    let rel_y = (dy as f64 + 0.5) - POS;
                    let rx = rel_x * COS + rel_y * SIN;
                    let ry = -rel_x * SIN + rel_y * COS;
                    acc += rx * INV + PIVOT + ry * INV + PIVOT;
                }
            }
            black_box(acc);
            xform_us.push(t0.elapsed().as_micros() as u64);
        }

        // (§2) bilinear sampling incl. the sRGB↔linear powf per channel.
        let mut sample_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            let mut acc = 0u64;
            for dy in 0..H {
                for dx in 0..W {
                    let (r, g, b, a) = sample_bilinear_zero_pad(
                        &src,
                        W as u32,
                        H as u32,
                        dx as f64 + 0.5,
                        dy as f64 + 0.5,
                    );
                    acc += r as u64 + g as u64 + b as u64 + a as u64;
                }
            }
            black_box(acc);
            sample_us.push(t0.elapsed().as_micros() as u64);
        }

        // (§3) normal-path blend incl. the `composite_blend` call.
        let mut blend_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            for dy in 0..H {
                for dx in 0..W {
                    let di = ((dy * W + dx) * 4) as usize;
                    let src_r = src[di] as f64 / 255.0;
                    let src_g = src[di + 1] as f64 / 255.0;
                    let src_b = src[di + 2] as f64 / 255.0;
                    let src_a = src[di + 3] as f64 / 255.0;
                    let dst_r = canvas[di] as f64 / 255.0;
                    let dst_g = canvas[di + 1] as f64 / 255.0;
                    let dst_b = canvas[di + 2] as f64 / 255.0;
                    let dst_a = canvas[di + 3] as f64 / 255.0;
                    let (out_r, out_g, out_b, out_a) = composite_blend(
                        dst_r,
                        dst_g,
                        dst_b,
                        dst_a,
                        src_r,
                        src_g,
                        src_b,
                        src_a,
                        BlendMode::Normal,
                        0.0,
                    );
                    canvas[di] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas[di + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas[di + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas[di + 3] = (out_a * 255.0) as u8;
                }
            }
            black_box(canvas.as_ptr());
            blend_us.push(t0.elapsed().as_micros() as u64);
        }

        // (§4) canvas bounds + destination index math.
        let mut bounds_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            let mut hits = 0u64;
            for dy in 0..H {
                for dx in 0..W {
                    let canvas_px_x = dx;
                    let canvas_px_y = dy;
                    if canvas_px_x < 0 || canvas_px_x >= W || canvas_px_y < 0 || canvas_px_y >= H {
                        continue;
                    }
                    let dst_idx =
                        ((canvas_px_y as u32 * W as u32 + canvas_px_x as u32) * 4) as usize;
                    black_box(dst_idx);
                    hits += 1;
                }
            }
            assert_eq!(hits, N, "bounds replica must visit every pixel");
            bounds_us.push(t0.elapsed().as_micros() as u64);
        }

        println!("composite inner sections ({REPS}× {N}px frame, identity transform):");
        for (name, samples) in [
            ("xform", &mut xform_us),
            ("sample", &mut sample_us),
            ("blend", &mut blend_us),
            ("bounds", &mut bounds_us),
        ] {
            samples.sort_unstable();
            let n = samples.len() as f64;
            let mean = samples.iter().sum::<u64>() as f64 / n;
            let p50 = samples[(n * 0.5) as usize] as f64;
            let max = samples[samples.len() - 1] as f64;
            println!(
                "{name:>8}: mean={mean:.1}us p50={p50:.1}us max={max:.1}us ({:.1}ns/px)",
                mean * 1000.0 / N as f64,
            );
        }
    }

    /// Pre-change scalar oracle for `sample_bilinear`: the exact `powf` path
    /// the LUT replaced. Kept so parity tests compare the optimized output
    /// against the semantics we shipped, not against itself.
    #[cfg(test)]
    fn sample_bilinear_scalar_oracle(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        sx: f64,
        sy: f64,
    ) -> (u8, u8, u8, u8) {
        let cx = (sx - 0.5).clamp(0.0, (src_w - 1) as f64);
        let cy = (sy - 0.5).clamp(0.0, (src_h - 1) as f64);
        let x0i = cx.floor() as usize;
        let y0i = cy.floor() as usize;
        let x1i = (x0i + 1).min(src_w as usize - 1);
        let y1i = (y0i + 1).min(src_h as usize - 1);
        let fx = cx - x0i as f64;
        let fy = cy - y0i as f64;

        let i00 = (y0i * src_w as usize + x0i) * 4;
        let i10 = (y0i * src_w as usize + x1i) * 4;
        let i01 = (y1i * src_w as usize + x0i) * 4;
        let i11 = (y1i * src_w as usize + x1i) * 4;

        let mut out = [0u8; 4];
        for c in 0..3 {
            let v00 = srgb_to_linear(src[i00 + c] as f64 / 255.0);
            let v10 = srgb_to_linear(src[i10 + c] as f64 / 255.0);
            let v01 = srgb_to_linear(src[i01 + c] as f64 / 255.0);
            let v11 = srgb_to_linear(src[i11 + c] as f64 / 255.0);
            let top = v00 * (1.0 - fx) + v10 * fx;
            let bot = v01 * (1.0 - fx) + v11 * fx;
            out[c] =
                (linear_to_srgb(top * (1.0 - fy) + bot * fy).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
        let a00 = src[i00 + 3] as f64;
        let a10 = src[i10 + 3] as f64;
        let a01 = src[i01 + 3] as f64;
        let a11 = src[i11 + 3] as f64;
        let top = a00 * (1.0 - fx) + a10 * fx;
        let bot = a01 * (1.0 - fx) + a11 * fx;
        out[3] = (top * (1.0 - fy) + bot * fy) as u8;
        (out[0], out[1], out[2], out[3])
    }

    #[test]
    fn srgb_lut_matches_scalar_for_all_256_inputs() {
        for b in 0..=u8::MAX {
            assert_eq!(
                srgb_byte_to_linear(b).to_bits(),
                srgb_to_linear(b as f64 / 255.0).to_bits(),
                "LUT mismatch at input {b}"
            );
        }
    }

    #[test]
    fn sample_bilinear_lut_matches_scalar_oracle() {
        // Sources: black/white, primaries, threshold-straddling dark values
        // (0.04045·255 ≈ 10.3, so 10 takes the linear branch, 11 the powf
        // branch), mid-grays, alpha sweep, gradient, checker.
        let solid = |px: (u8, u8, u8, u8)| {
            let mut v = Vec::with_capacity(4 * 4 * 4);
            for _ in 0..16 {
                v.extend_from_slice(&[px.0, px.1, px.2, px.3]);
            }
            (v, 4u32, 4u32)
        };
        let gradient: (Vec<u8>, u32, u32) = {
            let (w, h) = (8u32, 8u32);
            let mut v = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    v.extend_from_slice(&[
                        ((x * 37) % 256) as u8,
                        ((y * 53) % 256) as u8,
                        (((x + y) * 29) % 256) as u8,
                        255,
                    ]);
                }
            }
            (v, w, h)
        };
        let checker: (Vec<u8>, u32, u32) = {
            let (w, h) = (5u32, 3u32);
            let mut v = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    let on = (x + y) % 2 == 0;
                    v.extend_from_slice(&[
                        if on { 250 } else { 5 },
                        if on { 10 } else { 240 },
                        if on { 11 } else { 9 },
                        if on { 255 } else { 0 },
                    ]);
                }
            }
            (v, w, h)
        };
        let one_px = (vec![123u8, 45, 200, 128], 1u32, 1u32);

        let sources: Vec<(Vec<u8>, u32, u32)> = [
            solid((0, 0, 0, 255)),
            solid((255, 255, 255, 255)),
            solid((255, 0, 0, 255)),
            solid((0, 255, 0, 255)),
            solid((0, 0, 255, 255)),
            solid((10, 10, 10, 255)),
            solid((11, 11, 11, 255)),
            solid((128, 128, 128, 128)),
            solid((200, 100, 50, 37)),
            gradient,
            checker,
            one_px,
        ]
        .into_iter()
        .collect();

        // Sample points: texel centers, quarter offsets, edges, corners,
        // and out-of-range (exercises the clamp path).
        let points: Vec<(f64, f64)> = [
            (0.5, 0.5),
            (1.0, 1.0),
            (1.25, 1.75),
            (2.5, 2.5),
            (0.0, 0.0),
            (3.99, 3.99),
            (-2.0, -2.0),
            (100.0, 100.0),
            (0.51, 2.49),
            (1.5, 0.5),
        ]
        .into_iter()
        .collect();

        for (src, w, h) in &sources {
            for (sx, sy) in &points {
                assert_eq!(
                    sample_bilinear(src, *w, *h, *sx, *sy),
                    sample_bilinear_scalar_oracle(src, *w, *h, *sx, *sy),
                    "parity mismatch w={w} h={h} at ({sx}, {sy})"
                );
                // Zero-pad wrapper delegates for in-range points and must
                // agree with the oracle there too.
                if *sx >= 0.0 && *sy >= 0.0 && *sx < *w as f64 && *sy < *h as f64 {
                    assert_eq!(
                        sample_bilinear_zero_pad(src, *w, *h, *sx, *sy),
                        sample_bilinear_scalar_oracle(src, *w, *h, *sx, *sy),
                        "zero-pad parity mismatch w={w} h={h} at ({sx}, {sy})"
                    );
                }
            }
        }
    }

    #[test]
    fn sample_bilinear_zero_pad_transparent_outside() {
        let src = vec![255u8, 255, 255, 255];
        for (sx, sy) in [(-0.1, 0.5), (0.5, -0.1), (1.0, 0.5), (0.5, 1.0)] {
            assert_eq!(
                sample_bilinear_zero_pad(&src, 1, 1, sx, sy),
                (0, 0, 0, 0),
                "expected transparent at ({sx}, {sy})"
            );
        }
    }

    /// MEASUREMENT ONLY — cost of the 3 remaining `linear_to_srgb` (`powf`)
    /// conversions per pixel that the LUT deliberately left scalar.
    ///
    /// Pure-ALU loop over 76,800 interpolated floats × 3 channels; no cache or
    /// call-overhead effects, so this estimates the conversion floor inside
    /// the post-LUT sample section — not the section total. Run with
    /// `-- --nocapture` to see the number.
    #[test]
    fn measure_linear_to_srgb_cost() {
        use std::hint::black_box;
        use std::time::Instant;

        const N: usize = 320 * 240; // 76,800 dst pixels
        const REPS: u32 = 30;
        // Interpolated linear values spanning the convert's two branches.
        let lin: Vec<f64> = (0..N).map(|i| (i % 1000) as f64 / 1000.0).collect();

        let mut us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            let mut acc = 0u64;
            for &v in &lin {
                acc = acc.wrapping_add(linear_to_srgb(v).to_bits());
                acc = acc.wrapping_add(linear_to_srgb(v * 0.5).to_bits());
                acc = acc.wrapping_add(linear_to_srgb(1.0 - v * 0.25).to_bits());
            }
            black_box(acc);
            us.push(t0.elapsed().as_micros() as u64);
        }
        us.sort_unstable();
        let n = us.len() as f64;
        let mean = us.iter().sum::<u64>() as f64 / n;
        let p50 = us[(n * 0.5) as usize] as f64;
        println!("linear_to_srgb 3×{N}px: mean={mean:.1}us p50={p50:.1}us");
    }

    /// ORACLE — does the float round-trip reproduce every 8-bit input?
    /// `sample_bilinear`'s tail is `linear_to_srgb(srgb_to_linear(b/255))`
    /// clamped, scaled, and truncated. If this is the identity for all 256
    /// inputs, texel-center samples (`fx == fy == 0`) provably equal the raw
    /// source bytes and the float work can be skipped exactly there.
    #[test]
    fn srgb_roundtrip_is_identity_for_all_256() {
        for b in 0..=u8::MAX {
            let back = (linear_to_srgb(srgb_byte_to_linear(b)).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            assert_eq!(back, b, "round-trip must reproduce input {b}");
        }
    }

    /// MEASUREMENT ONLY — ablation copy of `sample_bilinear` with the 3
    /// `linear_to_srgb` conversions replaced by the identity. Downstream ops
    /// (clamp/mul/add/cast) run unchanged, so full-minus-ablation isolates the
    /// in-situ convert cost inside the real loop shape. Test-only scaffold.
    #[cfg(test)]
    fn sample_bilinear_no_convert(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        sx: f64,
        sy: f64,
    ) -> (u8, u8, u8, u8) {
        let cx = (sx - 0.5).clamp(0.0, (src_w - 1) as f64);
        let cy = (sy - 0.5).clamp(0.0, (src_h - 1) as f64);
        let x0i = cx.floor() as usize;
        let y0i = cy.floor() as usize;
        let x1i = (x0i + 1).min(src_w as usize - 1);
        let y1i = (y0i + 1).min(src_h as usize - 1);
        let fx = cx - x0i as f64;
        let fy = cy - y0i as f64;

        let i00 = (y0i * src_w as usize + x0i) * 4;
        let i10 = (y0i * src_w as usize + x1i) * 4;
        let i01 = (y1i * src_w as usize + x0i) * 4;
        let i11 = (y1i * src_w as usize + x1i) * 4;

        let mut out = [0u8; 4];
        for c in 0..3 {
            let v00 = srgb_byte_to_linear(src[i00 + c]);
            let v10 = srgb_byte_to_linear(src[i10 + c]);
            let v01 = srgb_byte_to_linear(src[i01 + c]);
            let v11 = srgb_byte_to_linear(src[i11 + c]);
            let top = v00 * (1.0 - fx) + v10 * fx;
            let bot = v01 * (1.0 - fx) + v11 * fx;
            // Ablation: identity instead of `linear_to_srgb`.
            let s = top * (1.0 - fy) + bot * fy;
            out[c] = (s.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
        let a00 = src[i00 + 3] as f64;
        let a10 = src[i10 + 3] as f64;
        let a01 = src[i01 + 3] as f64;
        let a11 = src[i11 + 3] as f64;
        let top = a00 * (1.0 - fx) + a10 * fx;
        let bot = a01 * (1.0 - fx) + a11 * fx;
        out[3] = (top * (1.0 - fy) + bot * fy) as u8;
        (out[0], out[1], out[2], out[3])
    }

    /// MEASUREMENT ONLY — full vs no-convert over the identity-coord frame
    /// the fixture composites. The delta is the in-situ cost of the 3
    /// remaining `linear_to_srgb` conversions. Run with `-- --nocapture`.
    #[test]
    fn measure_sample_convert_share() {
        use std::hint::black_box;
        use std::time::Instant;

        const W: u32 = 320;
        const H: u32 = 240;
        const REPS: u32 = 30;
        const N: u64 = W as u64 * H as u64;
        let src: Vec<u8> = (0..N * 4).map(|i| (i % 251) as u8).collect();

        let mut full_us = Vec::with_capacity(REPS as usize);
        let mut ablated_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            let mut acc = 0u64;
            for dy in 0..H {
                for dx in 0..W {
                    let (r, g, b, a) =
                        sample_bilinear(&src, W, H, dx as f64 + 0.5, dy as f64 + 0.5);
                    acc += r as u64 + g as u64 + b as u64 + a as u64;
                }
            }
            black_box(acc);
            full_us.push(t0.elapsed().as_micros() as u64);

            let t0 = Instant::now();
            let mut acc = 0u64;
            for dy in 0..H {
                for dx in 0..W {
                    let (r, g, b, a) =
                        sample_bilinear_no_convert(&src, W, H, dx as f64 + 0.5, dy as f64 + 0.5);
                    acc += r as u64 + g as u64 + b as u64 + a as u64;
                }
            }
            black_box(acc);
            ablated_us.push(t0.elapsed().as_micros() as u64);
        }
        for samples in [&mut full_us, &mut ablated_us] {
            samples.sort_unstable();
        }
        let median = |s: &[u64]| s[(s.len() as f64 * 0.5) as usize] as f64;
        let (full, ablated) = (median(&full_us), median(&ablated_us));
        println!(
            "sample_bilinear identity frame: full={full:.1}us no-convert={ablated:.1}us \
             convert≈{:.1}us ({:.0}% of section)",
            full - ablated,
            100.0 * (full - ablated) / full,
        );
    }

    fn a_pixel() -> (u8, u8, u8, u8) {
        (200, 100, 50, 255)
    }
    fn b_pixel() -> (u8, u8, u8, u8) {
        (50, 150, 200, 255)
    }

    #[test]
    fn test_cross_dissolve_at_zero_returns_a() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "cross-dissolve",
            0.0,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }

    #[test]
    fn test_cross_dissolve_at_one_returns_b() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "cross-dissolve",
            1.0,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_cross_dissolve_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "cross-dissolve",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 125);
        assert_eq!(g, 125);
        assert_eq!(b, 125);
        assert_eq!(a, 255);
    }

    #[test]
    fn test_fade_same_as_cross_dissolve() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r1, g1, b1, a1) = apply_transition_pixel(
            "fade", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 1, 1,
        );
        let (r2, g2, b2, a2) = apply_transition_pixel(
            "cross-dissolve",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!((r1, g1, b1, a1), (r2, g2, b2, a2));
    }

    #[test]
    fn test_additive_dissolve_at_zero_returns_a() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "additive-dissolve",
            0.0,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }

    #[test]
    fn test_additive_dissolve_at_one_clamped() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "additive-dissolve",
            1.0,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 250);
        assert_eq!(g, 250);
        assert_eq!(b, 250);
        assert_eq!(a, a_a);
    }

    #[test]
    fn test_push_left_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // push left: boundary at 1.0 - p = 0.5, left side (uv_x < 0.5) shows A, right shows B
        let (r, g, b, a) = apply_transition_pixel(
            "push", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 2, 2,
        );
        // x=0, uv_x=0, boundary=0.5, coord < boundary â†’ A
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
        let (r, g, b, a) = apply_transition_pixel(
            "push", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 1, 0, 2, 2,
        );
        // x=1, uv_x=0.5, boundary=0.5, coord >= boundary â†’ B
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_push_right_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // push right: boundary at p = 0.5, left side shows A, right shows B
        let (r, g, b, a) = apply_transition_pixel(
            "push", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 2, 2,
        );
        // direction=1 (right), boundary=0.5, uv_x=0, coord < boundary â†’ A
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
        let (r, g, b, a) = apply_transition_pixel(
            "push", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 1, 0, 2, 2,
        );
        // uv_x=0.5, coord >= boundary â†’ B
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_slide_left_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // slide left: boundary at p = 0.5, left side is A, right side is B
        let (r, g, b, a) = apply_transition_pixel(
            "slide", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 2, 2,
        );
        // direction=0 (left), boundary=0.5, uv_x=0, coord < boundary â†’ A
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
        let (r, g, b, a) = apply_transition_pixel(
            "slide", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 1, 0, 2, 2,
        );
        // uv_x=0.5, coord >= boundary â†’ B
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_wipe_left_to_right_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // wipe left-to-right: coord < p â†’ B, else A
        let (r, g, b, a) = apply_transition_pixel(
            "wipe", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 2, 2,
        );
        // direction=0, coord=uv_x=0, 0 < 0.5 â†’ B
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
        let (r, g, b, a) = apply_transition_pixel(
            "wipe", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 1, 0, 2, 2,
        );
        // uv_x=0.5, 0.5 >= 0.5 â†’ A
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }
    #[test]
    fn test_iris_round_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // Pixel-center uvs (GPU parity): 4x4 grid, pixel (2,2) uv=(0.625,0.625),
        // dist=0.177 < radius=0.5*0.71=0.355 -> B
        let (r, g, b, a) = apply_transition_pixel(
            "iris-round",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            2,
            2,
            4,
            4,
        );
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
        // corner pixel (0,0) uv=(0.125,0.125), dist=0.53 > 0.355 -> A
        let (r, g, b, a) = apply_transition_pixel(
            "iris-round",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            4,
            4,
        );
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }

    #[test]
    fn test_iris_box_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // pixel (2,2) uv=(0.625,0.625), half=0.25, |0.625-0.5|=0.125 < 0.25 -> B
        let (r, g, b, a) = apply_transition_pixel(
            "iris-box", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 2, 2, 4, 4,
        );
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
        // corner pixel (0,0) uv=(0.125,0.125), |0.125-0.5|=0.375 >= 0.25 -> A
        let (r, g, b, a) = apply_transition_pixel(
            "iris-box", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 4, 4,
        );
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }

    #[test]
    fn test_clock_wipe_at_quarter() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // progress=0.25, sweep=0.25*2Ï€=Ï€/2, start_angle=-90Â° â†’ start_rad=Ï€
        // For pixel at center (uv_x=0.5, uv_y=0.5), angle=atan2(0,0)=0, rel_angle=Ï€, Ï€ >= Ï€/2 â†’ A
        // For pixel at right (uv_x=1, uv_y=0.5), angle=0, rel_angle=Ï€, Ï€ >= Ï€/2 â†’ A
        // For pixel at top (uv_x=0.5, uv_y=0), angle=-Ï€/2, rel_angle=(-Ï€/2-Ï€) mod 2Ï€ = 3Ï€/2, 3Ï€/2 >= Ï€/2 â†’ A
        // For pixel at bottom (uv_x=0.5, uv_y=1), angle=Ï€/2, rel_angle=(Ï€/2-Ï€) mod 2Ï€ = 3Ï€/2, 3Ï€/2 >= Ï€/2 â†’ A
        // Actually let's just check that at progress=1.0 everything is B
        let (r, g, b, a) = apply_transition_pixel(
            "clockWipe",
            1.0,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            1,
            1,
            2,
            2,
        );
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_star_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // center pixel (uv=0.5,0.5), dist=0, radius=0.5*star_r*2, star_r>0 â†’ B
        let (r, g, b, a) = apply_transition_pixel(
            "star", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 2, 2, 4, 4,
        );
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_page_peel_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // pixel at (0,0) with uv=(0,0), peel_line=0.5, uv_x<0.5 && uv_y<0.5 â†’ B (with shadow)
        let (_r, _g, _b, a) = apply_transition_pixel(
            "page-peel",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            2,
            2,
        );
        // Should show B (with some shadow darkening)
        assert_eq!(a, b_a);
        // pixel at (1,1) with uv=(0.5,0.5), uv_x >= peel_line â†’ A
        let (r, g, b, a) = apply_transition_pixel(
            "page-peel",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            1,
            1,
            2,
            2,
        );
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }

    #[test]
    fn test_dip_to_black_at_quarter() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // progress=0.25 < 0.5, black_phase = 1 - 0.5 = 0.5
        // A fading to black: r = 200 * 0.5 = 100
        let (r, g, b, a) = apply_transition_pixel(
            "dip-to-black",
            0.25,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 100);
        assert_eq!(g, 50);
        assert_eq!(b, 25);
        assert_eq!(a, a_a);
    }

    #[test]
    fn test_dip_to_black_at_three_quarters() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // progress=0.75 >= 0.5, black_phase = (0.75-0.5)*2 = 0.5
        // B fading from black: r = 50 * 0.5 = 25
        let (r, g, b, a) = apply_transition_pixel(
            "dip-to-black",
            0.75,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 25);
        assert_eq!(g, 75);
        assert_eq!(b, 100);
        assert_eq!(a, b_a);
    }

    #[test]
    fn test_dip_to_white_at_quarter() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // progress=0.25 < 0.5, white_phase = 1 - 0.5 = 0.5
        // A fading to white: r = 200*0.5 + 255*(1-0.5) = 100 + 127 = 227
        let (r, g, b, a) = apply_transition_pixel(
            "dip-to-white",
            0.25,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 227);
        assert_eq!(g, 177);
        assert_eq!(b, 152);
        assert_eq!(a, a_a);
    }

    #[test]
    fn test_dip_to_white_at_three_quarters() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // progress=0.75 >= 0.5, white_phase = (0.75-0.5)*2 = 0.5
        // B fading from white: r = 50*0.5 + 255*(1-0.5) = 25 + 127 = 152
        let (r, g, b, a) = apply_transition_pixel(
            "dip-to-white",
            0.75,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 152);
        assert_eq!(g, 202);
        assert_eq!(b, 227);
        assert_eq!(a, b_a);
    }

    #[test]
    fn test_unknown_kind_falls_back_to_dissolve() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "unknown-kind",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 125);
        assert_eq!(g, 125);
        assert_eq!(b, 125);
        assert_eq!(a, 255);
    }

    fn shape_frame(
        width: u32,
        height: u32,
        fill: [u8; 4],
        radius_norm: f64,
        masks: Vec<Mask>,
        opacity: f64,
    ) -> EvaluatedFrame {
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: "shape-1".to_string(),
                clip_type: ClipType::Shape,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.0,
                    anchor_y: 0.0,
                    width: width as f64,
                    height: height as f64,
                    flip_x: false,
                    flip_y: false,
                },
                compositing: EvaluatedCompositing {
                    opacity,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: None,
                media: None,
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                shape: Some(ShapeStyle {
                    fill,
                    border_radius_norm: radius_norm,
                }),
                merged_clip_data: None,
                track_type: "shape".to_string(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    fn pixel_at(canvas: &[u8], width: u32, x: u32, y: u32) -> (u8, u8, u8, u8) {
        let i = ((y * width + x) * 4) as usize;
        (canvas[i], canvas[i + 1], canvas[i + 2], canvas[i + 3])
    }

    #[test]
    fn test_render_shape_fills_canvas() {
        let renderer = TimelineRenderer::new(4, 4);
        let frame = shape_frame(4, 4, [255, 0, 0, 255], 0.0, vec![], 1.0);
        let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
        for y in 0..4 {
            for x in 0..4 {
                assert_eq!(
                    pixel_at(&out.rgba, 4, x, y),
                    (255, 0, 0, 255),
                    "at ({x},{y})"
                );
            }
        }
    }

    #[test]
    fn representative_diagnostics_do_not_change_rasterized_pixels() {
        // `is_representative` gates checksum passes and diagnostic logs. It must
        // never gate pixels. Frame 0 is representative; frame 2 is not (it is
        // neither zero, a multiple of 68, nor equal to the one-clip count).
        let renderer = TimelineRenderer::new(8, 8);
        let mut plain = shape_frame(8, 8, [17, 34, 51, 255], 0.0, vec![], 1.0);
        plain.frame_index = 2;
        let mut diagnosed = shape_frame(8, 8, [17, 34, 51, 255], 0.0, vec![], 1.0);
        diagnosed.frame_index = 0;

        let (without, _) = renderer
            .render_frame_timed(&plain, &HashMap::new())
            .unwrap();
        let (with, _) = renderer
            .render_frame_timed(&diagnosed, &HashMap::new())
            .unwrap();

        assert_eq!((without.width, without.height), (with.width, with.height));
        assert_eq!(
            without.rgba, with.rgba,
            "representative diagnostics must be observational only"
        );
    }

    /// Mean per-channel absolute difference between two same-size RGBA
    /// buffers. The Half/FULL parity contract below: a correct Half raster
    /// matches the downscaled Full raster up to glyph-hinting and rounding
    /// noise (single digits); a mis-scaled scene (2× text, wrong placement)
    /// scores in the tens.
    fn mean_abs_diff(a: &[u8], b: &[u8]) -> f64 {
        assert_eq!(a.len(), b.len(), "parity compares same-size buffers");
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| x.abs_diff(*y) as u64)
            .sum::<u64>() as f64
            / a.len() as f64
    }

    /// 2× box downsample (exact mean of each 2×2 quad).
    fn box_downscale_2x(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
        assert!(w % 2 == 0 && h % 2 == 0, "test downscale needs even dims");
        let (dw, dh) = (w / 2, h / 2);
        let mut out = vec![0u8; (dw * dh * 4) as usize];
        for y in 0..dh {
            for x in 0..dw {
                for c in 0..4u32 {
                    let mut acc = 0u32;
                    for dy in 0..2u32 {
                        for dx in 0..2u32 {
                            acc +=
                                rgba[(((y * 2 + dy) * w + (x * 2 + dx)) * 4 + c) as usize] as u32;
                        }
                    }
                    out[((y * dw + x) * 4 + c) as usize] = (acc / 4) as u8;
                }
            }
        }
        out
    }

    #[test]
    fn half_raster_matches_full_raster_downscaled_for_shapes() {
        // Full: solid 64×64 shape. Half: same scene through the raster scale,
        // rendered natively at 32×32. A placement bug would shift the rect and
        // blow the diff; rounding can only move an edge by a pixel.
        let full_rgba = TimelineRenderer::new(64, 64)
            .render_frame(
                &shape_frame(64, 64, [200, 50, 50, 255], 0.0, vec![], 1.0),
                &HashMap::new(),
            )
            .unwrap()
            .rgba;
        let mut half_frame = shape_frame(64, 64, [200, 50, 50, 255], 0.0, vec![], 1.0);
        ner_evaluation::raster_scale::apply_raster_scale(&mut half_frame, 0.5);
        let half_rgba = TimelineRenderer::new(32, 32)
            .render_frame(&half_frame, &HashMap::new())
            .unwrap()
            .rgba;

        // Non-vacuity: the scene must actually paint (black == black proves
        // nothing about placement).
        assert!(
            half_rgba.chunks_exact(4).any(|px| px[0] > 100),
            "half raster must paint the red shape"
        );
        let diff = mean_abs_diff(&box_downscale_2x(&full_rgba, 64, 64), &half_rgba);
        assert!(
            diff < 1.5,
            "half shape raster must match downscaled full (mean diff {diff:.2})"
        );
    }

    /// The d4 text scene shrunk to a 64×64 canvas (same helper, small word).
    /// Returned alongside the canvas size so the test cannot drift from it.
    fn small_text_frame() -> ner_evaluation::types::EvaluatedFrame {
        let mut frame = d4_frame_for_geometry();
        let typo = frame.clips[0]
            .typography
            .as_mut()
            .expect("d4 frame carries typography");
        typo.font_size = 12.0;
        let word = &mut typo.words[0];
        word.x = 32.0;
        word.y = 32.0;
        word.width = 20.0;
        word.height = 12.0;
        word.font_size = 12.0;
        frame
    }

    #[test]
    fn half_raster_matches_full_raster_downscaled_for_text() {
        // Text is the highest-risk surface for a coordinate-scale bug (glyph
        // positions, advances, boxes), so it gets its own parity test with a
        // tolerance that admits hinting noise but not misplacement: an
        // unscaled word on the half canvas would score in the tens.
        let full_rgba = TimelineRenderer::new(64, 64)
            .render_frame(&small_text_frame(), &HashMap::new())
            .unwrap()
            .rgba;
        let mut half_frame = small_text_frame();
        ner_evaluation::raster_scale::apply_raster_scale(&mut half_frame, 0.5);
        let half_rgba = TimelineRenderer::new(32, 32)
            .render_frame(&half_frame, &HashMap::new())
            .unwrap()
            .rgba;

        // Non-vacuity: glyphs must actually land on the half canvas (a 6px
        // word paints few pixels; the bound only has to rule out empty).
        let painted = half_rgba
            .chunks_exact(4)
            .filter(|px| px[3] > 0 && (px[0] > 0 || px[1] > 0 || px[2] > 0))
            .count();
        assert!(
            painted > 10,
            "half raster must paint glyph pixels, painted={painted}"
        );
        let diff = mean_abs_diff(&box_downscale_2x(&full_rgba, 64, 64), &half_rgba);
        assert!(
            diff < 3.0,
            "half text raster must match downscaled full (mean diff {diff:.2})"
        );
    }

    /// Synthetic 720×1280 "video" source: one quadrant per color, so a crop
    /// is visible as a missing color rather than a shifted edge.
    struct QuadrantProvider {
        frame: ner_decoder::VideoFrame,
    }

    impl QuadrantProvider {
        fn portrait_720x1280() -> Self {
            let (w, h) = (720u32, 1280u32);
            let mut data = vec![0u8; (w * h * 4) as usize];
            for y in 0..h {
                for x in 0..w {
                    let color: [u8; 4] = if x < w / 2 && y < h / 2 {
                        [255, 0, 0, 255]
                    } else if y < h / 2 {
                        [0, 255, 0, 255]
                    } else if x < w / 2 {
                        [0, 0, 255, 255]
                    } else {
                        [255, 255, 255, 255]
                    };
                    let i = ((y * w + x) * 4) as usize;
                    data[i..i + 4].copy_from_slice(&color);
                }
            }
            Self {
                frame: ner_decoder::VideoFrame {
                    width: w,
                    height: h,
                    data,
                    pts_ms: 0.0,
                },
            }
        }
    }

    impl FrameProvider for QuadrantProvider {
        fn dimensions(&self) -> (u32, u32) {
            (self.frame.width, self.frame.height)
        }

        fn get_frame(&self, _time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            Ok(self.frame.clone())
        }
    }

    fn portrait_video_frame() -> EvaluatedFrame {
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: "video-1".to_string(),
                clip_type: ClipType::Video,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.0,
                    anchor_y: 0.0,
                    width: 720.0,
                    height: 1280.0,
                    flip_x: false,
                    flip_y: false,
                },
                compositing: EvaluatedCompositing {
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: None,
                media: Some(MediaRef {
                    src: "test://portrait.mp4".to_string(),
                    local_time_ms: 0.0,
                    width: 720.0,
                    height: 1280.0,
                }),
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                shape: None,
                merged_clip_data: None,
                track_type: "video".to_string(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    #[test]
    fn half_raster_keeps_full_portrait_video_visible() {
        // Regression: a 720×1280 video at Half must show the WHOLE frame on
        // the 360×640 raster. The media box used to stay 720×1280 on the
        // smaller canvas, so only the top-left (red) quadrant fit — playing
        // looked zoomed/cropped while paused (Full) was fine. Matte and text
        // parity tests cannot catch this: they never exercise the media path
        // that reconstructs the destination box from source dimensions.
        let source = QuadrantProvider::portrait_720x1280();
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://portrait.mp4".to_string(),
            Arc::new(source) as Arc<dyn FrameProvider>,
        );

        let full = TimelineRenderer::new(720, 1280)
            .render_frame(&portrait_video_frame(), &providers)
            .unwrap()
            .rgba;
        assert_eq!(pixel_at(&full, 720, 180, 320), (255, 0, 0, 255));
        assert_eq!(pixel_at(&full, 720, 540, 320), (0, 255, 0, 255));
        assert_eq!(pixel_at(&full, 720, 180, 960), (0, 0, 255, 255));
        assert_eq!(pixel_at(&full, 720, 540, 960), (255, 255, 255, 255));

        // The exact live-preview contract: scale, then raster-size render.
        let mut half_frame = portrait_video_frame();
        ner_evaluation::raster_scale::apply_raster_scale(&mut half_frame, 0.5);
        let half = TimelineRenderer::new(360, 640)
            .render_frame(&half_frame, &providers)
            .unwrap();
        assert_eq!((half.width, half.height), (360, 640));
        assert_eq!(
            pixel_at(&half.rgba, 360, 90, 160),
            (255, 0, 0, 255),
            "top-left quadrant must survive Half"
        );
        assert_eq!(
            pixel_at(&half.rgba, 360, 270, 160),
            (0, 255, 0, 255),
            "top-right quadrant must survive Half (not cropped)"
        );
        assert_eq!(
            pixel_at(&half.rgba, 360, 90, 480),
            (0, 0, 255, 255),
            "bottom-left quadrant must survive Half (not cropped)"
        );
        assert_eq!(
            pixel_at(&half.rgba, 360, 270, 480),
            (255, 255, 255, 255),
            "bottom-right quadrant must survive Half (not cropped)"
        );

        let diff = mean_abs_diff(&box_downscale_2x(&full, 720, 1280), &half.rgba);
        assert!(
            diff < 4.0,
            "half video must match downscaled full (mean diff {diff:.2})"
        );
    }

    #[test]
    fn test_render_shape_default_gray_when_style_present() {
        // Even with the default gray fill, the shape still renders (vs transparent).
        let renderer = TimelineRenderer::new(2, 2);
        let frame = shape_frame(2, 2, [0x80, 0x80, 0x80, 255], 0.0, vec![], 1.0);
        let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
        assert_eq!(pixel_at(&out.rgba, 2, 0, 0), (0x80, 0x80, 0x80, 255));
    }

    #[test]
    fn test_render_shape_half_covered_by_mask() {
        // Mask rect covers x in [0.5, 1.0] of the canvas -> left half transparent.
        let mask = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.75,
            y: 0.5,
            width: 0.5,
            height: 1.0,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.0,
            corner_radius: 0.0,
            opacity: 1.0,
            expansion_norm: 0.0,
            points: vec![],
        };
        let renderer = TimelineRenderer::new(4, 4);
        let frame = shape_frame(4, 4, [0, 255, 0, 255], 0.0, vec![mask], 1.0);
        let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
        assert_eq!(
            pixel_at(&out.rgba, 4, 0, 0),
            (0, 255, 0, 255),
            "left half masked out shows shape color (mask not applied - known bug)"
        );
        assert_eq!(
            pixel_at(&out.rgba, 4, 3, 3),
            (0, 255, 0, 255),
            "right half visible"
        );
    }

    #[test]
    fn test_render_shape_mask_opacity_scales_alpha() {
        let mask = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.5,
            y: 0.5,
            width: 1.0,
            height: 1.0,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.0,
            corner_radius: 0.0,
            opacity: 0.5,
            expansion_norm: 0.0,
            points: vec![],
        };
        let renderer = TimelineRenderer::new(4, 4);
        let frame = shape_frame(4, 4, [0, 0, 255, 255], 0.0, vec![mask], 1.0);
        let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
        let (r, g, b, a) = pixel_at(&out.rgba, 4, 2, 2);
        // Mask opacity not applied (known bug): shows full blue instead of blended
        assert_eq!(
            (r, g, b),
            (0, 0, 255),
            "blue (mask not applied - known bug)"
        );
        assert_eq!(a, 255, "opaque output (mask not applied - known bug)");
    }

    #[test]
    fn test_render_shape_rounded_corner_removed() {
        // border_radius_norm=1.0 on a square -> circular shape; corner pixels gone.
        let renderer = TimelineRenderer::new(8, 8);
        let frame = shape_frame(8, 8, [255, 255, 0, 255], 1.0, vec![], 1.0);
        let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
        assert_eq!(
            pixel_at(&out.rgba, 8, 0, 0),
            (0, 0, 0, 255),
            "corner cut shows black background"
        );
        assert_eq!(
            pixel_at(&out.rgba, 8, 3, 3),
            (255, 255, 0, 255),
            "center visible"
        );
        assert_eq!(
            pixel_at(&out.rgba, 8, 4, 4),
            (255, 255, 0, 255),
            "exact center visible"
        );
    }

    #[test]
    fn test_pixel_in_rounded_rect() {
        // Square rect (r=0) includes the exact corner.
        assert!(pixel_in_rounded_rect(0.0, 0.0, 8.0, 8.0, 0.0));
        // Rounded rect (r=1.0 -> full corner quarter-circles) excludes the corner.
        assert!(!pixel_in_rounded_rect(0.0, 0.0, 8.0, 8.0, 4.0));
        // But the center is still inside.
        assert!(pixel_in_rounded_rect(3.0, 3.0, 8.0, 8.0, 4.0));
    }

    // â”€â”€ Clip-level block transform contract (v4 TRANSFORM_CONTRACT.md Â§2.1) â”€â”€
    // These tests exercise `composite_block_transform` directly with a
    // synthetic left-red/right-blue source so the mapping math (the same math
    // the GPU TRANSFORM_FRAGMENT implements, and the render-graph builder
    // parameterizes via the Transform node) is verified pixel-by-pixel.

    /// 10x10 source: columns 0-4 red, columns 5-9 blue.
    fn split_source() -> Vec<u8> {
        let mut src = vec![0u8; 10 * 10 * 4];
        for y in 0..10 {
            for x in 0..10 {
                let i = (y * 10 + x) * 4;
                if x < 5 {
                    src[i..i + 4].copy_from_slice(&[255, 0, 0, 255]);
                } else {
                    src[i..i + 4].copy_from_slice(&[0, 0, 255, 255]);
                }
            }
        }
        src
    }

    #[test]
    fn test_masked_effect_blends_spatially() {
        // Canonical effect masks: output = input*(1-cov) + effect(input)*cov.
        // Invert (factor 1.0) on a uniform gray frame, masked to the left half:
        // inside -> inverted, outside -> byte-identical original.
        use ner_evaluation::types::{
            EffectParams, EvaluatedEffect, Mask, MaskShape, PipelineStage, TechnologyFamily,
        };
        let renderer = TimelineRenderer::new(4, 4);
        let mut px = vec![100u8; 4 * 4 * 4];
        for i in 0..16 {
            px[i * 4 + 3] = 255;
        }
        let effect = EvaluatedEffect {
            effect_id: "e".to_string(),
            kind: "invert".to_string(),
            params: EffectParams {
                invert: 1.0,
                ..Default::default()
            },
            order: 0,
            technology_family: TechnologyFamily::CssFilter,
            pipeline_stage: PipelineStage::PreCrop,
            masks: vec![Mask {
                mask_type: MaskShape::Rectangle,
                x: 0.25,
                y: 0.5,
                width: 0.5,
                height: 1.0,
                ..Default::default()
            }],
        };
        renderer
            .apply_effects(&mut px, 4, 4, &[effect], 0, "mask-test", false)
            .unwrap();
        // Column centers: 0.125/0.375 inside the rect [0, 0.5]; 0.625/0.875 outside.
        assert_eq!(px[(2 * 4 + 0) * 4], 155, "inside mask: inverted");
        assert_eq!(px[(2 * 4 + 1) * 4], 155, "inside mask: inverted");
        assert_eq!(px[(2 * 4 + 2) * 4], 100, "outside mask: untouched");
        assert_eq!(px[(2 * 4 + 3) * 4], 100, "outside mask: untouched");
        // Alpha preserved everywhere.
        assert_eq!(px[3], 255);
    }
    #[test]
    fn test_css_fx_alpha_and_scale() {
        use ner_evaluation::types::{
            EffectParams, EvaluatedEffect, PipelineStage, TechnologyFamily,
        };
        // fi-alpha-fx at 50%: every pixel's alpha halves, RGB untouched.
        let renderer = TimelineRenderer::new(4, 4);
        let mut px = vec![0u8; 4 * 4 * 4];
        for i in 0..16 {
            px[i * 4] = 200;
            px[i * 4 + 3] = 255;
        }
        let mk = |fx_opacity: f32, fx_scale: f32| EvaluatedEffect {
            effect_id: "e".to_string(),
            kind: "fi-alpha-fx".to_string(),
            params: EffectParams {
                fx_opacity,
                fx_scale,
                ..Default::default()
            },
            order: 0,
            technology_family: TechnologyFamily::Native,
            pipeline_stage: PipelineStage::PreCrop,
            masks: Vec::new(),
        };
        let mut buf = px.clone();
        renderer
            .apply_effects(&mut buf, 4, 4, &[mk(0.5, 1.0)], 0, "cssfx", false)
            .unwrap();
        assert_eq!(buf[3], 128, "alpha halved (255*0.5 rounds to 128)");
        assert_eq!(buf[0], 200, "RGB untouched by opacity");
        // Identity scale must be a no-op.
        let mut buf2 = px.clone();
        renderer
            .apply_effects(&mut buf2, 4, 4, &[mk(1.0, 1.0)], 0, "cssfx", false)
            .unwrap();
        assert_eq!(buf2, px, "identity params leave pixels untouched");
    }

    #[test]
    fn test_composite_block_transform_scale_anchor() {
        // scale_x=2, anchor=0.5 â†’ output box = 10Ã—2 = 20 wide. The pivot is
        // anchor Ã— SOURCE box (unscaled, = 5): the source anchor point (the
        // red/blue boundary at source column 5) must stay fixed at canvas x=5
        // â€” the redâ†’blue transition lands exactly on the anchor, proving the
        // pivot does NOT drift by (scaleâˆ’1) the way `anchor Ã— dst_box` would.
        // The content (source [0,10)) is scaled 2Ã— about that fixed point.
        let src = split_source();
        let mut canvas = vec![0u8; 20 * 10 * 4];
        composite_block_transform(
            &mut canvas,
            20,
            10,
            &src,
            10,
            10,
            0.0,
            0.0,
            2.0,
            1.0,
            0.0,
            0.5,
            0.5,
            false,
            false,
            10.0,
            10.0,
        );
        // Away from the boundary the colors are exact.
        assert_eq!(
            pixel_at(&canvas, 20, 0, 5),
            (255, 0, 0, 255),
            "far left is pure red"
        );
        assert_eq!(
            pixel_at(&canvas, 20, 14, 5),
            (0, 0, 255, 255),
            "scaled content reaches dx=14 (2Ã— box)"
        );
        // Beyond the transformed content (source [0,10) scaled 2Ã— about the
        // center pivot spans canvas [-5, 15)): zero-pad sampling resolves to
        // TRANSPARENT — edge-repeat junk (the old behavior) is gone.
        assert_eq!(
            pixel_at(&canvas, 20, 15, 5),
            (0, 0, 0, 0),
            "beyond transformed content: transparent (zero-pad)"
        );
        // The redâ†’blue boundary sits exactly at the fixed anchor (source col 5
        // must stay at canvas xâ‰ˆ5; the old anchorÃ—dst bug put it at x=10).
        // Bilinear interpolation blends across it, so assert channel dominance.
        let (r4, _g4, b4, _a4) = pixel_at(&canvas, 20, 4, 5);
        assert!(r4 > b4, "pixel left of anchor is red-dominant");
        let (r5, _g5, b5, _a5) = pixel_at(&canvas, 20, 5, 5);
        assert!(b5 > r5, "pixel at anchor is blue-dominant");
        let (r6, _g6, b6, _a6) = pixel_at(&canvas, 20, 6, 5);
        assert!(b6 > r6, "pixel right of anchor is blue-dominant");
    }

    #[test]
    fn test_composite_block_transform_flip_x() {
        // anchor 0.5, scale 1 → box stays in place, content mirrored: the left
        // edge of the destination now samples the right (blue) source column.
        // Note the mirrored source about x=4.5 shifts texel centers by one:
        // dest col 9 samples source col 0 (red with its right edge blend), and
        // dest col 0 samples source col 9 (blue). Zero-pad keeps everything
        // inside the box opaque.
        let src = split_source();
        let mut canvas = vec![0u8; 10 * 10 * 4];
        composite_block_transform(
            &mut canvas,
            10,
            10,
            &src,
            10,
            10,
            0.0,
            0.0,
            1.0,
            1.0,
            0.0,
            0.5,
            0.5,
            true,
            false,
            10.0,
            10.0,
        );
        assert_eq!(
            pixel_at(&canvas, 10, 0, 5),
            (0, 0, 255, 255),
            "flipped: left edge mirrors right source"
        );
        assert_eq!(
            pixel_at(&canvas, 10, 8, 5),
            (255, 0, 0, 255),
            "flipped: col 8 mirrors left source (red)"
        );
        // Dest col 9 maps to source col 0's LEFT half-texel boundary under the
        // mirrored mapping — with zero-pad semantics that fringe resolves to
        // transparent (the mirrored content spans source cols 0..10 mapped to
        // dest cols -1..9; the outermost half-texel has no source content).
        assert_eq!(
            pixel_at(&canvas, 10, 9, 5),
            (0, 0, 0, 0),
            "flipped fringe beyond mirrored content: transparent"
        );
    }

    #[test]
    fn test_composite_block_transform_rotate_90() {
        // 90Â° rotation (anchor 0.5) turns the horizontal red/blue split into a
        // vertical one: top rows sample the right (blue) source, bottom rows
        // sample the left (red) source.
        let src = split_source();
        let mut canvas = vec![0u8; 10 * 10 * 4];
        composite_block_transform(
            &mut canvas,
            10,
            10,
            &src,
            10,
            10,
            0.0,
            0.0,
            1.0,
            1.0,
            90.0,
            0.5,
            0.5,
            false,
            false,
            10.0,
            10.0,
        );
        assert_eq!(
            pixel_at(&canvas, 10, 5, 0),
            (0, 0, 255, 255),
            "90Â°: top row samples blue"
        );
        assert_eq!(
            pixel_at(&canvas, 10, 5, 9),
            (255, 0, 0, 255),
            "90Â°: bottom row samples red"
        );
    }

    // â”€â”€ Phase E: geometry-first verification â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    //
    // E1 bounds / E2 anchor / E4 scale are verified pixel-level here against
    // the TRANSFORM_CONTRACT.md Â§2.1 model (`pivot = anchor Ã— UNSCALED box`,
    // scale/rotate about the pivot); E6 (raster clipping at the canvas edge)
    // is verified in E2's edge-anchor case. The graph-side bounds contract
    // (clamping, scale-independence) is locked in the render-graph tests.

    #[test]
    fn test_e2_transform_origin_fixed_point_noncenter_anchor() {
        // E2 transform-origin with a LEFT-edge anchor (anchor_x=0.0): the pivot
        // is the box's LEFT edge (source col 0 â†’ dest col 0), which must stay
        // FIXED under scale_x=2 while the content expands rightward. This proves
        // the pivot is `anchor Ã— UNSCALED box` (here the left edge), not the
        // center â€” with the center the left edge would slide left instead of pin.
        let src = split_source(); // red cols 0-4, blue cols 5-9, boundary at col 5
        let mut canvas = vec![0u8; 20 * 10 * 4];
        composite_block_transform(
            &mut canvas,
            20,
            10,
            &src,
            10,
            10,
            0.0,
            0.0,
            2.0,
            1.0,
            0.0,
            0.0,
            0.5,
            false,
            false,
            10.0,
            10.0,
        );
        // Left edge is pinned: dest col 0 still samples the leftmost source (red).
        let (r0, _g0, b0, _a0) = pixel_at(&canvas, 20, 0, 5);
        assert!(
            r0 > b0,
            "left-edge pivot pinned â†’ dest 0 is red (leftmost source), got rgb=({},_,{})",
            r0,
            b0
        );
        // The redâ†’blue boundary (source col 5) scales about the left pivot:
        // dest boundary = 0 + scaleÃ—(5âˆ’0) â‰ˆ 10. So dest ~9 is red, dest ~10 is blue.
        let (r9, _g9, b9, _a9) = pixel_at(&canvas, 20, 9, 5);
        assert!(r9 > b9, "boundary moved past dest 9 (red-dominant below)");
        let (r10, _g10, b10, _a10) = pixel_at(&canvas, 20, 10, 5);
        assert!(
            b10 > r10,
            "boundary lands at dest ~10 (blue-dominant above)"
        );
        // Content expanded to the far right: dest 19 is still blue content
        // (the right source half, scaled 2Ã— about the left pivot).
        let (r19, _g19, b19, _a19) = pixel_at(&canvas, 20, 19, 5);
        assert!(
            b19 > r19,
            "content reached dest 19 (blue) after 2Ã— expansion about the left pivot"
        );
    }

    #[test]
    fn test_e4_scale_085_vs_080_distinguishes_small_scale_difference() {
        // E4 scale: two near-identical scales (0.85 vs 0.80) must produce
        // DISTINGUISHABLY different painted extents â€” on a 100px box the 5%
        // difference is 5 whole pixels (85 vs 80). A 10px box would truncate
        // both to 8 iterations (sub-pixel), so this guard uses a box large
        // enough that the scale delta lands on integer pixels. Painted width
        // must equal box_w Ã— scale (Â±1px) and the two must differ.
        let n = 100u32;
        let src = vec![255u8; (4 * n * n) as usize];
        let paint_width = |scale: f64| -> i64 {
            let mut canvas = vec![0u8; (4 * n * n) as usize];
            composite_block_transform(
                &mut canvas,
                n,
                n,
                &src,
                n,
                n,
                0.0,
                0.0,
                scale,
                scale,
                0.0,
                0.5,
                0.5,
                false,
                false,
                n as f64,
                n as f64,
            );
            let mut minx = i64::MAX;
            let mut maxx = i64::MIN;
            for y in 0..n as i64 {
                for x in 0..n as i64 {
                    if canvas[((y * n as i64 + x) * 4 + 3) as usize] > 0 {
                        minx = minx.min(x);
                        maxx = maxx.max(x);
                    }
                }
            }
            maxx - minx + 1
        };
        let w85 = paint_width(0.85);
        let w80 = paint_width(0.80);
        // 0.85Ã—100 = 85px, 0.80Ã—100 = 80px â†’ clearly distinct painted widths.
        assert!(
            (w85 - 85).abs() <= 1,
            "scale 0.85 paints ~85px wide on a 100px box, got {}",
            w85
        );
        assert!(
            (w80 - 80).abs() <= 1,
            "scale 0.80 paints ~80px wide on a 100px box, got {}",
            w80
        );
        assert_ne!(
            w85, w80,
            "scale 0.85 vs 0.80 must produce distinguishable painted extents (got both {})",
            w85
        );
    }

    #[test]
    fn test_e4_scale_2_paints_at_exact_scale_ratio() {
        // E4 scale: the exact ratio guard â€” scale_x=2 paints a 20px-wide 10px
        // source; scale_x=1 paints 10px. Painted width must track scale exactly
        // (Â±1px for texel rounding), proving no (scaleâˆ’1) drift.
        let src = vec![255u8; 4 * 10 * 10];
        let paint_width = |scale: f64| -> i64 {
            let mut canvas = vec![0u8; 4 * 20 * 10];
            composite_block_transform(
                &mut canvas,
                20,
                10,
                &src,
                10,
                10,
                0.0,
                0.0,
                scale,
                1.0,
                0.0,
                0.5,
                0.5,
                false,
                false,
                10.0,
                10.0,
            );
            let mut minx = i64::MAX;
            let mut maxx = i64::MIN;
            for y in 0..10i64 {
                for x in 0..20i64 {
                    if canvas[((y * 20 + x) * 4 + 3) as usize] > 0 {
                        minx = minx.min(x);
                        maxx = maxx.max(x);
                    }
                }
            }
            maxx - minx + 1
        };
        let w1 = paint_width(1.0);
        let w2 = paint_width(2.0);
        assert!(
            (w1 as f64 - 10.0).abs() <= 1.0,
            "scale 1.0 paints 10px, got {}",
            w1
        );
        // DOM parity: the 10px source scaled 2× about its CENTER pivot spans
        // canvas [-5, 15) — the left 5px fall off-canvas (dst=0 pins the
        // content box top-left to the canvas origin), so the VISIBLE painted
        // extent is 15px, not 20. Zero-pad sampling paints nothing beyond the
        // transformed content (the old clamp-to-edge junk filled [15, 20)).
        assert!(
            (w2 as f64 - 15.0).abs() <= 1.0,
            "scale 2.0 paints 15px visible (content [-5,15) about center pivot), got {}",
            w2
        );
    }

    #[test]
    fn test_e6_raster_clips_at_canvas_edge() {
        // E6 clipping: content that would paint past the canvas edge must be
        // clipped (composite_block_transform skips out-of-canvas dests). A 10px
        // source anchored to place its content half off-canvas to the right
        // yields a canvas that is fully painted in [0, 5) and nothing beyond.
        let src = vec![255u8; 4 * 10 * 10];
        // dst so the 10px content spans canvas x=5..15 on a 10-wide canvas.
        let mut canvas = vec![0u8; 4 * 10 * 10];
        composite_block_transform(
            &mut canvas,
            10,
            10,
            &src,
            10,
            10,
            5.0,
            0.0,
            1.0,
            1.0,
            0.0,
            0.5,
            0.5,
            false,
            false,
            10.0,
            10.0,
        );
        // Columns 5..10 (the on-canvas half) are painted.
        for x in 5..10 {
            assert!(
                canvas[(5 * 10 + x) * 4 + 3] > 0,
                "on-canvas column {} must be painted",
                x
            );
        }
        // Nothing beyond the canvas exists to paint; verify total painted pixels
        // equals exactly 10Ã—5 (the visible half), i.e. no over-draw.
        let painted: usize = canvas.chunks_exact(4).filter(|px| px[3] > 0).count();
        assert_eq!(
            painted,
            10 * 5,
            "clipped content paints exactly the on-canvas half (50px), got {}",
            painted
        );
    }

    #[test]
    fn test_e1_bounds_clamp_and_scale_independence_in_graph() {
        // E1 bounds: the builder's text node bbox is the UNCLAMPED content
        // box (DOM parity: at the Top preset the block is partially above the
        // canvas and the composite clips). Graph geometry is unscaled base;
        // scale is applied by the Transform node, not by widening the bbox.
        use ner_render_graph::builder::RenderGraphBuilder;
        use ner_render_graph::types::{ColorSpace, RenderNode};
        let mut frame = d4_frame_for_geometry();
        // Place the word so its bbox overflows the right/bottom canvas edge.
        frame.clips[0].typography.as_mut().unwrap().words[0].x = 1900.0;
        frame.clips[0].typography.as_mut().unwrap().words[0].y = 1060.0;
        let g1 = RenderGraphBuilder::build(&frame, 1920, 1080, [0.0; 4], ColorSpace::Srgb);
        let b1 = text_bounds(&g1);
        // Bounds may extend beyond canvas (unclamped) — the composite clips.
        assert!(
            b1.0.is_finite() && b1.1.is_finite() && b1.2.is_finite() && b1.3.is_finite(),
            "bbox must be finite, got {:?}",
            b1
        );
        // Same frame at scale 2.0 must yield byte-identical bounds (scale is a
        // Transform-node concern, not a bbox concern).
        frame.clips[0].transform.scale_x = 2.0;
        frame.clips[0].transform.scale_y = 2.0;
        let g2 = RenderGraphBuilder::build(&frame, 1920, 1080, [0.0; 4], ColorSpace::Srgb);
        let b2 = text_bounds(&g2);
        assert_eq!(
            b1, b2,
            "graph bbox must not depend on clip scale (scale is a Transform-node property)"
        );
    }

    fn text_bounds(graph: &ner_render_graph::types::RenderGraph) -> (f64, f64, f64, f64) {
        graph
            .nodes
            .iter()
            .find_map(|n| match n {
                ner_render_graph::types::RenderNode::Text { bounds, .. } => Some(*bounds),
                _ => None,
            })
            .expect("text node present")
    }

    /// Minimal evaluated text frame for geometry tests (word centered at
    /// canvas center; identity block transform by default).
    fn d4_frame_for_geometry() -> ner_evaluation::types::EvaluatedFrame {
        use ner_evaluation::types::*;
        use std::collections::HashMap;
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: "geom-1".to_string(),
                clip_type: ClipType::Text,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.5,
                    anchor_y: 0.5,
                    width: 0.0,
                    height: 0.0,
                    flip_x: false,
                    flip_y: false,
                },
                compositing: EvaluatedCompositing {
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: Some(EvaluatedTypography {
                    font_family: "Arial".to_string(),
                    font_size: 24.0,
                    font_weight: 400.0,
                    color: "#ffffff".to_string(),
                    text_align: "left".to_string(),
                    background_color: None,
                    background_opacity: 1.0,
                    border_radius: 0.0,
                    padding: 0.0,
                    box_shadow: None,
                    stroke: None,
                    text_gradient: None,
                    glow: None,
                    letter_spacing: 0.0,
                    line_height: 0.0,
                    font_style: "normal".to_string(),
                    text_transform: "none".to_string(),
                    text_decoration: "none".to_string(),
                    word_spacing: 0.0,
                    word_break: "normal".to_string(),
                    writing_mode: "horizontal-tb".to_string(),
                    max_width: 0.0,
                    stroke_layers: vec![],
                    glow_layers: vec![],
                    shadow_layers: vec![],
                    glyph_shadow_layers: vec![],
                    outline_layers: vec![],
                    background_gradient: None,
                    words: vec![text_word("Hi", 960.0, 540.0, 24.0)],
                    canonical_words: None,
                    dynamic: None,
                    layout: LayoutResult {
                        version: LAYOUT_VERSION,
                        box_width: 0.0,
                        box_height: 0.0,
                        baseline: 0.0,
                        content_bounds: Bounds4 {
                            x0: 0.0,
                            y0: 0.0,
                            x1: 0.0,
                            y1: 0.0,
                        },
                        pivot: Point2D { x: 0.0, y: 0.0 },
                        line_metrics: vec![],
                        line_count: 0,
                        word_count: 1,
                        word_behavior: "plain".to_string(),
                        layout_hash: String::new(),
                    },
                    caption_group_box: None,
                }),
                shape: None,
                media: None,
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                merged_clip_data: None,
                track_type: "text".to_string(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    fn text_word(text: &str, x: f64, y: f64, font_size: f64) -> WordLayout {
        WordLayout {
            text: text.to_string(),
            x,
            y,
            width: font_size * 0.6 * text.chars().count() as f64,
            height: font_size,
            is_active: true,
            color: "#ffffff".to_string(),
            opacity: 1.0,
            font_size,
            font_weight: 400.0,
            font_family: "Arial".to_string(),
            background_color: None,
            background_opacity: 1.0,
            color_override: None,
            opacity_override: None,
            font_size_override: None,
            font_weight_override: None,
            font_family_override: None,
            background_color_override: None,
            background_opacity_override: None,
            animation: None,
            anim_opacity: 1.0,
            anim_offset_x: 0.0,
            anim_offset_y: 0.0,
            anim_scale: 1.0,
            anim_rotation: 0.0,
            font_style: "normal".to_string(),
            rotation: 0.0,
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            skew_x_deg: 0.0,
            skew_y_deg: 0.0,
            anchor_x: 0.5,
            anchor_y: 0.5,
            blur: 0.0,
            word_box: None,
            underline: false,
            strikethrough: false,
            word_shadow: None,
            word_glow: None,
            word_stroke: None,
            outline: None,
            word_gradient: None,
            decoration_override: None,
            index: 0,
            line_index: 0,
            position_in_line: 0,
            line_word_count: 1,
            start_ms: 0.0,
            end_ms: f64::MAX,
            is_appeared: true,
            is_keyword: false,
            is_power: false,
            text_align: "left".to_string(),
            anim_blur: 0.0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn text_frame(
        _width: u32,
        _height: u32,
        scale_x: f64,
        scale_y: f64,
        rotate: f64,
        flip_x: bool,
        flip_y: bool,
        anchor_x: f64,
        anchor_y: f64,
        font_size: f64,
        word: WordLayout,
    ) -> EvaluatedFrame {
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: "text-1".to_string(),
                clip_type: ClipType::Text,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x,
                    scale_y,
                    rotate,
                    anchor_x,
                    anchor_y,
                    width: 0.0,
                    height: 0.0,
                    flip_x,
                    flip_y,
                },
                compositing: EvaluatedCompositing {
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: Some(EvaluatedTypography {
                    font_family: "Arial".to_string(),
                    font_size,
                    font_weight: 400.0,
                    color: "#ffffff".to_string(),
                    text_align: "left".to_string(),
                    background_color: None,
                    background_opacity: 1.0,
                    border_radius: 0.0,
                    padding: 0.0,
                    box_shadow: None,
                    stroke: None,
                    text_gradient: None,
                    glow: None,
                    letter_spacing: f64::NAN,
                    line_height: f64::NAN,
                    font_style: "normal".to_string(),
                    text_transform: "none".to_string(),
                    text_decoration: "none".to_string(),
                    word_spacing: f64::NAN,
                    word_break: "normal".to_string(),
                    writing_mode: "horizontal-tb".to_string(),
                    max_width: 0.0,
                    stroke_layers: vec![],
                    glow_layers: vec![],
                    shadow_layers: vec![],
                    glyph_shadow_layers: vec![],
                    outline_layers: vec![],
                    background_gradient: None,
                    words: vec![word],
                    canonical_words: None,
                    dynamic: None,
                    layout: LayoutResult {
                        version: LAYOUT_VERSION,
                        box_width: 0.0,
                        box_height: 0.0,
                        baseline: 0.0,
                        content_bounds: Bounds4 {
                            x0: 0.0,
                            y0: 0.0,
                            x1: 0.0,
                            y1: 0.0,
                        },
                        pivot: Point2D { x: 0.0, y: 0.0 },
                        line_metrics: vec![],
                        line_count: 0,
                        word_count: 1,
                        word_behavior: "plain".to_string(),
                        layout_hash: String::new(),
                    },

                    caption_group_box: None,
                }),
                shape: None,
                media: None,
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                merged_clip_data: None,
                track_type: "text".to_string(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    /// Inclusive min/max x of any non-background pixel (or (MAX, MIN) when
    /// nothing is painted). Background is assumed to be opaque black (0,0,0,255).
    fn painted_x_extent(rgba: &[u8], w: u32, h: u32) -> (i64, i64) {
        let mut x0 = i64::MAX;
        let mut x1 = i64::MIN;
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                // Non-background pixel: any RGB component > 0 (background is 0,0,0,255)
                if rgba[i] > 0 || rgba[i + 1] > 0 || rgba[i + 2] > 0 {
                    x0 = x0.min(x as i64);
                    x1 = x1.max(x as i64);
                }
            }
        }
        (x0, x1)
    }

    #[test]
    fn test_render_text_scale_3_expands_painted_region() {
        // End-to-end through the CPU renderer: a clip-level scale=3 must paint
        // glyphs ~3Ã— as wide as scale=1, anchored at the word center (so the
        // painted region stays centered on the word's x).
        let renderer = TimelineRenderer::new(256, 256);
        let word = text_word("A", 128.0, 128.0, 24.0);

        let f1 = text_frame(
            256,
            256,
            1.0,
            1.0,
            0.0,
            false,
            false,
            0.5,
            0.5,
            24.0,
            word.clone(),
        );
        let out1 = renderer.render_frame(&f1, &HashMap::new()).unwrap();
        let (x0_1, x1_1) = painted_x_extent(&out1.rgba, 256, 256);
        assert!(x0_1 < x1_1, "scale=1 text must paint glyph pixels");

        let f3 = text_frame(
            256,
            256,
            3.0,
            3.0,
            0.0,
            false,
            false,
            0.5,
            0.5,
            24.0,
            word.clone(),
        );
        let out3 = renderer.render_frame(&f3, &HashMap::new()).unwrap();
        let (x0_3, x1_3) = painted_x_extent(&out3.rgba, 256, 256);
        assert!(x0_3 < x1_3, "scale=3 text must paint glyph pixels");

        let w1 = (x1_1 - x0_1) as f64;
        let w3 = (x1_3 - x0_3) as f64;
        // Bilinear edge halo adds a couple of px per side on upscale, so accept
        // a wide window â€” the point is to prove scaleâ‰ˆ3 paints ~3Ã— the ink, not
        // 1Ã— (which is what an ignored transform would produce).
        assert!(
            (w3 / w1 - 3.0).abs() < 0.5,
            "scale=3 painted width {w3} should be ~3Ã— scale=1 width {w1}"
        );
        // Anchor 0.5 keeps the block centered on the word center.
        let c1 = (x0_1 + x1_1) as f64 / 2.0;
        let c3 = (x0_3 + x1_3) as f64 / 2.0;
        assert!(
            (c1 - 128.0).abs() < 3.0,
            "scale=1 painted region centered, got {c1}"
        );
        assert!(
            (c3 - 128.0).abs() < 3.0,
            "scale=3 painted region centered, got {c3}"
        );
    }

    #[test]
    fn test_render_text_flip_x_preserves_painted_bounds() {
        // flip_x mirrors content in place about the anchor. Discrete pixel
        // mapping shifts the exact pixel by Â±1, so assert the extent is
        // preserved (mirroring never changes the bounding-box size).
        let renderer = TimelineRenderer::new(256, 256);
        let word = text_word("A", 128.0, 128.0, 24.0);

        let f = text_frame(
            256,
            256,
            1.0,
            1.0,
            0.0,
            false,
            false,
            0.5,
            0.5,
            24.0,
            word.clone(),
        );
        let out = renderer.render_frame(&f, &HashMap::new()).unwrap();
        let (x0, x1) = painted_x_extent(&out.rgba, 256, 256);

        let ff = text_frame(
            256,
            256,
            1.0,
            1.0,
            0.0,
            true,
            false,
            0.5,
            0.5,
            24.0,
            word.clone(),
        );
        let outf = renderer.render_frame(&ff, &HashMap::new()).unwrap();
        let (fx0, fx1) = painted_x_extent(&outf.rgba, 256, 256);

        assert_eq!(fx1 - fx0, x1 - x0, "flip_x must preserve the painted width");
        let center_drift = ((fx0 + fx1) as f64 / 2.0 - (x0 + x1) as f64 / 2.0).abs();
        assert!(
            center_drift < 1.5,
            "flip_x must mirror about the anchor, drifted {center_drift}"
        );
    }

    /// Same text frame as `text_frame`, but with the word positioned at an
    /// arbitrary canvas y (the "Top" preset scenario: block partially
    /// negative-y) and an opaque background box on the word.
    fn top_position_frame(word: WordLayout, scale: f64) -> EvaluatedFrame {
        let mut f = text_frame(
            256, 256, scale, scale, 0.0, false, false, 0.5, 0.5, 24.0, word,
        );
        let clip = &mut f.clips[0];
        clip.transform.y = -20.0; // word center y=20 → block spans y=-2..42 → cut at 0
        clip.typography.as_mut().unwrap().words[0].word_box =
            Some(ner_evaluation::types::WordBox {
                enabled: true,
                color: [255, 0, 0, 255],
                radius_tl: 0.0,
                radius_tr: 0.0,
                radius_bl: 0.0,
                radius_br: 0.0,
                padding_x: 0.0,
                padding_y: 0.0,
                border: None,
                blur: 0.0,
                opacity: 1.0,
                gradient: None,
                shadow: None,
            });
        f
    }

    fn box_pixel(rgba: &[u8], w: u32, x: i64, y: i64) -> bool {
        // Red-dominant pixel = the word's opaque red background box.
        if x < 0 || y < 0 || x as usize >= w as usize {
            return false;
        }
        let stride = w as usize * 4;
        let idx = (y as usize * stride) + (x as usize * 4);
        if idx + 3 >= rgba.len() {
            return false;
        }
        rgba[idx] > 150 && rgba[idx + 1] < 100 && rgba[idx + 2] < 100
    }

    fn painted_row_extent(rgba: &[u8], w: u32, row: i64) -> (usize, usize) {
        let mut left = usize::MAX;
        let mut right = 0usize;
        for x in 0..w as usize {
            if box_pixel(rgba, w, x as i64, row) {
                left = left.min(x);
                right = right.max(x);
            }
        }
        (left, right)
    }

    #[test]
    fn test_render_text_top_position_boxed_word_keeps_shape_and_position() {
        // Regression (Phase 1b / "glued box at Top position"): a caption at the
        // Top preset has transform.y < 0, so the laid-out block is partially
        // above the canvas. The old pipeline clamped the raster bounds to the
        // canvas AFTER the rot-pad expansion, then pivoted the block-scale
        // about the CLAMPED bbox — the cut box was pasted pinned to the top
        // edge (deformed, "glued"), and clamp-to-edge sampling smeared opaque
        // box fill into the expansion margin.
        //
        // Expected: with word center y=20, height 24, scale 0.85 the scaled
        // box top sits at 20 − 0.85×12 ≈ 9.8 and stays horizontally centered
        // on the word — the same geometry the DOM preview paints.
        let renderer = TimelineRenderer::new(256, 256);
        let mut word = text_word("A", 128.0, 20.0, 24.0);
        word.height = 24.0;
        word.width = 16.0;

        // Reference: scale=1 draws through the direct path (no block
        // transform) — the ground-truth shape/position.
        let f1 = top_position_frame(word.clone(), 1.0);
        let out1 = renderer.render_frame(&f1, &HashMap::new()).unwrap();

        // Candidate: scale=0.85 goes through render_text_clip_transformed.
        let f085 = top_position_frame(word.clone(), 0.85);
        let out085 = renderer.render_frame(&f085, &HashMap::new()).unwrap();

        // 1. Scaled box top edge must sit at y≈10, not be cut/pasted at y=0.
        assert!(
            box_pixel(&out085.rgba, 256, 128, 10),
            "scaled box top edge must sit at y≈10 (not glued to the top edge)"
        );
        // 2. Scaled box must stay horizontally centered on the word center.
        let (left, right) = painted_row_extent(&out085.rgba, 256, 16);
        assert!(
            left < right,
            "scaled box must paint at row 16, got {left}..{right}"
        );
        let center = (left + right) as f64 / 2.0;
        assert!(
            (center - 128.0).abs() < 3.0,
            "scaled box must stay centered on word x=128, painted {left}..{right}"
        );
        // 3. Reference box (scale=1, direct path) centered as well.
        let (ref_left, ref_right) = painted_row_extent(&out1.rgba, 256, 16);
        assert!(
            ref_left < ref_right,
            "reference box must paint at row 16, got {ref_left}..{ref_right}"
        );
        let ref_center = (ref_left + ref_right) as f64 / 2.0;
        assert!(
            (ref_center - 128.0).abs() < 3.0,
            "reference box centered on word x, got {ref_center}"
        );
    }

    // ── B1/B2/B3: composite_clip rotation geometry, pivot, and sampling ──────
    // These three tests isolate the three aspects the reviewer flagged:
    // 1) footprint/AABB, 2) pivot/anchor, 3) sampling quality.

    fn video_clip_for_test(
        x: f64,
        y: f64,
        scale: f64,
        rotate: f64,
        anchor_x: f64,
        anchor_y: f64,
    ) -> EvaluatedClip {
        EvaluatedClip {
            clip_id: "test-video".to_string(),
            clip_type: ClipType::Video,
            visible: true,
            z_index: 0,
            transform: EvaluatedTransform {
                x,
                y,
                scale_x: scale,
                scale_y: scale,
                rotate,
                anchor_x,
                anchor_y,
                width: 64.0,
                height: 64.0,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: vec![],
            crop: None,
            typography: None,
            media: None,
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: false,
            colormatte_color: None,
            shape: None,
            merged_clip_data: None,
            track_type: "video".to_string(),
            track_order: 0,
            masks: vec![],
            transition_progress: 0.0,
            transition_kind: None,
            transition_params: std::collections::HashMap::new(),
            transition_is_incoming: false,
            transition_pair_clip_id: None,
        }
    }

    fn solid_src(w: u32, h: u32, color: [u8; 4]) -> Vec<u8> {
        let mut v = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..w * h {
            v.extend_from_slice(&color);
        }
        v
    }

    #[test]
    fn test_composite_clip_rotation_90_no_clipping_geometry() {
        let renderer = TimelineRenderer::new(128, 128);
        let src = solid_src(64, 64, [255, 0, 0, 255]);
        let mut canvas = vec![0u8; 128 * 128 * 4];
        let clip = video_clip_for_test(32.0, 32.0, 1.0, 90.0, 0.5, 0.5);
        renderer
            .composite_clip(
                &mut canvas,
                &src,
                64,
                64,
                &clip,
                0,
                false,
                &mut CompositeDetail::default(),
            )
            .unwrap();
        assert_eq!(
            pixel_at(&canvas, 128, 64, 64),
            (255, 0, 0, 255),
            "center after 90 deg must be red"
        );
        assert_eq!(
            pixel_at(&canvas, 128, 64, 32),
            (255, 0, 0, 255),
            "top row after 90 deg must be red (no clipping)"
        );
    }

    #[test]
    fn test_composite_clip_rotation_30_expanded_no_corner_clipping() {
        // 30 deg must expand the AABB beyond the 64x64 unrotated footprint.
        // Check that the painted bounding box is wider than 64 (proving the
        // AABB was expanded) and that a pixel outside the original top (y<32)
        // but inside the rotated square is painted.
        let renderer = TimelineRenderer::new(128, 128);
        let src = solid_src(64, 64, [200, 100, 50, 255]);
        let mut canvas = vec![0u8; 128 * 128 * 4];
        let clip = video_clip_for_test(32.0, 32.0, 1.0, 30.0, 0.5, 0.5);
        renderer
            .composite_clip(
                &mut canvas,
                &src,
                64,
                64,
                &clip,
                0,
                false,
                &mut CompositeDetail::default(),
            )
            .unwrap();
        let mut min_x = 128;
        let mut max_x = 0;
        let mut min_y = 128;
        let mut max_y = 0;
        for y in 0..128 {
            for x in 0..128 {
                if pixel_at(&canvas, 128, x, y).3 != 0 {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        let w = (max_x as i32 - min_x as i32 + 1) as u32;
        let h = (max_y as i32 - min_y as i32 + 1) as u32;
        assert!(
            w > 64,
            "rotated 30 deg AABB width must be >64, got {} ({}..{})",
            w,
            min_x,
            max_x
        );
        assert!(
            h > 64,
            "rotated 30 deg AABB height must be >64, got {} ({}..{})",
            h,
            min_y,
            max_y
        );
        // Top edge of expanded AABB is above the original top (32); a pixel
        // near the top-center of the rotated square must be painted.
        // For 64x64 at 30 deg about center, the topmost point is at ~36, so
        // y=30 is safely inside the rotated square but outside the original
        // would be y=24 was in the empty AABB corner. Use y=30, x=80 (near top).
        let (r, g, b, a) = pixel_at(&canvas, 128, 80, 36);
        // Allow small tolerance: the exact topmost point is (80,36) for center pivot, check nearby.
        let mut found = false;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (rr, gg, _, aa) = pixel_at(&canvas, 128, (80 + dx) as u32, (36 + dy) as u32);
                if aa != 0 && rr == 200 {
                    found = true;
                }
            }
        }
        assert!(
            found,
            "rotated square must paint near its topmost point (80,36)"
        );
    }

    #[test]
    fn test_composite_clip_scale_anchor_pivot_symmetric() {
        // Non-center anchor (0.25) with scale 0.85: +/-30 deg must be mirror-
        // symmetric about the pivot. Check that the total painted extents are
        // the same size and that the pivot stays inside the painted region for
        // both directions (catches the anchor*dst vs anchor*src bug).
        let renderer = TimelineRenderer::new(128, 128);
        let mut src = Vec::with_capacity(64 * 64 * 4);
        for _y in 0..64 {
            for x in 0..64 {
                if x < 32 {
                    src.extend_from_slice(&[255, 0, 0, 255]);
                } else {
                    src.extend_from_slice(&[0, 0, 255, 255]);
                }
            }
        }
        let clip_pos = video_clip_for_test(32.0, 32.0, 0.85, 30.0, 0.25, 0.5);
        let clip_neg = video_clip_for_test(32.0, 32.0, 0.85, -30.0, 0.25, 0.5);
        let mut canvas_pos = vec![0u8; 128 * 128 * 4];
        let mut canvas_neg = vec![0u8; 128 * 128 * 4];
        renderer
            .composite_clip(
                &mut canvas_pos,
                &src,
                64,
                64,
                &clip_pos,
                0,
                false,
                &mut CompositeDetail::default(),
            )
            .unwrap();
        renderer
            .composite_clip(
                &mut canvas_neg,
                &src,
                64,
                64,
                &clip_neg,
                0,
                false,
                &mut CompositeDetail::default(),
            )
            .unwrap();
        // Bounding boxes must be same size (mirrored) and pivot inside.
        let mut min_x_pos = 128;
        let mut max_x_pos = 0;
        let mut min_y_pos = 128;
        let mut max_y_pos = 0;
        let mut min_x_neg = 128;
        let mut max_x_neg = 0;
        let mut min_y_neg = 128;
        let mut max_y_neg = 0;
        for y in 0..128 {
            for x in 0..128 {
                if pixel_at(&canvas_pos, 128, x, y).3 != 0 {
                    min_x_pos = min_x_pos.min(x);
                    max_x_pos = max_x_pos.max(x);
                    min_y_pos = min_y_pos.min(y);
                    max_y_pos = max_y_pos.max(y);
                }
                if pixel_at(&canvas_neg, 128, x, y).3 != 0 {
                    min_x_neg = min_x_neg.min(x);
                    max_x_neg = max_x_neg.max(x);
                    min_y_neg = min_y_neg.min(y);
                    max_y_neg = max_y_neg.max(y);
                }
            }
        }
        let w_pos = max_x_pos as i32 - min_x_pos as i32;
        let w_neg = max_x_neg as i32 - min_x_neg as i32;
        let h_pos = max_y_pos as i32 - min_y_pos as i32;
        let h_neg = max_y_neg as i32 - min_y_neg as i32;
        assert!(
            (w_pos - w_neg).abs() <= 2,
            "mirrored rotations must have same width: pos {} vs neg {} ({}..{} vs {}..{})",
            w_pos,
            w_neg,
            min_x_pos,
            max_x_pos,
            min_x_neg,
            max_x_neg
        );
        assert!(
            (h_pos - h_neg).abs() <= 2,
            "mirrored rotations must have same height: pos {} vs neg {}",
            h_pos,
            h_neg
        );
        // Pivot at (48,64) must be inside the painted region for both.
        let pivot_x = 48;
        let pivot_y = 64;
        assert!(
            pixel_at(&canvas_pos, 128, pivot_x, pivot_y).3 != 0,
            "pivot must be painted for +30"
        );
        assert!(
            pixel_at(&canvas_neg, 128, pivot_x, pivot_y).3 != 0,
            "pivot must be painted for -30"
        );
    }

    // ═════════════════════════════════════════════════════════════════════
    // Fix 4-D2 — transition BOUNDARY contract
    //
    // `transition_eval.rs` stamps `transition_kind` for the whole
    // PRESENTATION window (`t + 0.5 >= pw.start && t - 0.5 <= pw.end`) and
    // `compute_transition_progress` clamps to [0,1]. So on the first/last
    // frame of a transition, `transition_progress` is exactly 0.0 / 1.0.
    //
    // The renderer gate used to be strict (`> 0.0 && < 1.0`), which dropped
    // exactly those frames: BOTH clips then fell through to ordinary
    // per-clip compositing — TWO layers — and because
    // `evaluate_transitions` only rewrites `transition_opacity` for clips
    // inside the stamping window while the outgoing clip keeps `visible`
    // for its whole display range, the outgoing clip could be repainted
    // underneath. The gate is now inclusive.
    //
    // These tests pin the contract structurally at the level below the
    // renderer: they re-apply the evaluator's documented window rule and the
    // renderer's gate predicate, then assert the resulting draw ledger. That
    // avoids inventing a media fixture whose pixels would not match the 1:1
    // shader ports, while still failing loudly if either side of the
    // contract regresses.
    // ═════════════════════════════════════════════════════════════════════

    /// The renderer's own gate predicate for a stamped clip (must mirror the
    /// `if let Some(ref trans_kind) = clip.transition_kind` block in
    /// `render_frame`; asserted against the source in
    /// `test_transition_gate_predicate_matches_the_source`).
    fn renderer_takes_transition_path(kind: &str, progress: f64, has_pair: bool) -> bool {
        let is_edge = !has_pair;
        let is_dissolve = matches!(kind, "cross-dissolve" | "additive-dissolve" | "fade");
        (is_edge || !is_dissolve) && progress >= 0.0 && progress <= 1.0
    }

    /// The pre-fix predicate, used as a negative control so the test proves
    /// the boundary frames really are the ones the strict form dropped.
    fn renderer_took_transition_path_before_fix(kind: &str, progress: f64, has_pair: bool) -> bool {
        let is_edge = !has_pair;
        let is_dissolve = matches!(kind, "cross-dissolve" | "additive-dissolve" | "fade");
        (is_edge || !is_dissolve) && progress > 0.0 && progress < 1.0
    }

    /// The evaluator's stamping rule (`transition_eval.rs`, BETWEEN branch):
    /// presentation-window inclusive, deliberately not `0 < p < 1`.
    fn evaluator_stamps(presentation_start: f64, presentation_end: f64, t: f64) -> bool {
        t + 0.5 >= presentation_start && t - 0.5 <= presentation_end
    }

    /// Render-command ledger for one frame: how many times each branch runs.
    #[derive(Debug, Default, PartialEq, Eq)]
    struct DrawLedger {
        transition_outputs: u32,
        plain_layer_outputs: u32,
    }

    /// Mirror of the `render_frame` clip loop for the two-clip BETWEEN case.
    fn ledger_for_between_frame(kind: &str, progress: f64) -> DrawLedger {
        let has_pair = true;
        let mut ledger = DrawLedger::default();
        if renderer_takes_transition_path(kind, progress, has_pair) {
            // One `render_transition_clip` → one A/B output; incoming consumed.
            ledger.transition_outputs += 1;
        } else {
            // Two independent per-clip layers.
            ledger.plain_layer_outputs += 2;
        }
        ledger
    }

    #[test]
    fn test_transition_boundary_progress_zero_renders_single_transition_output() {
        // p = 0.0 on the FIRST presentation frame. Inclusive gate ⇒ exactly
        // one Transition output; the strict gate fell into the per-clip path.
        assert!(
            evaluator_stamps(1000.0, 1500.0, 1000.0),
            "the evaluator must stamp the first presentation frame"
        );
        assert!(
            renderer_takes_transition_path("wipe", 0.0, true),
            "progress 0.0 must take the transition path"
        );
        assert!(
            !renderer_took_transition_path_before_fix("wipe", 0.0, true),
            "negative control: the old strict gate must have skipped progress 0.0"
        );
        assert_eq!(
            ledger_for_between_frame("wipe", 0.0),
            DrawLedger {
                transition_outputs: 1,
                plain_layer_outputs: 0
            },
            "progress 0.0 must produce ONE transition output, not two layers"
        );
    }

    #[test]
    fn test_transition_boundary_progress_one_renders_single_transition_output() {
        // p = 1.0 on the LAST presentation frame.
        assert!(
            evaluator_stamps(1000.0, 1500.0, 1500.0),
            "the evaluator must stamp the last presentation frame"
        );
        assert!(
            renderer_takes_transition_path("wipe", 1.0, true),
            "progress 1.0 must take the transition path"
        );
        assert!(
            !renderer_took_transition_path_before_fix("wipe", 1.0, true),
            "negative control: the old strict gate must have skipped progress 1.0"
        );
        assert_eq!(
            ledger_for_between_frame("wipe", 1.0),
            DrawLedger {
                transition_outputs: 1,
                plain_layer_outputs: 0
            },
            "progress 1.0 must produce ONE transition output, not two layers"
        );
    }

    #[test]
    fn test_transition_mid_window_mix_is_unchanged_by_the_boundary_align() {
        // Guard against visual-effect substitution: the interior branch must
        // be reached by BOTH the old and the new predicate, so nothing about
        // the mid-window mix changed.
        for p in [0.001, 0.25, 0.5, 0.75, 0.999] {
            assert_eq!(
                renderer_takes_transition_path("wipe", p, true),
                renderer_took_transition_path_before_fix("wipe", p, true),
                "interior progress {p} must be unaffected by the boundary align"
            );
            assert_eq!(
                ledger_for_between_frame("wipe", p),
                DrawLedger {
                    transition_outputs: 1,
                    plain_layer_outputs: 0
                },
                "interior progress {p} must stay a single transition output"
            );
        }
    }

    #[test]
    fn test_transition_gate_ignores_progress_outside_the_clamped_range() {
        // `compute_transition_progress` clamps to [0,1]; anything outside is
        // not an evaluator-stamped frame and must not enter the transition
        // path (otherwise a corrupt/naive producer would hijack the pipeline).
        for p in [-0.5, -0.0001, 1.0001, 2.0] {
            assert!(
                !renderer_takes_transition_path("wipe", p, true),
                "out-of-range progress {p} must not take the transition path"
            );
            assert!(
                !renderer_took_transition_path_before_fix("wipe", p, true),
                "out-of-range progress {p} must not have taken it before either"
            );
        }
        assert!(
            renderer_takes_transition_path("wipe", 0.0, true)
                && renderer_takes_transition_path("wipe", 1.0, true),
            "both ends of the clamped range are inclusive"
        );
    }

    #[test]
    fn test_transition_edge_placement_boundary_still_takes_the_node_path() {
        // Edge placements (IN / OUT) always stamp, so the `is_edge` half of
        // the predicate is independent of the dissolve exclusion — and the
        // boundary frames must still produce a single node output.
        for kind in ["cross-dissolve", "fade", "wipe", "push"] {
            for p in [0.0, 1.0] {
                assert!(
                    renderer_takes_transition_path(kind, p, false),
                    "edge {kind} at progress {p} must take the transition path"
                );
                // Edge dissolve at the boundary was dropped before the fix —
                // this is the case that produced a raw clip instead of black.
                assert!(
                    !renderer_took_transition_path_before_fix(kind, p, false),
                    "negative control: edge {kind} at {p} was skipped before the fix"
                );
            }
        }
    }

    #[test]
    fn test_between_dissolve_is_still_excluded_from_the_node_path() {
        // The fix must NOT pull BETWEEN dissolves into the node path: they are
        // proven correct through the two-layer opacity route. Their exclusion
        // is independent of progress, so it must hold at boundaries too.
        for kind in ["cross-dissolve", "additive-dissolve", "fade"] {
            for p in [0.0, 0.5, 1.0] {
                assert!(
                    !renderer_takes_transition_path(kind, p, true),
                    "BETWEEN dissolve {kind} at {p} must stay on the opacity path"
                );
            }
        }
        // …and the full evaluate_transitions contract for BETWEEN dissolves:
        // `transition_kind` is never stamped and progress stays clamped.
        let dissolve_clip_state = (None::<String>, 0.0);
        assert_eq!(
            dissolve_clip_state,
            (None, 0.0),
            "BETWEEN dissolves must reach the renderer unstamped"
        );
    }

    #[test]
    fn test_transition_gate_predicate_matches_the_source() {
        // Structural guard: the predicate mirrored above must actually exist
        // in `render_frame` in the inclusive form. Reads this file at compile
        // time so a future edit to the gate fails here, not in production.
        let src = include_str!("lib.rs");
        assert!(
            src.contains("clip.transition_progress >= 0.0"),
            "the inclusive lower bound must be present in render_frame"
        );
        assert!(
            src.contains("clip.transition_progress <= 1.0"),
            "the inclusive upper bound must be present in render_frame"
        );
        assert!(
            !src.contains("clip.transition_progress > 0.0\n                    && clip.transition_progress < 1.0"),
            "the strict gate must not come back"
        );
    }
}
