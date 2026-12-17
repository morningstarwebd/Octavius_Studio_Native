//! N7 transitions registry API.
//!
//! TS sources (frozen, behavioral spec):
//! - `data/video-transitions.ts` — `VIDEO_TRANSITIONS` (67 entries: 31
//!   direct definitions + 36 factory-built FI/VR entries, order kept),
//!   shared `durationControl`/`directionControl`/`easingControl`/
//!   `softnessFactor`, `DISABLED_TRANSITION_KINDS` (15 kinds),
//!   `isTransitionDisabled(kind)`, `getTransitionDef(kind)` with canonical
//!   aliases (`cross-dissolve`→`fade`, `iris-round`→`circle`),
//!   `defaultDuration` in SECONDS.
//! - `data/transitions.ts` — legacy 15-entry thumbnail list (kind +
//!   direction variants for the old picker); NOT an evaluation registry and
//!   not transcribed (the live picker/registry is `VIDEO_TRANSITIONS`; the
//!   "104 kinds" prose in `ai/tools/transition-tools.ts` is stale — the code
//!   enumerates `VIDEO_TRANSITIONS.filter(!disabled)` = 52 enabled).
//! - `engine/commands.ts` — `applyTransition(out, inc, kind, durationMs,
//!   params = {}, options?)`, `removeTransition(id)`,
//!   `updateTransition(id, changes)` (reducer side closed in N3.6).
//! - `ai/tools/transition-tools.ts` — apply default
//!   `Math.round((def.defaultDuration ?? 0.5) * 1000)` ms; unknown/disabled
//!   kinds rejected at the tool layer (reducer still applies).
//!
//! Generated data: [`crate::transitions_registry`] (exact transcription via
//! `tools/migration/extract-transition-inventory.cjs`).

use std::collections::HashMap;

/// Mirror of TS `TransitionControlType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionControlType {
    Range,
    Color,
    Select,
    Toggle,
}

/// Mirror of a TS transition control `default`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransitionDefault {
    Num(f64),
    Str(&'static str),
    Bool(bool),
    None,
}

/// Mirror of TS `TransitionControl` (data side only).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransitionControl {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: TransitionControlType,
    pub default: TransitionDefault,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub unit: Option<&'static str>,
    pub options: &'static [(&'static str, &'static str)],
}

/// Mirror of TS `VideoTransitionDef` (data side only).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoTransitionDef {
    pub id: &'static str,
    pub kind: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    /// TS registry unit is SECONDS; the engine stores `durationMs`.
    pub default_duration_s: Option<f64>,
    pub has_direction: bool,
    pub disabled: bool,
    pub controls: &'static [TransitionControl],
}

/// Mirror of TS `getTransitionDef(kind)` INCLUDING the canonical aliases:
/// the editor stores `fade` for cross-dissolve and `circle` for iris-round.
/// Donor (FilmCraft) legacy ids resolve to their pixel-identical base arms
/// (`filmcraft-main/crates/render/src/transitions/legacy.rs`); `split_legacy`
/// is excluded on purpose (donor `split` differs from host center-split and
/// is adopted as its own kind).
pub fn transition_by_kind(kind: &str) -> Option<&'static VideoTransitionDef> {
    let canonical = match kind {
        "cross-dissolve" | "ocx-cross-dissolve" => "fade",
        "iris-round" => "circle",
        "cross_dissolve_legacy"
        | "ocx-tr-cross-dissolve-legacy"
        | "morph_cut"
        | "ocx-tr-morph-cut" => "fade",
        "additive_dissolve_legacy" | "ocx-tr-additive-dissolve-legacy" => "ocx-additive-dissolve",
        "film_dissolve_legacy" | "ocx-tr-film-dissolve-legacy" => "ocx-film-dissolve",
        "dip_to_black_legacy" | "ocx-tr-dip-to-black-legacy" => "ocx-dip-to-black",
        "dip_to_white_legacy" | "ocx-tr-dip-to-white-legacy" => "ocx-dip-to-white",
        "clock_wipe_legacy" | "ocx-tr-clock-wipe-legacy" => "clockWipe",
        "radial_wipe_legacy" | "ocx-tr-radial-wipe-legacy" => "ocx-radial-wipe",
        "push_legacy" | "ocx-tr-push-legacy" => "ocx-push",
        "whip_legacy" | "ocx-tr-whip-legacy" => "ocx-whip",
        "slide_legacy" | "ocx-tr-slide-legacy" => "slide",
        "cross_zoom_legacy" | "ocx-tr-cross-zoom-legacy" => "ocx-cross-zoom",
        other => other,
    };
    let mut all = crate::transitions_registry::VIDEO_TRANSITIONS
        .iter()
        .chain(crate::transitions_registry::ADOPTED_VIDEO_TRANSITIONS.iter());
    if let Some(found) = all.clone().find(|d| d.kind == canonical).copied() {
        return Some(found);
    }
    if !canonical.starts_with("ocx-") {
        return all
            .find(|d| d.kind.strip_prefix("ocx-") == Some(canonical))
            .copied();
    }
    None
}

