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
pub fn transition_by_kind(kind: &str) -> Option<&'static VideoTransitionDef> {
    let canonical = match kind {
        "cross-dissolve" => "fade",
        "iris-round" => "circle",
        other => other,
    };
    crate::transitions_registry::VIDEO_TRANSITIONS
        .iter()
        .find(|d| d.kind == canonical)
        .copied()
}

/// Lookup by registry `id` (no aliasing — ids are already canonical).
pub fn transition_by_id(id: &str) -> Option<&'static VideoTransitionDef> {
    crate::transitions_registry::VIDEO_TRANSITIONS
        .iter()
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
        assert_eq!(defs.first().unwrap().kind, "additive-dissolve");
        assert_eq!(defs.last().unwrap().kind, "cross-zoom");
    }

    #[test]
    fn canonical_aliases_match_get_transition_def() {
        assert_eq!(transition_by_kind("cross-dissolve").unwrap().kind, "fade");
        assert_eq!(transition_by_kind("fade").unwrap().kind, "fade");
        assert_eq!(transition_by_kind("iris-round").unwrap().kind, "circle");
        assert_eq!(transition_by_kind("circle").unwrap().kind, "circle");
        assert_eq!(transition_by_kind("nope"), None);
    }

    #[test]
    fn disabled_gate_matches_ts_kind_set() {
        // 15 disabled kinds: smart-tools + transformers.
        let disabled: Vec<&&VideoTransitionDef> = crate::transitions_registry::VIDEO_TRANSITIONS
            .iter()
            .filter(|d| d.disabled)
            .collect();
        assert_eq!(disabled.len(), 15);
        assert!(is_transition_disabled("fi-motion-camera"));
        assert!(is_transition_disabled("fi-motion-tween"));
        assert!(is_transition_disabled("fi-shape-flow"));
        assert!(is_transition_disabled("fi-3d-roll"));
        assert!(is_transition_disabled("fi-wave-impact"));
        // Animation / distortion / essentials / VR / core stay applicable.
        assert!(!is_transition_disabled("fi-block-motion"));
        assert!(!is_transition_disabled("fi-flicker"));
        assert!(!is_transition_disabled("fi-blur-to-color"));
        assert!(!is_transition_disabled("vr-gradient-wipe"));
        assert!(!is_transition_disabled("cross-zoom"));
        assert!(!is_transition_disabled("wipe"));
        assert!(!is_transition_disabled("fade"));
        assert!(!is_transition_disabled("nope"));
        assert_eq!(enabled_transitions().len(), 52);
    }

    #[test]
    fn default_duration_ms_mirrors_tool_path() {
        // Registry seconds → ms, rounded; cross-zoom overrides 0.5 → 0.4s.
        assert_eq!(default_duration_ms("wipe"), 500.0);
        assert_eq!(default_duration_ms("cross-zoom"), 400.0);
        assert_eq!(default_duration_ms("fi-motion-camera"), 750.0);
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
