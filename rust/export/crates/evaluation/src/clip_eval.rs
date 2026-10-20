use std::collections::HashMap;

use ner_snapshot::{Clip, ClipType as SnapshotClipType, KeyframeTrack, ProjectState};
use tracing::{debug, info};

use super::effect_domain::{effect_domain, EffectDomain};
use super::keyframe_eval;
use super::transition_eval;
use super::types::*;

pub fn evaluate_clip(
    project: &ProjectState,
    clip: &Clip,
    ctx: &FrameContext,
    frame_idx: u64,
    is_representative: bool,
) -> Option<EvaluatedClip> {
    let in_display_range = ctx.time_ms >= clip.display.from && ctx.time_ms < clip.display.to;

    // ── Transition-aware timing ──────────────────────────────────────────
    // For clips involved in an active transition, the display window and
    // trim offset may be adjusted (incoming clip pulled back + trim compensated).
    // We compute effective from/trim values so clip_time_ms is correct for
    // keyframe interpolation, effect evaluation, and media seek.
    let mut effective_display_from = clip.display.from;
    let mut effective_trim_from = clip.trim.from;
    let mut in_transition_window = false;

    for t in &project.transitions {
        // Zero and float dust both mean "no transition" (see
        // transition_eval::MIN_TRANSITION_DURATION_MS): skip before the
        // window math so a dust transition can never stretch visibility.
        if t.duration_ms < transition_eval::MIN_TRANSITION_DURATION_MS {
            continue;
        }
        let outgoing = project.clips.iter().find(|c| c.id == t.outgoing_clip_id);
        let incoming = t
            .incoming_clip_id
            .as_ref()
            .and_then(|id| project.clips.iter().find(|c| c.id == *id));

        let is_outgoing = t.outgoing_clip_id == clip.id;
        let is_incoming = t.incoming_clip_id.as_deref() == Some(&clip.id);
        if !is_outgoing && !is_incoming {
            continue;
        }

        let overlap = transition_eval::compute_transition_overlap(t, outgoing, incoming);
        let pw = &overlap.presentation_window;
        let time_in_window = ctx.time_ms >= pw.start && ctx.time_ms <= pw.end;
        if !time_in_window {
            continue;
        }

        in_transition_window = true;

        if is_incoming {
            let (adj_df, adj_tf) = transition_eval::adjusted_incoming(clip, &overlap);
            effective_display_from = adj_df;
            effective_trim_from = adj_tf;
        }

        break; // a clip can only be in one transition at a time
    }

    let visible = in_display_range || in_transition_window;
    if !visible && clip.clip_type != SnapshotClipType::Audio {
        return None;
    }

    let z_index = compute_z_index(project, clip);

    let clip_type = match clip.clip_type {
        SnapshotClipType::Video => ClipType::Video,
        SnapshotClipType::Image => ClipType::Image,
        SnapshotClipType::Text => ClipType::Text,
        SnapshotClipType::Caption => ClipType::Caption,
        SnapshotClipType::Audio => ClipType::Audio,
        SnapshotClipType::Adjustment => ClipType::Adjustment,
        SnapshotClipType::ColorMatte => ClipType::ColorMatte,
        SnapshotClipType::Merged => ClipType::Merged,
        SnapshotClipType::Shape => ClipType::Shape,
        SnapshotClipType::MotionGraphic => ClipType::MotionGraphic,
        SnapshotClipType::Illustration => ClipType::Illustration,
        SnapshotClipType::Overlay => ClipType::Overlay,
    };

    // Unsupported clip types are detected at snapshot validation (never silent
    // drop). If one still reaches evaluation (e.g. merged/edge cases), it must
    // not produce a renderable clip.
    if matches!(
        clip_type,
        ClipType::MotionGraphic | ClipType::Illustration | ClipType::Overlay
    ) {
        info!(
            "[EVAL] clip {} type {:?} is not renderable natively; skipping (must be rejected at validation)",
            clip.id, clip_type
        );
        return None;
    }

    let is_colormatte = clip.clip_type == SnapshotClipType::ColorMatte;
    let is_adjustment = clip.clip_type == SnapshotClipType::Adjustment;

    let colormatte_color = clip.colormatte_color;

    let is_merged = clip.is_merged;
    let merged_clip_data: Vec<super::types::MergedClipEntry> = clip
        .merged_clip_data
        .iter()
        .map(|mc| super::types::MergedClipEntry {
            id: mc.id.clone(),
            clip_type: match mc.clip_type {
                SnapshotClipType::Video => ClipType::Video,
                SnapshotClipType::Image => ClipType::Image,
                SnapshotClipType::Text => ClipType::Text,
                SnapshotClipType::Caption => ClipType::Caption,
                _ => ClipType::Video,
            },
            display: mc.display.clone(),
            trim: mc.trim.clone(),
            transform: mc.transform.clone(),
            details: mc.details.clone(),
            effects: mc.effects.clone(),
            keyframe_ids: mc.keyframe_ids.clone(),
        })
        .collect();

    let track = project.tracks.iter().find(|t| t.id == clip.track_id);
    let track_type = track.map(|t| t.track_type.clone()).unwrap_or_default();
    let track_order = track.map(|t| t.order).unwrap_or(0);

    let keyframe_data = project.keyframe_tracks.get(&clip.id);

    // ── Keyframe domain (TS authority) ───────────────────────────────────
    // The frozen editor samples every keyframe track at
    //   `use-keyframe-playback.ts:169`  const clipTimeMs = timelineMs - clipStart;
    // with `clipStart = clip.display?.from ?? 0` — i.e. **display-relative**,
    // deliberately WITHOUT `trim.from`. The panels write at the same domain
    // (`engine/clip-time.ts:39-44` getClipLocalTimeMs). Adding `trim.from`
    // here (as this used to) shifts every keyframe on a trimmed clip by the
    // trim in-point, so a keyframe placed at the playhead would fire at the
    // wrong frame. `trim.from` remains correct — and is still applied — on the
    // media-seek path below (`local_time_ms`), which is a different domain.
    let mut clip_time_ms = ctx.time_ms - clip.display.from;
    // Freeze guard: an incoming clip without a pre-roll handle stays unadjusted
    // through the transition window, so its local time goes negative before its
    // real display.from. Hold it on its first frame (time 0) instead of seeking
    // before the in-point — keeps the transition-exit boundary continuous.
    if in_transition_window && clip_time_ms < 0.0 {
        clip_time_ms = 0.0;
    }

    let transform = evaluate_transform(
        project,
        clip,
        ctx,
        keyframe_data,
        frame_idx,
        is_representative,
        clip_time_ms,
    );

    let compositing = evaluate_compositing(
        project,
        clip,
        ctx,
        keyframe_data,
        frame_idx,
        is_representative,
        clip_time_ms,
    );

    // DIAG: log clip timing chain
    let is_diag = std::env::var("NATIVE_DIAG").is_ok();
    if is_diag {
        debug!(
            "[DIAG_CLIP_TIME] clip={} in_transition={} display_from={:.2} display_to={:.2} trim_from={:.2} trim_to={:.2} timeline_ms={:.2} clip_local_ms={:.2} effective_df={:.2} effective_tf={:.2}",
            clip.id, in_transition_window, clip.display.from, clip.display.to,
            clip.trim.from, clip.trim.to, ctx.time_ms, clip_time_ms,
            effective_display_from, effective_trim_from
        );
    }

    // PREVIEW_FIX 1.2: the video evaluation path must never hand audio-DSP,
    // clip-time or analysis-only kinds to the pixel renderer. Audio effects
    // stay in the project/audio snapshot for the mixer; they are excluded
    // here, not deleted. Unknown kinds are also excluded from pixels and
    // must be reported at validation time (see preflight stage-aware check).
    let effects: Vec<EvaluatedEffect> = clip
        .effects
        .iter()
        .filter(|e| e.enabled)
        .filter(|e| effect_domain(e.kind.as_str()) == EffectDomain::VideoPixel)
        .enumerate()
        .map(|(i, e)| {
            // Clip duration drives the donor clip-progress presets
            // (grow/shrink/move/spin/wiggle/camera-shake).
            super::effect_eval::set_clip_duration_ms(clip_duration_ms(clip));
            // Sequence fps drives the timecode burn-in (donor `cx` rate);
            // the clip name drives name burn-ins (donor `cx.clip_name`).
            super::effect_eval::set_sequence_fps(ctx.fps);
            super::effect_eval::set_clip_name(&clip.name);
            super::effect_eval::evaluate_effect(
                e,
                i as u32,
                keyframe_data,
                clip_time_ms,
                &clip.id,
                frame_idx,
                is_representative,
            )
        })
        .collect();
    debug!(
        "[EVAL_FX] clip={} effects_in={} effects_out={}",
        clip.id,
        clip.effects.len(),
        effects.len()
    );
    // Preview diagnostics: which kinds were routed away from pixels and why.
    // Audio-DSP exclusions log once per kind per process at info (the manual
    // "compressor on a video clip" scenario must be visible by default);
    // the full per-frame picture is one RUST_LOG away at debug.
    {
        use std::sync::OnceLock;
        static LOGGED_AUDIO_KINDS: OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
            OnceLock::new();
        let excluded: Vec<(&str, EffectDomain)> = clip
            .effects
            .iter()
            .filter(|e| e.enabled)
            .map(|e| (e.kind.as_str(), effect_domain(e.kind.as_str())))
            .filter(|(_, d)| *d != EffectDomain::VideoPixel)
            .collect();
        if !excluded.is_empty() {
            let kinds: Vec<&str> = excluded.iter().map(|(k, _)| *k).collect();
            tracing::debug!(
                target: "native_preview",
                "[NATIVE-PREVIEW][EVAL] clip={} pixel_effects={} routed_away={:?}",
                clip.id,
                effects.len(),
                excluded
                    .iter()
                    .map(|(k, d)| format!("{k}:{d:?}"))
                    .collect::<Vec<_>>(),
            );
            let audio: Vec<&&str> = kinds
                .iter()
                .filter(|k| effect_domain(k) == EffectDomain::AudioDsp)
                .collect();
            if !audio.is_empty() {
                let seen = LOGGED_AUDIO_KINDS.get_or_init(Default::default);
                let mut seen = seen.lock().unwrap_or_else(|e| e.into_inner());
                let fresh: Vec<String> = audio
                    .iter()
                    .map(|k| k.to_string())
                    .filter(|k| seen.insert(k.clone()))
                    .collect();
                if !fresh.is_empty() {
                    tracing::info!(
                        target: "native_preview",
                        "[NATIVE-PREVIEW][EVAL] clip={} audio kinds kept for the mixer (not pixels): {:?}",
                        clip.id,
                        fresh,
                    );
                }
            }
        }
    }

    let crop = evaluate_crop(
        project,
        clip,
        ctx,
        keyframe_data,
        frame_idx,
        is_representative,
        clip_time_ms,
    );

    let typography = match clip.clip_type {
        SnapshotClipType::Text | SnapshotClipType::Caption => {
            evaluate_typography(project, clip, ctx, &transform)
        }
        _ => None,
    };

    if let Some(ref typo) = typography {
        super::diag::log_parity_matrix(clip, typo);
    }

    let shape = match clip.clip_type {
        SnapshotClipType::Shape => evaluate_shape(project, clip),
        _ => None,
    };

    let media = if clip.clip_type == SnapshotClipType::Video
        || clip.clip_type == SnapshotClipType::Image
    {
        clip.details.get("src").and_then(|v| v.as_str()).map(|src| {
            // Phase 10 time-remapping: when the clip has a `timeRemap`
            // keyframe track with more than one keyframe (mirroring
            // `hasSpeedKeyframes` in video.tsx:512), the media seek time is
            // driven by the speed-curve LUT (`buildSourceTimeLUT`,
            // keyframe-engine.ts:308) instead of the linear
            // display→trim mapping. The LUT input is display-relative time
            // (`outputTimeMs = (frame / fps) * 1000`), and its output is the
            // source time which is then offset by `trim.from` — exactly
            // `seekTime = (trim.from / 1000) + sourceTimeSec` in video.tsx:529.
            let trim_from = if in_transition_window && effective_display_from != clip.display.from {
                effective_trim_from
            } else {
                clip.trim.from
            };
            let mut display_relative_ms =
                if in_transition_window && effective_display_from != clip.display.from {
                    ctx.time_ms - effective_display_from
                } else {
                    ctx.time_ms - clip.display.from
                };
            // Freeze guard (see clip_time_ms above): hold the first frame
            // while the transition window precedes the clip's display.from.
            if in_transition_window && display_relative_ms < 0.0 {
                display_relative_ms = 0.0;
            }
            let raw_local = match keyframe_data.and_then(|kf| kf.get("timeRemap")) {
                Some(track) if track.keyframes.len() > 1 => {
                    let kfs: Vec<(f64, f64, String)> = track
                        .keyframes
                        .iter()
                        .map(|k| (k.time, k.value, k.interpolation.clone()))
                        .collect();
                    trim_from
                        + super::keyframe_eval::compute_source_time_at_frame(
                            &kfs,
                            track.default_value,
                            display_relative_ms,
                            16,
                        )
                }
                _ => {
                    // Static timeRemap / playbackRate fallback — mirrors
                    // video.tsx:742 `effectivePlaybackRate = max(0.0625,
                    // (timeRemap/100)*playbackRate)` and audio.tsx:31.
                    // The snapshot writer defers both properties as static
                    // details (snapshot-canonicalize.ts DEFERRED_PASSTHROUGH),
                    // so when no multi-keyframe LUT exists the native
                    // evaluator must apply the percentage directly.
                    let time_remap_pct = clip
                        .details
                        .get("timeRemap")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(100.0);
                    let playback_rate = clip
                        .details
                        .get("playbackRate")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(1.0);
                    let effective = (time_remap_pct / 100.0) * playback_rate.max(0.0);
                    let factor = effective.max(0.0625);
                    trim_from + display_relative_ms * factor
                }
            };
            // Reverse playback (Phase 6 temporal foundation): `details.reverse`
            // mirrors the forward source-time mapping inside the trim window —
            // source = trim.to − (forward − trim.from) — so preview and export
            // evaluate the same mirrored source times.
            //
            // PREVIEW_FIX 5.1: `trim.to` is an exclusive endpoint. The mirror
            // can land exactly on it at the start of reverse playback, where
            // a provider may return empty/black. Nudge inside the valid
            // interval; the clamp below then holds the edge frame.
            let is_reversed = clip.details.get("reverse").and_then(|v| v.as_bool()) == Some(true)
                && clip.trim.to > clip.trim.from;
            let raw_local = if is_reversed {
                let mirrored = clip.trim.to - (raw_local - trim_from);
                if mirrored >= clip.trim.to {
                    // 0.5 ms sits inside any real frame (>1 ms at ≤1000 fps)
                    // while staying on the last valid source frame.
                    clip.trim.to - 0.5
                } else {
                    mirrored
                }
            } else {
                raw_local
            };
            // Preview parity clamp: webgl-transition-compositor.tsx:711 clamps the
            // outgoing source time to [trimFrom, trimTo] so transitions hold the
            // last real frame instead of seeking into the decoder dead-zone past
            // the video stream end (container duration > stream end → ffmpeg
            // returns empty/black). Matches the browser's HTMLVideoElement
            // clamp/hold-last-frame semantic.
            let local_time_ms = if clip.trim.to > clip.trim.from {
                raw_local.max(clip.trim.from).min(clip.trim.to)
            } else if clip.trim.to > 0.0 {
                raw_local.max(clip.trim.from).min(clip.trim.to)
            } else {
                raw_local.max(clip.trim.from)
            };
            // Media box dimensions: `details.width/height` are the
            // authoritative intrinsic size the editor stamps on import
            // (project-panel.tsx buildDragPayload). A missing / zero value
            // must NOT collapse to 1×1 — fall back to the project canvas so
            // the Transform/Transition chain keeps full resolution and the
            // executor's decoded-frame path (which uses the real frame
            // size) stays dominant.
            let fallback = (project.width.max(2) as f64, project.height.max(2) as f64);
            let width = clip
                .details
                .get("width")
                .and_then(|v| v.as_f64())
                .filter(|v| *v > 0.0)
                .unwrap_or(fallback.0);
            let height = clip
                .details
                .get("height")
                .and_then(|v| v.as_f64())
                .filter(|v| *v > 0.0)
                .unwrap_or(fallback.1);
            MediaRef {
                src: src.to_string(),
                provider_key: crate::types::provider_key_for(&src, &clip.id),
                local_time_ms,
                width,
                height,
                frame_blend: clip
                    .details
                    .get("frameBlend")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0)
                    .clamp(0.0, 100.0),
                source_reversed: is_reversed,
                trim_from_ms: trim_from,
                trim_to_ms: clip.trim.to,
            }
        })
    } else {
        None
    };

    let transition_opacity = 1.0;

    let masks = evaluate_masks(clip);

    Some(EvaluatedClip {
        clip_id: clip.id.clone(),
        clip_type,
        visible,
        z_index,
        transform,
        compositing,
        effects,
        crop,
        typography,
        media,
        transition_opacity,
        additive_blend: false,
        is_adjustment,
        is_colormatte,
        colormatte_color,
        shape,
        merged_clip_data: if is_merged {
            Some(merged_clip_data)
        } else {
            None
        },
        track_type,
        track_order,
        masks,
        transition_kind: None,
        transition_params: HashMap::new(),
        transition_pair_clip_id: None,
        transition_progress: 0.0,
        transition_is_incoming: false,
    })
}

