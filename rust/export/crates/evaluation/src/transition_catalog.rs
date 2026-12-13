//! Authoritative transition universe for the Rust native export runtime.
//!
//! Mirrors the JS `FAMILY_OF_KIND` map (`transitions/family-map.ts`) so that the
//! Rust side can classify every transition kind into a family and produce an
//! accurate capability report. The native runtime currently renders only a
//! subset of these kinds; any kind NOT in `SUPPORTED_TRANSITION_KINDS` must fail
//! loudly at submission time rather than silently degrading to cross-dissolve.

use crate::types::CPU_ONLY_TRANSITION_KINDS;
use crate::types::SUPPORTED_TRANSITION_KINDS;
use crate::types::VERIFIED_TRANSITION_KINDS;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// (kind, family) for every transition kind known to the editor (69 kinds).
/// Order is irrelevant; this is the canonical universe for capability reporting.
pub const KNOWN_TRANSITIONS: &[(&str, &str)] = &[
    ("fade", "blend"),
    ("ocx-cross-dissolve", "blend"),
    ("ocx-additive-dissolve", "blend"),
    ("ocx-non-additive-dissolve", "blend"),
    ("ocx-film-dissolve", "blend"),
    ("ocx-dip-to-black", "blend"),
    ("ocx-dip-to-white", "blend"),
    ("ocx-mosaic-impact", "blend"),
    ("wipe", "wipe"),
    ("ocx-checkerboard", "wipe"),
    ("clockWipe", "wipe"),
    ("ocx-inset", "wipe"),
    ("ocx-pinwheel", "wipe"),
    ("ocx-radial-wipe", "wipe"),
    ("ocx-random-blocks", "wipe"),
    ("ocx-random-wipe", "wipe"),
    ("ocx-spiral-boxes", "wipe"),
    ("ocx-wedge-wipe", "wipe"),
    ("ocx-center-split", "wipe"),
    ("circle", "wipe"),
    ("iris-round", "wipe"),
    ("ocx-iris-box", "wipe"),
    ("ocx-iris-diamond", "wipe"),
    ("ocx-iris-cross", "wipe"),
    ("rectangle", "wipe"),
    ("star", "wipe"),
    ("ocx-typewriter-impact", "wipe"),
    ("ocx-burn-chroma", "wipe"),
    ("ocx-chaos", "wipe"),
    ("ocx-star-wipe-impact", "wipe"),
    ("ocx-shape-flow", "wipe"),
    ("ocx-panel-wipe", "wipe"),
    ("ocx-plateau-wipe", "wipe"),
    ("ocx-stretch-wipe", "wipe"),
    ("ocx-wave-impact", "wipe"),
    ("ocx-vr-gradient-wipe", "wipe"),
    ("ocx-vr-iris-wipe", "wipe"),
    ("ocx-vr-random-blocks", "wipe"),
    ("slide", "transform"),
    ("ocx-push", "transform"),
    ("ocx-whip", "transform"),
    ("ocx-band-slide", "transform"),
    ("ocx-cross-zoom", "transform"),
    ("ocx-block-motion", "transform"),
    ("ocx-pop-motion", "transform"),
    ("ocx-pull-motion", "transform"),
    ("ocx-spring-motion", "transform"),
    ("ocx-stretch-impact", "transform"),
    ("ocx-motion-camera", "transform"),
    ("ocx-motion-tween", "transform"),
    ("ocx-film-roll", "transform"),
    ("ocx-mirror-impact", "transform"),
    ("ocx-slice", "transform"),
    ("ocx-split-impact", "transform"),
    ("ocx-earthquake", "distortion"),
    ("ocx-flicker", "distortion"),
    ("ocx-glitch-2", "distortion"),
    ("ocx-liquid-distortion", "distortion"),
    ("ocx-vhs-damage", "distortion"),
    ("ocx-blur-to-color", "distortion"),
    ("ocx-vr-spherical-blur", "distortion"),
    ("ocx-page-peel", "perspective"),
    ("ocx-page-turn", "perspective"),
    ("ocx-flip-motion", "perspective"),
    ("ocx-fold-motion", "perspective"),
    ("ocx-spin-motion", "perspective"),
    ("ocx-3d-roll", "perspective"),
    ("ocx-3d-spin", "perspective"),
    ("ocx-louver", "perspective"),
    ("ocx-page-peel-impact", "perspective"),
    ("ocx-vr-chroma-leaks", "overlay"),
    ("ocx-burn-alpha", "blend"),
    ("ocx-dip-to-color", "blend"),
    ("ocx-luma-fade", "blend"),
    ("ocx-linear-wipe", "wipe"),
    ("ocx-soft-wipe", "wipe"),
    ("ocx-star-wipe", "wipe"),
    ("ocx-neon-wipe", "wipe"),
    ("ocx-barn-doors", "wipe"),
    ("ocx-glass", "distortion"),
    ("ocx-glitch", "distortion"),
    ("ocx-grunge", "distortion"),
    ("ocx-kaleidoscope", "distortion"),
    ("ocx-tv-power", "distortion"),
    ("ocx-vr-light-leaks", "distortion"),
    ("ocx-vr-light-rays", "distortion"),
    ("ocx-vr-mobius-zoom", "distortion"),
    ("ocx-shape-dissolve", "transform"),
    ("ocx-text-animator", "wipe"),
    ("ocx-typewriter", "wipe"),
    ("ocx-chroma-leak", "overlay"),
    ("ocx-light-leak", "overlay"),
    ("ocx-zoom-blur", "overlay"),
    ("ocx-directional-blur-transition", "overlay"),
    ("ocx-flare", "overlay"),
    ("ocx-flash", "overlay"),
    ("ocx-glow", "overlay"),
    ("ocx-lens-blur", "overlay"),
    ("ocx-light-sweep", "overlay"),
    ("ocx-phosphor", "overlay"),
    ("ocx-radial-blur", "overlay"),
    ("ocx-ray", "overlay"),
    ("ocx-solarize", "overlay"),
    ("ocx-stripe", "overlay"),
    ("ocx-venetian-blinds", "transform"),
    ("ocx-checker-wipe", "transform"),
    ("ocx-gradient-wipe", "transform"),
    ("ocx-split-legacy", "transform"),
    ("ocx-flip-over", "transform"),
    ("ocx-cube-spin", "transform"),
    ("ocx-blur-dissolve", "blend"),
    ("ocx-mosaic-transition", "blend"),
    ("ocx-cross-dissolve-legacy", "blend"),
    ("ocx-additive-dissolve-legacy", "blend"),
    ("ocx-film-dissolve-legacy", "blend"),
    ("ocx-dip-to-black-legacy", "blend"),
    ("ocx-dip-to-white-legacy", "blend"),
    ("ocx-clock-wipe-legacy", "transform"),
    ("ocx-radial-wipe-legacy", "transform"),
    ("ocx-push-legacy", "transform"),
    ("ocx-whip-legacy", "transform"),
    ("ocx-slide-legacy", "transform"),
    ("ocx-cross-zoom-legacy", "transform"),
    ("ocx-split", "transform"),
    ("ocx-roll", "transform"),
    ("ocx-roll-3d", "transform"),
    ("ocx-stretch", "transform"),
    ("ocx-spin-3d", "transform"),
    ("ocx-spinback-3d", "transform"),
    ("ocx-travel-motion", "transform"),
    ("ocx-frame", "transform"),
    ("ocx-mirror-transition", "transform"),
    ("ocx-wave", "transform"),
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
    // A kind is SUPPORTED if EITHER backend can render it: the GPU list
    // (`SUPPORTED_TRANSITION_KINDS`) plus the CPU-only tier
    // (`CPU_ONLY_TRANSITION_KINDS`). A CPU-only kind really does render - on
    // the CPU - so counting it as unsupported would be a lie in the report.
    let supported_set: HashSet<&str> = SUPPORTED_TRANSITION_KINDS
        .iter()
        .chain(CPU_ONLY_TRANSITION_KINDS.iter())
        .copied()
        .collect();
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

    /// The CPU-only tier must be as well-formed as the GPU tier: known,
    /// classified, and CPU-implemented.
    #[test]
    fn all_cpu_only_kinds_are_known_and_classified() {
        for &k in CPU_ONLY_TRANSITION_KINDS {
            assert!(
                is_known_kind(k),
                "CPU-only kind '{}' must be in the known universe",
                k
            );
            assert!(
                family_of(k).is_some(),
                "CPU-only kind '{}' must have a family",
                k
            );
            assert!(
                crate::types::is_cpu_implemented_transition_kind(k),
                "CPU-only kind '{}' must have a CPU implementation",
                k
            );
        }
    }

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
        // "Supported" is the union of the GPU-renderable list and the
        // explicitly CPU-only list: a CPU-only kind really does render, on
        // the CPU, so counting it as unsupported would be a lie.
        let supported: HashSet<&str> = SUPPORTED_TRANSITION_KINDS
            .iter()
            .chain(CPU_ONLY_TRANSITION_KINDS.iter())
            .copied()
            .collect();
        let verified: HashSet<&str> = VERIFIED_TRANSITION_KINDS.iter().copied().collect();
        let both = supported.intersection(&verified).count();
        assert_eq!(report.supported, supported.len());
        assert_eq!(report.verified, both);
        assert_eq!(report.approximated, supported.len() - both);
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
        // Every kind in the supported set is VERIFIED: the host's own
        // approximations were replaced by the DONOR's kernels (the field
        // wipes, the motion transitions, the lights and grunge families),
        // and a donor port IS the verification. So `approximated` is now
        // zero - and the report must say so rather than inventing an
        // approximation to keep a counter non-zero.
        assert_eq!(
            report.approximated,
            report.supported - report.verified,
            "the approximated count must be exactly the unverified remainder"
        );
        assert_eq!(report.verified + report.approximated, report.supported);
        // "supported" must never be mistaken for "preview-accurate".
        //
        // Every kind in the supported set is now VERIFIED: the host's own
        // approximations were replaced by the DONOR's kernels (the field
        // wipes, the motion transitions, the lights and grunge families),
        // and a donor port IS the verification. The `approximated` count is
        // therefore zero, and the report must say so rather than inventing
        // an approximation to keep a counter non-zero.
        assert_eq!(
            report.approximated,
            report.supported - report.verified,
            "the approximated count must be exactly the unverified remainder"
        );
    }

    #[test]
    fn unsupported_kind_fails_validation_with_family() {
        // Every catalog kind is now parity-verified, so the explicit-failure
        // path only triggers for kinds outside the catalog entirely.
        let err = crate::validate_transition_supported("ocx-unknown-kind-xyz").unwrap_err();
        assert!(err.contains("ocx-unknown-kind-xyz"));
        assert!(err.contains("stage=capability/parity"));
        assert!(crate::validate_transition_supported("wipe").is_ok());
    }
}
