//! N8 caption-template registry and apply patch.
//!
//! Source authority:
//! - `video-editor/src/features/editor/data/caption-templates.ts`
//!   (`templates`, `DEFAULT_TEMPLATE_ID`, `CATEGORY_ORDER`);
//! - `video-editor/src/features/editor/data/caption-template-apply.ts`
//!   (`buildTemplateDetailsPatch`, `applyCaptionTemplate`).
//!
//! TTR for the data module failed (`Unsupported ExportNamedDeclaration`), so
//! the registry is source-exact generated JSON. This module applies the source
//! field-by-field mapping; it does not synthesize a simplified template model.

use serde_json::{json, Map, Value};

include!("caption_templates_registry.rs");

pub fn all_templates() -> Vec<Value> {
    CAPTION_TEMPLATES_JSON
        .iter()
        .map(|raw| serde_json::from_str(raw).expect("generated caption template must parse"))
        .collect()
}


/// Catalogue-rebrand alias: pre-rebrand template ids resolve to the
/// canonical ocx-cap-* id so old saved projects keep their preset.
pub fn legacy_caption_template_alias(id: &str) -> Option<&'static str> {
    match id {
        "kalakar-gfxm" => Some("ocx-cap-bodoni-radiance"),
        "kalakar-glow" => Some("ocx-cap-imperial-lime"),
        "kalakar" => Some("ocx-cap-regal-lime"),
        "deep-glow" => Some("ocx-cap-amethyst-pulse"),
        "kalakar-word" => Some("ocx-cap-sovereign-focus"),
        "kalakar-shadow" => Some("ocx-cap-golden-scepter"),
        "hormozi-style" => Some("ocx-cap-chartreuse-monarch"),
        "double-trouble" => Some("ocx-cap-twin-crown"),
        "devin-jatho" => Some("ocx-cap-violet-emperor"),
        "black-punch" => Some("ocx-cap-obsidian-punch"),
        "tabahi" => Some("ocx-cap-royal-impact"),
        "seedha-saadha" => Some("ocx-cap-majestic-pop"),
        "ziada" => Some("ocx-cap-tiered-crown"),
        "mota" => Some("ocx-cap-emerald-regal"),
        "ali-abdaal" => Some("ocx-cap-ivory-scholar"),
        "clean-motion" => Some("ocx-cap-alabaster-fade"),
        "clean-glow-style" => Some("ocx-cap-pearl-glow"),
        "kalakar-clean" => Some("ocx-cap-ivory-serene"),
        "search-bar" => Some("ocx-cap-regent-rise"),
        "dull" => Some("ocx-cap-velvet-script"),
        "bubble-style" => Some("ocx-cap-jade-bubble"),
        "editing-skool" => Some("ocx-cap-crown-punch"),
        "mr-beast-style-1" => Some("ocx-cap-grand-impact"),
        "mr-beast-style-2" => Some("ocx-cap-golden-thunder"),
        "highlighted-word" => Some("ocx-cap-amber-regal"),
        "top-up" => Some("ocx-cap-topaz-highlight"),
        "zero-gravity" => Some("ocx-cap-ethereal-levitation"),
        "delhi" => Some("ocx-cap-silver-cinema"),
        "iman-gadzhi" => Some("ocx-cap-sovereign-statement"),
        "pixelated-word" => Some("ocx-cap-digital-duchess"),
        "liquid-glass" => Some("ocx-cap-venetian-glass"),
        _ => None,
    }
}

pub fn template_by_id(id: &str) -> Option<Value> {
    let resolved = legacy_caption_template_alias(id).unwrap_or(id);
    all_templates().into_iter().find(|t| t["id"] == resolved)
}

pub fn get_template(id: &str) -> Value {
    template_by_id(id).unwrap_or_else(|| template_by_id(DEFAULT_CAPTION_TEMPLATE_ID).unwrap())
}

pub fn categories() -> Vec<&'static str> {
    CAPTION_TEMPLATE_CATEGORY_ORDER.to_vec()
}

pub fn animation_entries() -> &'static [&'static str] {
    &CAPTION_ANIMATION_ENTRIES
}

pub fn word_behavior_modes() -> &'static [&'static str] {
    &CAPTION_WORD_BEHAVIOR_MODES
}