/// Clip duration in ms, the donor `env.clip_seconds()` equivalent
/// (`vfx/mod.rs:439-449`). Uses display span (inclusive of transitions)
/// with the trim span as a fallback.
fn clip_duration_ms(clip: &Clip) -> f64 {
    let display = clip.display.to - clip.display.from;
    if display > 1e-9 {
        return display;
    }
    (clip.trim.to - clip.trim.from).max(0.0)
}

fn compute_z_index(project: &ProjectState, clip: &Clip) -> i32 {
    let track_order = project
        .tracks
        .iter()
        .find(|t| t.id == clip.track_id)
        .map(|t| t.order as i32)
        .unwrap_or(0);
    let is_adjustment = clip.clip_type == SnapshotClipType::Adjustment;
    if is_adjustment {
        track_order * 1000 + 500
    } else {
        track_order * 1000
    }
}

fn get_keyframe_value(
    keyframe_data: Option<&HashMap<String, KeyframeTrack>>,
    property: &str,
    time_ms: f64,
    default: f64,
    clip_id: &str,
    frame_idx: u64,
    is_representative: bool,
) -> f64 {
    match keyframe_data {
        Some(tracks) => match tracks.get(property) {
            Some(track) => {
                let resolved = keyframe_eval::sample_track(track, time_ms);
                if is_representative {
                    debug!(
                        "[KEYFRAME] frame={} clip={} property={} time_ms={:.2} num_keyframes={} default={} resolved={}",
                        frame_idx, clip_id, property, time_ms, track.keyframes.len(), track.default_value, resolved
                    );
                }
                resolved
            }
            None => {
                if is_representative {
                    debug!(
                        "[KEYFRAME] frame={} clip={} property={} time_ms={:.2} NO_TRACK default={}",
                        frame_idx, clip_id, property, time_ms, default
                    );
                }
                default
            }
        },
        None => default,
    }
}

