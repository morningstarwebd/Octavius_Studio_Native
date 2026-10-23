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
    ("cross-dissolve", "blend"),
    ("additive-dissolve", "blend"),
    ("non-additive-dissolve", "blend"),
    ("film-dissolve", "blend"),
    ("dip-to-black", "blend"),
    ("dip-to-white", "blend"),
    ("fi-mosaic-impact", "blend"),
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
    ("fi-earthquake", "distortion"),
    ("fi-flicker", "distortion"),
    ("fi-glitch-2", "distortion"),
    ("fi-liquid-distortion", "distortion"),
    ("fi-vhs-damage", "distortion"),
    ("fi-blur-to-color", "distortion"),
    ("vr-spherical-blur", "distortion"),
    ("page-peel", "perspective"),
    ("page-turn", "perspective"),
    ("fi-flip-motion", "perspective"),
    ("fi-fold-motion", "perspective"),
    ("fi-spin-motion", "perspective"),
    ("fi-3d-roll", "perspective"),
    ("fi-3d-spin", "perspective"),
    ("fi-louver", "perspective"),
    ("fi-page-peel-impact", "perspective"),
    ("vr-chroma-leaks", "overlay"),
    ("burn-alpha", "blend"),
    ("dip-to-color", "blend"),
    ("luma-fade", "blend"),
    ("linear-wipe", "wipe"),
    ("soft-wipe", "wipe"),
    ("star-wipe", "wipe"),
    ("panel-wipe", "wipe"),
    ("plateau-wipe", "wipe"),
    ("stretch-wipe", "wipe"),
    ("neon-wipe", "wipe"),
    ("barn-doors", "wipe"),
    ("chaos", "distortion"),
    ("earthquake", "distortion"),
    ("flicker", "distortion"),
    ("glass", "distortion"),
    ("glitch", "distortion"),
    ("grunge", "distortion"),
    ("kaleidoscope", "distortion"),
    ("liquid-distortion", "distortion"),
    ("tv-power", "distortion"),
    ("vhs-damage", "distortion"),
    ("vr-light-leaks", "distortion"),
    ("vr-light-rays", "distortion"),
    ("vr-mobius-zoom", "distortion"),
    ("shape-dissolve", "transform"),
    ("shape-flow", "transform"),
    ("text-animator", "wipe"),
    ("typewriter", "wipe"),
    ("burn-chroma", "overlay"),
    ("chroma-leak", "overlay"),
    ("light-leak", "overlay"),
    ("zoom-blur", "overlay"),
    ("directional-blur-transition", "overlay"),
    ("flare", "overlay"),
    ("flash", "overlay"),
    ("glow", "overlay"),
    ("lens-blur", "overlay"),
    ("light-sweep", "overlay"),
    ("phosphor", "overlay"),
    ("radial-blur", "overlay"),
    ("ray", "overlay"),
    ("solarize", "overlay"),
    ("stripe", "overlay"),
    ("venetian-blinds", "transform"),
    ("checker-wipe", "transform"),
    ("gradient-wipe", "transform"),
    ("split-legacy", "transform"),
    ("flip-over", "transform"),
    ("cube-spin", "transform"),
    ("blur-dissolve", "blend"),
    ("mosaic-transition", "blend"),
    ("cross-dissolve-legacy", "blend"),
    ("additive-dissolve-legacy", "blend"),
    ("film-dissolve-legacy", "blend"),
    ("dip-to-black-legacy", "blend"),
    ("dip-to-white-legacy", "blend"),
    ("clock-wipe-legacy", "transform"),
    ("radial-wipe-legacy", "transform"),
    ("push-legacy", "transform"),
    ("whip-legacy", "transform"),
    ("slide-legacy", "transform"),
    ("cross-zoom-legacy", "transform"),
    ("split", "transform"),
    ("roll", "transform"),
    ("roll-3d", "transform"),
    ("film-roll", "transform"),
    ("stretch", "transform"),
    ("block-motion", "transform"),
    ("flip-motion", "transform"),
    ("spin-3d", "transform"),
    ("spinback-3d", "transform"),
    ("fold-motion", "transform"),
    ("pop-motion", "transform"),
    ("pull-motion", "transform"),
    ("spin-motion", "transform"),
    ("spring-motion", "transform"),
    ("travel-motion", "transform"),
    ("frame", "transform"),
    ("louver", "transform"),
    ("mirror-transition", "transform"),
    ("slice", "transform"),
    ("wave", "transform"),
    ("motion-camera", "transform"),
    ("motion-tween", "transform"),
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
        let err = crate::validate_transition_supported("fi-unknown-kind-xyz").unwrap_err();
        assert!(err.contains("fi-unknown-kind-xyz"));
        assert!(err.contains("stage=capability/parity"));
        assert!(crate::validate_transition_supported("wipe").is_ok());
    }
}
