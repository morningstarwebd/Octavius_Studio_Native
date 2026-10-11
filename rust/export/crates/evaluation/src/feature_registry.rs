//! Feature registry + validator (Phase 1 enforcement, Rust side).
//!
//! Mirrors `specs/canonical-text-schema/feature-registry.json` (single source
//! of truth). A caption clip whose `details` contains a key absent from the
//! registry FAILS validation — unmappable editor properties are never
//! silently ignored.

use crate::diag::{canonical_target_present, text_node_rows_full};
use crate::types::EvaluatedTypography;
use serde::Serialize;
use std::collections::HashSet;
use std::sync::LazyLock;

pub struct FeatureEntry {
    pub editor_key: &'static str,
    pub canonical_target: &'static str,
    pub kind: &'static str,
    pub source: &'static str,
    pub status: &'static str,
}

pub const FEATURES: &[FeatureEntry] = &[
    entry("text", "canonicalWord.text", "string", "caption-layout"),
    entry(
        "words",
        "canonicalWord.text/canonicalWord.startMs/canonicalWord.endMs",
        "array",
        "word-state",
    ),
    entry(
        "wordBehavior",
        "layout.wordBehavior",
        "string",
        "caption-layout",
    ),
    entry(
        "wordColors",
        "canonicalWord.fillColor",
        "record",
        "word-resolve",
    ),
    entry(
        "wordDecorations",
        "canonicalWord.underline/canonicalWord.strikethrough",
        "record",
        "word-resolve",
    ),
    entry(
        "wordWeights",
        "canonicalWord.fontWeight",
        "record",
        "word-resolve",
    ),
    entry(
        "wordSizes",
        "canonicalWord.fontSize",
        "record",
        "word-resolve",
    ),
    entry(
        "wordLetterSpacings",
        "canonicalWord.letterSpacing",
        "record",
        "word-resolve",
    ),
    entry(
        "wordWordSpacings",
        "canonicalWord.wordSpacing",
        "record",
        "word-resolve",
    ),
    entry(
        "wordOpacities",
        "canonicalWord.opacity",
        "record",
        "word-resolve",
    ),
    entry(
        "wordFontFamilies",
        "canonicalWord.fontFamily",
        "record",
        "word-resolve",
    ),
    entry(
        "wordFontStyles",
        "canonicalWord.fontStyle",
        "record",
        "word-resolve",
    ),
    entry(
        "wordTextTransforms",
        "canonicalWord.text",
        "record",
        "word-resolve",
    ),
    entry(
        "wordTextAligns",
        "canonicalWord.textAlign",
        "record",
        "word-resolve",
    ),
    entry("wordXs", "canonicalWord.offsetX", "record", "word-resolve"),
    entry("wordYs", "canonicalWord.offsetY", "record", "word-resolve"),
    entry(
        "wordRotations",
        "canonicalWord.rotationDeg",
        "record",
        "word-resolve",
    ),
    entry(
        "wordScales",
        "canonicalWord.scale",
        "record",
        "word-resolve",
    ),
    entry(
        "wordShadows",
        "canonicalWord.shadow",
        "record",
        "word-resolve",
    ),
    entry("wordGlows", "canonicalWord.glow", "record", "word-resolve"),
    entry(
        "wordStrokes",
        "canonicalWord.stroke",
        "record",
        "word-resolve",
    ),
    entry(
        "wordOutlines",
        "canonicalWord.stroke",
        "record",
        "word-resolve",
    ),
    entry(
        "wordGradients",
        "canonicalWord.fillGradient",
        "record",
        "word-resolve",
    ),
    entry(
        "wordBackgrounds",
        "canonicalWord.backgroundColor/canonicalWord.backgroundOpacity",
        "record",
        "word-resolve",
    ),
    entry(
        "wordBoxes",
        "canonicalWord.backgroundColor/canonicalWord.borderRadius/canonicalWord.padding",
        "record",
        "word-resolve",
    ),
    entry(
        "wordBlurAmount",
        "canonicalWord.blur",
        "number",
        "word-resolve",
    ),
    entry(
        "activeColor",
        "canonicalWord.fillColor",
        "string",
        "word-resolve",
    ),
    entry(
        "appearedColor",
        "canonicalWord.fillColor",
        "string",
        "word-resolve",
    ),
    entry(
        "isKeywordColor",
        "canonicalWord.fillColor",
        "string",
        "word-resolve",
    ),
    entry(
        "activeFillColor",
        "canonicalWord.fillColor",
        "string",
        "word-resolve",
    ),
    entry(
        "color",
        "canonicalTypography.color",
        "string",
        "typography-eval",
    ),
    entry(
        "fontFamily",
        "canonicalTypography.fontFamily",
        "string",
        "typography-eval",
    ),
    entry(
        "fontSize",
        "canonicalTypography.fontSize",
        "number",
        "typography-eval",
    ),
    entry(
        "fontWeight",
        "canonicalTypography.fontWeight",
        "number",
        "typography-eval",
    ),
    entry(
        "fontStyle",
        "canonicalTypography.fontStyle",
        "string",
        "typography-eval",
    ),
    entry(
        "letterSpacing",
        "canonicalTypography.letterSpacing",
        "number",
        "typography-eval",
    ),
    entry(
        "lineHeight",
        "canonicalTypography.lineHeight",
        "number",
        "typography-eval",
    ),
    entry(
        "lineGap",
        "canonicalWord.lineHeight",
        "number",
        "typography-eval",
    ),
    entry(
        "lineBreaks",
        "layout.lineMetrics",
        "array",
        "caption-layout",
    ),
    entry(
        "textAlign",
        "canonicalTypography.textAlign",
        "string",
        "typography-eval",
    ),
    entry(
        "textTransform",
        "canonicalTypography.textTransform",
        "string",
        "typography-eval",
    ),
    entry(
        "textDecoration",
        "canonicalTypography.textDecoration",
        "string",
        "typography-eval",
    ),
    entry(
        "wordSpacing",
        "canonicalTypography.wordSpacing",
        "number",
        "typography-eval",
    ),
    entry(
        "textPosition",
        "layout.baseline",
        "string",
        "caption-layout",
    ),
    entry(
        "maxWidth",
        "canonicalTypography.maxWidth",
        "number",
        "typography-eval",
    ),
    entry(
        "width",
        "canonicalTypography.maxWidth",
        "number",
        "typography-eval",
    ),
    entry(
        "backdropBlur",
        "canonicalWord.blur",
        "number",
        "word-resolve",
    ),
    entry("blur", "canonicalWord.blur", "number", "word-resolve"),
    entry(
        "backgroundColor",
        "canonicalTypography.backgroundColor",
        "string",
        "typography-eval",
    ),
    entry(
        "background",
        "canonicalWord.backgroundColor",
        "string",
        "typography-eval",
    ),
    entry(
        "backgroundOpacity",
        "canonicalTypography.backgroundOpacity",
        "number",
        "typography-eval",
    ),
    entry(
        "borderWidth",
        "canonicalWord.stroke.width",
        "number",
        "typography-eval",
    ),
    entry(
        "borderColor",
        "canonicalWord.stroke.color",
        "string",
        "typography-eval",
    ),
    entry(
        "borderRadius",
        "canonicalTypography.borderRadius",
        "number",
        "typography-eval",
    ),
    entry(
        "padding",
        "canonicalTypography.padding",
        "number",
        "typography-eval",
    ),
    entry(
        "containerPaddingX",
        "canonicalWord.padding",
        "number",
        "typography-eval",
    ),
    entry(
        "containerPaddingY",
        "canonicalWord.padding",
        "number",
        "typography-eval",
    ),
    entry(
        "boxBackgroundEnabled",
        "canonicalWord.backgroundColor",
        "boolean",
        "word-resolve",
    ),
    entry(
        "boxColor",
        "canonicalWord.backgroundColor",
        "string",
        "word-resolve",
    ),
    entry(
        "boxOpacity",
        "canonicalWord.backgroundOpacity",
        "number",
        "word-resolve",
    ),
    entry(
        "boxPaddingX",
        "canonicalWord.padding",
        "number",
        "word-resolve",
    ),
    entry(
        "boxPaddingY",
        "canonicalWord.padding",
        "number",
        "word-resolve",
    ),
    entry(
        "boxRadius",
        "canonicalWord.borderRadius",
        "number",
        "word-resolve",
    ),
    entry(
        "boxRadiusTL",
        "canonicalWord.borderRadius",
        "number",
        "word-resolve",
    ),
    entry(
        "boxRadiusTR",
        "canonicalWord.borderRadius",
        "number",
        "word-resolve",
    ),
    entry(
        "boxRadiusBL",
        "canonicalWord.borderRadius",
        "number",
        "word-resolve",
    ),
    entry(
        "boxRadiusBR",
        "canonicalWord.borderRadius",
        "number",
        "word-resolve",
    ),
    entry(
        "boxRadiusLinked",
        "canonicalWord.borderRadius",
        "boolean",
        "word-resolve",
    ),
    entry(
        "boxBorderWidth",
        "canonicalWord.border.width",
        "number",
        "word-resolve",
    ),
    entry(
        "boxBorderColor",
        "canonicalWord.border.color",
        "string",
        "word-resolve",
    ),
    entry(
        "boxShadow2",
        "canonicalWord.shadow",
        "object",
        "word-resolve",
    ),
    entry(
        "boxStyle",
        "canonicalWord.backgroundColor",
        "string",
        "word-resolve",
    ),
    entry("boxBlur", "canonicalWord.blur", "number", "word-resolve"),
    entry(
        "boxGradientType",
        "canonicalTypography.backgroundGradient",
        "string",
        "word-resolve",
    ),
    entry(
        "boxGradientColorA",
        "canonicalTypography.backgroundGradient",
        "string",
        "word-resolve",
    ),
    entry(
        "boxGradientColorB",
        "canonicalTypography.backgroundGradient",
        "string",
        "word-resolve",
    ),
    entry(
        "boxGradientAngle",
        "canonicalTypography.backgroundGradient",
        "number",
        "word-resolve",
    ),
    entry(
        "boxShadow",
        "canonicalTypography.boxShadow",
        "object",
        "typography-eval",
    ),
    entry(
        "textShadow",
        "canonicalTypography.shadowLayers",
        "object",
        "typography-eval",
    ),
    entry(
        "postScriptName",
        "canonicalTypography.fontFamily",
        "string",
        "typography-eval",
    ),
    entry(
        "strokeWidth",
        "canonicalTypography.stroke.width",
        "number",
        "typography-eval",
    ),
    entry(
        "strokeColor",
        "canonicalTypography.stroke.color",
        "string",
        "typography-eval",
    ),
    entry(
        "wordBreak",
        "canonicalTypography.wordBreak",
        "string",
        "typography-eval",
    ),
    entry(
        "writingMode",
        "canonicalTypography.writingMode",
        "string",
        "typography-eval",
    ),
    entry(
        "glow",
        "canonicalTypography.glow",
        "object",
        "typography-eval",
    ),
    entry(
        "textGradient",
        "canonicalTypography.textGradient",
        "object",
        "typography-eval",
    ),
    entry(
        "effects",
        "canonicalTypography.strokeLayers",
        "object",
        "typography-eval",
    ),
    entry(
        "animation",
        "canonicalWord.animation.kind",
        "string",
        "word-animation",
    ),
    entry(
        "animationDuration",
        "canonicalWord.animation.durationMs",
        "number",
        "word-animation",
    ),
    entry(
        "perWordStaggerMs",
        "canonicalWord.animation.delayMs / typography.animation.stagger",
        "number",
        "word-animation",
    ),
    entry(
        "animations",
        "canonicalWord.animation / typography.animation.gallery(in|out|loop)",
        "object",
        "word-animation+gallery",
    ),
    entry(
        "animatedWordIndices",
        "typography.animation.perWordEntry",
        "array",
        "gallery",
    ),
    entry(
        "animDurationMs",
        "typography.animation.durationMs",
        "number",
        "gallery",
    ),
    entry(
        "impactIntensity",
        "typography.animation.impactLevel",
        "number",
        "gallery",
    ),
    entry(
        "motionVariability",
        "typography.animation.motionVariability",
        "number",
        "gallery",
    ),
];