/// Lookup by registry `id` (no aliasing — ids are already canonical).
pub fn transition_by_id(id: &str) -> Option<&'static VideoTransitionDef> {
    crate::transitions_registry::VIDEO_TRANSITIONS
        .iter()
        .chain(crate::transitions_registry::ADOPTED_VIDEO_TRANSITIONS.iter())
        .find(|d| d.id == id)
        .copied()
}

/// Mirror of TS `isTransitionDisabled(kind)`: kind-level set only.
/// Unknown kinds are NOT disabled (TS `Set.has` parity).
pub fn is_transition_disabled(kind: &str) -> bool {
    transition_by_kind(kind)
        .map(|d| d.disabled)
        .unwrap_or(false)
}

/// Typed apply-time defaults: `defaultTransitionParams(def)` in TS.
///
/// The bag is `HashMap<String, serde_json::Value>` so a colour control
/// keeps its hex string and a toggle its boolean — the previous
/// `Num(_) | _ => 0.0` coercion silently turned every non-numeric control
/// into 0 at apply time, which is what made colour/toggle transition
/// controls uneditable in the native store.
pub fn default_transition_params(kind: &str) -> HashMap<String, serde_json::Value> {
    use serde_json::Value;
    let mut out = HashMap::new();
    if let Some(def) = transition_by_kind(kind) {
        for c in def.controls {
            // A structural key is not a uniform — it must not be in the bag.
            if is_structural_transition_key(c.key) {
                continue;
            }
            let v = match c.default {
                TransitionDefault::Num(n) => Value::from(n),
                TransitionDefault::Str(s) => Value::from(s),
                TransitionDefault::Bool(b) => Value::from(b),
                TransitionDefault::None => continue,
            };
            out.insert(c.key.to_string(), v);
        }
    }
    out
}

/// Control keys that live ON the transition, not in its shader uniforms.
///
/// `duration`, `easing`, `alignment` and `reverse` are STRUCTURAL: they
/// describe the transition's own timing and shape. `placement` decides WHICH
/// interval the transition occupies. None of them is a shader input.
///
/// The retired encoder emitted them anyway — `duration` is a Range control on
/// every one of the 67 definitions and `easing` a Select on most — so a
/// shader that happened to declare a `duration` uniform picked up a value it
/// never asked for, and the uniform bag carried fields the renderer does not
/// read.
pub const STRUCTURAL_TRANSITION_KEYS: &[&str] =
    &["duration", "easing", "alignment", "reverse", "placement"];

/// Is `key` a structural (non-uniform) transition control?
pub fn is_structural_transition_key(key: &str) -> bool {
    STRUCTURAL_TRANSITION_KEYS.contains(&key)
}

/// The canonical softness band scale.
///
/// The panel controls softness in PERCENT (0..100); the render backends
/// consume a BAND — the smoothstep half-width around the progress edge, in
/// normalised progress space:
///
/// ```text
/// s_band = clamp(s_ui, 0, 100) / 100 × 0.15
/// ```
///
/// The conversion happens ONCE, here, at the boundary. A backend consumes the
/// band directly and must not divide by 100 again.
///
/// This mirrors `ner_evaluation::transition_eval::softness_band`; the two are
/// pinned together by the parity test in this module's test block (the
/// production dependency direction forbids a real edge).
pub const SOFTNESS_BAND_SCALE: f64 = 0.15;

