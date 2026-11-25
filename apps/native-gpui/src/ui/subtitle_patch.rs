//! Typed write model for the React Subtitle tab.
//!
//! Ground truth: `subtitle-edit-panel.tsx:54-72,151-228` (broadcast patches),
//! `animation-gallery-panel/part_01.tsx:17-30` (animation metadata),
//! `part_02.tsx:70-87` (animation apply), `preset-gallery-panel.tsx:345-350`
//! and `data/caption-template-apply.ts:218-237` (preset apply).

use crate::ui::text_patch as text;
use octavius_core::commands::EditorCommand;
use serde_json::{Value, json};

pub const MODE_STRAIGHT: &str = "Straight";
pub const MODE_BREAK: &str = "Break";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnimationDef {
    pub key: &'static str,
    pub duration_ms: u32,
    pub stagger_ms: u32,
    pub loop_anim: bool,
    pub reverse: bool,
}

/// Exact `ANIMATIONS` table from `animation-gallery-panel/part_01.tsx:17-30`.
/// Index 0 is the GPUI "None" card and is intentionally inert.
pub const ANIMATION_DEFS: &[AnimationDef] = &[
    AnimationDef { key: "none", duration_ms: 0, stagger_ms: 0, loop_anim: false, reverse: false },
    AnimationDef { key: "slideUp", duration_ms: 250, stagger_ms: 40, loop_anim: false, reverse: false },
    AnimationDef { key: "slideDown", duration_ms: 250, stagger_ms: 40, loop_anim: false, reverse: true },
    AnimationDef { key: "slideLeft", duration_ms: 250, stagger_ms: 40, loop_anim: false, reverse: false },
    AnimationDef { key: "slideRight", duration_ms: 250, stagger_ms: 40, loop_anim: false, reverse: false },
    AnimationDef { key: "popUp", duration_ms: 250, stagger_ms: 35, loop_anim: false, reverse: false },
    AnimationDef { key: "popDown", duration_ms: 250, stagger_ms: 35, loop_anim: false, reverse: true },
    AnimationDef { key: "zoomIn", duration_ms: 220, stagger_ms: 35, loop_anim: false, reverse: false },
    AnimationDef { key: "zoomOut", duration_ms: 220, stagger_ms: 35, loop_anim: false, reverse: true },
    AnimationDef { key: "typewriter", duration_ms: 400, stagger_ms: 0, loop_anim: false, reverse: false },
    AnimationDef { key: "spin", duration_ms: 1000, stagger_ms: 0, loop_anim: true, reverse: false },
    AnimationDef { key: "flip", duration_ms: 1000, stagger_ms: 0, loop_anim: true, reverse: false },
    AnimationDef { key: "rotation", duration_ms: 300, stagger_ms: 50, loop_anim: false, reverse: false },
];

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

/// Caption-level detail patch (React `dispatchToAll` -> `updateDetails`).
pub fn detail_command(clip_id: &str, key: &str, value: Value) -> Option<EditorCommand> {
    details_command(clip_id, json!({ key: value }))
}

pub fn atomic_command(clip_id: &str, entries: &[(&str, Value)]) -> Option<EditorCommand> {
    if clip_id.is_empty() || entries.is_empty() {
        return None;
    }
    let mut map = serde_json::Map::new();
    for (key, value) in entries {
        map.insert((*key).to_string(), value.clone());
    }
    details_command(clip_id, Value::Object(map))
}

/// React `layout-section.tsx:36-52`: the truth is `details.wordBehavior`,
/// with lowercase `layoutMode` and mirrored `mode`. Existing behaviour keys
/// are preserved. `wordLayoutMode` does not exist in the React source.
pub fn mode_command(clip_id: &str, break_mode: bool, current: &Value) -> Option<EditorCommand> {
    let mut behavior: serde_json::Map<String, Value> = current
        .get("wordBehavior")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mode = if break_mode { "break" } else { "straight" };
    behavior.insert("layoutMode".to_string(), json!(mode));
    behavior.insert("mode".to_string(), json!(mode));
    detail_command(clip_id, "wordBehavior", Value::Object(behavior))
}

pub fn font_size_command(clip_id: &str, current: f64, delta: f64) -> Option<EditorCommand> {
    let size = ((text::sanitize(current) + delta).clamp(1.0, 1000.0).round()) as i64;
    detail_command(clip_id, "fontSize", json!(size))
}