const fn entry(
    key: &'static str,
    target: &'static str,
    kind: &'static str,
    source: &'static str,
) -> FeatureEntry {
    FeatureEntry {
        editor_key: key,
        canonical_target: target,
        kind,
        source,
        status: "mapped",
    }
}

static REGISTERED_KEYS: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| FEATURES.iter().map(|f| f.editor_key).collect());

pub fn is_registered_feature(key: &str) -> bool {
    REGISTERED_KEYS.contains(key)
}

/// Dynamic, per-clip coverage status for a registered editor key — the runtime
/// replacement for the static `status: "mapped"` (see §9b). Answers "is this
/// editor key actually read by the evaluator for this clip?":
///
/// - `Resolved`   — the key is present in `clip.details` (the evaluator reads it).
/// - `Defaulted`  — the key is registered but absent; the evaluator applies its
///                  canonical default.
/// - `Unsupported`— the key is present but NOT registered; it cannot be rendered
///                  or exported (would fail validation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Coverage {
    Resolved,
    Defaulted,
    Unsupported,
}

pub fn feature_coverage(clip: &ner_snapshot::Clip, key: &str) -> Coverage {
    if !is_registered_feature(key) {
        return Coverage::Unsupported;
    }
    if clip.details.contains_key(key) {
        Coverage::Resolved
    } else {
        Coverage::Defaulted
    }
}