/// Faithful port of `buildTemplateDetailsPatch` + `applyCaptionTemplate`
/// defaults for the clip shape the native timeline owns. The editor UI later
/// dispatches the resulting details through the canonical `UPDATE_CLIP` command.
pub fn template_details_patch(id: &str, text: &str) -> Value {
    let t = get_template(id);
    let resolved_id = t["id"].as_str().unwrap_or(DEFAULT_CAPTION_TEMPLATE_ID);
    let typography = object(&t, "typography");
    let layout = object(&t, "layout");
    let colors = object(&t, "colors");
    let effects = object(&t, "effects");
    let word = object(&t, "wordBehavior");
    let animation = object(&t, "animation");

    let mut patch = Map::new();
    patch.insert("text".into(), json!(text));
    patch.insert(
        "fontFamily".into(),
        typography.get("fontFamily").cloned().unwrap_or(Value::Null),
    );
    patch.insert(
        "fontWeight".into(),
        typography.get("fontWeight").cloned().unwrap_or(json!(400)),
    );
    patch.insert(
        "fontSize".into(),
        typography.get("fontSize").cloned().unwrap_or(json!(64)),
    );
    patch.insert(
        "lineHeight".into(),
        typography.get("lineHeight").cloned().unwrap_or(json!(1.2)),
    );
    if let Some(ls) = typography.get("letterSpacing") {
        patch.insert("letterSpacing".into(), ls.clone());
    }
    patch.insert(
        "textTransform".into(),
        typography
            .get("textTransform")
            .cloned()
            .unwrap_or(json!("none")),
    );
    patch.insert(
        "fontStyle".into(),
        typography
            .get("fontStyle")
            .cloned()
            .unwrap_or(json!("normal")),
    );
    patch.insert(
        "textAlign".into(),
        layout.get("align").cloned().unwrap_or(json!("center")),
    );
    patch.insert(
        "containerPaddingX".into(),
        layout
            .get("containerPaddingX")
            .cloned()
            .unwrap_or(json!(24)),
    );
    patch.insert(
        "containerPaddingY".into(),
        layout
            .get("containerPaddingY")
            .cloned()
            .unwrap_or(json!(12)),
    );
    patch.insert(
        "borderRadius".into(),
        layout.get("borderRadius").cloned().unwrap_or(json!(12)),
    );
    patch.insert(
        "background".into(),
        colors.get("background").cloned().unwrap_or(Value::Null),
    );
    patch.insert(
        "color".into(),
        colors.get("text").cloned().unwrap_or(json!("#FFFFFF")),
    );
    patch.insert(
        "highlight".into(),
        colors.get("highlight").cloned().unwrap_or(Value::Null),
    );
    patch.insert(
        "secondary".into(),
        colors.get("secondary").cloned().unwrap_or(Value::Null),
    );
    patch.insert(
        "muted".into(),
        colors.get("muted").cloned().unwrap_or(Value::Null),
    );
    patch.insert(
        "glowColor".into(),
        colors.get("glow").cloned().unwrap_or(Value::Null),
    );
    if effects.is_empty() {
        patch.insert("effects".into(), json!({}));
    } else {
        patch.insert("effects".into(), Value::Object(effects.clone()));
    }
    patch.insert("wordBehavior".into(), Value::Object(word.clone()));
    patch.insert("animation".into(), Value::Object(animation.clone()));
    patch.insert(
        "animationDuration".into(),
        animation.get("durationMs").cloned().unwrap_or(json!(150)),
    );
    patch.insert(
        "perWordStaggerMs".into(),
        animation
            .get("perWordStaggerMs")
            .cloned()
            .unwrap_or(json!(70)),
    );
    patch.insert("appliedTemplateId".into(), json!(resolved_id));
    Value::Object(patch)
}

pub fn default_template_id() -> &'static str {
    DEFAULT_CAPTION_TEMPLATE_ID
}

fn object(parent: &Value, key: &str) -> Map<String, Value> {
    parent
        .get(key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn read_json(path: &str) -> Value {
        let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join(path);
        serde_json::from_str(&std::fs::read_to_string(full).unwrap()).unwrap()
    }

    #[test]
    fn generated_template_registry_matches_source_json_count_and_order() {
        let inv = read_json("docs/native/CAPTION_TEMPLATE_INVENTORY.json");
        let source_ids: Vec<&str> = inv["templates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_str().unwrap())
            .collect();
        assert_eq!(CAPTION_TEMPLATE_COUNT, source_ids.len());
        assert_eq!(CAPTION_TEMPLATE_IDS.as_slice(), source_ids.as_slice());
    }

    #[test]
    fn default_template_matches_source() {
        assert_eq!(DEFAULT_CAPTION_TEMPLATE_ID, "ocx-cap-alabaster-fade");
        let patch = template_details_patch("missing", "hello");
        assert_eq!(patch["appliedTemplateId"], "ocx-cap-alabaster-fade");
        assert_eq!(patch["fontFamily"], "Inter");
    }

    #[test]
    fn taxonomy_counts_are_source_derived() {
        assert_eq!(CAPTION_ANIMATION_ENTRIES.len(), 12);
        assert_eq!(CAPTION_WORD_BEHAVIOR_MODES.len(), 12);
        assert_eq!(CAPTION_TEMPLATE_CATEGORY_ORDER.len(), 8);
    }

    #[test]
    fn apply_patch_preserves_source_template_effects_and_word_behavior() {
        let patch = template_details_patch("ocx-cap-imperial-lime", "hello");
        assert_eq!(patch["effects"]["glow"]["radius"], 22);
        assert_eq!(patch["wordBehavior"]["mode"], "keywordHighlight");
        assert_eq!(patch["animation"]["entry"], "slideUpImpact");
    }
}
