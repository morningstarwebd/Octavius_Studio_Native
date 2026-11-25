use super::*;
use octavius_app::dispatch::Store;

const CLIP: &str = "clip-text-1";

#[test]
fn numeric_values_are_sanitized_like_react() {
    assert_eq!(sanitize(f64::NAN), 0.0);
    assert_eq!(sanitize(f64::INFINITY), 0.0);
    assert_eq!(sanitize(-42.5), -42.5);
    let cmd = edit_command(CLIP, "fontSize", json!(48)).unwrap();
    let wire = serde_json::to_value(cmd).unwrap();
    assert_eq!(wire["type"], json!("UPDATE_CLIP"));
    assert_eq!(wire["payload"]["details"]["fontSize"], json!(48));
    assert!(edit_command("", "text", json!("x")).is_none());
}

#[test]
fn font_size_clamps_and_rounds() {
    let wire = serde_json::to_value(font_size_command(CLIP, 120.0, -1.0).unwrap()).unwrap();
    assert_eq!(wire["payload"]["details"]["fontSize"], json!(119));
    let wire = serde_json::to_value(font_size_command(CLIP, 1.0, -1.0).unwrap()).unwrap();
    assert_eq!(wire["payload"]["details"]["fontSize"], json!(1));
    let wire = serde_json::to_value(font_size_command(CLIP, 1000.0, 1.0).unwrap()).unwrap();
    assert_eq!(wire["payload"]["details"]["fontSize"], json!(1000));
}

#[test]
fn typography_presets_carry_exact_react_keys() {
    for (preset, color, weight, transform) in [
        (Preset::Title, "#ffffff", "700", "uppercase"),
        (Preset::Heading, "#ffffff", "700", "none"),
        (Preset::Subtitle, "#aaaaaa", "500", "none"),
        (Preset::Body, "#ffffff", "400", "none"),
        (Preset::Impact, "#ffffff", "900", "uppercase"),
    ] {
        let cmd = preset_command(CLIP, preset, &json!({})).unwrap();
        let wire = serde_json::to_value(cmd).unwrap();
        assert_eq!(wire["payload"]["details"]["color"], json!(color));
        assert_eq!(wire["payload"]["details"]["fontWeight"], json!(weight));
        assert_eq!(wire["payload"]["details"]["textTransform"], json!(transform));
        assert_eq!(wire["payload"]["details"].as_object().unwrap().len(), 3);
    }
    let cmd = preset_command(CLIP, Preset::Elegant, &json!({})).unwrap();
    let wire = serde_json::to_value(cmd).unwrap();
    assert_eq!(wire["payload"]["details"]["fontStyle"], json!("normal"));
    assert_eq!(wire["payload"]["details"].as_object().unwrap().len(), 4);
}

#[test]
fn effects_presets_merge_without_dropping_other_groups() {
    let current = json!({ "effects": {
        "outline": { "enabled": true, "layers": [{ "color": "#123456" }] },
        "bevel": { "enabled": true, "layers": [] }
    } });
    let cmd = preset_command(CLIP, Preset::GlowBorder, &current).unwrap();
    let wire = serde_json::to_value(cmd).unwrap();
    // React's mergeEffects overwrites listed groups but keeps unlisted ones.
    assert_eq!(wire["payload"]["details"]["effects"]["bevel"]["enabled"], json!(true));
    assert_eq!(wire["payload"]["details"]["effects"]["outline"]["enabled"], json!(false));
    assert_eq!(wire["payload"]["details"]["effects"]["stroke"]["layers"][0]["color"], json!("#00ffff"));
    let cmd = effect_toggle_command(CLIP, &current, "shadow", true).unwrap();
    let wire = serde_json::to_value(cmd).unwrap();
    assert_eq!(wire["payload"]["details"]["effects"]["shadow"]["enabled"], json!(true));
    assert_eq!(wire["payload"]["details"]["effects"]["outline"]["enabled"], json!(true));
}