/// Coverage for every registered feature on a clip, plus any `details` key
/// that is present but unregistered (surfaces `Unsupported` even when the
/// validator is bypassed or the registry drifts). Registry order is preserved
/// for registered keys; unregistered keys follow.
pub fn clip_feature_coverage(clip: &ner_snapshot::Clip) -> Vec<(String, Coverage)> {
    let mut out = Vec::with_capacity(FEATURES.len() + clip.details.len());
    for f in FEATURES {
        out.push((
            f.editor_key.to_string(),
            feature_coverage(clip, f.editor_key),
        ));
    }
    for key in clip.details.keys() {
        if !is_registered_feature(key) {
            out.push((key.clone(), Coverage::Unsupported));
        }
    }
    out
}

/// Envelope keys carried by every clip (not caption features).
const ENVELOPE_KEYS: &[&str] = &["id", "name", "type"];

/// Validate a caption clip's `details`. Returns one error string per
/// unregistered key. Empty vec = valid.
pub fn validate_caption_details(
    details: &serde_json::Map<String, serde_json::Value>,
) -> Vec<String> {
    let mut errors = Vec::new();
    for key in details.keys() {
        if ENVELOPE_KEYS.contains(&key.as_str()) {
            continue;
        }
        if !is_registered_feature(key) {
            errors.push(format!(
                "unmapped caption feature \"{key}\": not present in the canonical feature \
                 registry (specs/canonical-text-schema/feature-registry.json); it cannot be \
                 rendered or exported. Register it in the schema + registry first."
            ));
        }
    }
    errors
}

