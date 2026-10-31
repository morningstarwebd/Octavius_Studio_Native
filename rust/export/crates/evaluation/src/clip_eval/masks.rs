use std::collections::HashMap;

use ner_mask_intel::{
    CombineMode, MatteAlpha, MatteFormat, MatteInput, MatteTimeDomain, MediaTime,
    MissingMattePolicy,
};
use ner_snapshot::{Clip, KeyframeTrack};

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
    pub fn at_clip(ms: f64) -> Self {
        Self { clip_ms: ms, source_ms: ms, timeline_ms: ms }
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
    parse_mask_bag_timed_with_assets(
        clip.details.get("masks"),
        clip.details.get("maskAssets"),
        keyframes,
        times,
    )
}

fn find_asset<'a>(v: &'a serde_json::Value, id: &str) -> Option<&'a serde_json::Value> {
    let list = v.as_array().or_else(|| v.get("assets").and_then(|a| a.as_array()))?;
    list.iter().find(|i| {
        i.get("id").and_then(|x| x.as_str()) == Some(id)
            || i.get("maskAssetId").and_then(|x| x.as_str()) == Some(id)
    })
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
    parse_mask_bag_timed_with_assets(value, None, keyframes, times)
}

/// Timed mask parse with optional reusable mask asset lookup.
pub fn parse_mask_bag_timed_with_assets(
    value: Option<&serde_json::Value>,
    assets_val: Option<&serde_json::Value>,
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

    let thread_assets = if assets_val.is_none() {
        crate::effect_eval::clip_mask_assets()
    } else {
        None
    };
    let effective_assets = assets_val.or(thread_assets.as_ref());

    let mut result = Vec::new();
    for m in mask_list {
        // Disabled masks are skipped — matches the preview (`getMaskStyle`
        // returns {} for `enabled === false`).
        if m.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
            continue;
        }

        let asset_id_opt = m
            .get("maskAssetId")
            .or_else(|| m.get("assetId"))
            .and_then(|v| v.as_str());

        let asset_src_opt = asset_id_opt.and_then(|aid| {
            effective_assets
                .and_then(|aval| find_asset(aval, aid))
                .map(|a| a.get("mask").filter(|v| v.is_object()).unwrap_or(a))
        });

        let matte = parse_matte_input(m, times)
            .or_else(|| asset_src_opt.and_then(|src| parse_matte_input(src, times)));

        let mask_type_str = m
            .get("type")
            .or_else(|| asset_src_opt.and_then(|src| src.get("type")))
            .and_then(|v| v.as_str())
            .or_else(|| if matte.is_some() { Some("matte") } else { None });

        let mask_type_str = match mask_type_str {
            Some(t) => t,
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

        let raw_points = m
            .get("points")
            .filter(|v| v.as_array().map(|a| !a.is_empty()).unwrap_or(false))
            .or_else(|| asset_src_opt.and_then(|src| src.get("points")));

        let points: Vec<(f64, f64)> = raw_points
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

        let bezier_path: Option<ner_mask_intel::BezierPath> = m
            .get("path")
            .or_else(|| m.get("bezierPath"))
            .or_else(|| asset_src_opt.and_then(|src| src.get("path").or_else(|| src.get("bezierPath"))))
            .and_then(|v| serde_json::from_value(v.clone()).ok());

        let path_keyframes: Vec<crate::types::PathKeyframe> = m
            .get("pathKeyframes")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|kf| {
                        let id = kf.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        let time_ms = kf.get("time").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let interpolation = kf.get("interpolation").and_then(|v| v.as_str()).map(|s| s.to_string());
                        let path: ner_mask_intel::BezierPath = kf
                            .get("bezierPath")
                            .or_else(|| kf.get("path"))
                            .and_then(|p| serde_json::from_value(p.clone()).ok())?;
                        Some(crate::types::PathKeyframe { id, time_ms, path, interpolation })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let get_f64 = |k: &str, def: f64| -> f64 {
            m.get(k)
                .or_else(|| asset_src_opt.and_then(|s| s.get(k)))
                .and_then(|v| v.as_f64())
                .unwrap_or(def)
        };
        let get_bool = |k: &str, def: bool| -> bool {
            m.get(k)
                .or_else(|| asset_src_opt.and_then(|s| s.get(k)))
                .and_then(|v| v.as_bool())
                .unwrap_or(def)
        };

        let x = get_f64("x", 0.5);
        let y = get_f64("y", 0.5);
        let width = get_f64("width", 0.0);
        let height = get_f64("height", 0.0);
        let rotation = get_f64("rotation", 0.0);
        let inverted = get_bool("inverted", false);
        let feather_norm = get_f64("feather", 0.0);
        let corner_radius = get_f64("cornerRadius", 0.0);
        let opacity = get_f64("opacity", 1.0);
        let expansion_norm = get_f64("expansion", 0.0);

        let combine = m
            .get("combine")
            .or_else(|| m.get("mode"))
            .or_else(|| asset_src_opt.and_then(|s| s.get("combine").or_else(|| s.get("mode"))))
            .and_then(|v| v.as_str())
            .and_then(CombineMode::from_wire)
            .unwrap_or(CombineMode::Lighten);

        let mut mask = Mask {
            mask_type: mask_shape,
            x,
            y,
            width,
            height,
            rotation,
            inverted,
            combine,
            feather_norm,
            corner_radius,
            opacity,
            expansion_norm,
            points,
            matte,
            bezier_path,
            path_keyframes,
        };

        let mask_id = m.get("id").and_then(|v| v.as_str());
        super::mask_anim::apply_mask_keyframes(
            &mut mask,
            mask_id,
            asset_id_opt,
            keyframes,
            time_ms,
        );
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
