use std::collections::HashMap;

use ner_mask_intel::{
    CombineMode, MatteAlpha, MatteFormat, MatteInput, MatteTimeDomain, MediaTime,
    MissingMattePolicy,
};
use ner_snapshot::{Clip, KeyframeTrack};

use crate::keyframe_eval;
use crate::types::*;

/// The three clocks a matte can be authored against (see [`MatteTimeDomain`]).
///
/// `source_ms` is the value the clip evaluator already computed for media
/// seeking (trim + speed LUT + reverse + clamp); it must never be recomputed
/// independently here, or preview and export can disagree on seek results.
#[derive(Clone, Copy, Debug)]
pub struct MaskTimes {
    pub clip_ms: f64,
    pub source_ms: f64,
    pub timeline_ms: f64,
}

impl MaskTimes {
    /// All clocks collapse to one value — the legacy behaviour used when no
    /// timeline context is available (unit tests, effect-only callers).
    pub fn at_clip(ms: f64) -> Self {
        Self {
            clip_ms: ms,
            source_ms: ms,
            timeline_ms: ms,
        }
    }

    pub fn for_domain(&self, domain: MatteTimeDomain) -> f64 {
        match domain {
            MatteTimeDomain::Clip => self.clip_ms,
            MatteTimeDomain::Source => self.source_ms,
            MatteTimeDomain::Timeline => self.timeline_ms,
        }
    }
}

pub fn evaluate_masks(
    clip: &Clip,
    keyframes: Option<&HashMap<String, KeyframeTrack>>,
    time_ms: f64,
) -> Vec<Mask> {
    evaluate_masks_timed(clip, keyframes, MaskTimes::at_clip(time_ms))
}

pub fn evaluate_masks_timed(
    clip: &Clip,
    keyframes: Option<&HashMap<String, KeyframeTrack>>,
    times: MaskTimes,
) -> Vec<Mask> {
    parse_mask_bag_timed(clip.details.get("masks"), keyframes, times)
}

/// Parse a canonical mask bag (`{ masks: [...] }` — the ClipMasks schema used
/// by both clip-level opacity masks and per-effect `effectMasks`). Shared by
/// the opacity-mask evaluator and the effect-mask evaluator so the geometry,
/// feather, expansion, inversion and multi-mask semantics stay identical.
///
/// `keyframes`/`time_ms` drive mask tracking: a mask whose id has
/// `mask.{id}.a|b|c|d|tx|ty` tracks is transformed by the sampled
/// seed→frame affine (element-fraction space, written by the native
/// tracker). Without tracks the static geometry is used unchanged.
pub fn parse_mask_bag(
    value: Option<&serde_json::Value>,
    keyframes: Option<&HashMap<String, KeyframeTrack>>,
    time_ms: f64,
) -> Vec<Mask> {
    parse_mask_bag_timed(value, keyframes, MaskTimes::at_clip(time_ms))
}

/// Timed mask parse. Tracking affine still samples `clip_ms` (the tracker
/// writes clip-local keys); only the matte timestamp follows the mask's
/// `matteTimeDomain`.
pub fn parse_mask_bag_timed(
    value: Option<&serde_json::Value>,
    keyframes: Option<&HashMap<String, KeyframeTrack>>,
    times: MaskTimes,
) -> Vec<Mask> {
    let time_ms = times.clip_ms;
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
        let matte = parse_matte_input(m, times);
        let mask_type_str = match m.get("type").and_then(|v| v.as_str()) {
            Some(t) => t,
            // A matte entry may omit `type` entirely; geometry is unused.
            None if matte.is_some() => "matte",
            None => continue,
        };
        let mask_shape = match mask_type_str {
            "oval" | "ellipse" => MaskShape::Oval,
            "rectangle" | "rect" => MaskShape::Rectangle,
            "custom" | "polygon" => MaskShape::Custom,
            // Matte masks carry no geometry; the shape is a placeholder that is
            // never evaluated (ResolvedMaskStack samples the frame instead).
            "matte" => MaskShape::Rectangle,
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
        let mut mask = Mask {
            mask_type: mask_shape,
            x: m.get("x").and_then(|v| v.as_f64()).unwrap_or(0.5),
            y: m.get("y").and_then(|v| v.as_f64()).unwrap_or(0.5),
            width: m.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0),
            height: m.get("height").and_then(|v| v.as_f64()).unwrap_or(0.0),
            rotation: m.get("rotation").and_then(|v| v.as_f64()).unwrap_or(0.0),
            inverted: m.get("inverted").and_then(|v| v.as_bool()).unwrap_or(false),
            // Mask combination mode. `combine` is the canonical key; `mode` is
            // accepted so the wire format can follow the donor project. Absent
            // or unknown values fall back to Lighten (= the legacy union), so
            // existing projects keep their exact output.
            combine: m
                .get("combine")
                .or_else(|| m.get("mode"))
                .and_then(|v| v.as_str())
                .and_then(CombineMode::from_wire)
                .unwrap_or(CombineMode::Lighten),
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
            matte,
        };
        // Matte frames are already tracked; applying the geometry affine would
        // move a shape that is not sampled.
        if mask.matte.is_none() {
            if let Some(id) = m.get("id").and_then(|v| v.as_str()) {
                apply_tracked_affine(&mut mask, id, keyframes, time_ms);
            }
        }
        result.push(mask);
    }
    result
}

