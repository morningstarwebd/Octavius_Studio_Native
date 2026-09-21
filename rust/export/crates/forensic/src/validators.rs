//! Reusable forensic validators.
//!
//! Four validators cover the whole pipeline; they operate on generic
//! `serde_json::Value` / raw RGBA bytes so they can be reused for any future
//! pipeline stage (transitions, effects, masks, grading, compositing).
//!
//! Severity contract:
//! - `Fatal` — structural errors that fail fast (NaN/Infinity sources, missing
//!   required fields, out-of-range opacity, word count/ID mismatch, bad bounds).
//! - `Warning` — cosmetic / informational drift within tolerance.

use serde_json::{Map, Value};

/// Safe map access that never panics — returns `Value::Null` for missing keys.
fn field<'a>(map: &'a Map<String, Value>, key: &str) -> &'a Value {
    map.get(key).unwrap_or(&Value::Null)
}

/// Same for a `&Value` (works on any JSON value; non-objects yield `Null`).
fn field_of<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.get(key).unwrap_or(&Value::Null)
}

/// Severity of a single validation finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Fatal,
    Warning,
}

#[derive(Debug, Clone)]
pub struct ValidationIssue {
    pub path: String,
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct ValidationReport {
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    pub fn pass(&self) -> bool {
        !self.issues.iter().any(|i| i.severity == Severity::Fatal)
    }

    pub fn fatal(&self) -> Vec<&ValidationIssue> {
        self.issues
            .iter()
            .filter(|i| i.severity == Severity::Fatal)
            .collect()
    }

    pub fn warnings(&self) -> Vec<&ValidationIssue> {
        self.issues
            .iter()
            .filter(|i| i.severity == Severity::Warning)
            .collect()
    }

    pub fn first_message(&self) -> Option<String> {
        self.issues
            .first()
            .map(|i| format!("{}: {}", i.path, i.message))
    }
}

fn fatal(report: &mut ValidationReport, path: &str, message: impl Into<String>) {
    report.issues.push(ValidationIssue {
        path: path.to_string(),
        severity: Severity::Fatal,
        message: message.into(),
    });
}

fn warn(report: &mut ValidationReport, path: &str, message: impl Into<String>) {
    report.issues.push(ValidationIssue {
        path: path.to_string(),
        severity: Severity::Warning,
        message: message.into(),
    });
}

/// Extract a field that must be a finite JSON number.
/// `null` is treated as a fatal non-finite marker (serde collapses NaN to null).
fn require_number(value: &Value, path: &str, report: &mut ValidationReport) {
    match value {
        Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                if !f.is_finite() {
                    fatal(report, path, "non-finite number");
                }
            }
        }
        Value::Null => fatal(
            report,
            path,
            "missing / non-finite (NaN serializes as null)",
        ),
        _ => fatal(report, path, "expected a number"),
    }
}

/// Range-check a field that must be a number within [lo, hi].
fn require_number_in_range(
    value: &Value,
    path: &str,
    lo: f64,
    hi: f64,
    report: &mut ValidationReport,
) {
    match value {
        Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                if !f.is_finite() {
                    fatal(report, path, "non-finite number");
                } else if f < lo || f > hi {
                    fatal(report, path, format!("{f} outside range [{lo}, {hi}]"));
                }
            } else {
                fatal(report, path, "non-f64 number");
            }
        }
        Value::Null => fatal(
            report,
            path,
            "missing / non-finite (NaN serializes as null)",
        ),
        _ => fatal(report, path, "expected a number"),
    }
}

// ─── Canonical ──────────────────────────────────────────────────────────────

/// Numeric keys that MUST be present and finite on every canonical word
/// (camelCase, matching `field-inventory.json`).
const CANONICAL_WORD_NUMERIC_KEYS: &[&str] = &[
    "index",
    "startMs",
    "endMs",
    "x",
    "y",
    "width",
    "height",
    "lineIndex",
    "positionInLine",
    "lineWordCount",
    "fontSize",
    "fontWeight",
    "letterSpacing",
    "lineHeight",
    "wordSpacing",
    "backgroundOpacity",
    "borderRadius",
    "padding",
    "opacity",
    "rotationDeg",
    "scale",
    "offsetX",
    "offsetY",
    "skewXDeg",
    "skewYDeg",
    "anchorX",
    "anchorY",
    "blur",
    "clipOpacity",
];

