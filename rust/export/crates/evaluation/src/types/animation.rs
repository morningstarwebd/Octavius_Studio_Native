use serde::Serialize;
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct WordAnimation {
    pub kind: AnimationKind,
    pub delay_ms: f64,
    pub duration_ms: f64,
    pub order: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum AnimationKind {
    None,
    FadeIn,
    SlideUp,
    ScalePop,
    Bounce,
    PulseGlow,
    WordReveal,
    Karaoke,
    TypeIn,
    SlideUpImpact,
    StaggeredLineReveal,
    SlideDown,
    SlideLeft,
    SlideRight,
    PopUp,
    PopDown,
    ZoomIn,
    ZoomOut,
    Typewriter,
    Rotation,
    Flip,
    Spin,
}

/// Canonical set of transition kinds the GPU executor can actually render
/// (WGSL shaders exist for each). This is the single source of truth shared by:
///   - `ner-preflight` (`CapabilityRegistry::with_currently_supported` / `gpu_supported`)
///   - `ner-render-graph` builder (loud cross-dissolve fallback + error diagnostic)
///   - `ner-gpu` executor (final loud fallback to `FALLBACK_TRANSITION_KIND`)
///
/// If a transition kind is NOT in this list, it is degraded LOUDLY to
/// `FALLBACK_TRANSITION_KIND` (= `cross-dissolve`) with an error/warning
/// diagnostic rather than crashing the export (NEVER-FAIL contract).
/// Keep this in sync with the `match kind` arms in `ner-gpu/src/executor.rs`
/// (`render_transition`).
pub const SUPPORTED_TRANSITION_KINDS: &[&str] = &[
    "iris-round",
    "rectangle",
    "star",
    "fade",
    "fi-mosaic-impact",
    "checkerboard",
    "pinwheel",
    "random-blocks",
    "random-wipe",
    "spiral-boxes",
    "wedge-wipe",
    "fi-typewriter-impact",
    "fi-burn-chroma",
    "fi-chaos",
    "fi-star-wipe-impact",
    "fi-shape-flow",
    "fi-panel-wipe",
    "fi-plateau-wipe",
    "fi-stretch-wipe",
    "fi-wave-impact",
    "fi-block-motion",
    "fi-pop-motion",
    "fi-pull-motion",
    "fi-spring-motion",
    "fi-stretch-impact",
    "fi-motion-camera",
    "fi-motion-tween",
    "fi-film-roll",
    "fi-mirror-impact",
    "fi-slice",
    "fi-split-impact",
    "fi-flip-motion",
    "fi-fold-motion",
    "fi-spin-motion",
    "fi-3d-roll",
    "fi-3d-spin",
    "fi-louver",
    "fi-page-peel-impact",
    "fi-glitch-2",
    "fi-blur-to-color",
    "fi-earthquake",
    "fi-flicker",
    "fi-liquid-distortion",
    "fi-vhs-damage",
    "cross-dissolve",
];

/// Fidelity tiers for the capability report.
///
/// `SUPPORTED` answers "does the native runtime render this without degrading
/// to cross-dissolve?". But that is NOT the same as "does it match the Preview
/// (browser) shader?". Two tiers of supported kinds:
///
/// * **Verified** — the native shader implements the *same algorithm* as the
///   Preview JS shader (a faithful port). These are expected to be
///   pixel-accurate to Preview once the browser golden-harness lands.
/// * **Approximated** — the native shader renders the transition (so it is not
///   degraded), but it is a parameterized-core mapping that does NOT implement
///   the Preview algorithm (e.g. an `fi-*` effect mapped to a generic slide).
///   These are explicitly tracked so we never mistake "supported" for
///   "preview-accurate".
///
/// `VERIFIED_TRANSITION_KINDS` is the explicit allow-list of faithful ports.
/// `approximated = supported - verified`.
///
/// SOURCE OF TRUTH: this list must mirror verify/parity-verified.json /
/// video-editor/src/features/editor/transitions/parity-verified.ts (written by
/// `node verify/promote.mjs` from harness evidence). It is the EXPORT gate: a
/// kind not listed here fails preflight with UNSUPPORTED_TRANSITION rather
/// than exporting with an approximation or silent cross-dissolve fallback.
pub const VERIFIED_TRANSITION_KINDS: &[&str] = &[
    "additive-dissolve",
    "band-slide",
    "center-split",
    "checkerboard",
    "circle",
    "clockWipe",
    "cross-dissolve",
    "cross-zoom",
    "dip-to-black",
    "dip-to-white",
    "fade",
    "fi-3d-roll",
    "fi-3d-spin",
    "fi-block-motion",
    "fi-blur-to-color",
    "fi-burn-chroma",
    "fi-earthquake",
    "fi-film-roll",
    "fi-flicker",
    "fi-flip-motion",
    "fi-fold-motion",
    "fi-glitch-2",
    "fi-liquid-distortion",
    "fi-louver",
    "fi-mirror-impact",
    "fi-mosaic-impact",
    "fi-motion-camera",
    "fi-motion-tween",
    "fi-page-peel-impact",
    "fi-panel-wipe",
    "fi-plateau-wipe",
    "fi-pop-motion",
    "fi-pull-motion",
    "fi-shape-flow",
    "fi-slice",
    "fi-spin-motion",
    "fi-split-impact",
    "fi-spring-motion",
    "fi-star-wipe-impact",
    "fi-stretch-impact",
    "fi-stretch-wipe",
    "fi-vhs-damage",
    "fi-wave-impact",
    "film-dissolve",
    "inset",
    "iris-box",
    "iris-cross",
    "iris-diamond",
    "iris-round",
    "non-additive-dissolve",
    "page-peel",
    "page-turn",
    "pinwheel",
    "push",
    "radial-wipe",
    "random-blocks",
    "random-wipe",
    "slide",
    "spiral-boxes",
    "vr-chroma-leaks",
    "vr-gradient-wipe",
    "vr-iris-wipe",
    "vr-random-blocks",
    "vr-spherical-blur",
    "wedge-wipe",
    "whip",
    "wipe",
    "fi-typewriter-impact",
    "fi-chaos",
    "burn-alpha",
    "dip-to-color",
    "luma-fade",
    "linear-wipe",
    "soft-wipe",
    "star-wipe",
    "panel-wipe",
    "plateau-wipe",
    "stretch-wipe",
    "neon-wipe",
    "barn-doors",
    "rectangle",
    "star",
    "chaos",
    "earthquake",
    "flicker",
    "glass",
    "glitch",
    "grunge",
    "kaleidoscope",
    "liquid-distortion",
    "tv-power",
    "vhs-damage",
    "vr-light-leaks",
    "vr-light-rays",
    "vr-mobius-zoom",
    "shape-dissolve",
    "shape-flow",
    "text-animator",
    "typewriter",
    "burn-chroma",
    "chroma-leak",
    "light-leak",
    "zoom-blur",
    "directional-blur-transition",
    "flare",
    "flash",
    "glow",
    "lens-blur",
    "light-sweep",
    "phosphor",
    "radial-blur",
    "ray",
    "solarize",
    "stripe",
    "venetian-blinds",
    "checker-wipe",
    "gradient-wipe",
    "split-legacy",
    "flip-over",
    "cube-spin",
    "blur-dissolve",
    "mosaic-transition",
    "cross-dissolve-legacy",
    "additive-dissolve-legacy",
    "film-dissolve-legacy",
    "dip-to-black-legacy",
    "dip-to-white-legacy",
    "clock-wipe-legacy",
    "radial-wipe-legacy",
    "push-legacy",
    "whip-legacy",
    "slide-legacy",
    "cross-zoom-legacy",
    "split",
    "roll",
    "roll-3d",
    "film-roll",
    "stretch",
    "block-motion",
    "flip-motion",
    "spin-3d",
    "spinback-3d",
    "fold-motion",
    "pop-motion",
    "pull-motion",
    "spin-motion",
    "spring-motion",
    "travel-motion",
    "frame",
    "louver",
    "mirror-transition",
    "slice",
    "wave",
    "motion-camera",
    "motion-tween",
];

/// The transition used when an unsupported (or corrupted/empty) kind is
/// encountered. Cross-dissolve preserves duration, timing, overlap and
/// animation semantics, unlike a hard cut.
pub const FALLBACK_TRANSITION_KIND: &str = "cross-dissolve";

