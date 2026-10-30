use std::collections::HashMap;

use ner_snapshot::{Clip, ClipType as SnapshotClipType, ProjectState};
use tracing::{debug, info};

use super::effect_domain::{effect_domain, EffectDomain};
use super::transition_eval;
use super::types::*;

pub mod compositing;
pub mod geometry;
pub mod masks;
pub mod transform;
pub mod typography;

#[cfg(test)]
mod tests;

pub use compositing::{compute_z_index, evaluate_compositing};
pub use geometry::{clip_duration_ms, evaluate_crop, evaluate_shape};
pub use masks::{evaluate_masks, parse_mask_bag};
pub use transform::{evaluate_transform, get_keyframe_value};
pub use typography::evaluate_typography;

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

    let media = if clip.clip_type == SnapshotClipType::Merged {
        Some(MediaRef {
            src: clip
                .details
                .get("src")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            provider_key: String::new(),
            local_time_ms: ctx.time_ms,
            width: project.width as f64,
            height: project.height as f64,
            frame_blend: 0.0,
            source_reversed: false,
            trim_from_ms: 0.0,
            trim_to_ms: 0.0,
        })
    } else if clip.clip_type == SnapshotClipType::Video || clip.clip_type == SnapshotClipType::Image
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
        recordly: None,
    })
}
