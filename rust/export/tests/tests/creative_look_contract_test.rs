//! Guards the boundary between the TypeScript option authority, the generated
//! Rust registry and the native selector mapping. A numeric selector is an
//! implementation detail; the semantic string is the identity.

use serde_json::Value;

const REGISTRY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../engine/crates/octavius-core/src/lumetri_registry.rs"
);

#[test]
fn generated_look_authority_matches_native_selector_mapping() {
    let rs = std::fs::read_to_string(REGISTRY).expect("generated registry must exist");
    const MARKER: &str = "LUMETRI_CREATIVE_LOOK_OPTIONS_JSON: &str = r##\"";
    let start = rs
        .find(MARKER)
        .expect("registry must contain the creative look JSON")
        + MARKER.len();
    let end = start
        + rs[start..]
            .find("\"##")
            .expect("generated JSON must terminate");
    let options: Vec<Value> = serde_json::from_str(&rs[start..end]).expect("valid option JSON");

    let expected: [(&str, u8, &str); 11] = [
        ("none", 0, "none"),
        ("cinematic", 1, ""),
        ("vintage", 2, ""),
        ("bw", 0, "monochrome"),
        ("vibrant", 3, ""),
        ("muted", 4, ""),
        ("film", 0, "warm_film"),
        ("warm", 0, "golden_hour"),
        ("cool", 0, "cool_blue"),
        ("high-contrast", 5, ""),
        ("faded", 0, "faded_matte"),
    ];
    assert_eq!(options.len(), expected.len());
    for (option, (id, code, donor)) in options.iter().zip(expected) {
        assert_eq!(option["value"].as_str(), Some(id), "semantic id must be stable");
        assert!(
            option["value"].as_str().is_some(),
            "option identity must never be numeric"
        );
        assert_eq!(
            option["donor"].as_str().unwrap_or(""),
            donor,
            "donor provenance must match the reviewed mapping"
        );
        assert_eq!(
            ner_color::look::code(id),
            code,
            "native selector must match the canonical authority"
        );
    }

    // Only the five approved looks may select a native transform; everything
    // else must fail closed even if a stale numeric index leaks in.
    for code in 6..=255u8 {
        let out = ner_color::look::apply_code(code, 100.0, [0.2, 0.4, 0.6]);
        assert_eq!(out, [0.2, 0.4, 0.6], "unknown selector must be identity");
    }
}
