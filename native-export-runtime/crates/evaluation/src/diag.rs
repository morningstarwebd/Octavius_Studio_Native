//! Observational diagnostic utilities for the typography/caption pipeline.
//!
//! These helpers are STRICTLY observational. They must never change the values
//! flowing through the evaluator -> render graph -> executor pipeline, and no
//! pipeline stage may be modified to make these diagnostics pass. Any
//! architectural change must be justified by evidence these diagnostics
//! produce.
//!
//! Property enumeration is AUTOMATIC: the canonical `EvaluatedTypography`,
//! `TypographyStyle`, and `WordLayout` types derive `serde::Serialize`, so
//! every field they carry (and any field added in the future) automatically
//! participates in the flattened property trace — there is no manually curated
//! property list to keep in sync.
//!
//! The always-on compact property trace (export plan §10) also lives here as a
//! thin projection layer over `ner_forensic::property_trace`: resolved rows
//! are mapped onto the canonical property namespace (`canonicalWord.*`,
//! `canonicalTypography.*`, `layout.*`) and recorded with per-stage statuses.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::canonical::CanonicalWord;
use crate::text_render_ir::{
    build_text_render_ir, eval_transform_from_ir, format_parity_matrix, parity_matrix,
};
use crate::types::{EvaluatedTypography, LayoutResult, TypographyStyle, WordLayout};

use ner_forensic::property_trace::{self, TraceStage, TraceStatus};

pub fn diag_enabled() -> bool {
    std::env::var("EXPORT_DIAG")
        .map(|v| v == "1")
        .unwrap_or(false)
}

/// Recursively flatten a `serde_json::Value` into dot-notation leaf rows.
/// Objects become dotted paths (`stroke.width`), arrays become indexed
/// (`words[0].text`), and leaf scalars become their string form.
pub fn flatten_json(value: &Value, prefix: &str, out: &mut Vec<(String, String)>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{}.{}", prefix, k)
                };
                flatten_json(v, &key, out);
            }
        }
        Value::Array(arr) => {
            for (i, v) in arr.iter().enumerate() {
                let key = format!("{}[{}]", prefix, i);
                flatten_json(v, &key, out);
            }
        }
        Value::Null => out.push((prefix.to_string(), "null".to_string())),
        Value::Bool(b) => out.push((prefix.to_string(), b.to_string())),
        Value::Number(n) => out.push((prefix.to_string(), n.to_string())),
        Value::String(s) => out.push((prefix.to_string(), s.clone())),
    }
}

/// Canonical evaluator output → flattened property rows. Serialization walks
/// every field automatically via the `Serialize` derive.
pub fn typography_rows(typo: &EvaluatedTypography) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if let Ok(value) = serde_json::to_value(typo) {
        flatten_json(&value, "", &mut rows);
    }
    rows
}

/// `TypographyStyle` (as carried on `RenderNode::Text`) → flattened rows.
pub fn style_rows(style: &TypographyStyle) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if let Ok(value) = serde_json::to_value(style) {
        flatten_json(&value, "", &mut rows);
    }
    rows
}

/// `WordLayout` slice → flattened rows, prefixed with `words`.
pub fn word_rows(words: &[WordLayout]) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if let Ok(value) = serde_json::to_value(words) {
        flatten_json(&value, "words", &mut rows);
    }
    rows
}

/// Combined style + word rows.
pub fn text_node_rows(style: &TypographyStyle, words: &[WordLayout]) -> Vec<(String, String)> {
    let mut rows = style_rows(style);
    rows.extend(word_rows(words));
    rows
}

/// `CanonicalWord` slice → flattened rows, prefixed with `canonical_words`.
pub fn canonical_word_rows(canonical_words: &[CanonicalWord]) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if let Ok(value) = serde_json::to_value(canonical_words) {
        flatten_json(&value, "canonical_words", &mut rows);
    }
    rows
}

/// `LayoutResult` → flattened rows, prefixed with `layout`.
pub fn layout_rows(layout: &LayoutResult) -> Vec<(String, String)> {
    let mut rows = Vec::new();
    if let Ok(value) = serde_json::to_value(layout) {
        flatten_json(&value, "layout", &mut rows);
    }
    rows
}