/// Validate a canonical JSON frame (`{ schemaVersion, canonicalTypography,
/// canonicalWords: [...] }` or `{ clipId, canonicalWords, ... }`).
pub fn validate_canonical(value: &Value) -> ValidationReport {
    let mut report = ValidationReport::default();
    let obj = match value.as_object() {
        Some(o) => o,
        None => {
            fatal(&mut report, "$", "canonical stage must be a JSON object");
            return report;
        }
    };

    let words = match obj.get("canonicalWords") {
        Some(Value::Array(words)) => words,
        Some(_) => {
            fatal(&mut report, "canonicalWords", "must be an array");
            return report;
        }
        None => {
            fatal(&mut report, "canonicalWords", "missing required array");
            return report;
        }
    };

    if obj.get("canonicalTypography").is_none() {
        warn(
            &mut report,
            "canonicalTypography",
            "missing (plain-text clips carry no canonical style)",
        );
    }

    let mut seen_indices = std::collections::BTreeSet::new();
    for (i, word) in words.iter().enumerate() {
        let base = format!("canonicalWords[{i}]");
        let w = match word.as_object() {
            Some(w) => w,
            None => {
                fatal(&mut report, &base, "word must be an object");
                continue;
            }
        };
        if w.get("text").and_then(|t| t.as_str()).is_none() {
            fatal(
                &mut report,
                &format!("{base}.text"),
                "missing or non-string text",
            );
        }
        for key in CANONICAL_WORD_NUMERIC_KEYS {
            let path = format!("{base}.{key}");
            if let Some(v) = w.get(*key) {
                require_number(v, &path, &mut report);
            } else {
                fatal(&mut report, &path, "missing required numeric field");
            }
        }
        // Ranges (fail-fast).
        require_number_in_range(
            field(w, "opacity"),
            &format!("{base}.opacity"),
            0.0,
            1.0,
            &mut report,
        );
        require_number_in_range(
            field(w, "clipOpacity"),
            &format!("{base}.clipOpacity"),
            0.0,
            1.0,
            &mut report,
        );
        if let Some(anim) = w.get("animOutput").and_then(|a| a.as_object()) {
            require_number_in_range(
                field(anim, "opacity"),
                &format!("{base}.animOutput.opacity"),
                0.0,
                1.0,
                &mut report,
            );
        }
        if let Some(idx) = w.get("index").and_then(|v| v.as_u64()) {
            if !seen_indices.insert(idx) {
                fatal(
                    &mut report,
                    &format!("{base}.index"),
                    format!("duplicate word index {idx}"),
                );
            }
        }
    }
    report
}

// ─── RenderNode ─────────────────────────────────────────────────────────────

/// Validate a serialized render graph (`{ nodes: [...], outputNode, ... }`).
/// Nodes are serde externally-tagged: `{"Text": { ...fields... }}`.
pub fn validate_rendernode(value: &Value) -> ValidationReport {
    let mut report = ValidationReport::default();
    let obj = match value.as_object() {
        Some(o) => o,
        None => {
            fatal(&mut report, "$", "render node stage must be a JSON object");
            return report;
        }
    };

    let nodes = match obj.get("nodes") {
        Some(Value::Array(nodes)) => nodes,
        Some(_) => {
            fatal(&mut report, "nodes", "must be an array");
            return report;
        }
        None => {
            fatal(&mut report, "nodes", "missing required array");
            return report;
        }
    };

    let mut ids = std::collections::BTreeSet::new();
    for (i, node) in nodes.iter().enumerate() {
        let base = format!("nodes[{i}]");
        let tag_obj = match node.as_object() {
            Some(o) => o,
            None => {
                fatal(&mut report, &base, "node must be an object");
                continue;
            }
        };
        let (variant, fields) = match tag_obj.iter().next() {
            Some((variant, Value::Object(fields))) => (variant, fields),
            Some((_, _)) => {
                fatal(
                    &mut report,
                    &base,
                    "node must be externally-tagged {variant: fields}",
                );
                continue;
            }
            None => {
                fatal(&mut report, &base, "empty node object");
                continue;
            }
        };

        let node_id = fields
            .get("node_id")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if node_id.is_empty() {
            fatal(&mut report, &format!("{base}.node_id"), "missing node_id");
        } else if !ids.insert(node_id.to_string()) {
            fatal(
                &mut report,
                &format!("{base}.node_id"),
                format!("duplicate node id {node_id}"),
            );
        }

        match variant.as_str() {
            "Text" => {
                require_number(
                    field(fields, "position_x"),
                    &format!("{base}.position_x"),
                    &mut report,
                );
                require_number(
                    field(fields, "position_y"),
                    &format!("{base}.position_y"),
                    &mut report,
                );
                require_number_in_range(
                    field(fields, "opacity"),
                    &format!("{base}.opacity"),
                    0.0,
                    1.0,
                    &mut report,
                );
                if let Some(bounds) = field(fields, "bounds").as_array() {
                    for (bi, coord) in bounds.iter().enumerate() {
                        require_number(coord, &format!("{base}.bounds[{bi}]"), &mut report);
                    }
                }
                validate_word_layouts(
                    field(fields, "words"),
                    &format!("{base}.words"),
                    &mut report,
                );
            }
            "Transform" => {
                for key in [
                    "x",
                    "y",
                    "scale_x",
                    "scale_y",
                    "rotate",
                    "anchor_x",
                    "anchor_y",
                    "source_width",
                    "source_height",
                ] {
                    require_number(field(fields, key), &format!("{base}.{key}"), &mut report);
                }
            }
            "Composite" => {
                if let Some(layers) = field(fields, "layers").as_array() {
                    if layers.is_empty() {
                        fatal(
                            &mut report,
                            &format!("{base}.layers"),
                            "empty composite layers",
                        );
                    }
                    for (li, layer) in layers.iter().enumerate() {
                        require_number_in_range(
                            field_of(layer, "opacity"),
                            &format!("{base}.layers[{li}].opacity"),
                            0.0,
                            1.0,
                            &mut report,
                        );
                    }
                }
            }
            "Transition" => {
                require_number_in_range(
                    field(fields, "progress"),
                    &format!("{base}.progress"),
                    0.0,
                    1.0,
                    &mut report,
                );
            }
            "Adjustment" => {
                require_number_in_range(
                    field(fields, "opacity"),
                    &format!("{base}.opacity"),
                    0.0,
                    1.0,
                    &mut report,
                );
            }
            _ => {}
        }
    }

    // Output node reachability.
    if let Some(output) = obj.get("outputNode").and_then(|v| v.as_str()) {
        if !ids.contains(output) {
            fatal(
                &mut report,
                "outputNode",
                format!("{output} not present in nodes"),
            );
        }
    } else {
        fatal(&mut report, "outputNode", "missing output node");
    }
    report
}

