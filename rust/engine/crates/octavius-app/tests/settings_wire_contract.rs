use octavius_app::changed_slices::changed_slices;
use octavius_core::commands::set_sequence_settings;

#[test]
fn sequence_settings_is_a_render_relevant_change() {
    let changed = changed_slices(&set_sequence_settings(1920, 1080, 24_000, 1_001, 1, 1));
    assert!(changed.iter().any(|slice| slice == "sequences"));
    assert!(changed.iter().any(|slice| slice == "ui"));
    // The desktop dispatch gate rebuilds the preview snapshot for these slices.
    const RENDER_SLICES: &[&str] = &["clips", "tracks", "sequences", "transitions", "effects",
        "keyframesByClip", "fonts", "mediaAssets", "background", "globalGrading", "project"];
    assert!(changed.iter().any(|slice| RENDER_SLICES.contains(&slice.as_str())));
}

#[test]
fn wire_payload_uses_camel_case_fields() {
    let value = serde_json::to_value(set_sequence_settings(1080, 1920, 30_000, 1_001, 1, 1)).unwrap();
    assert_eq!(value["type"], "SET_SEQUENCE_SETTINGS");
    assert_eq!(value["payload"]["fpsNum"], 30_000);
    assert_eq!(value["payload"]["fpsDen"], 1_001);
    assert_eq!(value["payload"]["parNum"], 1);
    assert_eq!(value["payload"]["parDen"], 1);
}
