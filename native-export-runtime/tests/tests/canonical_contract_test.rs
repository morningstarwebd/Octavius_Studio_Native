//! F3 canonical contract regression test.
//!
//! Locks in the container-contract decision documented in
//! `specs/canonical-text-schema/CONTRACT.md`:
//!
//!   1. A bare legacy `backgroundColor` is CONTAINER state: it surfaces on
//!      `canonicalTypography` only â€” word entries stay null (no per-word
//!      propagation just because the schema has the field).
//!   2. Caption box keys (`boxBackgroundEnabled` + `boxColor`) are WORD-scoped:
//!      they surface on `canonicalWords[*]` and NOT on `canonicalTypography`.
//!   3. Glyph paint (`effects.stroke`) is materialized identically on the
//!      typography level AND every word â€” rendering is per-glyph, consumers
//!      must not re-derive inheritance.
//!   4. `boxShadow2` requires an explicit `enabled: true` (preview switch);
//!      without it no shadow may appear anywhere.

mod common;

use common::canonical::{build_rust_canonical_from_fixture, deep_eq};
use serde_json::json;

fn base_details() -> serde_json::Value {
    json!({
        "text": "Hello World",
        "fontFamily": "Inter",
        "fontSize": 40,
        "fontWeight": 700,
        "color": "#FFFFFF",
        "textAlign": "center",
        "words": [
            { "word": "Hello", "start": 0.0, "end": 5000.0 },
            { "word": "World", "start": 0.0, "end": 5000.0 }
        ]
    })
}

fn fixture_for(details: serde_json::Value) -> serde_json::Value {
    json!({
        "name": "contract-probe",
        "layer": "typography",
        "fps": 30,
        "canvasWidth": 640,
        "canvasHeight": 360,
        "samples": [0],
        "timeMs": 1000,
        "clip": {
            "id": "probe",
            "clip_type": "caption",
            "display": { "from": 0.0, "to": 5000.0 },
            "trim": { "from": 0.0, "to": 5000.0 },
            "details": details
        }
    })
}

fn canonical_for(details: serde_json::Value) -> serde_json::Value {
    let frame = build_rust_canonical_from_fixture(&fixture_for(details))
        .expect("canonical frame must evaluate");
    serde_json::to_value(&frame).expect("serialize")
}

fn assert_field(root: &serde_json::Value, path: &str, expected: serde_json::Value) {
    // Walk segments like canonicalWords / [0] / backgroundColor.
    let mut actual = root.clone();
    let mut buffer = String::new();
    let mut flush = |buf: &mut String, cur: &serde_json::Value| -> serde_json::Value {
        if buf.is_empty() {
            return cur.clone();
        }
        let seg = std::mem::take(buf);
        let next = cur
            .get(&seg)
            .unwrap_or_else(|| panic!("missing {seg} while resolving {path}"));
        next.clone()
    };
    for ch in path.chars() {
        match ch {
            '$' | '.' => {
                actual = flush(&mut buffer, &actual);
            }
            '[' => {
                actual = flush(&mut buffer, &actual);
            }
            ']' => {
                let idx: usize = buffer
                    .trim()
                    .parse()
                    .unwrap_or_else(|_| panic!("bad index in {path}"));
                buffer.clear();
                let arr = actual
                    .as_array()
                    .unwrap_or_else(|| panic!("not an array at {path}"));
                actual = arr
                    .get(idx)
                    .unwrap_or_else(|| panic!("index {idx} out of range at {path}"))
                    .clone();
            }
            _ => buffer.push(ch),
        }
    }
    actual = flush(&mut buffer, &actual);
    let mut diffs = Vec::new();
    deep_eq(&expected, &actual, path, &mut diffs);
    assert!(
        diffs.is_empty(),
        "{path}: expected {:?}, got {:?}",
        expected,
        diffs
    );
}

#[test]
fn contract_legacy_background_is_container_only() {
    let details = {
        let mut d = base_details();
        d["backgroundColor"] = json!("#1e1e2e");
        d
    };
    let c = canonical_for(details);
    // Typography level carries it...
    assert_field(
        &c,
        "$.canonicalTypography.backgroundColor",
        json!("#1e1e2e"),
    );
    // ...but words stay null: no implicit per-word propagation.
    assert_field(
        &c,
        "$.canonicalWords[0].backgroundColor",
        serde_json::Value::Null,
    );
    assert_field(
        &c,
        "$.canonicalWords[1].backgroundColor",
        serde_json::Value::Null,
    );
}

#[test]
fn contract_box_keys_are_word_scoped() {
    let details = {
        let mut d = base_details();
        d["boxBackgroundEnabled"] = json!(true);
        d["boxColor"] = json!("#1e1e2e");
        d["boxOpacity"] = json!(0.85);
        d["boxRadius"] = json!(8);
        d["boxPaddingX"] = json!(10);
        d
    };
    let c = canonical_for(details);
    // Box-scoped solid color must NOT surface at typography level...
    assert_field(
        &c,
        "$.canonicalTypography.backgroundColor",
        serde_json::Value::Null,
    );
    // ...it lives on each word.
    assert_field(&c, "$.canonicalWords[0].backgroundColor", json!("#1e1e2e"));
    assert_field(&c, "$.canonicalWords[0].backgroundOpacity", json!(0.85));
    assert_field(&c, "$.canonicalWords[1].backgroundColor", json!("#1e1e2e"));
}

#[test]
fn contract_glyph_paint_materializes_on_every_word() {
    let details = {
        let mut d = base_details();
        d["effects"] = json!({
            "stroke": {
                "enabled": true,
                "layers": [{ "width": 3.0, "color": "#000000", "opacity": 1.0 }]
            }
        });
        d
    };
    let c = canonical_for(details);
    let expected_stroke = json!({ "width": 3.0, "color": { "r": 0, "g": 0, "b": 0, "a": 255 } });
    assert_field(&c, "$.canonicalTypography.stroke", expected_stroke.clone());
    assert_field(&c, "$.canonicalWords[0].stroke", expected_stroke.clone());
    assert_field(&c, "$.canonicalWords[1].stroke", expected_stroke);
}

#[test]
fn contract_box_shadow_requires_explicit_enabled() {
    // boxShadow2 WITHOUT enabled -> preview switch is off -> no shadow anywhere.
    let off = {
        let mut d = base_details();
        d["boxShadow2"] = json!({ "x": 3, "y": 4, "blur": 6, "color": "#000000" });
        d
    };
    let c = canonical_for(off);
    assert_field(
        &c,
        "$.canonicalTypography.boxShadow",
        serde_json::Value::Null,
    );
    assert_field(&c, "$.canonicalWords[0].shadow", serde_json::Value::Null);

    // boxShadow2 WITH enabled:true -> word-level shadow materializes.
    let on = {
        let mut d = base_details();
        d["boxShadow2"] = json!({ "enabled": true, "x": 3, "y": 4, "blur": 6, "color": "#000000" });
        d
    };
    let c = canonical_for(on);
    let expected_shadow = json!({
        "x": 3.0, "y": 4.0, "blur": 6.0,
        "color": { "r": 0, "g": 0, "b": 0, "a": 255 }
    });
    assert_field(&c, "$.canonicalWords[0].shadow", expected_shadow.clone());
    assert_field(&c, "$.canonicalWords[1].shadow", expected_shadow);
}
