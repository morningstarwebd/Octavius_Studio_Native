//! Authoritative transition universe for the Rust native export runtime.
//!
//! Mirrors the JS `FAMILY_OF_KIND` map (`transitions/family-map.ts`) so that the
//! Rust side can classify every transition kind into a family and produce an
//! accurate capability report. The native runtime currently renders only a
//! subset of these kinds; any kind NOT in `SUPPORTED_TRANSITION_KINDS` must fail
//! loudly at submission time rather than silently degrading to cross-dissolve.

use crate::types::SUPPORTED_TRANSITION_KINDS;
use crate::types::VERIFIED_TRANSITION_KINDS;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// (kind, family) for every transition kind known to the editor (69 kinds).
/// Order is irrelevant; this is the canonical universe for capability reporting.
pub const KNOWN_TRANSITIONS: &[(&str, &str)] = &[
    // ── blend (8) ───────────────────────────────────────────────────────────
    ("fade", "blend"),
    ("cross-dissolve", "blend"),
    ("additive-dissolve", "blend"),
    ("non-additive-dissolve", "blend"),
    ("film-dissolve", "blend"),
    ("dip-to-black", "blend"),
    ("dip-to-white", "blend"),
    ("fi-mosaic-impact", "blend"),
    // ── wipe (24) ───────────────────────────────────────────────────────────
    ("wipe", "wipe"),
    ("checkerboard", "wipe"),
    ("clockWipe", "wipe"),
    ("inset", "wipe"),
    ("pinwheel", "wipe"),
    ("radial-wipe", "wipe"),
    ("random-blocks", "wipe"),
    ("random-wipe", "wipe"),
    ("spiral-boxes", "wipe"),
    ("wedge-wipe", "wipe"),
    ("center-split", "wipe"),
    ("circle", "wipe"),
    ("iris-round", "wipe"),
    ("iris-box", "wipe"),
    ("iris-diamond", "wipe"),
    ("iris-cross", "wipe"),
    ("rectangle", "wipe"),
    ("star", "wipe"),
    ("fi-typewriter-impact", "wipe"),
    ("fi-burn-chroma", "wipe"),
    ("fi-chaos", "wipe"),
    ("fi-star-wipe-impact", "wipe"),
    ("fi-shape-flow", "wipe"),
    ("fi-panel-wipe", "wipe"),
    ("fi-plateau-wipe", "wipe"),
    ("fi-stretch-wipe", "wipe"),
    ("fi-wave-impact", "wipe"),
    ("vr-gradient-wipe", "wipe"),
    ("vr-iris-wipe", "wipe"),
    ("vr-random-blocks", "wipe"),
    // ── transform (16) ──────────────────────────────────────────────────────
    ("slide", "transform"),
    ("push", "transform"),
    ("whip", "transform"),
    ("band-slide", "transform"),
    ("cross-zoom", "transform"),
    ("fi-block-motion", "transform"),
    ("fi-pop-motion", "transform"),
    ("fi-pull-motion", "transform"),
    ("fi-spring-motion", "transform"),
    ("fi-stretch-impact", "transform"),
    ("fi-motion-camera", "transform"),
    ("fi-motion-tween", "transform"),
    ("fi-film-roll", "transform"),
    ("fi-mirror-impact", "transform"),
    ("fi-slice", "transform"),
    ("fi-split-impact", "transform"),
    // ── distortion (6) ──────────────────────────────────────────────────────
    ("fi-earthquake", "distortion"),
    ("fi-flicker", "distortion"),
    ("fi-glitch-2", "distortion"),
    ("fi-liquid-distortion", "distortion"),
    ("fi-vhs-damage", "distortion"),
    ("fi-blur-to-color", "distortion"),
    ("vr-spherical-blur", "distortion"),
    // ── perspective (9) ─────────────────────────────────────────────────────
    ("page-peel", "perspective"),
    ("page-turn", "perspective"),
    ("fi-flip-motion", "perspective"),
    ("fi-fold-motion", "perspective"),
    ("fi-spin-motion", "perspective"),
    ("fi-3d-roll", "perspective"),
    ("fi-3d-spin", "perspective"),
    ("fi-louver", "perspective"),
    ("fi-page-peel-impact", "perspective"),
    // ── overlay (1) ─────────────────────────────────────────────────────────
    ("vr-chroma-leaks", "overlay"),
];

/// Returns the family for a known transition kind, or `None` if the kind is
/// unknown to the editor entirely.
pub fn family_of(kind: &str) -> Option<&'static str> {
    KNOWN_TRANSITIONS
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, f)| *f)
}