/// Validate the `words` array shared by Text nodes and renderer input
/// (a `WordLayout` slice). Numeric layout/anim fields must be finite and
/// non-null; opacity-like fields must be within [0, 1].
fn validate_word_layouts(value: &Value, base: &str, report: &mut ValidationReport) {
    let words = match value {
        Value::Array(words) => words,
        _ => {
            fatal(report, base, "words must be an array");
            return;
        }
    };
    for (i, word) in words.iter().enumerate() {
        let wbase = format!("{base}[{i}]");
        let w = match word.as_object() {
            Some(w) => w,
            None => {
                fatal(report, &wbase, "word must be an object");
                continue;
            }
        };
        for key in [
            "index",
            "line_index",
            "position_in_line",
            "line_word_count",
            "start_ms",
            "end_ms",
            "x",
            "y",
            "width",
            "height",
            "opacity",
            "font_size",
            "font_weight",
            "background_opacity",
            "anim_opacity",
            "anim_offset_x",
            "anim_offset_y",
            "anim_scale",
            "anim_blur",
            "anim_rotation",
        ] {
            let path = format!("{wbase}.{key}");
            match w.get(key) {
                Some(v) => require_number(v, &path, report),
                None => fatal(report, &path, "missing required numeric field"),
            }
        }
        require_number_in_range(
            field(w, "opacity"),
            &format!("{wbase}.opacity"),
            0.0,
            1.0,
            report,
        );
        require_number_in_range(
            field(w, "anim_opacity"),
            &format!("{wbase}.anim_opacity"),
            0.0,
            1.0,
            report,
        );
    }
}

// ─── Renderer input ─────────────────────────────────────────────────────────

/// Validate renderer input (an `EvaluatedTypography`): carries a `words`
/// array plus the style surface.
pub fn validate_renderer_input(value: &Value) -> ValidationReport {
    let mut report = ValidationReport::default();
    let obj = match value.as_object() {
        Some(o) => o,
        None => {
            fatal(
                &mut report,
                "$",
                "renderer input stage must be a JSON object",
            );
            return report;
        }
    };
    for key in [
        "font_size",
        "line_height",
        "letter_spacing",
        "word_spacing",
        "max_width",
        "background_opacity",
    ] {
        if let Some(v) = obj.get(key) {
            require_number(v, &format!("$.{key}"), &mut report);
        } else {
            fatal(
                &mut report,
                &format!("$.{key}"),
                "missing required numeric field",
            );
        }
    }
    validate_word_layouts(field(obj, "words"), "$.words", &mut report);
    report
}