/// Structured keyframe interpolation moved to `keyframe_eval::sample_track`.
///
/// This module used to carry its own `interpolate_keyframes_structured`, a
/// near-copy of the sampler. It was NOT identical, and the differences were
/// real bugs rather than style:
///
///   - degenerate segment (two keyframes at the same time): this copy divided by
///     `(b.time - a.time).max(1e-9)`, which yields a huge `u`, so the eased
///     result was garbage; `sample_track` returns `b.value`, matching the
///     "later keyframe wins" rule the tuple API's NaN guard approximates.
///   - `hold`/`step`: this copy special-cased them, `sample_track` relies on
///     `segment_progress_snapshot` returning the 0 sentinel — both land on
///     `a.value`, so that one was harmless duplication.
///   - the non-finite guard: this copy fell back to the linear `u`;
///     `sample_track` does not need it because the catalog never returns
///     non-finite for a known id.
///
/// With two samplers, a transform property and an effect property could resolve
/// the SAME keyframe differently. Hard rule §1.15 puts the math in exactly one
/// place, so this module now calls `keyframe_eval::sample_track` like every
/// other consumer.

fn evaluate_transform(
    _project: &ProjectState,
    clip: &Clip,
    _ctx: &FrameContext,
    keyframe_data: Option<&HashMap<String, KeyframeTrack>>,
    frame_idx: u64,
    is_representative: bool,
    clip_time_ms: f64,
) -> EvaluatedTransform {
    let base = &clip.transform;

    let x = get_keyframe_value(
        keyframe_data,
        "x",
        clip_time_ms,
        base.x,
        &clip.id,
        frame_idx,
        is_representative,
    );
    let y = get_keyframe_value(
        keyframe_data,
        "y",
        clip_time_ms,
        base.y,
        &clip.id,
        frame_idx,
        is_representative,
    );
    let scale_x = get_keyframe_value(
        keyframe_data,
        "scaleX",
        clip_time_ms,
        base.scale_x,
        &clip.id,
        frame_idx,
        is_representative,
    );
    let scale_y = get_keyframe_value(
        keyframe_data,
        "scaleY",
        clip_time_ms,
        base.scale_y,
        &clip.id,
        frame_idx,
        is_representative,
    );
    let rotate = get_keyframe_value(
        keyframe_data,
        "rotate",
        clip_time_ms,
        base.rotate,
        &clip.id,
        frame_idx,
        is_representative,
    );
    let anchor_x = get_keyframe_value(
        keyframe_data,
        "anchorX",
        clip_time_ms,
        base.anchor_x,
        &clip.id,
        frame_idx,
        is_representative,
    );
    let anchor_y = get_keyframe_value(
        keyframe_data,
        "anchorY",
        clip_time_ms,
        base.anchor_y,
        &clip.id,
        frame_idx,
        is_representative,
    );

    let width = clip
        .details
        .get("width")
        .and_then(|v| v.as_f64())
        .filter(|v| *v > 0.0)
        .unwrap_or(0.0);
    let height = clip
        .details
        .get("height")
        .and_then(|v| v.as_f64())
        .filter(|v| *v > 0.0)
        .unwrap_or(0.0);

    EvaluatedTransform {
        x,
        y,
        scale_x,
        scale_y,
        rotate,
        anchor_x,
        anchor_y,
        width,
        height,
        flip_x: base.flip_x,
        flip_y: base.flip_y,
    }
}

fn evaluate_compositing(
    _project: &ProjectState,
    clip: &Clip,
    _ctx: &FrameContext,
    keyframe_data: Option<&HashMap<String, KeyframeTrack>>,
    frame_idx: u64,
    is_representative: bool,
    clip_time_ms: f64,
) -> EvaluatedCompositing {
    let base = &clip.transform;

    let opacity = get_keyframe_value(
        keyframe_data,
        "opacity",
        clip_time_ms,
        base.opacity,
        &clip.id,
        frame_idx,
        is_representative,
    );

    let blend_mode_str = clip
        .details
        .get("blendMode")
        .and_then(|v| v.as_str())
        .unwrap_or("normal");
    let blend_mode = match blend_mode_str {
        "dissolve" => BlendMode::Dissolve,
        "multiply" => BlendMode::Multiply,
        "screen" => BlendMode::Screen,
        "overlay" => BlendMode::Overlay,
        "darken" => BlendMode::Darken,
        "lighten" => BlendMode::Lighten,
        "color-dodge" => BlendMode::ColorDodge,
        "color-burn" => BlendMode::ColorBurn,
        "hard-light" => BlendMode::HardLight,
        "soft-light" => BlendMode::SoftLight,
        "difference" => BlendMode::Difference,
        "exclusion" => BlendMode::Exclusion,
        "hue" => BlendMode::Hue,
        "saturation" => BlendMode::Saturation,
        "color" => BlendMode::Color,
        "luminosity" => BlendMode::Luminosity,
        "linear-burn" => BlendMode::LinearBurn,
        "darker-color" => BlendMode::DarkerColor,
        "linear-dodge" => BlendMode::LinearDodge,
        "lighter-color" => BlendMode::LighterColor,
        "vivid-light" => BlendMode::VividLight,
        "linear-light" => BlendMode::LinearLight,
        "pin-light" => BlendMode::PinLight,
        "hard-mix" => BlendMode::HardMix,
        "subtract" => BlendMode::Subtract,
        "divide" => BlendMode::Divide,
        "linear-dodge-add" => BlendMode::LinearDodge, // alias from Premiere "Linear Dodge (Add)"
        _ => {
            if blend_mode_str != "normal" {
                tracing::warn!(
                    "[EVAL] unknown blendMode '{}' → Normal fallback (clip={})",
                    blend_mode_str,
                    clip.id
                );
            }
            BlendMode::Normal
        }
    };

    // Blend-mode param: HSL modes use 0.5 as neutral; Dissolve carries a
    // per-clip stable hash seed (0..1) so per-pixel dithering is deterministic
    // and temporally stable. Filled here so CPU and GPU see the same seed
    // through EvaluatedCompositing/CompositeLayer.
    let blend_mode_param = if matches!(
        blend_mode,
        BlendMode::Hue | BlendMode::Saturation | BlendMode::Color | BlendMode::Luminosity
    ) {
        Some(0.5_f64)
    } else if matches!(blend_mode, BlendMode::Dissolve) {
        // FNV-1a hash of clip id → 0..1
        let mut h: u64 = 14695981039346656037;
        for b in clip.id.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(1099511628211);
        }
        // Mix in frame index for uniqueness across evaluations while staying
        // frame-stable within one render (seed doesn't vary per frame).
        let seed = (h % 1000000) as f64 / 1000000.0;
        Some(seed)
    } else {
        None
    };

    EvaluatedCompositing {
        opacity,
        blend_mode,
        blend_mode_param,
    }
}

fn evaluate_masks(clip: &Clip) -> Vec<Mask> {
    parse_mask_bag(clip.details.get("masks"))
}

/// Parse a canonical mask bag (`{ masks: [...] }` — the ClipMasks schema used
/// by both clip-level opacity masks and per-effect `effectMasks`). Shared by
/// the opacity-mask evaluator and the effect-mask evaluator so the geometry,
/// feather, expansion, inversion and multi-mask semantics stay identical.
pub fn parse_mask_bag(value: Option<&serde_json::Value>) -> Vec<Mask> {
    let masks_obj = match value.and_then(|v| v.as_object()) {
        Some(obj) => obj,
        None => return Vec::new(),
    };
    let mask_list = match masks_obj.get("masks").and_then(|v| v.as_array()) {
        Some(arr) => arr,
        None => return Vec::new(),
    };

    let mut result = Vec::new();
    for m in mask_list {
        // Disabled masks are skipped — matches the preview (`getMaskStyle`
        // returns {} for `enabled === false`).
        if m.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
            continue;
        }
        let mask_type_str = match m.get("type").and_then(|v| v.as_str()) {
            Some(t) => t,
            None => continue,
        };
        let mask_shape = match mask_type_str {
            "oval" | "ellipse" => MaskShape::Oval,
            "rectangle" | "rect" => MaskShape::Rectangle,
            "custom" | "polygon" => MaskShape::Custom,
            _ => continue,
        };
        let points: Vec<(f64, f64)> = m
            .get("points")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|p| {
                        let x = p.get("x").and_then(|v| v.as_f64())?;
                        let y = p.get("y").and_then(|v| v.as_f64())?;
                        Some((x, y))
                    })
                    .collect()
            })
            .unwrap_or_default();
        result.push(Mask {
            mask_type: mask_shape,
            x: m.get("x").and_then(|v| v.as_f64()).unwrap_or(0.5),
            y: m.get("y").and_then(|v| v.as_f64()).unwrap_or(0.5),
            width: m.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0),
            height: m.get("height").and_then(|v| v.as_f64()).unwrap_or(0.0),
            rotation: m.get("rotation").and_then(|v| v.as_f64()).unwrap_or(0.0),
            inverted: m.get("inverted").and_then(|v| v.as_bool()).unwrap_or(false),
            feather_norm: m.get("feather").and_then(|v| v.as_f64()).unwrap_or(0.0),
            corner_radius: m
                .get("cornerRadius")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0),
            opacity: m.get("opacity").and_then(|v| v.as_f64()).unwrap_or(1.0),
            // Pen/polygon expansion as a fraction of the element width. Absent
            // (legacy fixtures / oval/rect, whose expansion is pre-applied into
            // their geometry) means 0.
            expansion_norm: m.get("expansion").and_then(|v| v.as_f64()).unwrap_or(0.0),
            points,
        });
    }
    result
}

