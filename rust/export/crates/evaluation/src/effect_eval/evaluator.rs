use std::collections::HashMap;

use ner_protocol::snapshot::Effect;
use ner_snapshot::KeyframeTrack;

use super::bridges::{canonical_effect_kind, prepare_effect_params};
use super::context::*;
use crate::clip_eval::{parse_mask_bag_timed, MaskTimes};
use crate::types::*;

pub fn evaluate_effect(
    effect: &Effect,
    order: u32,
    keyframe_tracks: Option<&HashMap<String, KeyframeTrack>>,
    clip_time_ms: f64,
    clip_id: &str,
    frame_idx: u64,
    is_representative: bool,
) -> EvaluatedEffect {
    evaluate_effect_timed(
        effect,
        order,
        keyframe_tracks,
        clip_time_ms,
        clip_id,
        frame_idx,
        is_representative,
        MaskTimes::at_clip(clip_time_ms),
    )
}

/// Timed effect evaluation: effect masks resolve their matte timestamps from
/// the same clip/source/timeline clocks as clip-level masks.
pub fn evaluate_effect_timed(
    effect: &Effect,
    order: u32,
    keyframe_tracks: Option<&HashMap<String, KeyframeTrack>>,
    clip_time_ms: f64,
    clip_id: &str,
    frame_idx: u64,
    is_representative: bool,
    mask_times: MaskTimes,
) -> EvaluatedEffect {
    let params = prepare_effect_params(
        effect,
        keyframe_tracks,
        clip_time_ms,
        clip_id,
        frame_idx,
        is_representative,
    );
    let kind = canonical_effect_kind(&effect.kind).to_string();

    let mut canonical = EffectParams::from_browser(&kind, &params);
    if kind == "wave-warp" {
        // Donor phase formula `seconds * speed * TAU` (effects.rs:229) plus
        // the static phase offset control.
        canonical.wave_phase_rad =
            clip_time_ms as f32 / 1000.0 * canonical.wave_speed * std::f32::consts::TAU
                + canonical.wave_phase_deg.to_radians();
    }
    if kind == "strobe" {
        // Donor gate `seconds % period < duration` (effects.rs:202) with
        // the donor's `period.max(0.001)` guard, evaluated at clip-local
        // time so the kernel stays a pure pixel function.
        let seconds = clip_time_ms as f64 / 1000.0;
        let period = effect
            .params
            .get("period")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.5)
            .max(0.001);
        let duration = effect
            .params
            .get("duration")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.05);
        canonical.strobe_on = seconds.rem_euclid(period) < duration;
    }
    if kind == "posterize-time" {
        // Donor quantization `q = floor(t·rate + 1e-6)/rate` (temporal.rs:18)
        // precomputed from clip-local time; the seek delta maps the offset to
        // source ms (static-speed assumption, same as the donor's `env.frame`
        // clip-time lookup). The renderer applies it via the temporal cache.
        let seconds = clip_time_ms as f64 / 1000.0;
        let rate = canonical.posterize_rate.max(0.01);
        let q = (seconds * rate + 1e-6).floor() / rate;
        canonical.posterize_seek_delta_ms = (q - seconds) * 1000.0;
    }
    if kind == "light-leaks" {
        // Donor animation clock `t = seconds * speed` (lights.rs:173)
        // precomputed from clip-local time so the kernel stays a pure
        // pixel function and keyframed speed animates correctly.
        let speed = effect
            .params
            .get("speed")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        canonical.leaks_t = clip_time_ms as f32 / 1000.0 * speed as f32;
    }
    if kind == "noise" {
        // Donor grain frame index `(cx.seconds * 30) as u64` (color.rs:447),
        // precomputed from clip-local time so the kernel stays a pure pixel
        // function and animated grain re-seeds deterministically per frame.
        canonical.noise_t = clip_time_ms as f64 / 1000.0;
    }
    if kind == "lightning" {
        // Donor re-strike clock `(seconds * speed / 10).floor`
        // (`stylize.rs:510`), precomputed from clip-local time so the kernel
        // stays a pure pixel function and bolts re-draw over time.
        let speed = effect
            .params
            .get("speed")
            .and_then(|v| v.as_f64())
            .unwrap_or(10.0)
            .max(0.0);
        canonical.lightning_strike = (clip_time_ms as f64 / 1000.0 * speed / 10.0).floor() as f32;
    }
    // Transform preset clocks/easing — donor easing + clip progress
    // resolved here from clip-local time so the kernels stay pure pixel
    // functions (and keyframed params animate the frame result).
    {
        let seconds = clip_time_ms / 1000.0;
        let progress = clip_progress(clip_time_ms);
        let span = effect
            .params
            .get("__frame_span")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
            .max(0.0);
        let ease_kind = easing_index_opt(effect.params.get("easing").and_then(|v| v.as_str()));
        let eased = ease_curve(ease_kind, progress);
        match kind.as_str() {
            "grow" => {
                canonical.grow_scale_pct = ease_pair(
                    effect
                        .params
                        .get("from")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(100.0),
                    effect
                        .params
                        .get("to")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(120.0),
                    eased,
                ) as f32;
            }
            "shrink" => {
                canonical.shrink_scale_pct = ease_pair(
                    effect
                        .params
                        .get("from")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(120.0),
                    effect
                        .params
                        .get("to")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(100.0),
                    eased,
                ) as f32;
            }
            "move" => {
                canonical.move_progress = progress as f32;
                canonical.move_span = span as f32;
                canonical.move_easing = ease_kind as f32;
            }
            "spin" => {
                let ang = effect
                    .params
                    .get("amount")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(360.0);
                canonical.spin_angle_deg = (ang * progress) as f32;
            }
            "wiggle" => {
                canonical.wiggle_t = seconds
                    * effect
                        .params
                        .get("frequency")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(2.0);
            }
            "camera-shake" => {
                canonical.shake_t0 = seconds;
            }
            _ => {}
        }
    }

    // Canonical per-effect masks (`effect.params.effectMasks`) — same ClipMasks
    // schema and parser as clip-level opacity masks. Mask = spatial selector
    // for the effect; the effect implementation itself is untouched.
    let masks = parse_mask_bag_timed(
        effect.params.get("effectMasks"),
        keyframe_tracks,
        mask_times,
    );

    EvaluatedEffect {
        effect_id: effect.id.clone(),
        kind: kind.clone(),
        params: canonical,
        // Authored strings (text controls) bypass the f64 param map.
        // Generated texts: timecode from clip time + sequence fps,
        // clip-name/metadata from the owning clip's name
        // (donor `cx.timecode` / `cx.clip_name`).
        text: if kind == "timecode" {
            format_timecode(clip_time_ms, sequence_fps())
        } else if kind == "clip-name" {
            clip_name_override()
        } else if kind == "metadata-burnin" {
            burnin_text(
                clip_time_ms,
                sequence_fps(),
                &clip_name_override(),
                &effect
                    .params
                    .get("prefix")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                effect
                    .params
                    .get("source")
                    .and_then(|v| v.as_str())
                    .unwrap_or("sequence-timecode"),
            )
        } else {
            effect
                .params
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        },
        order,
        technology_family: TechnologyFamily::classify(&kind),
        pipeline_stage: PipelineStage::for_effect(&kind),
        masks,
    }
}