/// End-to-end "silent drop" detector (Rule 3 — Zero silent drops).
///
/// For every feature REGISTERED in `FEATURES` that is present in the editor
/// snapshot (`clip.details`), verify its canonical target actually resolved
/// into the evaluated carriers (`EvaluatedTypography`). If a registered,
/// snapshot-present feature is absent from the evaluation output, the property
/// was silently dropped between Snapshot and Evaluator — emit
/// `[EXPORT_PROPERTY_LOST]` and return it so the export pipeline can fail in
/// development builds.
///
/// This closes the gap left by `validate_caption_details` (which only checks
/// Snapshot→registry, not Snapshot→pixels): a property can be "known" yet
/// still dropped downstream with no error today.
pub fn lost_properties(
    clip: &ner_snapshot::Clip,
    typo: &EvaluatedTypography,
) -> Vec<(String, String)> {
    let rows = text_node_rows_full(typo);
    let mut lost = Vec::new();
    for f in FEATURES {
        if clip.details.contains_key(f.editor_key)
            && !canonical_target_present(f.canonical_target, &rows)
        {
            eprintln!(
                "[EXPORT_PROPERTY_LOST] property={} target={} stage=Evaluator",
                f.editor_key, f.canonical_target
            );
            lost.push((f.editor_key.to_string(), f.canonical_target.to_string()));
        }
    }
    lost
}

