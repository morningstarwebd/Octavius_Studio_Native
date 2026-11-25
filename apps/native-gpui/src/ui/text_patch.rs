//! Typed write model for the React Text properties panel.
//!
//! Ground truth: `text-properties-panel.tsx:48-102` (dispatchEdit + effects
//! merge), `text-section.tsx:38-54` (11 presets), `:437-464` (font size),
//! `format-section.tsx:43-192` (format toggles), `per-word-effects.ts:64-68`
//! (shallow effects merge). No rendering lives here.

use octavius_core::commands::EditorCommand;
use serde_json::{Map, Value, json};

/// React `dispatchEdit`: `Number.isFinite(value) ? value : 0`.
pub fn sanitize(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

/// serde_json distinguishes 48.0 from 48; React's JS numbers do not.
/// Emit an integer literal when the value is whole for byte-stable wire JSON.
fn json_number(value: f64) -> Value {
    if value.fract() == 0.0 && value.is_finite() {
        json!(value as i64)
    } else {
        json!(value)
    }
}

fn details_command(clip_id: &str, details: Value) -> Option<EditorCommand> {
    if clip_id.is_empty() {
        return None;
    }
    Some(EditorCommand::UpdateClip {
        clipId: clip_id.to_string(),
        details: Some(details),
        transform: None,
        display: None,
        trim: None,
        name: None,
        appliedEffects: None,
    })
}

/// One key, sanitised exactly like React's numeric-safe `dispatchEdit`.
pub fn edit_command(clip_id: &str, property: &str, value: Value) -> Option<EditorCommand> {
    let value = match value {
        Value::Number(number) => match number.as_f64() {
            Some(number) => json_number(sanitize(number)),
            None => json!(0),
        },
        other => other,
    };
    details_command(clip_id, json!({ property: value }))
}

/// React's object form: one `UPDATE_CLIP` carrying the whole patch.
pub fn atomic_command(clip_id: &str, entries: &[(&str, Value)]) -> Option<EditorCommand> {
    if clip_id.is_empty() || entries.is_empty() {
        return None;
    }
    let mut object = Map::new();
    for (key, value) in entries {
        object.insert((*key).to_string(), value.clone());
    }
    details_command(clip_id, Value::Object(object))
}

/// `fontSize` minus/plus: React's minus clamps to >=1; NumericField bounds
/// are 1..1000. The plus button has no explicit clamp, but the field's max
/// is the authority for the displayed value.
pub fn font_size_command(clip_id: &str, current: f64, delta: f64) -> Option<EditorCommand> {
    let next = (sanitize(current) + delta).clamp(1.0, 1000.0).round() as i64;
    edit_command(clip_id, "fontSize", json!(next))
}

/// Text box edit. React writes `text`, `words`, `lineBreaks` in three
/// dispatches; native derivation splits on whitespace/newlines.
pub fn text_commands(clip_id: &str, text: &str) -> Vec<EditorCommand> {
    let words: Vec<Value> = text
        .split_whitespace()
        .enumerate()
        .map(|(index, word)| {
            json!({ "word": word, "start": index * 100, "end": (index + 1) * 100 })
        })
        .collect();
    let line_breaks: Vec<usize> = text
        .char_indices()
        .filter(|(_, character)| *character == '\n')
        .map(|(index, _)| index)
        .collect();
    let mut commands = Vec::with_capacity(3);
    if let Some(command) = edit_command(clip_id, "text", json!(text)) {
        commands.push(command);
    }
    if let Some(command) = edit_command(clip_id, "words", json!(words)) {
        commands.push(command);
    }
    if let Some(command) = edit_command(clip_id, "lineBreaks", json!(line_breaks)) {
        commands.push(command);
    }
    commands
}

/// Shallow `mergeEffects(current, patch)` â€” top-level effect groups only.
pub fn merge_effects(current: &Value, patch: &Value) -> Value {
    let mut merged: Map<String, Value> = current.as_object().cloned().unwrap_or_default();
    if let Some(object) = patch.as_object() {
        for (key, value) in object {
            merged.insert(key.clone(), value.clone());
        }
    }
    Value::Object(merged)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Title,
    Heading,
    Subtitle,
    Body,
    Impact,
    Elegant,
    BoldWhite,
    Uppercase,
    GlowBorder,
    YellowHighlight,
    RedBorder,
}

/// Exact payload from `text-section.tsx:38-54`. Multiple `cb(...)` calls are
/// emitted as one atomic patch (one undo entry) with the same keys.
pub fn preset_command(clip_id: &str, preset: Preset, current: &Value) -> Option<EditorCommand> {
    let disabled_effects = json!({
        "stroke": { "enabled": false, "layers": [] },
        "shadow": { "enabled": false, "layers": [] },
        "glow": { "enabled": false, "layers": [] },
        "outline": { "enabled": false, "layers": [] },
    });
    let entries: Vec<(&str, Value)> = match preset {
        Preset::Title => vec![("color", json!("#ffffff")), ("fontWeight", json!("700")), ("textTransform", json!("uppercase"))],
        Preset::Heading => vec![("color", json!("#ffffff")), ("fontWeight", json!("700")), ("textTransform", json!("none"))],
        Preset::Subtitle => vec![("color", json!("#aaaaaa")), ("fontWeight", json!("500")), ("textTransform", json!("none"))],
        Preset::Body => vec![("color", json!("#ffffff")), ("fontWeight", json!("400")), ("textTransform", json!("none"))],
        Preset::Impact => vec![("color", json!("#ffffff")), ("fontWeight", json!("900")), ("textTransform", json!("uppercase"))],
        Preset::Elegant => vec![("color", json!("#d4af37")), ("fontWeight", json!("300")), ("fontStyle", json!("normal")), ("textTransform", json!("none"))],
        Preset::BoldWhite => vec![("color", json!("#ffffff")), ("fontWeight", json!("700")), ("textTransform", json!("none"))],
        Preset::Uppercase => vec![("fontWeight", json!("700")), ("textTransform", json!("uppercase"))],
        Preset::GlowBorder => vec![
            ("color", json!("#00ffff")),
            ("fontWeight", current.get("fontWeight").cloned().unwrap_or(json!("400"))),
            ("effects", json!({
                "stroke": { "enabled": true, "layers": [{ "color": "#00ffff", "width": 2, "opacity": 1 }] },
                "shadow": { "enabled": false, "layers": [] },
                "glow": { "enabled": false, "layers": [] },
                "outline": { "enabled": false, "layers": [] },
            })),
        ],
        Preset::YellowHighlight => vec![
            ("color", json!("#000000")),
            ("fontWeight", json!("700")),
            ("boxBackgroundEnabled", json!(true)),
            ("boxColor", json!("#ffde00")),
            ("boxOpacity", json!(1)),
            ("boxStyle", json!("solid")),
            ("boxRadius", current.get("boxRadius").filter(|value| value.is_number()).cloned().unwrap_or(json!(8))),
            ("boxRadiusLinked", json!(true)),
            ("effects", disabled_effects),
            ("backgroundColor", json!("transparent")),
        ],
        Preset::RedBorder => vec![
            ("color", json!("#ffffff")),
            ("effects", json!({
                "stroke": { "enabled": true, "layers": [{ "color": "#ff3333", "width": 4, "opacity": 1 }] },
                "shadow": { "enabled": false, "layers": [] },
                "glow": { "enabled": false, "layers": [] },
                "outline": { "enabled": false, "layers": [] },
            })),
        ],
    };
    let mut command = atomic_command(clip_id, &entries)?;
    // Effects presets must merge with existing groups, not erase them.
    if let EditorCommand::UpdateClip { details: Some(Value::Object(object)), .. } = &mut command {
        if let Some(Value::Object(effects)) = object.get_mut("effects") {
            if let Some(current_effects) = current.get("effects") {
                let merged = merge_effects(current_effects, &Value::Object(effects.clone()));
                if let Value::Object(map) = merged {
                    *effects = map;
                }
            }
        }
    }
    Some(command)
}

/// Map a rendered chip label to its React preset payload.
pub fn preset_for_label(label: &str) -> Option<Preset> {
    match label {
        "Title" => Some(Preset::Title),
        "Heading" => Some(Preset::Heading),
        "Subtitle" => Some(Preset::Subtitle),
        "Body" => Some(Preset::Body),
        "Impact" => Some(Preset::Impact),
        "Elegant" => Some(Preset::Elegant),
        "Bold White" => Some(Preset::BoldWhite),
        "UPPERCASE" => Some(Preset::Uppercase),
        "Glow Border" => Some(Preset::GlowBorder),
        "Yellow Highlight" => Some(Preset::YellowHighlight),
        "Red Border" => Some(Preset::RedBorder),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatTarget {
    Bold,
    Italic,
    Underline,
    Strike,
    Align(usize),
    Case(usize),
}

/// Format toggle payloads from `format-section.tsx:67-75,104-109,139,181`.
pub fn format_command(clip_id: &str, target: FormatTarget, current: &Value) -> Option<EditorCommand> {
    let text = |key: &str| -> String {
        current.get(key).and_then(Value::as_str).unwrap_or("").to_string()
    };
    match target {
        FormatTarget::Bold => {
            let weight = text("fontWeight");
            let bold = weight == "700" || weight == "bold";
            atomic_command(clip_id, &[("fontWeight", json!(if bold { "400" } else { "700" }))])
        }
        FormatTarget::Italic => {
            let italic = text("fontStyle") == "italic";
            atomic_command(clip_id, &[("fontStyle", json!(if italic { "normal" } else { "italic" }))])
        }
        FormatTarget::Underline | FormatTarget::Strike => {
            let flag = if target == FormatTarget::Underline { "underline" } else { "line-through" };
            let decoration = text("textDecoration");
            let mut values: Vec<&str> = decoration.split_whitespace()
                .filter(|value| *value == "underline" || *value == "line-through").collect();
            if let Some(index) = values.iter().position(|value| *value == flag) {
                values.remove(index);
            } else {
                values.push(flag);
            }
            atomic_command(clip_id, &[("textDecoration", json!(if values.is_empty() { "none".to_string() } else { values.join(" ") }))])
        }
        FormatTarget::Align(index) => {
            let values = ["left", "center", "right"];
            atomic_command(clip_id, &[("textAlign", json!(values.get(index).copied().unwrap_or("center")))])
        }
        FormatTarget::Case(index) => {
            let values = ["none", "uppercase", "lowercase", "capitalize"];
            atomic_command(clip_id, &[("textTransform", json!(values.get(index).copied().unwrap_or("none")))])
        }
    }
}

/// React `effects-section/part_02.tsx:24-31,65-72,102-107`: a toggled group
/// keeps its existing layers even when disabled; a group with no layers gets
/// one default layer on either transition.
fn default_layer(key: &str) -> Value {
    match key {
        "shadow" => json!({ "x": 2, "y": 2, "blur": 4, "color": "#000000", "opacity": 0.5, "enabled": true }),
        "glow" => json!({ "color": "#FFFFFF", "blur": 18, "intensity": 1, "spread": 0, "opacity": 1, "enabled": true }),
        "stroke" => json!({ "color": "#000000", "width": 2, "opacity": 1, "enabled": true }),
        _ => json!({ "enabled": true }),
    }
}

/// Text Shadow / Glow / Stroke rows: merge one effect group into `details.effects`.
pub fn effect_toggle_command(clip_id: &str, current: &Value, key: &str, enabled: bool) -> Option<EditorCommand> {
    if clip_id.is_empty() || key.is_empty() {
        return None;
    }
    let stored_layers = current
        .get("effects")
        .and_then(|effects| effects.get(key))
        .and_then(|effect| effect.get("layers"))
        .and_then(Value::as_array)
        .cloned()
        .filter(|layers| !layers.is_empty())
        .unwrap_or_else(|| vec![default_layer(key)]);
    let patch = json!({ key: { "enabled": enabled, "layers": stored_layers } });
    let merged = merge_effects(&current.get("effects").cloned().unwrap_or(json!({})), &patch);
    details_command(clip_id, json!({ "effects": merged }))
}

#[cfg(test)]
#[path = "text_patch_tests.rs"]
mod tests;