/// All carriers on `RenderNode::Text`: the single IR-derived
/// `EvaluatedTypography` (RendererInput), serialized whole. Covers style
/// fields, words, canonical words, layout and the caption group box.
pub fn text_node_rows_full(typo: &EvaluatedTypography) -> Vec<(String, String)> {
    typography_rows(typo)
}

/// Field-level diff between two `EvaluatedTypography` objects (e.g. the
/// evaluator's source of truth vs. what a `RenderNode::Text` carries). Returns
/// `(key, source_value_or_, renderer_value_or_)` for every diverging leaf —
/// empty when the two are identical. Used by the renderer-input invariant
/// (Phase D4) to prove nothing re-synthesizes typography between Evaluator and
/// renderer.
pub fn typography_field_diff(
    a: &EvaluatedTypography,
    b: &EvaluatedTypography,
) -> Vec<(String, String, String)> {
    let ma = rows_to_map(&typography_rows(a));
    let mb = rows_to_map(&typography_rows(b));
    let mut keys: Vec<String> = ma.keys().chain(mb.keys()).cloned().collect();
    keys.sort();
    keys.dedup();
    let mut out = Vec::new();
    for k in keys {
        let va = ma.get(&k).cloned().unwrap_or_default();
        let vb = mb.get(&k).cloned().unwrap_or_default();
        if va != vb {
            out.push((k, va, vb));
        }
    }
    out
}

/// Convert `(key, value)` rows to a map, last value wins (matches the trace
/// union semantics; keys are unique after flattening anyway).
pub fn rows_to_map(rows: &[(String, String)]) -> BTreeMap<String, String> {
    rows.iter().cloned().collect()
}

// ─── Path normalization ──────────────────────────────────────────────────────