/// The canonical softness band for a UI softness value (percent).
#[inline]
pub fn softness_band(softness_ui: f64) -> f64 {
    if !softness_ui.is_finite() {
        return 0.0;
    }
    (softness_ui.clamp(0.0, 100.0) / 100.0) * SOFTNESS_BAND_SCALE
}

/// Encode a typed transition-param bag into shader uniforms — the Rust
/// counterpart of `transitions/params.ts::encodeTransitionParams` and the
/// single sanctioned crossing into `HashMap<String, f64>`.
///
///   range  → number verbatim, EXCEPT `softness`, which is converted to the
///            canonical softness BAND
///   select → option INDEX (numeric values are already an index)
///   toggle → 1.0 / 0.0
///   color  → `<key>R` / `<key>G` / `<key>B` in 0..1
///
/// Structural keys (`duration`, `easing`, `alignment`, `reverse`,
/// `placement`) are NEVER emitted: they are not shader inputs.
///
/// Non-numeric values are dropped rather than emitted, so no string can
/// ever reach a numeric consumer (the WebGL/CPU preview paths both treat
/// the bag as uniforms). Keys not declared by the def pass through when
/// already numeric.
pub fn encode_transition_params(
    kind: &str,
    params: &HashMap<String, serde_json::Value>,
) -> HashMap<String, f64> {
    let def = transition_by_kind(kind);
    let mut out = HashMap::new();
    for (key, value) in params {
        // A structural key is not a shader input, whatever the value is.
        if is_structural_transition_key(key) {
            continue;
        }
        let ctrl = def.and_then(|d| d.controls.iter().find(|c| c.key == key));
        if let Some(c) = ctrl {
            match c.kind {
                TransitionControlType::Range => {
                    if let Some(n) = value.as_f64() {
                        if n.is_finite() {
                            if key == "softness" {
                                out.insert(key.clone(), softness_band(n));
                            } else {
                                out.insert(key.clone(), n);
                            }
                        }
                    }
                }
                TransitionControlType::Select => {
                    if let Some(n) = value.as_f64() {
                        if n.is_finite() {
                            out.insert(key.clone(), n);
                        }
                    } else if let Some(s) = value.as_str() {
                        let idx = c.options.iter().position(|(_, v)| *v == s);
                        let fallback = c.options.iter().position(|(_, v)| {
                            *v == match c.default {
                                TransitionDefault::Str(d) => d,
                                _ => "",
                            }
                        });
                        let i = idx.or(fallback).unwrap_or(0);
                        out.insert(key.clone(), i as f64);
                    }
                }
                TransitionControlType::Toggle => {
                    out.insert(
                        key.clone(),
                        if value.as_bool().unwrap_or(false) {
                            1.0
                        } else {
                            0.0
                        },
                    );
                }
                TransitionControlType::Color => {
                    let hex =
                        value
                            .as_str()
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| match c.default {
                                TransitionDefault::Str(s) => s.to_string(),
                                _ => "#000000".to_string(),
                            });
                    let (r, g, b) = parse_hex_rgb(&hex);
                    // Canonical colour convention: 0..1 channels, matching the
                    // GLSL uniforms (`u_dipColor_r` and friends) and the WGSL
                    // dip colour. The retired 0..255 convention did not match
                    // the only consumer, so a non-white dip colour was
                    // clamped to white.
                    out.insert(format!("{key}R"), r / 255.0);
                    out.insert(format!("{key}G"), g / 255.0);
                    out.insert(format!("{key}B"), b / 255.0);
                }
            }
            continue;
        }
        // Unknown key: legacy uniform name — pass through only when numeric.
        if let Some(n) = value.as_f64() {
            if n.is_finite() {
                out.insert(key.clone(), n);
            }
        }
    }
    out
}