/// `handleApply` from `animation-gallery-panel/part_02.tsx:70-87`.
pub fn animation_command(clip_id: &str, index: usize) -> Option<EditorCommand> {
    let definition = ANIMATION_DEFS.get(index)?;
    // React `part_02.tsx:109-113`: the None card clears all animations.
    if definition.key == "none" {
        return atomic_command(clip_id, &[("animations", json!({ "in": null, "out": null, "loop": null }))]);
    }
    let animations = if definition.loop_anim {
        json!({ "in": null, "out": null, "loop": { "name": definition.key } })
    } else {
        json!({
            "in": { "name": definition.key, "direction": if definition.reverse { "reverse" } else { "normal" } },
            "out": null,
            "loop": null,
        })
    };
    atomic_command(clip_id, &[
        ("animations", animations),
        ("perWordStaggerMs", json!(definition.stagger_ms)),
        ("animDurationMs", json!(definition.duration_ms)),
    ])
}

/// React `data/caption-templates.ts`: `colors.text` is the caption colour —
/// NOT the gallery card's accent colour. Values are keyed by template id.
pub fn text_color_for_preset(preset_id: &str) -> &'static str {
    match preset_id {
        "kalakar-glow" | "kalakar" | "deep-glow" | "kalakar-word" | "kalakar-shadow"
        | "double-trouble" | "tabahi" | "seedha-saadha" | "ziada" | "mota"
        | "clean-motion" | "clean-glow-style" | "kalakar-clean" | "search-bar"
        | "dull" | "bubble-style" | "editing-skool" | "mr-beast-style-1"
        | "highlighted-word" | "top-up" | "zero-gravity" | "iman-gadzhi"
        | "pixelated-word" | "liquid-glass" => "#FFFFFF",
        "hormozi-style" => "#97DE25",
        "devin-jatho" => "#A34EFF",
        "black-punch" | "ali-abdaal" => "#000000",
        "mr-beast-style-2" => "#FFD700",
        "delhi" => "#AAAAAA",
        _ => "#FFFFFF",
    }
}

/// React `applyCaptionTemplate` writes the typed template patch plus
/// `appliedTemplateId`. Full typography/word-override expansion comes from the
/// TS `caption-templates` dataset and is native-only/Deferred; the typed
/// identity and `colors.text` are owned here.
pub fn preset_command(clip_id: &str, preset_id: &str) -> Option<EditorCommand> {
    if clip_id.is_empty() || preset_id.is_empty() {
        return None;
    }
    atomic_command(clip_id, &[
        ("appliedTemplateId", json!(preset_id)),
        ("color", json!(text_color_for_preset(preset_id))),
    ])
}

/// Format glyph and effect toggle payloads reuse P04's exact builders.
pub fn format_command(clip_id: &str, target: text::FormatTarget, current: &Value) -> Option<EditorCommand> {
    text::format_command(clip_id, target, current)
}