#[test]
fn format_toggles_match_react_defaults_and_values() {
    let empty = json!({});
    let bold = serde_json::to_value(format_command(CLIP, FormatTarget::Bold, &empty).unwrap()).unwrap();
    assert_eq!(bold["payload"]["details"]["fontWeight"], json!("700"));
    let bold_on = serde_json::to_value(format_command(CLIP, FormatTarget::Bold, &json!({ "fontWeight": "bold" })).unwrap()).unwrap();
    assert_eq!(bold_on["payload"]["details"]["fontWeight"], json!("400"));
    let under = serde_json::to_value(format_command(CLIP, FormatTarget::Underline, &json!({ "textDecoration": "line-through" })).unwrap()).unwrap();
    assert_eq!(under["payload"]["details"]["textDecoration"], json!("line-through underline"));
    let align = serde_json::to_value(format_command(CLIP, FormatTarget::Align(2), &empty).unwrap()).unwrap();
    assert_eq!(align["payload"]["details"]["textAlign"], json!("right"));
    let case = serde_json::to_value(format_command(CLIP, FormatTarget::Case(3), &empty).unwrap()).unwrap();
    assert_eq!(case["payload"]["details"]["textTransform"], json!("capitalize"));
}

#[test]
fn text_edit_writes_three_patches() {
    let commands = text_commands(CLIP, "Hello\nworld");
    assert_eq!(commands.len(), 3);
    let wire = serde_json::to_value(&commands[0]).unwrap();
    assert_eq!(wire["payload"]["details"]["text"], json!("Hello\nworld"));
    let words = serde_json::to_value(&commands[1]).unwrap();
    assert_eq!(words["payload"]["details"]["words"][0]["word"], json!("Hello"));
    let breaks = serde_json::to_value(&commands[2]).unwrap();
    assert_eq!(breaks["payload"]["details"]["lineBreaks"][0], json!(5));
}

#[test]
fn effect_toggle_preserves_layers_and_creates_defaults() {
    let current = json!({ "effects": { "shadow": {
        "enabled": true,
        "layers": [{ "x": 9, "y": 9, "blur": 12, "color": "#111111", "opacity": 0.5, "enabled": true }]
    } } });
    let off = effect_toggle_command(CLIP, &current, "shadow", false).unwrap();
    let wire = serde_json::to_value(off).unwrap();
    assert_eq!(wire["payload"]["details"]["effects"]["shadow"]["enabled"], json!(false));
    assert_eq!(wire["payload"]["details"]["effects"]["shadow"]["layers"][0]["blur"], json!(12));
    assert_eq!(wire["payload"]["details"]["effects"]["shadow"]["layers"][0]["color"], json!("#111111"));
    let on = effect_toggle_command(CLIP, &json!({}), "glow", true).unwrap();
    let wire = serde_json::to_value(on).unwrap();
    assert_eq!(wire["payload"]["details"]["effects"]["glow"]["layers"][0]["blur"], json!(18));
    assert_eq!(wire["payload"]["details"]["effects"]["glow"]["layers"][0]["color"], json!("#FFFFFF"));
    assert!(effect_toggle_command("", &current, "shadow", true).is_none());
    assert!(effect_toggle_command(CLIP, &current, "", true).is_none());
}

#[test]
fn decorative_presets_carry_exact_react_keys() {
    let cmd = preset_command(CLIP, Preset::YellowHighlight, &json!({})).unwrap();
    let wire = serde_json::to_value(cmd).unwrap();
    let details = wire["payload"]["details"].as_object().unwrap();
    assert_eq!(details.len(), 10);
    assert_eq!(details["boxColor"], json!("#ffde00"));
    assert_eq!(details["boxOpacity"], json!(1));
    assert_eq!(details["boxRadius"], json!(8));
    assert_eq!(details["boxRadiusLinked"], json!(true));
    assert_eq!(details["backgroundColor"], json!("transparent"));
    let cmd = preset_command(CLIP, Preset::RedBorder, &json!({})).unwrap();
    let wire = serde_json::to_value(cmd).unwrap();
    assert_eq!(wire["payload"]["details"].as_object().unwrap().len(), 2);
    assert_eq!(wire["payload"]["details"]["effects"]["stroke"]["layers"][0]["width"], json!(4));
    assert!(atomic_command(CLIP, &[]).is_none());
}

#[test]
fn typed_patch_mutates_the_authoritative_store() {
    let mut store = Store::new("P04 Contract");
    store.project = octavius_core::fixtures::create_test_project("P04 Contract");
    let before = store.revision();
    let clip_id = "clip-video-interview-1";
    let command = preset_command(clip_id, Preset::Subtitle, &json!({})).unwrap();
    assert!(store.dispatch(command));
    assert!(store.revision() > before);
    let details = &store.project.clips[clip_id].details;
    assert_eq!(details["color"], json!("#aaaaaa"));
    assert_eq!(details["fontWeight"], json!("500"));
}