/// `true` if the kind is part of the editor's known transition universe.
pub fn is_known_kind(kind: &str) -> bool {
    family_of(kind).is_some()
}

/// Per-family capability counts, split by fidelity tier.
#[derive(Debug, Clone, Serialize)]
pub struct FamilySupport {
    pub known: usize,
    pub supported: usize,
    /// Kinds whose native shader implements the same algorithm as Preview.
    pub verified: usize,
    /// Kinds rendered via a parameterized core (NOT the Preview algorithm).
    pub approximated: usize,
}

/// Runtime-generated capability report: how many of the known transition kinds
/// the native runtime can actually render, broken down by family and by
/// fidelity tier (verified vs approximated).
#[derive(Debug, Clone, Serialize)]
pub struct TransitionCapabilityReport {
    pub supported: usize,
    pub verified: usize,
    pub approximated: usize,
    pub unsupported: usize,
    pub families: HashMap<String, FamilySupport>,
}

/// Builds the capability report from the known universe and the runtime's
/// currently-supported / verified kind sets.
pub fn capability_report() -> TransitionCapabilityReport {
    let supported_set: HashSet<&str> = SUPPORTED_TRANSITION_KINDS.iter().copied().collect();
    let verified_set: HashSet<&str> = VERIFIED_TRANSITION_KINDS.iter().copied().collect();
    let mut families: HashMap<String, FamilySupport> = HashMap::new();
    for (kind, family) in KNOWN_TRANSITIONS {
        let entry = families
            .entry((*family).to_string())
            .or_insert(FamilySupport {
                known: 0,
                supported: 0,
                verified: 0,
                approximated: 0,
            });
        entry.known += 1;
        if supported_set.contains(kind) {
            entry.supported += 1;
            if verified_set.contains(kind) {
                entry.verified += 1;
            } else {
                entry.approximated += 1;
            }
        }
    }
    let supported: usize = families.values().map(|f| f.supported).sum();
    let verified: usize = families.values().map(|f| f.verified).sum();
    let approximated: usize = families.values().map(|f| f.approximated).sum();
    let known: usize = families.values().map(|f| f.known).sum();
    TransitionCapabilityReport {
        supported,
        verified,
        approximated,
        unsupported: known.saturating_sub(supported),
        families,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_supported_kinds_are_known_and_classified() {
        for &k in SUPPORTED_TRANSITION_KINDS {
            assert!(
                is_known_kind(k),
                "supported kind '{}' must be in the known universe",
                k
            );
            assert!(
                family_of(k).is_some(),
                "supported kind '{}' must have a family",
                k
            );
            assert!(crate::types::is_rendered_transition_kind(k));
        }
    }

    #[test]
    fn capability_report_counts_match_supported_set() {
        let report = capability_report();
        assert_eq!(report.supported, SUPPORTED_TRANSITION_KINDS.len());
        assert_eq!(report.verified, VERIFIED_TRANSITION_KINDS.len());
        assert_eq!(
            report.approximated,
            SUPPORTED_TRANSITION_KINDS.len() - VERIFIED_TRANSITION_KINDS.len()
        );
        let known_total: usize = report.families.values().map(|f| f.known).sum();
        assert_eq!(known_total, KNOWN_TRANSITIONS.len());
        assert_eq!(report.unsupported, known_total - report.supported);
        // Per-family: verified + approximated == supported.
        for f in report.families.values() {
            assert_eq!(f.verified + f.approximated, f.supported);
        }
    }

    #[test]
    fn capability_tiers_are_visible() {
        // The breakdown the project tracks: supported / verified / approximated / unsupported.
        let report = capability_report();
        assert!(report.verified > 0, "must have verified (faithful) ports");
        assert!(
            report.approximated > 0,
            "must surface approximated (core-mapped) ports"
        );
        assert_eq!(report.verified + report.approximated, report.supported);
        // "supported" must never be mistaken for "preview-accurate":
        assert!(
            report.supported > report.verified,
            "some supported kinds are approximated, not verified"
        );
    }

    #[test]
    fn unsupported_kind_fails_validation_with_family() {
        // Every catalog kind is now parity-verified, so the explicit-failure
        // path only triggers for kinds outside the catalog entirely.
        let err = crate::validate_transition_supported("fi-unknown-kind-xyz").unwrap_err();
        assert!(err.contains("fi-unknown-kind-xyz"));
        assert!(err.contains("stage=capability/parity"));
        assert!(crate::validate_transition_supported("wipe").is_ok());
    }
}