/// Evaluate a shape clip's canonical style — a faithful port of the preview's
/// `player/items/shape.tsx` semantics: a solid rectangle filling the element
/// with `backgroundColor` (preview default `#808080`) and a `borderRadius`
/// percentage applied to `min(details.width, details.height)`.
fn evaluate_shape(project: &ProjectState, clip: &Clip) -> Option<ShapeStyle> {
    let details = &clip.details;

    let color_str = details
        .get("backgroundColor")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| details.get("shapeFill").and_then(|v| v.as_str()))
        .unwrap_or("#808080");

    let fill = parse_hex_color(color_str).unwrap_or([0x80, 0x80, 0x80, 255]);

    // Preview: `min(details.width || 600, details.height || 120) * (borderRadius / 100)`.
    let radius_pct = details
        .get("borderRadius")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
        .clamp(0.0, 100.0);
    let rect_w = details
        .get("width")
        .and_then(|v| v.as_f64())
        .unwrap_or(600.0);
    let rect_h = details
        .get("height")
        .and_then(|v| v.as_f64())
        .unwrap_or(120.0);
    let radius_px = rect_w.min(rect_h) * (radius_pct / 100.0);

    // Store as a fraction of half the smaller canvas dimension so the renderer
    // can re-derive the pixel radius on the actual rect.
    let min_canvas = (project.width as f64).min(project.height as f64);
    let border_radius_norm = if min_canvas > 0.0 {
        ((2.0 * radius_px) / min_canvas).clamp(0.0, 1.0)
    } else {
        0.0
    };

    Some(ShapeStyle {
        fill,
        border_radius_norm,
    })
}

fn evaluate_crop(
    _project: &ProjectState,
    clip: &Clip,
    _ctx: &FrameContext,
    keyframe_data: Option<&HashMap<String, KeyframeTrack>>,
    frame_idx: u64,
    is_representative: bool,
    clip_time_ms: f64,
) -> Option<Crop> {
    let has_crop = clip.details.contains_key("cropTop")
        || clip.details.contains_key("cropRight")
        || clip.details.contains_key("cropBottom")
        || clip.details.contains_key("cropLeft");

    if !has_crop {
        return None;
    }

    let top = get_keyframe_value(
        keyframe_data,
        "cropTop",
        clip_time_ms,
        clip.details
            .get("cropTop")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        &clip.id,
        frame_idx,
        is_representative,
    );
    let right = get_keyframe_value(
        keyframe_data,
        "cropRight",
        clip_time_ms,
        clip.details
            .get("cropRight")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        &clip.id,
        frame_idx,
        is_representative,
    );
    let bottom = get_keyframe_value(
        keyframe_data,
        "cropBottom",
        clip_time_ms,
        clip.details
            .get("cropBottom")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        &clip.id,
        frame_idx,
        is_representative,
    );
    let left = get_keyframe_value(
        keyframe_data,
        "cropLeft",
        clip_time_ms,
        clip.details
            .get("cropLeft")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        &clip.id,
        frame_idx,
        is_representative,
    );

    Some(Crop {
        top,
        right,
        bottom,
        left,
    })
}