pub fn effect_toggle_command(clip_id: &str, current: &Value, key: &str, enabled: bool) -> Option<EditorCommand> {
    text::effect_toggle_command(clip_id, current, key, enabled)
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_app::dispatch::Store;

    const CLIP: &str = "clip-video-interview-1";

    #[test]
    fn animation_table_matches_react_metadata_exactly() {
        // Every field of every row, not a sample: a mutation anywhere reddens.
        let expected: &[(&str, u32, u32, bool, bool)] = &[
            ("none", 0, 0, false, false),
            ("slideUp", 250, 40, false, false),
            ("slideDown", 250, 40, false, true),
            ("slideLeft", 250, 40, false, false),
            ("slideRight", 250, 40, false, false),
            ("popUp", 250, 35, false, false),
            ("popDown", 250, 35, false, true),
            ("zoomIn", 220, 35, false, false),
            ("zoomOut", 220, 35, false, true),
            ("typewriter", 400, 0, false, false),
            ("spin", 1000, 0, true, false),
            ("flip", 1000, 0, true, false),
            ("rotation", 300, 50, false, false),
        ];
        assert_eq!(ANIMATION_DEFS.len(), expected.len());
        for (definition, (key, duration, stagger, loop_anim, reverse)) in ANIMATION_DEFS.iter().zip(expected) {
            assert_eq!(definition.key, *key);
            assert_eq!(definition.duration_ms, *duration);
            assert_eq!(definition.stagger_ms, *stagger);
            assert_eq!(definition.loop_anim, *loop_anim);
            assert_eq!(definition.reverse, *reverse);
        }
        // The rendered card grid and the command table must share ordering.
        for (card, definition) in crate::ui::subtitle_animation_model::ANIMATION_CARDS.iter().zip(ANIMATION_DEFS) {
            assert_eq!(card.key, definition.key);
        }
    }

    #[test]
    fn animation_apply_writes_exact_react_payload() {
        let slide = serde_json::to_value(animation_command(CLIP, 2).unwrap()).unwrap();
        assert_eq!(slide["type"], json!("UPDATE_CLIP"));
        assert_eq!(slide["payload"]["details"]["animations"]["in"]["name"], json!("slideDown"));
        assert_eq!(slide["payload"]["details"]["animations"]["in"]["direction"], json!("reverse"));
        assert_eq!(slide["payload"]["details"]["perWordStaggerMs"], json!(40));
        assert_eq!(slide["payload"]["details"]["animDurationMs"], json!(250));
        let spin = serde_json::to_value(animation_command(CLIP, 10).unwrap()).unwrap();
        assert_eq!(spin["payload"]["details"]["animations"]["loop"]["name"], json!("spin"));
        assert_eq!(spin["payload"]["details"]["animations"]["in"], Value::Null);
        let clear = serde_json::to_value(animation_command(CLIP, 0).unwrap()).unwrap();
        assert_eq!(clear["payload"]["details"]["animations"]["in"], Value::Null);
        assert_eq!(clear["payload"]["details"]["animations"]["loop"], Value::Null);
        assert!(animation_command(CLIP, 99).is_none());
    }

    #[test]
    fn mode_writes_react_word_behavior_not_a_native_only_key() {
        let current = json!({ "wordBehavior": { "breakMode": "centre", "isolatePower": true } });
        let mode = serde_json::to_value(mode_command(CLIP, true, &current).unwrap()).unwrap();
        let behavior = &mode["payload"]["details"]["wordBehavior"];
        assert_eq!(behavior["layoutMode"], json!("break"));
        assert_eq!(behavior["mode"], json!("break"));
        assert_eq!(behavior["breakMode"], json!("centre")); // preserved
        assert_eq!(behavior["isolatePower"], json!(true)); // preserved
        assert!(mode["payload"]["details"].get("wordLayoutMode").is_none());
        let straight = serde_json::to_value(mode_command(CLIP, false, &current).unwrap()).unwrap();
        assert_eq!(straight["payload"]["details"]["wordBehavior"]["mode"], json!("straight"));
        let size = serde_json::to_value(font_size_command(CLIP, 48.0, -1.0).unwrap()).unwrap();
        assert_eq!(size["payload"]["details"]["fontSize"], json!(47));
        let size = serde_json::to_value(font_size_command(CLIP, 1.0, -1.0).unwrap()).unwrap();
        assert_eq!(size["payload"]["details"]["fontSize"], json!(1));
    }

    #[test]
    fn preset_apply_uses_react_colors_text_not_card_accent() {
        let cmd = preset_command(CLIP, "kalakar-glow").unwrap();
        let wire = serde_json::to_value(cmd).unwrap();
        assert_eq!(wire["payload"]["details"]["appliedTemplateId"], json!("kalakar-glow"));
        assert_eq!(wire["payload"]["details"]["color"], json!("#FFFFFF"));
        assert_eq!(text_color_for_preset("deep-glow"), "#FFFFFF");
        assert_eq!(text_color_for_preset("devin-jatho"), "#A34EFF");
        assert_eq!(text_color_for_preset("black-punch"), "#000000");
        assert_eq!(text_color_for_preset("ali-abdaal"), "#000000");
        assert_eq!(text_color_for_preset("mr-beast-style-2"), "#FFD700");
        assert_eq!(text_color_for_preset("delhi"), "#AAAAAA");
        assert!(preset_command("", "kalakar").is_none());
        assert!(preset_command(CLIP, "").is_none());
        assert!(detail_command("", "text", json!("x")).is_none());
    }

    #[test]
    fn typed_patch_mutates_the_authoritative_store() {
        let mut store = Store::new("P05 Contract");
        store.project = octavius_core::fixtures::create_test_project("P05 Contract");
        let before = store.revision();
        assert!(store.dispatch(animation_command(CLIP, 1).unwrap()));
        assert!(store.revision() > before);
        let details = &store.project.clips[CLIP].details;
        assert_eq!(details["animations"]["in"]["name"], json!("slideUp"));
        assert_eq!(details["animDurationMs"], json!(250));
    }
}