/// `#rgb` / `#rrggbb` → 0..255 channels; anything else → black.
fn parse_hex_rgb(hex: &str) -> (f64, f64, f64) {
    let ch = |s: &str| u8::from_str_radix(s, 16).map(f64::from).unwrap_or(0.0);
    let h = hex.trim().trim_start_matches('#');
    match h.len() {
        3 => (
            ch(&h[0..1].repeat(2)),
            ch(&h[1..2].repeat(2)),
            ch(&h[2..3].repeat(2)),
        ),
        6 => (ch(&h[0..2]), ch(&h[2..4]), ch(&h[4..6])),
        _ => (0.0, 0.0, 0.0),
    }
}

/// Apply-time default: `Math.round((def.defaultDuration ?? 0.5) * 1000)`
/// (transition-tools execute path). Unknown kinds fall back to 0.5s like TS.
pub fn default_duration_ms(kind: &str) -> f64 {
    transition_by_kind(kind)
        .and_then(|d| d.default_duration_s)
        .unwrap_or(0.5)
        .mul_add(1000.0, 0.0)
        .round()
}

/// Enabled registry entries in source order (what `list_transitions`
/// enumerates: `VIDEO_TRANSITIONS.filter(!disabled)`).
pub fn enabled_transitions() -> Vec<&'static VideoTransitionDef> {
    crate::transitions_registry::VIDEO_TRANSITIONS
        .iter()
        .filter(|d| !d.disabled)
        .copied()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The canonical softness band table.
    ///
    /// `s_band = clamp(s_ui, 0, 100) / 100 × 0.15`.
    ///
    /// The same table is pinned on the TypeScript side
    /// (`apps/editor-ui/tests/transition-params.test.ts`) and in the native
    /// renderer (`ner_evaluation::transition_eval::softness_band`). The
    /// production dependency direction forbids a real edge between this
    /// crate and `ner-evaluation`, so the three are locked together by
    /// these tests instead.
    #[test]
    fn softness_band_follows_the_canonical_table() {
        let table = [(0.0, 0.0), (1.0, 0.0015), (50.0, 0.075), (100.0, 0.15)];
        for (ui, band) in table {
            assert!(
                (softness_band(ui) - band).abs() < 1e-12,
                "softness {ui} % must encode to the band {band}, got {}",
                softness_band(ui)
            );
        }
        // Out-of-range clamps; a non-finite value is zero.
        assert_eq!(softness_band(-10.0), 0.0);
        assert_eq!(softness_band(250.0), 0.15);
        assert_eq!(softness_band(f64::NAN), 0.0);
    }

    #[test]
    fn the_encoder_emits_the_softness_band_not_the_percent() {
        let mut params = HashMap::new();
        params.insert("softness".to_string(), serde_json::json!(50.0));
        let out = encode_transition_params("wipe", &params);
        assert_eq!(
            out.get("softness").copied(),
            Some(0.075),
            "the encoder must convert the percent to the band ONCE"
        );
    }

    #[test]
    fn structural_keys_never_become_uniforms() {
        // `duration` is a Range control on every definition and `easing` a
        // Select on most, so without this filter they leaked into the
        // uniform bag.
        let mut params = HashMap::new();
        params.insert("duration".to_string(), serde_json::json!(0.5));
        params.insert("easing".to_string(), serde_json::json!("ease-in-out"));
        params.insert("alignment".to_string(), serde_json::json!("center"));
        params.insert("reverse".to_string(), serde_json::json!(true));
        params.insert("placement".to_string(), serde_json::json!("IN"));
        let out = encode_transition_params("wipe", &params);
        assert!(
            out.is_empty(),
            "structural keys must not reach the uniform bag, got {out:?}"
        );
        for key in STRUCTURAL_TRANSITION_KEYS {
            assert!(
                is_structural_transition_key(key),
                "{key} must be structural"
            );
        }
    }

    #[test]
    fn the_encoder_emits_colour_channels_in_zero_to_one() {
        // The canonical colour convention: 0..1 channels, matching the GLSL
        // (`u_dipColor_r`) and the WGSL dip colour. The retired 0..255
        // convention did not match the only consumer.
        let mut params = HashMap::new();
        params.insert("dipColor".to_string(), serde_json::json!("#ff0000"));
        let out = encode_transition_params("ocx-dip-to-white", &params);
        assert_eq!(out.get("dipColorR").copied(), Some(1.0));
        assert_eq!(out.get("dipColorG").copied(), Some(0.0));
        assert_eq!(out.get("dipColorB").copied(), Some(0.0));
    }

    #[test]
    fn default_params_omit_the_structural_keys() {
        // `duration` and `easing` are first-class transition fields, not
        // params — the TypeScript twin omits them too.
        let params = default_transition_params("ocx-cross-zoom");
        assert!(!params.contains_key("duration"));
        assert!(!params.contains_key("easing"));
        assert!(params.contains_key("zoomAmount"));
    }

    #[test]
    fn registry_count_matches_ts_video_transitions() {
        assert_eq!(
            crate::transitions_registry::VIDEO_TRANSITIONS.len(),
            67,
            "native == ts VIDEO_TRANSITIONS entries"
        );
    }

    #[test]
    fn registry_ids_and_kinds_unique_with_source_anchors() {
        let defs = crate::transitions_registry::VIDEO_TRANSITIONS;
        let mut ids = std::collections::HashSet::new();
        let mut kinds = std::collections::HashSet::new();
        for d in defs {
            assert!(ids.insert(d.id), "duplicate id {}", d.id);
            assert!(kinds.insert(d.kind), "duplicate kind {}", d.kind);
            assert!(
                !d.controls.is_empty(),
                "transition {} has no controls",
                d.kind
            );
            // Every entry carries a duration control (TS registry invariant).
            assert!(
                d.controls.iter().any(|c| c.key == "duration"),
                "transition {} has no duration control",
                d.kind
            );
        }
        assert_eq!(defs.first().unwrap().kind, "ocx-additive-dissolve");
        assert_eq!(defs.last().unwrap().kind, "ocx-cross-zoom");
    }

    #[test]
    fn canonical_aliases_match_get_transition_def() {
        assert_eq!(transition_by_kind("cross-dissolve").unwrap().kind, "fade");
        assert_eq!(transition_by_kind("ocx-cross-dissolve").unwrap().kind, "fade");
        assert_eq!(transition_by_kind("fade").unwrap().kind, "fade");
        assert_eq!(transition_by_kind("iris-round").unwrap().kind, "circle");
        assert_eq!(transition_by_kind("circle").unwrap().kind, "circle");
        assert_eq!(transition_by_kind("push").unwrap().kind, "ocx-push");
        assert_eq!(transition_by_kind("ocx-push").unwrap().kind, "ocx-push");
        assert_eq!(transition_by_kind("nope"), None);
    }

    #[test]
    fn all_canonical_and_unprefixed_kinds_resolve() {
        for def in crate::transitions_registry::VIDEO_TRANSITIONS
            .iter()
            .chain(crate::transitions_registry::ADOPTED_VIDEO_TRANSITIONS.iter())
        {
            assert_eq!(
                transition_by_kind(def.kind).map(|d| d.kind),
                Some(def.kind),
                "canonical kind {} must resolve",
                def.kind
            );
            if let Some(unprefixed) = def.kind.strip_prefix("ocx-") {
                assert_eq!(
                    transition_by_kind(unprefixed).map(|d| d.kind),
                    Some(def.kind),
                    "unprefixed legacy kind {unprefixed} must resolve to {}",
                    def.kind
                );
            }
        }
    }

    #[test]
    fn donor_legacy_aliases_resolve_to_host_canonical_kinds() {
        for (legacy, base) in [
            ("cross_dissolve_legacy", "fade"),
            ("ocx-tr-cross-dissolve-legacy", "fade"),
            ("morph_cut", "fade"),
            ("ocx-tr-morph-cut", "fade"),
            ("additive_dissolve_legacy", "ocx-additive-dissolve"),
            ("ocx-tr-additive-dissolve-legacy", "ocx-additive-dissolve"),
            ("film_dissolve_legacy", "ocx-film-dissolve"),
            ("ocx-tr-film-dissolve-legacy", "ocx-film-dissolve"),
            ("dip_to_black_legacy", "ocx-dip-to-black"),
            ("ocx-tr-dip-to-black-legacy", "ocx-dip-to-black"),
            ("dip_to_white_legacy", "ocx-dip-to-white"),
            ("ocx-tr-dip-to-white-legacy", "ocx-dip-to-white"),
            ("clock_wipe_legacy", "clockWipe"),
            ("ocx-tr-clock-wipe-legacy", "clockWipe"),
            ("radial_wipe_legacy", "ocx-radial-wipe"),
            ("ocx-tr-radial-wipe-legacy", "ocx-radial-wipe"),
            ("push_legacy", "ocx-push"),
            ("ocx-tr-push-legacy", "ocx-push"),
            ("whip_legacy", "ocx-whip"),
            ("ocx-tr-whip-legacy", "ocx-whip"),
            ("slide_legacy", "slide"),
            ("ocx-tr-slide-legacy", "slide"),
            ("cross_zoom_legacy", "ocx-cross-zoom"),
            ("ocx-tr-cross-zoom-legacy", "ocx-cross-zoom"),
        ] {
            assert_eq!(
                transition_by_kind(legacy).unwrap().kind,
                base,
                "{legacy} must resolve to {base}"
            );
        }
        // split_legacy excluded on purpose (donor split != center-split).
        assert_eq!(transition_by_kind("split_legacy"), None);
        assert_eq!(transition_by_kind("ocx-tr-split-legacy"), None);
    }

    #[test]
    fn disabled_gate_matches_ts_kind_set() {
        // 15 disabled kinds: smart-tools + transformers.
        let disabled: Vec<&&VideoTransitionDef> = crate::transitions_registry::VIDEO_TRANSITIONS
            .iter()
            .filter(|d| d.disabled)
            .collect();
        assert_eq!(disabled.len(), 15);
        assert!(is_transition_disabled("ocx-motion-camera"));
        assert!(is_transition_disabled("ocx-motion-tween"));
        assert!(is_transition_disabled("ocx-shape-flow"));
        assert!(is_transition_disabled("ocx-3d-roll"));
        assert!(is_transition_disabled("ocx-wave-impact"));
        // Animation / distortion / essentials / VR / core stay applicable.
        assert!(!is_transition_disabled("ocx-block-motion"));
        assert!(!is_transition_disabled("ocx-flicker"));
        assert!(!is_transition_disabled("ocx-blur-to-color"));
        assert!(!is_transition_disabled("ocx-vr-gradient-wipe"));
        assert!(!is_transition_disabled("ocx-cross-zoom"));
        assert!(!is_transition_disabled("wipe"));
        assert!(!is_transition_disabled("fade"));
        assert!(!is_transition_disabled("nope"));
        assert_eq!(enabled_transitions().len(), 52);
    }

    #[test]
    fn default_duration_ms_mirrors_tool_path() {
        // Registry seconds → ms, rounded; cross-zoom overrides 0.5 → 0.4s.
        assert_eq!(default_duration_ms("wipe"), 500.0);
        assert_eq!(default_duration_ms("ocx-cross-zoom"), 400.0);
        assert_eq!(default_duration_ms("ocx-motion-camera"), 750.0);
        assert_eq!(default_duration_ms("nope"), 500.0);
    }

    #[test]
    fn easing_control_offers_ts_option_set() {
        let def = transition_by_kind("slide").unwrap();
        let easing = def.controls.iter().find(|c| c.key == "easing").unwrap();
        let values: Vec<&str> = easing.options.iter().map(|(_, v)| *v).collect();
        assert_eq!(
            values,
            vec!["linear", "ease-in", "ease-out", "ease-in-out", "spring"]
        );
        // Wipe carries direction + softness instead of easing (source-exact).
        let wipe = transition_by_kind("wipe").unwrap();
        let keys: Vec<&str> = wipe.controls.iter().map(|c| c.key).collect();
        assert_eq!(keys, vec!["duration", "direction", "softness"]);
    }
}