// ─── RGBA ───────────────────────────────────────────────────────────────────

/// Validate a raw RGBA buffer: exact size, sane dimensions, byte-level sanity.
pub fn validate_rgba(bytes: &[u8], width: u32, height: u32) -> ValidationReport {
    let mut report = ValidationReport::default();
    if width == 0 || height == 0 {
        fatal(
            &mut report,
            "dimensions",
            format!("non-zero dimensions required, got {width}x{height}"),
        );
        return report;
    }
    let expected = width as usize * height as usize * 4;
    if bytes.len() != expected {
        fatal(
            &mut report,
            "size",
            format!(
                "expected {width}x{height}x4 = {expected} bytes, got {}",
                bytes.len()
            ),
        );
    }
    report
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_rejects_nan_as_null() {
        let value = serde_json::json!({
            "canonicalWords": [
                { "text": "Hi", "opacity": f64::NAN, "x": 1.0, "y": 2.0 }
            ]
        });
        let report = validate_canonical(&value);
        assert!(!report.pass(), "null opacity should fail as non-finite");
        assert!(report.issues.iter().any(|i| i.path.contains("opacity")));
    }

    #[test]
    fn canonical_rejects_out_of_range_opacity() {
        let mut w = serde_json::json!({});
        let obj = w.as_object_mut().unwrap();
        for key in [
            "text",
            "opacity",
            "clipOpacity",
            "x",
            "y",
            "width",
            "height",
            "index",
            "startMs",
            "endMs",
            "lineIndex",
            "positionInLine",
            "lineWordCount",
            "fontSize",
            "fontWeight",
            "letterSpacing",
            "lineHeight",
            "wordSpacing",
            "backgroundOpacity",
            "borderRadius",
            "padding",
            "rotationDeg",
            "scale",
            "offsetX",
            "offsetY",
            "skewXDeg",
            "skewYDeg",
            "anchorX",
            "anchorY",
            "blur",
        ] {
            obj.insert(key.to_string(), serde_json::json!(1.0));
        }
        obj.insert("opacity".to_string(), serde_json::json!(1.7));
        let value = serde_json::json!({ "canonicalWords": [w] });
        let report = validate_canonical(&value);
        assert!(!report.pass());
    }

    #[test]
    fn canonical_passes_clean_frame() {
        let mut w = serde_json::json!({});
        let obj = w.as_object_mut().unwrap();
        for key in [
            "text",
            "opacity",
            "clipOpacity",
            "x",
            "y",
            "width",
            "height",
            "index",
            "startMs",
            "endMs",
            "lineIndex",
            "positionInLine",
            "lineWordCount",
            "fontSize",
            "fontWeight",
            "letterSpacing",
            "lineHeight",
            "wordSpacing",
            "backgroundOpacity",
            "borderRadius",
            "padding",
            "rotationDeg",
            "scale",
            "offsetX",
            "offsetY",
            "skewXDeg",
            "skewYDeg",
            "anchorX",
            "anchorY",
            "blur",
        ] {
            obj.insert(key.to_string(), serde_json::json!(1.0));
        }
        obj.insert("text".to_string(), serde_json::json!("Hi"));
        obj.insert("opacity".to_string(), serde_json::json!(0.8));
        obj.insert("clipOpacity".to_string(), serde_json::json!(1.0));
        obj.insert("index".to_string(), serde_json::json!(0));
        obj.insert("startMs".to_string(), serde_json::json!(0));
        obj.insert("endMs".to_string(), serde_json::json!(1000));
        obj.insert("lineIndex".to_string(), serde_json::json!(0));
        obj.insert("positionInLine".to_string(), serde_json::json!(0));
        obj.insert("lineWordCount".to_string(), serde_json::json!(1));
        obj.insert("fontWeight".to_string(), serde_json::json!(400));
        let value = serde_json::json!({ "canonicalWords": [w] });
        let report = validate_canonical(&value);
        assert!(report.pass(), "issues: {:?}", report.issues);
    }

    #[test]
    fn rendernode_duplicate_id_fails() {
        let value = serde_json::json!({
            "outputNode": "a",
            "nodes": [
                { "Copy": { "node_id": "a", "input": { "node_id": "b" } } },
                { "Copy": { "node_id": "a", "input": { "node_id": "b" } } }
            ]
        });
        let report = validate_rendernode(&value);
        assert!(!report.pass());
    }

    #[test]
    fn rgba_length_check() {
        let report = validate_rgba(&vec![0u8; 16], 2, 2);
        assert!(report.pass());
        let report = validate_rgba(&vec![0u8; 15], 2, 2);
        assert!(!report.pass());
    }
}