/// Parse the optional matte descriptor on a mask entry.
///
/// The descriptor is additive: entries without any matte identity keep the
/// geometry path byte-for-byte. `source: "matte"` alone is not enough — a set
/// identity is required for a meaningful lookup. `mattePtsUs` pins the
/// timestamp unconditionally; otherwise `matteTimeDomain` selects the clock
/// (default: clip-local, the pre-Phase-2.1 behaviour).
fn parse_matte_input(m: &serde_json::Value, times: MaskTimes) -> Option<MatteInput> {
    let set_id = m
        .get("matteSetId")
        .or_else(|| m.get("matteSet"))
        .and_then(|v| v.as_str())
        .filter(|id| !id.is_empty())?
        .to_string();
    let asset_id = m
        .get("matteAssetId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let time_domain = m
        .get("matteTimeDomain")
        .and_then(|v| v.as_str())
        .and_then(MatteTimeDomain::from_wire)
        .unwrap_or_default();
    let pts = match m.get("mattePtsUs").and_then(|v| v.as_i64()) {
        Some(pts_us) => MediaTime::new(pts_us, 1, 1_000_000),
        None => MediaTime::new(
            (times.for_domain(time_domain) * 1000.0).round() as i64,
            1,
            1_000_000,
        ),
    }?;

    Some(MatteInput {
        asset_id,
        set_id,
        pts,
        time_domain,
        // Missing dimensions are a contract violation the resolver reports;
        // they never silently fall back to geometry.
        width: m.get("matteWidth").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        height: m.get("matteHeight").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        format: m
            .get("matteFormat")
            .and_then(|v| v.as_str())
            .and_then(MatteFormat::from_wire)
            .unwrap_or(MatteFormat::R8Unorm),
        alpha: m
            .get("matteAlpha")
            .and_then(|v| v.as_str())
            .and_then(MatteAlpha::from_wire)
            .unwrap_or_default(),
        missing: m
            .get("missingMatte")
            .and_then(|v| v.as_str())
            .and_then(MissingMattePolicy::from_wire)
            .unwrap_or_default(),
    })
}

/// Sample the `mask.{id}.a|b|c|d|tx|ty` tracks and map the mask geometry.
///
/// The affine lives in element-fraction space, matching the canonical mask
/// build above. Oval/rect only consume the similarity's center + axis scale
/// (the canonical mask has no rotation channel shared with the DOM preview,
/// which renders via `ellipse()`/`rect()`); custom paths consume the full
/// affine, which is why freeform tracking (including rotation) stays exact.
fn apply_tracked_affine(
    mask: &mut Mask,
    mask_id: &str,
    keyframes: Option<&HashMap<String, KeyframeTrack>>,
    time_ms: f64,
) {
    let Some(tracks) = keyframes else {
        return;
    };
    let prefix = format!("mask.{mask_id}.");
    let sample = |suffix: &str, default: f64| -> f64 {
        tracks
            .get(&format!("{prefix}{suffix}"))
            .map(|t| keyframe_eval::sample_track(t, time_ms))
            .unwrap_or(default)
    };
    if !tracks.contains_key(&format!("{prefix}a")) {
        return;
    }
    let (a, b, c, d) = (sample("a", 1.0), sample("b", 0.0), sample("c", 0.0), sample("d", 1.0));
    let (tx, ty) = (sample("tx", 0.0), sample("ty", 0.0));
    let is_identity = (a - 1.0).abs() < 1e-9
        && b.abs() < 1e-9
        && c.abs() < 1e-9
        && (d - 1.0).abs() < 1e-9
        && tx.abs() < 1e-9
        && ty.abs() < 1e-9;
    if is_identity {
        return;
    }

    let (cx, cy) = (mask.x, mask.y);
    let ncx = a * cx + c * cy + tx;
    let ncy = b * cx + d * cy + ty;

    match mask.mask_type {
        MaskShape::Custom => {
            for p in mask.points.iter_mut() {
                *p = (a * p.0 + c * p.1 + tx, b * p.0 + d * p.1 + ty);
            }
            mask.x = ncx;
            mask.y = ncy;
        }
        _ => {
            // Column norms = the transformed axis lengths (uniform scale for
            // the tracker's similarity steps, degenerate-safe via max()).
            mask.width *= (a * a + b * b).sqrt().max(1e-9);
            mask.height *= (c * c + d * d).sqrt().max(1e-9);
            mask.x = ncx;
            mask.y = ncy;
        }
    }
}