/// True when every key in `details` is registered in the canonical feature
/// registry (i.e. no unmapped editor property). Used by the export validation
/// boundary and the forensic harness to guarantee zero unmapped properties.
pub fn all_keys_registered(details: &std::collections::HashMap<String, serde_json::Value>) -> bool {
    details
        .keys()
        .all(|k| ENVELOPE_KEYS.contains(&k.as_str()) || is_registered_feature(k))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn details_obj(value: serde_json::Value) -> serde_json::Map<String, serde_json::Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn registry_has_no_duplicate_keys() {
        let mut seen = HashSet::new();
        for f in FEATURES {
            assert!(
                seen.insert(f.editor_key),
                "duplicate feature key: {}",
                f.editor_key
            );
        }
    }

    #[test]
    fn valid_caption_passes() {
        let d = details_obj(json!({
            "text": "hello world",
            "words": [],
            "color": "#ffffff",
            "fontSize": 48.0,
            "textAlign": "center",
            "animation": "fadeIn",
            "wordColors": {"0": "#ff0000"}
        }));
        assert!(validate_caption_details(&d).is_empty());
    }

    #[test]
    fn unmapped_key_fails() {
        let d = details_obj(json!({ "text": "hi", "totallyNewFeature": true }));
        let errors = validate_caption_details(&d);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("totallyNewFeature"));
    }

    #[test]
    fn envelope_keys_ignored() {
        let d = details_obj(json!({ "id": "x", "name": "n", "type": "caption", "text": "hi" }));
        assert!(validate_caption_details(&d).is_empty());
    }

    fn clip_with(details: serde_json::Value) -> ner_snapshot::Clip {
        ner_snapshot::Clip {
            id: "c1".into(),
            name: "c1".into(),
            clip_type: ner_snapshot::ClipType::Caption,
            track_id: "t1".into(),
            display: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            trim: ner_protocol::snapshot::TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            transform: ner_protocol::snapshot::Transform {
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
            details: details_obj(details).into_iter().collect(),
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        }
    }

    #[test]
    fn feature_coverage_resolved_defaulted_unsupported() {
        let clip = clip_with(json!({ "text": "hi", "fontSize": 48.0, "mysteryKey": 1 }));
        assert_eq!(feature_coverage(&clip, "text"), Coverage::Resolved);
        assert_eq!(feature_coverage(&clip, "fontSize"), Coverage::Resolved);
        assert_eq!(feature_coverage(&clip, "wordColors"), Coverage::Defaulted);
        assert_eq!(feature_coverage(&clip, "mysteryKey"), Coverage::Unsupported);
    }

    #[test]
    fn clip_feature_coverage_covers_registry_and_unknowns() {
        let clip = clip_with(json!({ "text": "hi" }));
        let coverage = clip_feature_coverage(&clip);
        assert_eq!(coverage.len(), FEATURES.len());
        assert!(coverage
            .iter()
            .any(|(k, c)| k == "text" && *c == Coverage::Resolved));
        assert!(coverage
            .iter()
            .any(|(k, c)| k == "wordColors" && *c == Coverage::Defaulted));
        let with_unknown = clip_with(json!({ "text": "hi", "brandNew": true }));
        let cov = clip_feature_coverage(&with_unknown);
        assert!(cov
            .iter()
            .any(|(k, c)| k == "brandNew" && *c == Coverage::Unsupported));
    }
}