fn evaluate_typography(
    project: &ProjectState,
    clip: &Clip,
    ctx: &FrameContext,
    transform: &EvaluatedTransform,
) -> Option<EvaluatedTypography> {
    let text = clip
        .details
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    if text.is_empty() {
        return None;
    }

    let canvas_width = project.width as f64;
    let canvas_height = project.height as f64;

    // Single source of truth: build the canonical IR once. Every visual value
    // downstream derives from it — no second parse of `clip.details`.
    let ir = super::text_render_ir::build_text_render_ir(clip);

    // Single shared layout engine (TRANSFORM_CONTRACT.md §3/§5): `build_layout`
    // measures into the content box, places its top-left at the object's
    // position, and resolves the immutable LayoutResult (box, pivot, baseline,
    // bounds, line metrics, layout hash) exactly once.
    let built = match ctx.measurer.as_deref() {
        Some(measurer) => super::typography_eval::build_layout(
            clip,
            canvas_width,
            canvas_height,
            transform,
            measurer,
            ctx.time_ms,
            ctx.fps,
        ),
        None => super::typography_eval::build_layout(
            clip,
            canvas_width,
            canvas_height,
            transform,
            &super::types::HeuristicTextMeasurer,
            ctx.time_ms,
            ctx.fps,
        ),
    };

    let mut words = built.words;
    let layout = built.layout;
    let style = super::text_render_ir::ir_to_typography_style(&ir, canvas_width);
    // Clip-level container background for ALL modes (caption boxed modes AND
    // plain text). Preview draws one continuous box around the whole text run
    // ("text run background"), not one per word — so plain text now resolves onto
    // the same unified group-box path as captions. `resolve_text_group_box`
    // returns None when any word carries its own background override, preserving
    // per-word backgrounds for caption word-highlight behavior.
    // A per-word background override (Preview word-highlight) lives in the
    // `wordBoxes` / `wordBackgrounds` detail objects — the same latch
    // `typography_eval` uses to suppress per-word boxes. Critically this must
    // NOT key off `word.background_color`: `build_layout` inherits the
    // clip-level `boxColor` into every word's `background_color` (via
    // `style.background_color`), so a plain clip-level box would otherwise be
    // mistaken for a per-word override and the unified group box would be
    // suppressed — losing the single background entirely.
    let has_per_word_bg = clip
        .details
        .get("wordBoxes")
        .and_then(|v| v.as_object())
        .map_or(false, |o| !o.is_empty())
        || clip
            .details
            .get("wordBackgrounds")
            .and_then(|v| v.as_object())
            .map_or(false, |o| !o.is_empty());
    let mut caption_group_box = crate::word_resolve::resolve_text_group_box(
        clip,
        (style.background_color.as_deref(), style.background_opacity),
        has_per_word_bg,
    );
    // `resolve_text_group_box` attaches a per-word-scoped `boxShadow2` shadow
    // when present. For a clip-level unified box the box shadow comes from the
    // editor's BOX-shadow sources (`boxShadow2` / legacy `boxShadow`) only —
    // collected into `style.shadow_layers`. `effects.shadow` is the editor's
    // TEXT Shadow control and must never land on the box (glyph shadows are
    // applied below via `glyph_shadow_layers`).
    if let Some(gb) = caption_group_box.as_mut() {
        if gb.shadow.is_none() {
            gb.shadow = style.shadow_layers.first().cloned();
        }
    }
    // Hard invariant (Text/Caption Render Contract §2): a unified clip-level
    // group box and per-word boxes are mutually exclusive. When the group box is
    // active and no word carries its own background override, EVERY
    // `WordLayout.word_box` MUST be `None` — the group box is the single source
    // of truth for background/border/padding/radius/shadow. Enforced at the
    // MODEL level (not only the renderer) so the diagnostic trace can never
    // report both `caption_group_box` and inherited per-word boxes at once.
    // This covers the plain-text path (`layout_with_style_full` unconditionally
    // resolves a per-word box from the inherited `boxColor`); the caption path
    // already suppresses via `suppress_per_word_bg`, so this is idempotent there.
    if caption_group_box.is_some() && !has_per_word_bg {
        for w in words.iter_mut() {
            w.word_box = None;
        }
    }

    // Round A (consolidated): clip-level glyph shadows (word_shadow) derive
    // from the single IR, resolved once in `build_text_render_ir`. The modern
    // `effects.shadow` layers (`glyph_shadow_layers` — the editor's Text Shadow
    // control) take precedence; the legacy `textShadow` family (ir.shadow) is
    // the fallback. No second parse of `clip.details` here.
    let glyph_shadow = ir
        .glyph_shadow_layers
        .first()
        .cloned()
        .or_else(|| ir.shadow.clone());
    if let Some(ts) = &glyph_shadow {
        let shadow = BoxShadow {
            x: ts.x,
            y: ts.y,
            blur: ts.blur,
            color: [ts.color.0, ts.color.1, ts.color.2, ts.color.3],
        };
        for w in words.iter_mut() {
            if w.word_shadow.is_none() {
                w.word_shadow = Some(shadow);
            }
        }
    }

    // Resolve the final weight/style. The editor sometimes ships a single font
    // file whose PostScript name already encodes the intended weight/style
    // ("Pacifico-BoldItalic") but does NOT set details.fontWeight/fontStyle.
    // When details doesn't carry an explicit weight/style, infer it from the
    // clip's referenced font so the rasterizer requests the correct face
    // instead of collapsing everything to Regular 400.
    let explicit_weight = clip
        .details
        .get("fontWeight")
        .or_else(|| clip.details.get("font_weight"))
        .is_some();
    let explicit_style = clip.details.get("fontStyle").is_some();
    let (final_weight, final_style) = if explicit_weight && explicit_style {
        (style.font_weight, style.font_style.clone())
    } else if let Some((w, st)) = super::typography_eval::infer_clip_font(project, clip) {
        let weight = if explicit_weight {
            style.font_weight
        } else {
            w as f64
        };
        let st = if explicit_style {
            style.font_style.clone()
        } else {
            st
        };
        (weight, st)
    } else {
        (style.font_weight, style.font_style.clone())
    };

    let canonical_words = if words.is_empty() {
        None
    } else {
        Some(super::word_resolve::resolve_canonical_words(
            clip,
            &style,
            &words,
            ctx.time_ms,
            ctx.fps,
        ))
    };

    // ── Property trace (always-on): Evaluator stage ──
    // Record every resolved canonical property path (canonicalWord.* /
    // canonicalTypography.* / layout.*) plus per-word override inheritance
    // and animation status. Observational only — never mutates `typo`.

    let mut typo = EvaluatedTypography {
        font_family: style.font_family,
        font_size: style.font_size,
        font_weight: final_weight,
        font_style: final_style,
        color: style.color,
        text_align: style.text_align,
        background_color: style.background_color,
        background_opacity: style.background_opacity,
        border_radius: style.border_radius,
        padding: style.padding,
        box_shadow: style.box_shadow,
        stroke: style.stroke,
        text_gradient: style.text_gradient,
        glow: style.glow,
        letter_spacing: style.letter_spacing,
        line_height: style.line_height,
        text_transform: style.text_transform,
        text_decoration: style.text_decoration,
        word_spacing: style.word_spacing,
        word_break: style.word_break,
        writing_mode: style.writing_mode,
        max_width: style.max_width,
        words,
        layout,
        caption_group_box,
        canonical_words,
        dynamic: None, // filled in below by typography::animation::evaluate_dynamic
        stroke_layers: style.stroke_layers,
        glow_layers: style.glow_layers,
        shadow_layers: style.shadow_layers,
        // ALL effects.shadow layers (Preview paints every layer as a CSS
        // text-shadow on the glyphs). The single-layer `word_shadow` stamp
        // below stays for per-word-override precedence and diagnostics.
        glyph_shadow_layers: ir
            .glyph_shadow_layers
            .iter()
            .map(|ts| BoxShadow {
                x: ts.x,
                y: ts.y,
                blur: ts.blur,
                color: [ts.color.0, ts.color.1, ts.color.2, ts.color.3],
            })
            .collect(),
        outline_layers: style.outline_layers,
        background_gradient: style.background_gradient,
    };

    // ── Animation / reveal technology (gallery family + reveals) ────────────
    // Runs AFTER static layout/paint resolution so it can fold its state into
    // the renderer-independent `dynamic` channel. Caption karaoke continues to
    // flow through WordLayout.anim_* as before; this path carries the gallery
    // in/out/loop + per-word entry + reveal families.
    crate::typography::animation::evaluate_dynamic(
        &clip.details,
        ctx.time_ms,
        clip.display.from,
        clip.display.to,
        &mut typo,
    );

    // OBSERVATIONAL ONLY: dump every evaluated field at the Evaluator stage.
    // This never alters the values flowing downstream.
    if super::diag::diag_enabled() {
        super::diag::log_stage_rows("Evaluator", &clip.id, &super::diag::typography_rows(&typo));
    }

    super::diag::trace_evaluator(&clip.id, clip, &typo);
    super::diag::trace_evaluator_word_overrides(&clip.id, clip, &typo.words);

    Some(typo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ner_protocol::snapshot::{TimeRange, Transform as SnapshotTransform};
    use ner_snapshot::{ClipType, ProjectState, Track};

    fn make_clip(details: serde_json::Value) -> Clip {
        Clip {
            id: "clip-1".to_string(),
            name: "clip-1".to_string(),
            clip_type: ClipType::ColorMatte,
            track_id: "track-1".to_string(),
            display: TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            transform: SnapshotTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                opacity: 1.0,
                flip_x: false,
                flip_y: false,
                anchor_x: 0.5,
                anchor_y: 0.5,
            },
            details: details.as_object().unwrap().clone().into_iter().collect(),
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        }
    }

    fn project() -> ProjectState {
        ProjectState {
            width: 320,
            height: 180,
            fps: 30.0,
            duration_ms: 1000.0,
            background: ner_protocol::snapshot::Background {
                bg_type: "color".to_string(),
                value: "#000000".to_string(),
            },
            tracks: vec![Track {
                id: "track-1".to_string(),
                track_type: "video".to_string(),
                order: 0,
                muted: false,
                hidden: false,
                clip_ids: vec!["clip-1".to_string()],
            }],
            clips: vec![],
            transitions: vec![],
            keyframe_tracks: std::collections::HashMap::new(),
            fonts: vec![],
            global_grading: ner_protocol::snapshot::GlobalGrading {
                enabled: false,
                params: std::collections::HashMap::new(),
            },
            total_frames: 31,
        }
    }

    #[test]
    fn evaluate_masks_maps_type_aliases() {
        let clip = make_clip(serde_json::json!({
            "masks": { "masks": [
                { "type": "ellipse", "x": 0.5, "y": 0.5 },
                { "type": "rect", "x": 0.5, "y": 0.5 },
                { "type": "polygon", "points": [{"x":0.2,"y":0.2},{"x":0.8,"y":0.2},{"x":0.5,"y":0.8}] },
                { "type": "nonsense" },
            ] },
        }));
        let masks = evaluate_masks(&clip);
        assert_eq!(masks.len(), 3, "unknown types are dropped");
        assert_eq!(masks[0].mask_type, MaskShape::Oval, "ellipse -> Oval");
        assert_eq!(
            masks[1].mask_type,
            MaskShape::Rectangle,
            "rect -> Rectangle"
        );
        assert_eq!(masks[2].mask_type, MaskShape::Custom, "polygon -> Custom");
        assert_eq!(masks[2].points.len(), 3);
    }

    #[test]
    fn evaluate_masks_skips_disabled() {
        let clip = make_clip(serde_json::json!({
            "masks": { "masks": [
                { "type": "rectangle", "enabled": false },
                { "type": "oval", "enabled": true },
            ] },
        }));
        let masks = evaluate_masks(&clip);
        assert_eq!(masks.len(), 1, "disabled masks are skipped");
        assert_eq!(masks[0].mask_type, MaskShape::Oval);
    }

    #[test]
    fn evaluate_masks_parses_phase8_fields() {
        let clip = make_clip(serde_json::json!({
            "masks": { "masks": [{
                "type": "rectangle",
                "x": 0.25, "y": 0.5,
                "width": 0.5, "height": 1.0,
                "rotation": 30.0,
                "inverted": true,
                "feather": 0.1,
                "cornerRadius": 0.5,
                "opacity": 0.5,
            }] },
        }));
        let masks = evaluate_masks(&clip);
        assert_eq!(masks.len(), 1);
        assert_eq!(masks[0].x, 0.25);
        assert_eq!(masks[0].feather_norm, 0.1);
        assert_eq!(masks[0].corner_radius, 0.5);
        assert_eq!(masks[0].opacity, 0.5);
        assert!(masks[0].inverted);
    }

    #[test]
    fn evaluate_masks_empty_when_absent() {
        let clip = make_clip(serde_json::json!({ "color": "#ff0000" }));
        assert!(evaluate_masks(&clip).is_empty());
    }

    #[test]
    fn evaluate_shape_defaults_gray() {
        let clip = make_clip(serde_json::json!({}));
        let shape = evaluate_shape(&project(), &clip).expect("shape eval");
        assert_eq!(shape.fill, [0x80, 0x80, 0x80, 255]);
        assert_eq!(shape.border_radius_norm, 0.0);
    }

    #[test]
    fn evaluate_shape_prefers_background_color_over_shape_fill() {
        let clip = make_clip(serde_json::json!({
            "backgroundColor": "#ff0000",
            "shapeFill": "#00ff00",
        }));
        let shape = evaluate_shape(&project(), &clip).expect("shape eval");
        assert_eq!(shape.fill, [0xff, 0x00, 0x00, 255]);
    }

    #[test]
    fn evaluate_shape_uses_shape_fill_as_fallback() {
        let clip = make_clip(serde_json::json!({ "shapeFill": "#00ff00ff" }));
        let shape = evaluate_shape(&project(), &clip).expect("shape eval");
        assert_eq!(shape.fill, [0x00, 0xff, 0x00, 0xff]);
    }

    #[test]
    fn evaluate_shape_border_radius_maps_to_norm() {
        // min_canvas = min(320,180) = 180. radius_px = min(600,120)*(50/100) = 60.
        // border_radius_norm = (2*60)/180 = 0.666...
        let clip = make_clip(serde_json::json!({ "borderRadius": 50 }));
        let shape = evaluate_shape(&project(), &clip).expect("shape eval");
        let expected = (2.0 * 60.0) / 180.0;
        assert!((shape.border_radius_norm - expected).abs() < 1e-9);
    }

    #[test]
    fn evaluate_shape_clamps_border_radius() {
        let clip = make_clip(serde_json::json!({ "borderRadius": 250 }));
        let shape = evaluate_shape(&project(), &clip).expect("shape eval");
        assert!(shape.border_radius_norm <= 1.0, "radius clamps to 100%");
    }

    #[test]
    fn evaluate_shape_falls_back_to_gray_on_bad_hex() {
        let clip = make_clip(serde_json::json!({ "backgroundColor": "not-a-color" }));
        let shape = evaluate_shape(&project(), &clip).expect("shape eval");
        assert_eq!(shape.fill, [0x80, 0x80, 0x80, 255]);
    }

    #[test]
    fn parse_hex_color_6_and_8_digit() {
        assert_eq!(parse_hex_color("#ff0000"), Some([0xff, 0x00, 0x00, 0xff]));
        assert_eq!(parse_hex_color("#00ff0080"), Some([0x00, 0xff, 0x00, 0x80]));
        // The parser trims a leading '#' so a bare hex also works.
        assert_eq!(parse_hex_color("ff0000"), Some([0xff, 0x00, 0x00, 0xff]));
        assert_eq!(parse_hex_color("#123"), None);
        assert_eq!(parse_hex_color(""), None);
    }

    #[test]
    fn mask_feather_coverage_falls_off_at_edge() {
        let mask = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.5,
            y: 0.5,
            width: 0.5,
            height: 0.5,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.1,
            opacity: 1.0,
            ..Default::default()
        };
        // Deep center: well inside (25px = 2.5σ for σ=10px) -> ~full visibility.
        assert!(
            mask.coverage_at(0.5, 0.5, 100.0, 100.0) > 0.99,
            "center near 1"
        );
        // Just outside the hard edge, within the feather band -> partial.
        let partial = mask.coverage_at(0.77, 0.5, 100.0, 100.0);
        assert!(
            partial > 0.0 && partial < 1.0,
            "feather edge is partial, got {partial}"
        );
        // Far outside the gaussian tail -> ~zero.
        assert!(
            mask.coverage_at(2.0, 0.5, 100.0, 100.0) < 0.001,
            "far outside ~0"
        );
    }

    #[test]
    fn mask_feather_matches_erf_profile() {
        // Rectangle with an exact SDF (flat top edge at y=1.0). Feather
        // contract: σ = ½·feather, so feather_norm 0.1 over elem_w 100 =
        // a 10px transition, σ = 5px. Width 2.0 keeps x fully inside so
        // the edge is a flat line.
        let mask = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.5,
            y: 0.5,
            width: 2.0,
            height: 1.0,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.1,
            opacity: 1.0,
            ..Default::default()
        };
        // At the boundary (d=0) the soft coverage is exactly 0.5.
        assert!(
            (mask.coverage_at(0.5, 1.0, 100.0, 100.0) - 0.5).abs() < 1e-6,
            "edge s=0.5"
        );
        // At one sigma OUTSIDE (d=5px) coverage ≈ 0.1587 (1 - 0.8413).
        let at_sigma = mask.coverage_at(0.5, 1.05, 100.0, 100.0);
        assert!(
            (at_sigma - 0.1587).abs() < 1e-3,
            "one sigma outside ≈ 0.159, got {at_sigma}"
        );
        // At one sigma INSIDE (d=-5px) coverage ≈ 0.8413.
        let inside_sigma = mask.coverage_at(0.5, 0.95, 100.0, 100.0);
        assert!(
            (inside_sigma - 0.8413).abs() < 1e-3,
            "one sigma inside ≈ 0.841, got {inside_sigma}"
        );
    }

    #[test]
    fn mask_no_feather_is_hard_edge() {
        let mask = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.5,
            y: 0.5,
            width: 0.5,
            height: 0.5,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.0,
            opacity: 1.0,
            ..Default::default()
        };
        assert_eq!(mask.coverage_at(0.5, 0.5, 100.0, 100.0), 1.0);
        assert_eq!(mask.coverage_at(0.76, 0.5, 100.0, 100.0), 0.0);
    }

    #[test]
    fn mask_opacity_is_mask_strength() {
        // With opacity 0.4: inside fully visible (1.0), outside partial (1-0.4=0.6).
        let mask = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.5,
            y: 0.5,
            width: 0.5,
            height: 0.5,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.0,
            opacity: 0.4,
            ..Default::default()
        };
        assert_eq!(mask.coverage_at(0.5, 0.5, 100.0, 100.0), 1.0);
        assert!((mask.coverage_at(0.9, 0.5, 100.0, 100.0) - 0.6).abs() < 1e-9);
        // Inverted with opacity 0.4: inside -> 1-0.4=0.6, outside -> 1.0.
        let inv = Mask {
            inverted: true,
            ..mask
        };
        assert!((inv.coverage_at(0.5, 0.5, 100.0, 100.0) - 0.6).abs() < 1e-9);
        assert_eq!(inv.coverage_at(0.9, 0.5, 100.0, 100.0), 1.0);
    }

    #[test]
    fn mask_union_is_max_visibility() {
        let a = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.3,
            y: 0.5,
            width: 0.3,
            height: 0.5,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.0,
            opacity: 1.0,
            ..Default::default()
        };
        let b = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.7,
            y: 0.5,
            width: 0.3,
            height: 0.5,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.0,
            opacity: 1.0,
            ..Default::default()
        };
        // Between the two rects (x=0.5) neither covers -> union = 0.
        assert_eq!(
            Mask::combined_coverage(&[a.clone(), b.clone()], 0.5, 0.5, 100.0, 100.0),
            0.0
        );
        // At x=0.35 inside A only -> 1.
        assert_eq!(
            Mask::combined_coverage(&[a, b], 0.35, 0.5, 100.0, 100.0),
            1.0
        );
    }

    #[test]
    fn mask_oval_sdf_soft_edge() {
        let mask = Mask {
            mask_type: MaskShape::Oval,
            x: 0.5,
            y: 0.5,
            width: 0.4,
            height: 0.4,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.05,
            opacity: 1.0,
            ..Default::default()
        };
        // Center inside -> 1.0.
        assert_eq!(mask.coverage_at(0.5, 0.5, 100.0, 100.0), 1.0);
        // Outside the ellipse -> partial gaussian falloff, not hard.
        let out = mask.coverage_at(0.9, 0.5, 100.0, 100.0);
        assert!(out > 0.0 && out < 1.0, "oval feather partial, got {out}");
    }

    #[test]
    fn mask_corner_radius_removes_corner() {
        let square = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.5,
            y: 0.5,
            width: 0.5,
            height: 0.5,
            rotation: 0.0,
            inverted: false,
            corner_radius: 0.0,
            ..Default::default()
        };
        let rounded = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.5,
            y: 0.5,
            width: 0.5,
            height: 0.5,
            rotation: 0.0,
            inverted: false,
            corner_radius: 1.0,
            ..Default::default()
        };
        // The exact corner is inside the square but outside the rounded rect.
        let corner = (0.745, 0.255);
        assert!(square.is_pixel_inside(corner.0, corner.1));
        assert!(!rounded.is_pixel_inside(corner.0, corner.1));
        // Center stays inside either way.
        assert!(rounded.is_pixel_inside(0.5, 0.5));
    }

    #[test]
    fn combined_coverage_is_union_max() {
        let a = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.25,
            y: 0.5,
            width: 0.5,
            height: 0.5,
            rotation: 0.0,
            inverted: false,
            opacity: 0.3,
            ..Default::default()
        };
        let b = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.5,
            y: 0.5,
            width: 0.5,
            height: 0.5,
            rotation: 0.0,
            inverted: false,
            opacity: 0.9,
            ..Default::default()
        };
        // Visibility semantics: inside a mask -> 1.0 (opacity only dims the
        // outside gray-out); outside a mask -> 1 - opacity. Union = max.
        // Point in both -> both fully visible -> 1.0.
        let cov = Mask::combined_coverage(&[a.clone(), b.clone()], 0.4, 0.5, 100.0, 100.0);
        assert_eq!(cov, 1.0);
        // Point only in b -> b's 1.0 beats a's outside 0.7.
        let cov_b = Mask::combined_coverage(&[a.clone(), b.clone()], 0.6, 0.5, 100.0, 100.0);
        assert_eq!(cov_b, 1.0);
        // Point outside both -> the lighter gray-out wins: max(0.7, 0.1) = 0.7.
        let cov_none = Mask::combined_coverage(&[a, b], 0.9, 0.5, 100.0, 100.0);
        assert!(
            (cov_none - 0.7).abs() < 1e-9,
            "outside both = max(1-op), got {cov_none}"
        );
    }

    /// Square custom mask (element 100x100): x in 30..70, y in 30..70.
    fn square_custom_mask(expansion_norm: f64) -> Mask {
        Mask {
            mask_type: MaskShape::Custom,
            x: 0.5,
            y: 0.5,
            width: 0.0,
            height: 0.0,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.0,
            corner_radius: 0.0,
            opacity: 1.0,
            expansion_norm,
            points: vec![(0.3, 0.3), (0.7, 0.3), (0.7, 0.7), (0.3, 0.7)],
        }
    }

    #[test]
    fn mask_polygon_expansion_dilates_boundary() {
        // +10px expansion: a point 10px outside the original edge (x=80)
        // becomes the new 50% boundary (hard edge -> inside).
        let mask = square_custom_mask(0.1);
        assert_eq!(
            mask.coverage_at(0.80, 0.5, 100.0, 100.0),
            1.0,
            "10px outside the original edge is inside after +10px dilation"
        );
        assert_eq!(
            mask.coverage_at(0.85, 0.5, 100.0, 100.0),
            0.0,
            "15px outside the original edge stays outside"
        );
        // The original edge (x=70) is now deep inside.
        assert_eq!(mask.coverage_at(0.70, 0.5, 100.0, 100.0), 1.0);
    }

    #[test]
    fn mask_polygon_expansion_erodes_boundary() {
        // -10px expansion: a point 8px inside the original edge (x=62) is
        // 2px OUTSIDE the eroded boundary. (Exactly at |e| inside — x=60 —
        // the point sits ON the eroded boundary, which is inclusive: d=0.)
        let mask = square_custom_mask(-0.1);
        assert_eq!(
            mask.coverage_at(0.62, 0.5, 100.0, 100.0),
            0.0,
            "8px inside the original edge is outside after -10px erosion"
        );
        assert_eq!(
            mask.coverage_at(0.55, 0.5, 100.0, 100.0),
            1.0,
            "deep interior stays inside"
        );
        assert_eq!(
            mask.coverage_at(0.60, 0.5, 100.0, 100.0),
            1.0,
            "on the eroded boundary -> inclusive inside"
        );
    }

    #[test]
    fn mask_polygon_expansion_zero_matches_plain_polygon() {
        let plain = square_custom_mask(0.0);
        assert_eq!(plain.coverage_at(0.5, 0.5, 100.0, 100.0), 1.0);
        assert_eq!(plain.coverage_at(0.75, 0.5, 100.0, 100.0), 0.0);
        // Boundary behavior identical to the unshifted SDF: just outside is out.
        assert_eq!(plain.coverage_at(0.71, 0.5, 100.0, 100.0), 0.0);
    }

    #[test]
    fn mask_polygon_expansion_composes_with_feather() {
        // With feather, the 50% coverage point must sit exactly at the
        // EXPANDED boundary (d - expansion = 0), not the original one.
        let mask = Mask {
            mask_type: MaskShape::Custom,
            x: 0.5,
            y: 0.5,
            width: 0.0,
            height: 0.0,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.1, // 10px transition, σ = 5px
            corner_radius: 0.0,
            opacity: 1.0,
            expansion_norm: 0.1, // +10px dilation
            points: vec![(0.3, 0.3), (0.7, 0.3), (0.7, 0.7), (0.3, 0.7)],
        };
        let s = mask.coverage_at(0.80, 0.5, 100.0, 100.0);
        assert!(
            (s - 0.5).abs() < 1e-6,
            "coverage at the dilated boundary = 0.5, got {s}"
        );
    }

    #[test]
    fn plain_text_clip_level_box_unifies_group_box_and_suppresses_per_word() {
        // Regression (Round 6): a plain-text clip with a clip-level box must
        // produce ONE unified `caption_group_box` and suppress per-word
        // `word_box` entries. The per-word-override latch must key off the
        // `wordBoxes`/`wordBackgrounds` detail objects, NOT `word.background_color`
        // (which `build_layout` inherits from the clip-level `boxColor` via
        // `style.background_color`). Keying off `word.background_color` made every
        // clip-level box look like a per-word override, suppressing the unified
        // group box entirely (export fell back to two separate word boxes).
        let clip = Clip {
            id: "clip-1".to_string(),
            name: "clip-1".to_string(),
            clip_type: SnapshotClipType::Text,
            track_id: "track-1".to_string(),
            display: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 4000.0,
            },
            trim: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 4000.0,
            },
            transform: ner_protocol::snapshot::Transform::default(),
            details: serde_json::json!({
                "text": "New Text",
                "words": [
                    {"word": "New", "start": 0.0, "end": 2000.0},
                    {"word": "Text", "start": 0.0, "end": 2000.0}
                ],
                "wordBehavior": {"mode": "plain"},
                "fontSize": 48.0,
                "boxBackgroundEnabled": true,
                "boxColor": "#ff0000",
                "boxOpacity": 1.0,
                "boxPaddingX": 24.0,
                "boxPaddingY": 12.0,
                "boxRadius": 8.0
            })
            .as_object()
            .unwrap()
            .clone()
            .into_iter()
            .collect(),
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        };
        let ctx = FrameContext {
            frame_index: 0,
            time_ms: 1000.0,
            fps: 30.0,
            width: 1920,
            height: 1080,
            cancellation: Default::default(),
            measurer: None,
        };
        let evaluated = evaluate_clip(&project(), &clip, &ctx, 0, true).expect("evaluate");
        let typo = evaluated.typography.expect("typography present");
        assert!(
            typo.caption_group_box.is_some(),
            "plain text clip-level box must yield a unified caption_group_box (got None)"
        );
        assert!(
            typo.words.iter().all(|w| w.word_box.is_none()),
            "per-word boxes must be suppressed when a unified group box exists"
        );
        // Padding from the clip-level boxPaddingX/Y must survive into the unified
        // group box. This pins the native mapping: `boxPaddingX` -> `caption_group_box.
        // padding_x`. If the export snapshot ever omits `boxPaddingX`/`boxPaddingY`
        // (only `boxColor`/`boxRadius`/`boxBorderWidth` are emitted), this asserts and
        // points at the upstream snapshot-emission gap rather than the evaluator.
        let gb_pad = typo.caption_group_box.as_ref().unwrap();
        assert_eq!(
            gb_pad.padding_x, 24.0,
            "clip-level boxPaddingX must reach the group box"
        );
        assert_eq!(
            gb_pad.padding_y, 12.0,
            "clip-level boxPaddingY must reach the group box"
        );

        // Sanity: with a genuine per-word override the group box is suppressed
        // and the per-word box is kept.
        let per_word = Clip {
            id: "clip-2".to_string(),
            name: "clip-2".to_string(),
            clip_type: SnapshotClipType::Text,
            track_id: "track-1".to_string(),
            display: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 4000.0,
            },
            trim: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 4000.0,
            },
            transform: ner_protocol::snapshot::Transform::default(),
            details: serde_json::json!({
                "text": "New Text",
                "words": [
                    {"word": "New", "start": 0.0, "end": 2000.0},
                    {"word": "Text", "start": 0.0, "end": 2000.0}
                ],
                "wordBehavior": {"mode": "plain"},
                "fontSize": 48.0,
                "boxBackgroundEnabled": true,
                "boxColor": "#ff0000",
                "wordBoxes": { "0": { "boxBackgroundEnabled": true, "boxColor": "#00ff00" } }
            })
            .as_object()
            .unwrap()
            .clone()
            .into_iter()
            .collect(),
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        };
        let evaluated_pw = evaluate_clip(&project(), &per_word, &ctx, 0, true).expect("evaluate");
        let typo_pw = evaluated_pw.typography.expect("typography present");
        assert!(
            typo_pw.caption_group_box.is_none(),
            "per-word background override must suppress the unified group box"
        );
        assert!(
            typo_pw.words.iter().any(|w| w.word_box.is_some()),
            "per-word background override must keep the per-word box"
        );
    }

    #[test]
    fn plain_text_no_word_behavior_suppresses_per_word_boxes() {
        // Hard contract test (Render Contract §2): a plain Text clip (NO
        // `wordBehavior`, which would route through the caption TS-parity
        // layout) must STILL unify onto the single clip-level group box and set
        // every `WordLayout.word_box = None`. This is the exact contradiction the
        // export diagnostic reported: `caption_group_box.enabled=true` while
        // `words[].word_box.enabled=true`. The plain path (`layout_with_style_full`)
        // unconditionally resolves a per-word box from the inherited `boxColor`;
        // the centralized suppression in `evaluate_clip` must null it.
        let clip = Clip {
            id: "clip-plain".to_string(),
            name: "clip-plain".to_string(),
            clip_type: SnapshotClipType::Text,
            track_id: "track-1".to_string(),
            display: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 4000.0,
            },
            trim: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 4000.0,
            },
            transform: ner_protocol::snapshot::Transform::default(),
            details: serde_json::json!({
                "text": "New Text",
                "fontSize": 48.0,
                "boxBackgroundEnabled": true,
                "boxColor": "#ff0000",
                "boxPaddingX": 24.0,
                "boxPaddingY": 12.0,
                "boxRadius": 8.0
            })
            .as_object()
            .unwrap()
            .clone()
            .into_iter()
            .collect(),
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        };
        let ctx = FrameContext {
            frame_index: 0,
            time_ms: 1000.0,
            fps: 30.0,
            width: 1920,
            height: 1080,
            cancellation: Default::default(),
            measurer: None,
        };
        let evaluated = evaluate_clip(&project(), &clip, &ctx, 0, true).expect("evaluate");
        let typo = evaluated.typography.expect("typography present");
        assert!(
            typo.caption_group_box.is_some(),
            "plain text clip-level box must yield a unified caption_group_box"
        );
        assert!(
            typo.words.iter().all(|w| w.word_box.is_none()),
            "plain text MUST NOT carry inherited per-word boxes when a group box exists \
             (contradiction: caption_group_box + word_box both enabled)"
        );
        let gb_pad = typo.caption_group_box.as_ref().unwrap();
        assert_eq!(
            gb_pad.padding_x, 24.0,
            "clip-level boxPaddingX must reach the group box"
        );
        assert_eq!(
            gb_pad.padding_y, 12.0,
            "clip-level boxPaddingY must reach the group box"
        );
    }

    #[test]
    fn plain_text_clip_level_box_attaches_shadow_to_group_box() {
        // Regression (Round 7 + semantic fix): a clip-level unified group box
        // carries its drop shadow from the editor's BOX-shadow sources
        // (`boxShadow2` modern / legacy `boxShadow`). The editor's
        // `effects.shadow` is the TEXT Shadow control — Preview renders it as
        // a glyph `text-shadow`, never on the box. Asserting both halves here
        // locks the split so neither side leaks into the other again.
        let clip = Clip {
            id: "clip-shadow".to_string(),
            name: "clip-shadow".to_string(),
            clip_type: SnapshotClipType::Text,
            track_id: "track-1".to_string(),
            display: ner_protocol::snapshot::TimeRange { from: 0.0, to: 4000.0 },
            trim: ner_protocol::snapshot::TimeRange { from: 0.0, to: 4000.0 },
            transform: ner_protocol::snapshot::Transform::default(),
            details: serde_json::json!({
                "text": "New Text",
                "words": [
                    {"word": "New", "start": 0.0, "end": 2000.0},
                    {"word": "Text", "start": 0.0, "end": 2000.0}
                ],
                "wordBehavior": {"mode": "plain"},
                "fontSize": 48.0,
                "boxBackgroundEnabled": true,
                "boxColor": "#ff0000",
                "boxPaddingX": 24.0,
                "boxRadius": 8.0,
                "boxShadow2": { "enabled": true, "x": 18.0, "y": 2.0, "blur": 26.0, "color": "#000000" },
                "effects": { "shadow": { "enabled": true, "layers": [ { "x": 4.0, "y": 5.0, "blur": 6.0, "color": "#222222" } ] } }
            })
            .as_object()
            .unwrap()
            .clone()
            .into_iter()
            .collect(),
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        };
        let ctx = FrameContext {
            frame_index: 0,
            time_ms: 1000.0,
            fps: 30.0,
            width: 1920,
            height: 1080,
            cancellation: Default::default(),
            measurer: None,
        };
        let evaluated = evaluate_clip(&project(), &clip, &ctx, 0, true).expect("evaluate");
        let typo = evaluated.typography.expect("typography present");
        let gb = typo.caption_group_box.expect("caption_group_box present");
        let shadow = gb
            .shadow
            .expect("clip-level group box must carry the boxShadow2 drop shadow");
        assert_eq!(shadow.x, 18.0, "shadow.x must match boxShadow2.x");
        assert_eq!(shadow.y, 2.0, "shadow.y must match boxShadow2.y");
        assert_eq!(shadow.blur, 26.0, "shadow.blur must match boxShadow2.blur");

        // effects.shadow is the TEXT Shadow control: lands on every word's
        // glyph shadow, NOT on the group box (box carries boxShadow2 values).
        for w in &typo.words {
            let ws = w
                .word_shadow
                .as_ref()
                .expect("effects.shadow must produce a glyph word_shadow");
            assert_eq!(
                ws.x, 4.0,
                "glyph shadow.x must match effects.shadow layer x"
            );
            assert_eq!(
                ws.y, 5.0,
                "glyph shadow.y must match effects.shadow layer y"
            );
            assert_eq!(
                ws.blur, 6.0,
                "glyph shadow.blur must match effects.shadow layer blur"
            );
        }

        // Sanity: legacy `boxShadow` object also attaches to the group box.
        let legacy = Clip {
            id: "clip-shadow-legacy".to_string(),
            name: "clip-shadow-legacy".to_string(),
            clip_type: SnapshotClipType::Text,
            track_id: "track-1".to_string(),
            display: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 4000.0,
            },
            trim: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 4000.0,
            },
            transform: ner_protocol::snapshot::Transform::default(),
            details: serde_json::json!({
                "text": "New Text",
                "words": [ {"word": "New", "start": 0.0, "end": 2000.0} ],
                "wordBehavior": {"mode": "plain"},
                "fontSize": 48.0,
                "boxBackgroundEnabled": true,
                "boxColor": "#ff0000",
                "boxShadow": { "x": 5.0, "y": 6.0, "blur": 7.0, "color": "#111111" }
            })
            .as_object()
            .unwrap()
            .clone()
            .into_iter()
            .collect(),
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        };
        let ev_l = evaluate_clip(&project(), &legacy, &ctx, 0, true).expect("evaluate");
        let typo_l = ev_l.typography.expect("typography present");
        let gb_l = typo_l.caption_group_box.expect("caption_group_box present");
        let sh_l = gb_l
            .shadow
            .expect("legacy boxShadow must attach to group box");
        assert_eq!(sh_l.blur, 7.0, "legacy boxShadow.blur must attach");
    }

    // ── B2: rendered transform values resolve through the shared sampler ────
    //
    // The keyframe_eval tests pin the SAMPLER. These pin the RENDER VALUE, i.e.
    // that `evaluate_clip` actually routes a transform property through it. The
    // two together are what makes "a preset renders as a curve, not a line" a
    // verified property of the pipeline rather than of one function.

    fn ctx_at(time_ms: f64) -> FrameContext {
        FrameContext {
            frame_index: (time_ms / 1000.0 * 30.0) as u64,
            time_ms,
            fps: 30.0,
            width: 1920,
            height: 1080,
            cancellation: Default::default(),
            measurer: None,
        }
    }

    /// A keyframe with only the fields these tests care about set.
    ///
    /// NOTE the two `Keyframe` types in this crate: the snapshot's
    /// `ner_snapshot::Keyframe` (which `KeyframeTrack` holds, and which
    /// `sample_track` reads) is the smaller one — `time`/`value`/
    /// `interpolation`/`out_handle`/`in_handle`/`preset_id`/`preset_params`.
    /// `ner_protocol::snapshot::Keyframe` is the WIRE type and carries extra
    /// `id`/`handles`/`outgoing_interpolation` fields. Using the wrong one is a
    /// compile error, not a silent one, which is why this helper exists.
    fn kf(
        time: f64,
        value: f64,
        interpolation: &str,
        preset_id: Option<&str>,
    ) -> ner_snapshot::Keyframe {
        ner_snapshot::Keyframe {
            time,
            value,
            interpolation: interpolation.to_string(),
            out_handle: None,
            in_handle: None,
            preset_id: preset_id.map(|s| s.to_string()),
            preset_params: None,
        }
    }

    /// A `x` track with the given preset on the outgoing segment.
    fn x_track(preset_id: &str) -> KeyframeTrack {
        KeyframeTrack {
            property: "x".to_string(),
            default_value: 0.0,
            keyframes: vec![
                kf(0.0, 0.0, "preset", Some(preset_id)),
                kf(1000.0, 100.0, "preset", None),
            ],
        }
    }

    /// The same track with `hold` on the outgoing segment.
    fn x_track_with_hold() -> KeyframeTrack {
        KeyframeTrack {
            property: "x".to_string(),
            default_value: 0.0,
            keyframes: vec![kf(0.0, 0.0, "hold", None), kf(1000.0, 100.0, "hold", None)],
        }
    }

    fn project_with_x_track(preset_id: &str, time_ms: f64) -> ProjectState {
        let mut p = project();
        p.clips = vec![make_clip(serde_json::json!({}))];
        p.duration_ms = 1000.0;
        p.total_frames = 31;
        let mut tracks = std::collections::HashMap::new();
        tracks.insert("x".to_string(), x_track(preset_id));
        p.keyframe_tracks.insert("clip-1".to_string(), tracks);
        let _ = time_ms;
        p
    }

    #[test]
    fn a_transform_preset_renders_its_curve_not_a_line() {
        // The rendered `transform.x` at 500 ms must be the circOut value
        // (86.6025), not the linear 50.0. This is the transform half of the
        // regression: the effect half is covered in effect_eval and
        // keyframe_eval.
        let p = project_with_x_track("circOut", 500.0);
        let clip = p.clips[0].clone();
        let evaluated = evaluate_clip(&p, &clip, &ctx_at(500.0), 15, true).expect("clip evaluates");
        assert!(
            (evaluated.transform.x - 86.602540378).abs() < 1e-5,
            "transform.x must follow circOut, got {}",
            evaluated.transform.x
        );
    }

    #[test]
    fn a_transform_linear_preset_renders_the_line() {
        // Negative control: same endpoints, `linear` preset, so the midpoint IS
        // the ramp. Without this the test above could pass for any reason.
        let p = project_with_x_track("linear", 500.0);
        let clip = p.clips[0].clone();
        let evaluated = evaluate_clip(&p, &clip, &ctx_at(500.0), 15, true).expect("clip evaluates");
        assert!(
            (evaluated.transform.x - 50.0).abs() < 1e-9,
            "linear preset must render the ramp, got {}",
            evaluated.transform.x
        );
    }

    #[test]
    fn a_transform_hold_segment_holds_then_jumps() {
        // `hold`/`step` must not interpolate: the value stays at the segment
        // start right up to (but not at) the next keyframe.
        let track = x_track_with_hold();
        let mut p = project();
        p.clips = vec![make_clip(serde_json::json!({}))];
        let mut tracks = std::collections::HashMap::new();
        tracks.insert("x".to_string(), track);
        p.keyframe_tracks.insert("clip-1".to_string(), tracks);
        let clip = p.clips[0].clone();

        for t in [100.0, 500.0, 999.0] {
            let evaluated = evaluate_clip(&p, &clip, &ctx_at(t), 0, true).expect("evaluates");
            assert!(
                evaluated.transform.x.abs() < 1e-9,
                "hold must stay at the start value at {t}, got {}",
                evaluated.transform.x
            );
        }
        // The display window is [from, to) — `evaluate_clip` returns None at
        // exactly `to`, so probe just inside it. The hold releases only at the
        // final keyframe, which this build cannot observe through the rendered
        // path; `sample_track` covers that endpoint directly.
        let end = evaluate_clip(&p, &clip, &ctx_at(999.999), 30, true).expect("evaluates");
        assert!(
            end.transform.x.abs() < 1e-9,
            "hold must still be holding just before the last keyframe, got {}",
            end.transform.x
        );
        // Direct sampler check for the release itself.
        let direct = keyframe_eval::sample_track(&x_track_with_hold(), 1000.0);
        assert!(
            (direct - 100.0).abs() < 1e-9,
            "hold releases at the last keyframe, got {direct}"
        );
    }

    #[test]
    fn a_degenerate_transform_segment_renders_finite() {
        // Two keyframes at the same time fed through the rendered path must not
        // produce NaN/inf. This is the divergence that the de-duplicated sampler
        // fixes: the old local copy divided by `max(span, 1e-9)`.
        let mut track = x_track("linear");
        track.keyframes = vec![
            kf(0.0, 10.0, "linear", None),
            kf(0.0, 20.0, "linear", None),
            kf(1000.0, 30.0, "linear", None),
        ];
        let mut p = project();
        p.clips = vec![make_clip(serde_json::json!({}))];
        let mut tracks = std::collections::HashMap::new();
        tracks.insert("x".to_string(), track);
        p.keyframe_tracks.insert("clip-1".to_string(), tracks);
        let clip = p.clips[0].clone();

        let evaluated = evaluate_clip(&p, &clip, &ctx_at(500.0), 15, true).expect("evaluates");
        assert!(
            evaluated.transform.x.is_finite(),
            "a degenerate segment must render a finite value, got {}",
            evaluated.transform.x
        );
        // With the duplicate gone, the shared sampler returns the later
        // same-timestamp value (20) and ramps it to 30 across the real segment.
        assert!(
            evaluated.transform.x >= 20.0 && evaluated.transform.x <= 30.0,
            "expected a value on the 20->30 ramp, got {}",
            evaluated.transform.x
        );
    }

    #[test]
    fn transform_and_effect_samplers_agree_on_the_same_track() {
        // The explicit anti-duplication guard: one track, sampled through the
        // clip path (transform) and directly (effect path), must agree exactly.
        // While `clip_eval` carried its own copy this could drift.
        let track = x_track("circOut");
        let direct = keyframe_eval::sample_track(&track, 500.0);

        let mut p = project();
        p.clips = vec![make_clip(serde_json::json!({}))];
        let mut tracks = std::collections::HashMap::new();
        tracks.insert("x".to_string(), track);
        p.keyframe_tracks.insert("clip-1".to_string(), tracks);
        let clip = p.clips[0].clone();
        let rendered = evaluate_clip(&p, &clip, &ctx_at(500.0), 15, true).expect("evaluates");

        assert_eq!(
            rendered.transform.x, direct,
            "the transform path and the shared sampler must produce the same value"
        );
    }
}