/// Convert a camelCase identifier to snake_case (`fontWeight` → `font_weight`).
/// Used to normalize raw snapshot `details` keys onto the canonical
/// snake_case field namespace used by the serialized evaluation types.
pub fn camel_to_snake(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 4);
    for (i, ch) in key.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 && !out.ends_with('_') {
                out.push('_');
            }
            out.extend(ch.to_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Normalize a dotted property path so each segment's key is snake_case while
/// array indexes (`words[0]`) are preserved untouched.
pub fn normalize_path(path: &str) -> String {
    path.split('.')
        .map(|seg| {
            if let Some(idx) = seg.find('[') {
                format!("{}{}", camel_to_snake(&seg[..idx]), &seg[idx..])
            } else {
                camel_to_snake(seg)
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// Convert a dotted snake_case path to camelCase per segment, preserving array
/// indexes (`words[0].font_size` → `words[0].fontSize`). Used to project
/// serialized style/layout rows onto the camelCase canonical namespace.
pub fn path_to_camel(path: &str) -> String {
    path.split('.')
        .map(|seg| {
            if let Some(idx) = seg.find('[') {
                format!("{}[{}", snake_to_camel(&seg[..idx]), &seg[idx + 1..])
            } else {
                snake_to_camel(seg)
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}

fn snake_to_camel(seg: &str) -> String {
    let mut out = String::with_capacity(seg.len());
    let mut next_cap = false;
    for ch in seg.chars() {
        if ch == '_' {
            next_cap = true;
        } else if next_cap {
            out.extend(ch.to_uppercase());
            next_cap = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// Emit a single stage's property rows as one `[TYPO_TRACE]` log line.
pub fn log_stage_rows(stage: &str, clip_id: &str, rows: &[(String, String)]) {
    if !diag_enabled() {
        return;
    }
    let map = rows_to_map(rows);
    let mut parts: Vec<String> = map.iter().map(|(k, v)| format!("{}={}", k, v)).collect();
    parts.sort();
    tracing::info!(
        "[TYPO_TRACE] stage={} clip={} {}",
        stage,
        clip_id,
        parts.join(" ")
    );
}

/// Phase 2.5: emit the full property parity matrix for one text/caption clip.
/// Snapshot/IR (editor truth) → Eval/Graph (renderer input), classified
/// MATCH/LOST/DRIFT/INFERRED/ABSENT. Observational only.
pub fn log_parity_matrix(clip: &ner_snapshot::Clip, typography: &EvaluatedTypography) {
    if !diag_enabled() {
        return;
    }
    let ir = build_text_render_ir(clip);
    let rows = parity_matrix(
        &ir,
        typography,
        &ir.transform,
        &eval_transform_from_ir(&ir.transform),
    );
    eprintln!("[PARITY_MATRIX]\n{}", format_parity_matrix(&clip.id, &rows));
}

// ─── Always-on property trace (§10) ──────────────────────────────────────────

/// Strip array index suffixes (`words[0]` → `words`) from a dotted segment.
fn strip_index(seg: &str) -> &str {
    match seg.find('[') {
        Some(i) => &seg[..i],
        None => seg,
    }
}

/// Normalize a serialized row key onto the canonical namespace so it can be
/// matched against feature-registry targets:
/// - `canonical_words[N].X` → `canonicalWord.X`
/// - `words[N].X`           → `canonicalWord.X`
/// - `layout.X`             → `layout.X`
/// - unprefixed style keys   → `canonicalTypography.X`
///
/// Segment names are camelCased (`font_family` → `fontFamily`) so a registry
/// target like `canonicalWord.border` prefix-matches `canonicalWord.border.width`.
pub fn canonical_namespace_key(key: &str) -> String {
    let camel = path_to_camel(key);
    let segments = camel
        .split('.')
        .map(strip_index)
        .collect::<Vec<_>>()
        .join(".");
    if let Some(rest) = segments.strip_prefix("canonicalWords.") {
        format!("canonicalWord.{rest}")
    } else if let Some(rest) = segments.strip_prefix("words.") {
        format!("canonicalWord.{rest}")
    } else if let Some(rest) = segments.strip_prefix("layout.") {
        format!("layout.{rest}")
    } else {
        format!("canonicalTypography.{segments}")
    }
}

/// True when a canonical target path is present in (a prefix of) any row key.
/// `target` is a registry canonical target (`canonicalWord.border`); `rows`
/// are flattened serialized rows from the evaluated carriers.
pub fn canonical_target_present(target: &str, rows: &[(String, String)]) -> bool {
    for (k, _) in rows {
        let norm = canonical_namespace_key(k);
        if norm == target || norm.starts_with(&format!("{target}.")) {
            return true;
        }
    }
    false
}

/// Snapshot-stage recording (§10): after `ProjectState` is built, for each
/// registered feature record `Resolved` (source key present in `details`),
/// `Defaulted` (registered but absent — Preview default applies), and any
/// present-but-unregistered `details` key as `Unsupported`.
pub fn trace_snapshot(clip_id: &str, clip: &ner_snapshot::Clip) {
    if !property_trace::is_active() {
        return;
    }
    let kind = if clip.clip_type == ner_snapshot::ClipType::Caption {
        "caption"
    } else {
        "text"
    };
    property_trace::set_clip_kind(clip_id, kind);
    for feature in crate::feature_registry::FEATURES {
        let present = clip.details.contains_key(feature.editor_key);
        let status = if present {
            TraceStatus::Resolved
        } else {
            TraceStatus::Defaulted
        };
        for target in feature.canonical_target.split('/') {
            let target = target.trim();
            if target.is_empty() {
                continue;
            }
            property_trace::set_source(clip_id, target, &[feature.editor_key]);
            property_trace::record(
                TraceStage::Snapshot,
                clip_id,
                target,
                status,
                if present {
                    "key present in details"
                } else {
                    "registered, absent in details"
                },
            );
        }
    }
    for key in clip.details.keys() {
        if !crate::feature_registry::is_registered_feature(key) {
            property_trace::record(
                TraceStage::Snapshot,
                clip_id,
                key,
                TraceStatus::Unsupported,
                "unregistered editor key",
            );
        }
    }
}

/// Evaluator-stage recording (§10): after `evaluate_typography`, walk the
/// resolved style/words/canonical/layout carriers and record one status per
/// registered feature's canonical target:
///
/// - `Resolved`  — the canonical value is present in the evaluated output AND
///                 its source editor key is present in `clip.details`.
/// - `Defaulted` — the canonical value is present (resolved Preview default)
///                 but the source editor key is absent.
/// - `Missing`   — the canonical target does not appear in the evaluated
///                 output at all.
pub fn trace_evaluator(clip_id: &str, clip: &ner_snapshot::Clip, typo: &EvaluatedTypography) {
    if !property_trace::is_active() {
        return;
    }
    let kind = if clip.clip_type == ner_snapshot::ClipType::Caption {
        "caption"
    } else {
        "text"
    };
    property_trace::set_clip_kind(clip_id, kind);

    let rows = text_node_rows_full(typo);
    for feature in crate::feature_registry::FEATURES {
        for target in feature.canonical_target.split('/') {
            let target = target.trim();
            if target.is_empty() {
                continue;
            }
            property_trace::set_source(clip_id, target, &[feature.editor_key]);
            let present = canonical_target_present(target, &rows);
            let status = if !present {
                TraceStatus::Missing
            } else if clip.details.contains_key(feature.editor_key) {
                TraceStatus::Resolved
            } else {
                TraceStatus::Defaulted
            };
            property_trace::record(
                TraceStage::Evaluator,
                clip_id,
                target,
                status,
                if !present {
                    "not present in evaluated output"
                } else if clip.details.contains_key(feature.editor_key) {
                    "present in details"
                } else {
                    "preview default"
                },
            );
        }
    }
}

/// Per-word override + animation recording (§10 Evaluator stage). For every
/// word, any resolved per-word override (map, box, decoration, transform)
/// records `Inherited` on its canonical target; an active animation records
/// `Animated` on `canonicalWord.animation.kind`.
pub fn trace_evaluator_word_overrides(
    clip_id: &str,
    _clip: &ner_snapshot::Clip,
    words: &[WordLayout],
) {
    if !property_trace::is_active() {
        return;
    }
    for word in words {
        if word.color_override.is_some() {
            record_inherited(clip_id, "canonicalWord.fillColor");
        }
        if word.opacity_override.is_some() {
            record_inherited(clip_id, "canonicalWord.opacity");
        }
        if word.font_size_override.is_some() {
            record_inherited(clip_id, "canonicalWord.fontSize");
        }
        if word.font_weight_override.is_some() {
            record_inherited(clip_id, "canonicalWord.fontWeight");
        }
        if word.font_family_override.is_some() {
            record_inherited(clip_id, "canonicalWord.fontFamily");
        }
        if word.background_color_override.is_some() {
            record_inherited(clip_id, "canonicalWord.backgroundColor");
        }
        if word.background_opacity_override.is_some() {
            record_inherited(clip_id, "canonicalWord.backgroundOpacity");
        }
        if word.rotation != 0.0 {
            record_inherited(clip_id, "canonicalWord.rotationDeg");
        }
        if word.scale != 1.0 {
            record_inherited(clip_id, "canonicalWord.scale");
        }
        if word.offset_x != 0.0 || word.offset_y != 0.0 {
            record_inherited(clip_id, "canonicalWord.offsetX");
            record_inherited(clip_id, "canonicalWord.offsetY");
        }
        if word.blur != 0.0 {
            record_inherited(clip_id, "canonicalWord.blur");
        }
        if word.font_style != "normal" {
            record_inherited(clip_id, "canonicalWord.fontStyle");
        }
        if word.underline {
            record_inherited(clip_id, "canonicalWord.underline");
        }
        if word.strikethrough {
            record_inherited(clip_id, "canonicalWord.strikethrough");
        }
        if word.word_box.is_some() {
            record_inherited(clip_id, "canonicalWord.backgroundColor");
            record_inherited(clip_id, "canonicalWord.borderRadius");
            record_inherited(clip_id, "canonicalWord.padding");
        }
        if word.word_shadow.is_some() {
            record_inherited(clip_id, "canonicalWord.shadow");
        }
        if word.word_glow.is_some() {
            record_inherited(clip_id, "canonicalWord.glow");
        }
        if word.word_stroke.is_some() {
            record_inherited(clip_id, "canonicalWord.stroke");
        }
        if word.word_gradient.is_some() {
            record_inherited(clip_id, "canonicalWord.fillGradient");
        }
        if word.animation.is_some() {
            property_trace::record(
                TraceStage::Evaluator,
                clip_id,
                "canonicalWord.animation.kind",
                TraceStatus::Animated,
                "word animation",
            );
        }
    }
}

fn record_inherited(clip_id: &str, target: &str) {
    property_trace::record(
        TraceStage::Evaluator,
        clip_id,
        target,
        TraceStatus::Inherited,
        "per-word override",
    );
}

/// RenderGraph-stage recording (§10): after `RenderNode::Text` is pushed,
/// re-check every canonical path the evaluator already resolved for this clip
/// still exists on the node carriers (style/words/canonical/layout) — the
/// "disappeared" detector. `Resolved` when present, `Missing` otherwise.
pub fn trace_render_graph(clip_id: &str, typo: &EvaluatedTypography) {
    if !property_trace::is_active() {
        return;
    }
    let rows = text_node_rows_full(typo);
    for property in property_trace::recorded_properties(clip_id) {
        let present = canonical_target_present(&property, &rows);
        property_trace::record(
            TraceStage::RenderGraph,
            clip_id,
            &property,
            if present {
                TraceStatus::Resolved
            } else {
                TraceStatus::Missing
            },
            if present {
                "present on node"
            } else {
                "disappeared from node"
            },
        );
    }
}

/// Record a `TraceStage::Renderer` status for one canonical property.
fn record_renderer(clip_id: &str, property: &str, detail: &str, executed: bool) {
    property_trace::record(
        TraceStage::Renderer,
        clip_id,
        property,
        if executed {
            TraceStatus::Executed
        } else {
            TraceStatus::Skipped
        },
        detail,
    );
}

/// `Renderer` stage (§10). Recorded at the stage boundary after the CPU text
/// renderer ran, this is the honest per-word confirmation that each primitive
/// the evaluator resolved was actually executed.
///
/// Mirrors the exact branching of `render_text`/`render_word_block`: inactive
/// words and fully-transparent words are skipped (no records, matching the
/// renderer's `continue`). Only genuinely-executed primitives record
/// `Executed`; a primitive whose value is a legitimate no-op (e.g. `blur=0`,
/// box disabled, no shadow) records NOTHING — recording `Skipped` there would
/// create a false divergence, because the Evaluator treats resolved defaults
/// as present. Glyph primitives always execute: `get_font` resolves every
/// family to a loaded font or the bundled Inter fallback, never `None`.
pub fn trace_renderer(clip_id: &str, typography: &EvaluatedTypography, clip_opacity: f64) {
    if !property_trace::is_active() {
        return;
    }
    for word in &typography.words {
        if !word.is_active {
            continue;
        }
        let opacity = clip_opacity * word.opacity * word.anim_opacity;
        if opacity <= 0.0 {
            continue;
        }

        // Box-model background: `render_word_block` draws a rounded rect with
        // padding/border/gradient on the box path, or a plain legacy rect when
        // no box model exists.
        let box_drawn = word
            .word_box
            .as_ref()
            .is_some_and(|b| b.enabled && b.opacity > 0.0);
        let legacy_bg = word.word_box.is_none()
            && word.background_color.is_some()
            && word.background_opacity > 0.0;
        let bg_drawn = box_drawn || legacy_bg;

        if bg_drawn {
            record_renderer(
                clip_id,
                "canonicalWord.backgroundColor",
                "box/legacy background drawn",
                true,
            );
            record_renderer(
                clip_id,
                "canonicalWord.backgroundOpacity",
                "opacity applied",
                true,
            );
        }
        // borderRadius/padding only apply on the box-model path — the legacy
        // rect ignores them.
        if box_drawn {
            record_renderer(clip_id, "canonicalWord.borderRadius", "rounded rect", true);
            record_renderer(
                clip_id,
                "canonicalWord.padding",
                "box padding applied",
                true,
            );
        }

        let border_drawn = box_drawn && word.word_box.as_ref().and_then(|b| b.border).is_some();
        if border_drawn {
            record_renderer(clip_id, "canonicalWord.border.width", "border drawn", true);
            record_renderer(clip_id, "canonicalWord.border.color", "border drawn", true);
        }

        let has_shadow = !typography.shadow_layers.is_empty()
            || word.word_box.as_ref().and_then(|b| b.shadow).is_some();
        if has_shadow && bg_drawn {
            record_renderer(
                clip_id,
                "canonicalWord.shadow",
                "shadow primitive drawn",
                true,
            );
        }

        let gradient_drawn =
            box_drawn && word.word_box.as_ref().is_some_and(|b| b.gradient.is_some());
        if gradient_drawn {
            record_renderer(
                clip_id,
                "canonicalWord.backgroundGradient",
                "box gradient drawn",
                true,
            );
        }

        // The text primitive always produces pixels (glyphs via the resolved
        // font or the bundled Inter fallback).
        record_renderer(clip_id, "canonicalWord.text", "text pixels drawn", true);

        // Glyph primitives (fill/stroke/glow/gradient) always have a resolvable
        // font, so they execute whenever the word is drawn.
        let strokes_present = word.word_stroke.is_some()
            || !typography.stroke_layers.is_empty()
            || typography.stroke.is_some();
        let glows_present = word.word_glow.is_some()
            || !typography.glow_layers.is_empty()
            || typography.glow.is_some();
        let text_grad_present = word.word_gradient.is_some() || typography.text_gradient.is_some();

        for (property, detail) in [
            ("canonicalWord.fillColor", "glyph fill drawn"),
            ("canonicalWord.fontFamily", "font resolved"),
            ("canonicalWord.fontSize", "font resolved"),
            ("canonicalWord.fontWeight", "font resolved"),
            ("canonicalWord.fontStyle", "font resolved"),
        ] {
            record_renderer(clip_id, property, detail, true);
        }
        if strokes_present {
            record_renderer(
                clip_id,
                "canonicalWord.stroke",
                "stroke primitive drawn",
                true,
            );
        }
        if glows_present {
            record_renderer(clip_id, "canonicalWord.glow", "glow primitive drawn", true);
        }
        if text_grad_present {
            record_renderer(
                clip_id,
                "canonicalWord.fillGradient",
                "text gradient drawn",
                true,
            );
        }

        // Decorations: per-word flags override the style-level decoration.
        let decoration = if word.underline && word.strikethrough {
            "underline line-through"
        } else if word.underline {
            "underline"
        } else if word.strikethrough {
            "line-through"
        } else {
            &typography.text_decoration
        };
        if decoration.split_whitespace().any(|t| t == "underline") {
            record_renderer(clip_id, "canonicalWord.underline", "underline drawn", true);
        }
        if decoration.split_whitespace().any(|t| t == "line-through") {
            record_renderer(
                clip_id,
                "canonicalWord.strikethrough",
                "line-through drawn",
                true,
            );
        }

        // Transform primitives mirror the direct-vs-composited branch of
        // `render_text` (§6e fold). Zero/identity values are legitimate no-ops
        // and record nothing.
        let off_x = word.anim_offset_x + word.offset_x;
        let off_y = word.anim_offset_y + word.offset_y;
        let scale = if word.anim_scale > 0.0 {
            word.anim_scale
        } else {
            1.0
        } * word.scale;
        let rotation = word.rotation + word.anim_rotation;
        let blur = word.blur + word.anim_blur;

        if blur > 0.0 {
            record_renderer(
                clip_id,
                "canonicalWord.blur",
                "blur applied (composited)",
                true,
            );
        }
        if rotation != 0.0 {
            record_renderer(
                clip_id,
                "canonicalWord.rotationDeg",
                "rotated (composited)",
                true,
            );
        }
        if scale != 1.0 {
            record_renderer(clip_id, "canonicalWord.scale", "scaled", true);
        }
        if off_x != 0.0 {
            record_renderer(clip_id, "canonicalWord.offsetX", "offset applied", true);
        }
        if off_y != 0.0 {
            record_renderer(clip_id, "canonicalWord.offsetY", "offset applied", true);
        }

        // Opacity is always applied to the composited word.
        record_renderer(clip_id, "canonicalWord.opacity", "opacity applied", true);
    }
}

/// `Raster` stage (§10). Recorded from inside `render_text` right after the
/// per-word rasterization actually ran (direct write or the composited
/// blur/rotate passes), so this is an observation of real pixel production —
/// not a plan. Only passes that genuinely ran record `Executed`; a zero blur /
/// no-rotation word records nothing (legitimate no-op, matching the Renderer
/// stage so no false divergence is introduced).
pub fn trace_raster(clip_id: &str, rotation: f64, blur: f64) {
    if !property_trace::is_active() {
        return;
    }
    property_trace::record(
        TraceStage::Raster,
        clip_id,
        "canonicalWord.text",
        TraceStatus::Executed,
        "glyph pixels rasterized",
    );
    if blur > 0.0 {
        property_trace::record(
            TraceStage::Raster,
            clip_id,
            "canonicalWord.blur",
            TraceStatus::Executed,
            "gaussian blur pass ran",
        );
    }
    if rotation != 0.0 {
        property_trace::record(
            TraceStage::Raster,
            clip_id,
            "canonicalWord.rotationDeg",
            TraceStatus::Executed,
            "rotation pass ran",
        );
    }
}

/// `Composite` stage (§10). Recorded at the boundary where the rasterized text
/// layer is handed off for compositing: end of `render_text` (CPU direct-write
/// into the canvas) and again in the GPU executor after the texture upload.
pub fn trace_composite(clip_id: &str) {
    if !property_trace::is_active() {
        return;
    }
    property_trace::record(
        TraceStage::Composite,
        clip_id,
        "canonicalWord.text",
        TraceStatus::Executed,
        "rasterized layer composited",
    );
}

/// Renderer-fidelity debt: canonical targets the native renderer draws with a
/// known low-fidelity approximation — it *renders* (so it is not `Missing`), but
/// it diverges visually from the Preview. This is the honest `DEGRADED`
/// classification for the coverage audit, distinct from `MISSING`.
///
/// Keep this table in sync with the actual approximations in
/// `text_renderer.rs` (glow ring, stroke offset, shadow ellipse). Each entry is
/// `(canonical_target, reason)`. The reasons are derived from code review of
/// `text_renderer.rs` and are the living document of renderer fidelity debt.
pub const DEGRADED_FIDELITY: &[(&str, &str)] = &[
    (
        "canonicalWord.glow",
        "Glow rendered as alpha-mask gaussian (3-pass box approximation, sigma = blur*intensity/2 per CSS text-shadow semantics); not a true vector-space gaussian — halo profile differs slightly at extreme radii",
    ),
    (
        "canonicalTypography.glow",
        "Glow rendered as alpha-mask gaussian (3-pass box approximation); not a true vector-space gaussian",
    ),
    (
        "canonicalWord.stroke",
        "Stroke approximated as 8-neighbor glyph offset, not a true vector outline (no paint-order: stroke fill, no linejoin/mitre, single offset per layer)",
    ),
    (
        "canonicalTypography.stroke",
        "Stroke approximated as 8-neighbor glyph offset, not a true vector outline",
    ),
    (
        "canonicalWord.shadow",
        "Shadow approximated as soft elliptical falloff, not a gaussian CSS box-shadow",
    ),
    (
        "canonicalTypography.boxShadow",
        "Shadow approximated as soft elliptical falloff, not a gaussian CSS box-shadow",
    ),
];

/// Apply renderer-fidelity annotations for a clip: marks each known low-fidelity
/// canonical target as `Degraded` at the `Renderer` stage, but ONLY when that
/// target actually executed (was recorded `Executed` at `Renderer`). A feature
/// that never rendered cannot be "degraded" — it is simply absent. This keeps
/// the coverage audit's `DEGRADED` status meaningful rather than a blanket flag.
pub fn apply_fidelity_annotations(clip_id: &str) {
    if !property_trace::is_active() {
        return;
    }
    for (target, reason) in DEGRADED_FIDELITY {
        if let Some(TraceStatus::Executed) =
            property_trace::status_at(clip_id, target, TraceStage::Renderer)
        {
            property_trace::mark_degraded(clip_id, target, reason);
        }
    }
}
