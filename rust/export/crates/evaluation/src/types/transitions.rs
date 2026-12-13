use super::*;

/// Returns true if the GPU executor has a shader to render this transition kind.
pub fn is_rendered_transition_kind(kind: &str) -> bool {
    let kind = resolve_donor_transition_alias(kind);
    SUPPORTED_TRANSITION_KINDS.contains(&kind) || CPU_ONLY_TRANSITION_KINDS.contains(&kind)
}

/// Strict resolver: maps a transition kind (after donor-alias resolution) to
/// the canonical kind in `SUPPORTED_TRANSITION_KINDS`, or `None` when the kind
/// cannot be rendered at all.
///
/// This is the ONLY resolution the graph builder and the executors should use.
/// [`normalize_transition_kind`] deliberately keeps a forgiving
/// cross-dissolve fallback for a single internal shader-dispatch site, and
/// callers that can act on an unsupported kind must use THIS function instead
/// so an unknown kind is reported rather than quietly rendered as a dissolve.
///
/// A caller receiving `None` must fail loudly (or omit the transition and
/// report it) — it must never substitute `cross-dissolve` on its own.
pub fn resolve_transition_kind(kind: &str) -> Option<&'static str> {
    let kind = resolve_donor_transition_alias(kind);
    // A kind is renderable if EITHER backend can render it: the GPU list
    // (`SUPPORTED_TRANSITION_KINDS`) or the CPU-only donor ports
    // (`CPU_ONLY_TRANSITION_KINDS`). A CPU-only kind really does render -
    // on the CPU - so resolving it to `None` here would make it degrade to
    // cross-dissolve and the donor's kernel would never run.
    //
    // The GPU executor still bails loudly on a kind it has no shader for
    // (the never-fail contract), and the renderer routes the frames that carry
    // one to the CPU compositor, so the GPU and the CPU never draw DIFFERENT
    // algorithms.
    SUPPORTED_TRANSITION_KINDS
        .iter()
        .chain(CPU_ONLY_TRANSITION_KINDS.iter())
        .copied()
        .find(|&k| k == kind)
}

/// Maps any transition kind (including unknown / corrupted / empty) to a kind
/// the GPU executor can render. Unknown kinds degrade to `cross-dissolve`.
///
/// **This is a last-resort internal shader-dispatch helper, not a policy.**
/// New code must use [`resolve_transition_kind`] and log loudly on `None`.
/// The EXPORT path never reaches this helper with an unverified kind:
/// preflight rejects the job first via [`export_transition_blockers`]
/// (fail-closed, PRA-03). This fallback remains for preview/internal
/// dispatch sites only, where it is always paired with an error diagnostic.
pub fn normalize_transition_kind(kind: &str) -> &'static str {
    resolve_transition_kind(kind).unwrap_or(FALLBACK_TRANSITION_KIND)
}

/// Historical transition kind spellings (pre-rebrand donor ids, host kinds,
/// legacy fi-* kinds, catalogue ocx-tr-* ids) resolve to the canonical
/// ocx-* kind so old projects validate and render instead of degrading.
pub fn resolve_donor_transition_alias(kind: &str) -> &str {
    // Canonicalization for every historical spelling (catalogue rebrand):
    // donor underscore ids, pre-rebrand host kinds, legacy fi-* kinds, and
    // the ocx-tr-* catalogue ids all resolve to the canonical ocx-* kind.
    // Basic kinds (fade/slide/wipe/...) pass through unchanged.
    match kind {
        "additive-dissolve" => "ocx-additive-dissolve",
        "additive-dissolve-legacy" => "ocx-additive-dissolve-legacy",
        "additive_dissolve" => "ocx-additive-dissolve",
        "additive_dissolve_legacy" => "ocx-additive-dissolve-legacy",
        "band-slide" => "ocx-band-slide",
        "band_slide" => "ocx-band-slide",
        "barn-doors" => "ocx-barn-doors",
        "barn_doors" => "ocx-barn-doors",
        "block-motion" => "ocx-block-motion",
        "block_motion" => "ocx-block-motion",
        "blur-dissolve" => "ocx-blur-dissolve",
        "blur_dissolve" => "ocx-blur-dissolve",
        "burn-alpha" => "ocx-burn-alpha",
        "burn-chroma" => "ocx-burn-chroma",
        "burn_alpha" => "ocx-burn-alpha",
        "burn_chroma" => "ocx-burn-chroma",
        "center-split" => "ocx-center-split",
        "center_split" => "ocx-center-split",
        "chaos" => "ocx-chaos",
        "checker-wipe" => "ocx-checker-wipe",
        "checker_wipe" => "ocx-checker-wipe",
        "checkerboard" => "ocx-checkerboard",
        "chroma-leak" => "ocx-chroma-leak",
        "chroma_leak" => "ocx-chroma-leak",
        "clock-wipe-legacy" => "ocx-clock-wipe-legacy",
        "clock_wipe" => "clockWipe",
        "clock_wipe_legacy" => "ocx-clock-wipe-legacy",
        "cross-dissolve" => "ocx-cross-dissolve",
        "cross-dissolve-legacy" => "ocx-cross-dissolve-legacy",
        "cross-zoom" => "ocx-cross-zoom",
        "cross-zoom-legacy" => "ocx-cross-zoom-legacy",
        "cross_dissolve" => "ocx-cross-dissolve",
        "cross_dissolve_legacy" => "ocx-cross-dissolve-legacy",
        "cross_zoom" => "ocx-cross-zoom",
        "cross_zoom_legacy" => "ocx-cross-zoom-legacy",
        "cube-spin" => "ocx-cube-spin",
        "cube_spin" => "ocx-cube-spin",
        "dip-to-black" => "ocx-dip-to-black",
        "dip-to-black-legacy" => "ocx-dip-to-black-legacy",
        "dip-to-color" => "ocx-dip-to-color",
        "dip-to-white" => "ocx-dip-to-white",
        "dip-to-white-legacy" => "ocx-dip-to-white-legacy",
        "dip_to_black" => "ocx-dip-to-black",
        "dip_to_black_legacy" => "ocx-dip-to-black-legacy",
        "dip_to_color" => "ocx-dip-to-color",
        "dip_to_white" => "ocx-dip-to-white",
        "dip_to_white_legacy" => "ocx-dip-to-white-legacy",
        "directional-blur-transition" => "ocx-directional-blur-transition",
        "directional_blur_transition" => "ocx-directional-blur-transition",
        "earthquake" => "ocx-earthquake",
        "fi-" => "ocx-",
        "fi-3d-roll" => "ocx-3d-roll",
        "fi-3d-spin" => "ocx-3d-spin",
        "fi-alpha-fx" => "ocx-alpha-fx",
        "fi-block-motion" => "ocx-block-motion",
        "fi-blur-fx" => "ocx-blur-fx",
        "fi-blur-to-color" => "ocx-blur-to-color",
        "fi-bokeh-blur-fx" => "ocx-bokeh-blur-fx",
        "fi-burn-chroma" => "ocx-burn-chroma",
        "fi-camera-shake-fx" => "ocx-camera-shake-fx",
        "fi-chaos" => "ocx-chaos",
        "fi-earthquake" => "ocx-earthquake",
        "fi-echo-glow-fx" => "ocx-echo-glow-fx",
        "fi-edge-glow-fx" => "ocx-edge-glow-fx",
        "fi-film-roll" => "ocx-film-roll",
        "fi-flicker" => "ocx-flicker",
        "fi-flip-motion" => "ocx-flip-motion",
        "fi-focus-blur-fx" => "ocx-focus-blur-fx",
        "fi-fold-motion" => "ocx-fold-motion",
        "fi-glint-fx" => "ocx-glint-fx",
        "fi-glitch-2" => "ocx-glitch-2",
        "fi-light-leaks-fx" => "ocx-light-leaks-fx",
        "fi-liquid-distortion" => "ocx-liquid-distortion",
        "fi-long-shadow-fx" => "ocx-long-shadow-fx",
        "fi-louver" => "ocx-louver",
        "fi-mirror-impact" => "ocx-mirror-impact",
        "fi-mosaic-fx" => "ocx-mosaic-fx",
        "fi-mosaic-impact" => "ocx-mosaic-impact",
        "fi-motion-camera" => "ocx-motion-camera",
        "fi-motion-tween" => "ocx-motion-tween",
        "fi-page-peel-impact" => "ocx-page-peel-impact",
        "fi-panel-wipe" => "ocx-panel-wipe",
        "fi-plateau-wipe" => "ocx-plateau-wipe",
        "fi-pop-motion" => "ocx-pop-motion",
        "fi-pull-motion" => "ocx-pull-motion",
        "fi-rgb-split-fx" => "ocx-rgb-split-fx",
        "fi-rounded-crop-fx" => "ocx-rounded-crop-fx",
        "fi-rush-zoom" => "ocx-rush-zoom",
        "fi-shape-flow" => "ocx-shape-flow",
        "fi-slice" => "ocx-slice",
        "fi-spin-motion" => "ocx-spin-motion",
        "fi-split-impact" => "ocx-split-impact",
        "fi-spring-motion" => "ocx-spring-motion",
        "fi-star-wipe-impact" => "ocx-star-wipe-impact",
        "fi-stretch-impact" => "ocx-stretch-impact",
        "fi-stretch-wipe" => "ocx-stretch-wipe",
        "fi-stroke-fx" => "ocx-stroke-fx",
        "fi-text-animator" => "ocx-text-animator",
        "fi-typewriter-impact" => "ocx-typewriter-impact",
        "fi-vhs-damage" => "ocx-vhs-damage",
        "fi-vignette-fx" => "ocx-vignette-fx",
        "fi-volumetric-rays-fx" => "ocx-volumetric-rays-fx",
        "fi-wave-impact" => "ocx-wave-impact",
        "fi-wonder-glow-fx" => "ocx-wonder-glow-fx",
        "film-dissolve" => "ocx-film-dissolve",
        "film-dissolve-legacy" => "ocx-film-dissolve-legacy",
        "film-roll" => "ocx-film-roll",
        "film_dissolve" => "ocx-film-dissolve",
        "film_dissolve_legacy" => "ocx-film-dissolve-legacy",
        "film_roll" => "ocx-film-roll",
        "flare" => "ocx-flare",
        "flash" => "ocx-flash",
        "flicker" => "ocx-flicker",
        "flip-motion" => "ocx-flip-motion",
        "flip-over" => "ocx-flip-over",
        "flip_motion" => "ocx-flip-motion",
        "flip_over" => "ocx-flip-over",
        "fold-motion" => "ocx-fold-motion",
        "fold_motion" => "ocx-fold-motion",
        "frame" => "ocx-frame",
        "glass" => "ocx-glass",
        "glitch" => "ocx-glitch",
        "glow" => "ocx-glow",
        "gradient-wipe" => "ocx-gradient-wipe",
        "gradient_wipe" => "ocx-gradient-wipe",
        "grunge" => "ocx-grunge",
        "inset" => "ocx-inset",
        "iris-box" => "ocx-iris-box",
        "iris-cross" => "ocx-iris-cross",
        "iris-diamond" => "ocx-iris-diamond",
        "iris_box" => "ocx-iris-box",
        "iris_cross" => "ocx-iris-cross",
        "iris_diamond" => "ocx-iris-diamond",
        "iris_round" => "circle",
        "kaleidoscope" => "ocx-kaleidoscope",
        "lens-blur" => "ocx-lens-blur",
        "lens_blur" => "ocx-lens-blur",
        "light-leak" => "ocx-light-leak",
        "light-sweep" => "ocx-light-sweep",
        "light_leak" => "ocx-light-leak",
        "light_sweep" => "ocx-light-sweep",
        "linear-wipe" => "ocx-linear-wipe",
        "linear_wipe" => "ocx-linear-wipe",
        "liquid-distortion" => "ocx-liquid-distortion",
        "liquid_distortion" => "ocx-liquid-distortion",
        "louver" => "ocx-louver",
        "luma-fade" => "ocx-luma-fade",
        "luma_fade" => "ocx-luma-fade",
        "mirror-transition" => "ocx-mirror-transition",
        "mirror_transition" => "ocx-mirror-transition",
        "morph_cut" => "ocx-cross-dissolve",
        "mosaic-transition" => "ocx-mosaic-transition",
        "mosaic_transition" => "ocx-mosaic-transition",
        "motion-camera" => "ocx-motion-camera",
        "motion-tween" => "ocx-motion-tween",
        "motion_camera" => "ocx-motion-camera",
        "motion_tween" => "ocx-motion-tween",
        "neon-wipe" => "ocx-neon-wipe",
        "neon_wipe" => "ocx-neon-wipe",
        "non-additive-dissolve" => "ocx-non-additive-dissolve",
        "non_additive_dissolve" => "ocx-non-additive-dissolve",
        "ocx-tr-additive-dissolve" => "ocx-additive-dissolve",
        "ocx-tr-additive-dissolve-legacy" => "ocx-additive-dissolve-legacy",
        "ocx-tr-band-slide" => "ocx-band-slide",
        "ocx-tr-barn-doors" => "ocx-barn-doors",
        "ocx-tr-block-motion" => "ocx-block-motion",
        "ocx-tr-blur-dissolve" => "ocx-blur-dissolve",
        "ocx-tr-burn-alpha" => "ocx-burn-alpha",
        "ocx-tr-burn-chroma" => "ocx-burn-chroma",
        "ocx-tr-center-split" => "ocx-center-split",
        "ocx-tr-chaos" => "ocx-chaos",
        "ocx-tr-checker-wipe" => "ocx-checker-wipe",
        "ocx-tr-chroma-leak" => "ocx-chroma-leak",
        "ocx-tr-clock-wipe" => "clockWipe",
        "ocx-tr-clock-wipe-legacy" => "ocx-clock-wipe-legacy",
        "ocx-tr-cross-dissolve" => "ocx-cross-dissolve",
        "ocx-tr-cross-dissolve-legacy" => "ocx-cross-dissolve-legacy",
        "ocx-tr-cross-zoom" => "ocx-cross-zoom",
        "ocx-tr-cross-zoom-legacy" => "ocx-cross-zoom-legacy",
        "ocx-tr-cube-spin" => "ocx-cube-spin",
        "ocx-tr-dip-to-black" => "ocx-dip-to-black",
        "ocx-tr-dip-to-black-legacy" => "ocx-dip-to-black-legacy",
        "ocx-tr-dip-to-color" => "ocx-dip-to-color",
        "ocx-tr-dip-to-white" => "ocx-dip-to-white",
        "ocx-tr-dip-to-white-legacy" => "ocx-dip-to-white-legacy",
        "ocx-tr-directional-blur-transition" => "ocx-directional-blur-transition",
        "ocx-tr-earthquake" => "ocx-earthquake",
        "ocx-tr-film-dissolve" => "ocx-film-dissolve",
        "ocx-tr-film-dissolve-legacy" => "ocx-film-dissolve-legacy",
        "ocx-tr-film-roll" => "ocx-film-roll",
        "ocx-tr-flare" => "ocx-flare",
        "ocx-tr-flash" => "ocx-flash",
        "ocx-tr-flicker" => "ocx-flicker",
        "ocx-tr-flip-motion" => "ocx-flip-motion",
        "ocx-tr-flip-over" => "ocx-flip-over",
        "ocx-tr-fold-motion" => "ocx-fold-motion",
        "ocx-tr-frame" => "ocx-frame",
        "ocx-tr-glass" => "ocx-glass",
        "ocx-tr-glitch" => "ocx-glitch",
        "ocx-tr-glow" => "ocx-glow",
        "ocx-tr-gradient-wipe" => "ocx-gradient-wipe",
        "ocx-tr-grunge" => "ocx-grunge",
        "ocx-tr-inset" => "ocx-inset",
        "ocx-tr-iris-box" => "ocx-iris-box",
        "ocx-tr-iris-cross" => "ocx-iris-cross",
        "ocx-tr-iris-diamond" => "ocx-iris-diamond",
        "ocx-tr-iris-round" => "circle",
        "ocx-tr-kaleidoscope" => "ocx-kaleidoscope",
        "ocx-tr-lens-blur" => "ocx-lens-blur",
        "ocx-tr-light-leak" => "ocx-light-leak",
        "ocx-tr-light-sweep" => "ocx-light-sweep",
        "ocx-tr-linear-wipe" => "ocx-linear-wipe",
        "ocx-tr-liquid-distortion" => "ocx-liquid-distortion",
        "ocx-tr-louver" => "ocx-louver",
        "ocx-tr-luma-fade" => "ocx-luma-fade",
        "ocx-tr-mirror-transition" => "ocx-mirror-transition",
        "ocx-tr-morph-cut" => "ocx-cross-dissolve",
        "ocx-tr-mosaic-transition" => "ocx-mosaic-transition",
        "ocx-tr-motion-camera" => "ocx-motion-camera",
        "ocx-tr-motion-tween" => "ocx-motion-tween",
        "ocx-tr-neon-wipe" => "ocx-neon-wipe",
        "ocx-tr-non-additive-dissolve" => "ocx-non-additive-dissolve",
        "ocx-tr-page-peel" => "ocx-page-peel",
        "ocx-tr-page-turn" => "ocx-page-turn",
        "ocx-tr-panel-wipe" => "ocx-panel-wipe",
        "ocx-tr-phosphor" => "ocx-phosphor",
        "ocx-tr-plateau-wipe" => "ocx-plateau-wipe",
        "ocx-tr-pop-motion" => "ocx-pop-motion",
        "ocx-tr-pull-motion" => "ocx-pull-motion",
        "ocx-tr-push" => "ocx-push",
        "ocx-tr-push-legacy" => "ocx-push-legacy",
        "ocx-tr-radial-blur" => "ocx-radial-blur",
        "ocx-tr-radial-wipe" => "ocx-radial-wipe",
        "ocx-tr-radial-wipe-legacy" => "ocx-radial-wipe-legacy",
        "ocx-tr-ray" => "ocx-ray",
        "ocx-tr-roll" => "ocx-roll",
        "ocx-tr-roll-3d" => "ocx-roll-3d",
        "ocx-tr-shape-dissolve" => "ocx-shape-dissolve",
        "ocx-tr-shape-flow" => "ocx-shape-flow",
        "ocx-tr-slice" => "ocx-slice",
        "ocx-tr-slide" => "slide",
        "ocx-tr-slide-legacy" => "ocx-slide-legacy",
        "ocx-tr-soft-wipe" => "ocx-soft-wipe",
        "ocx-tr-solarize" => "ocx-solarize",
        "ocx-tr-spin-3d" => "ocx-spin-3d",
        "ocx-tr-spin-motion" => "ocx-spin-motion",
        "ocx-tr-spinback-3d" => "ocx-spinback-3d",
        "ocx-tr-split" => "ocx-split",
        "ocx-tr-split-legacy" => "ocx-split-legacy",
        "ocx-tr-spring-motion" => "ocx-spring-motion",
        "ocx-tr-star-wipe" => "ocx-star-wipe",
        "ocx-tr-stretch" => "ocx-stretch",
        "ocx-tr-stretch-wipe" => "ocx-stretch-wipe",
        "ocx-tr-stripe" => "ocx-stripe",
        "ocx-tr-text-animator" => "ocx-text-animator",
        "ocx-tr-travel-motion" => "ocx-travel-motion",
        "ocx-tr-tv-power" => "ocx-tv-power",
        "ocx-tr-typewriter" => "ocx-typewriter",
        "ocx-tr-venetian-blinds" => "ocx-venetian-blinds",
        "ocx-tr-vhs-damage" => "ocx-vhs-damage",
        "ocx-tr-vr-chroma-leaks" => "ocx-vr-chroma-leaks",
        "ocx-tr-vr-gradient-wipe" => "ocx-vr-gradient-wipe",
        "ocx-tr-vr-iris-wipe" => "ocx-vr-iris-wipe",
        "ocx-tr-vr-light-leaks" => "ocx-vr-light-leaks",
        "ocx-tr-vr-light-rays" => "ocx-vr-light-rays",
        "ocx-tr-vr-mobius-zoom" => "ocx-vr-mobius-zoom",
        "ocx-tr-vr-random-blocks" => "ocx-vr-random-blocks",
        "ocx-tr-vr-spherical-blur" => "ocx-vr-spherical-blur",
        "ocx-tr-wave" => "ocx-wave",
        "ocx-tr-whip" => "ocx-whip",
        "ocx-tr-whip-legacy" => "ocx-whip-legacy",
        "ocx-tr-wipe" => "wipe",
        "ocx-tr-zoom-blur" => "ocx-zoom-blur",
        "page-peel" => "ocx-page-peel",
        "page-turn" => "ocx-page-turn",
        "page_peel" => "ocx-page-peel",
        "page_turn" => "ocx-page-turn",
        "panel-wipe" => "ocx-panel-wipe",
        "panel_wipe" => "ocx-panel-wipe",
        "phosphor" => "ocx-phosphor",
        "pinwheel" => "ocx-pinwheel",
        "plateau-wipe" => "ocx-plateau-wipe",
        "plateau_wipe" => "ocx-plateau-wipe",
        "pop-motion" => "ocx-pop-motion",
        "pop_motion" => "ocx-pop-motion",
        "pull-motion" => "ocx-pull-motion",
        "pull_motion" => "ocx-pull-motion",
        "push" => "ocx-push",
        "push-legacy" => "ocx-push-legacy",
        "push_legacy" => "ocx-push-legacy",
        "radial-blur" => "ocx-radial-blur",
        "radial-wipe" => "ocx-radial-wipe",
        "radial-wipe-legacy" => "ocx-radial-wipe-legacy",
        "radial_blur" => "ocx-radial-blur",
        "radial_wipe" => "ocx-radial-wipe",
        "radial_wipe_legacy" => "ocx-radial-wipe-legacy",
        "random-blocks" => "ocx-random-blocks",
        "random-wipe" => "ocx-random-wipe",
        "ray" => "ocx-ray",
        "roll" => "ocx-roll",
        "roll-3d" => "ocx-roll-3d",
        "roll_3d" => "ocx-roll-3d",
        "shape-dissolve" => "ocx-shape-dissolve",
        "shape-flow" => "ocx-shape-flow",
        "shape_dissolve" => "ocx-shape-dissolve",
        "shape_flow" => "ocx-shape-flow",
        "slice" => "ocx-slice",
        "slide-legacy" => "ocx-slide-legacy",
        "slide_legacy" => "ocx-slide-legacy",
        "soft-wipe" => "ocx-soft-wipe",
        "soft_wipe" => "ocx-soft-wipe",
        "solarize" => "ocx-solarize",
        "spin-3d" => "ocx-spin-3d",
        "spin-motion" => "ocx-spin-motion",
        "spin_3d" => "ocx-spin-3d",
        "spin_motion" => "ocx-spin-motion",
        "spinback-3d" => "ocx-spinback-3d",
        "spinback_3d" => "ocx-spinback-3d",
        "spiral-boxes" => "ocx-spiral-boxes",
        "split" => "ocx-split",
        "split-legacy" => "ocx-split-legacy",
        "split_legacy" => "ocx-split-legacy",
        "spring-motion" => "ocx-spring-motion",
        "spring_motion" => "ocx-spring-motion",
        "star-wipe" => "ocx-star-wipe",
        "star_wipe" => "ocx-star-wipe",
        "stretch" => "ocx-stretch",
        "stretch-wipe" => "ocx-stretch-wipe",
        "stretch_wipe" => "ocx-stretch-wipe",
        "stripe" => "ocx-stripe",
        "text-animator" => "ocx-text-animator",
        "text_animator" => "ocx-text-animator",
        "travel-motion" => "ocx-travel-motion",
        "travel_motion" => "ocx-travel-motion",
        "tv-power" => "ocx-tv-power",
        "tv_power" => "ocx-tv-power",
        "typewriter" => "ocx-typewriter",
        "venetian-blinds" => "ocx-venetian-blinds",
        "venetian_blinds" => "ocx-venetian-blinds",
        "vhs-damage" => "ocx-vhs-damage",
        "vhs_damage" => "ocx-vhs-damage",
        "vr-chroma-leaks" => "ocx-vr-chroma-leaks",
        "vr-gradient-wipe" => "ocx-vr-gradient-wipe",
        "vr-iris-wipe" => "ocx-vr-iris-wipe",
        "vr-light-leaks" => "ocx-vr-light-leaks",
        "vr-light-rays" => "ocx-vr-light-rays",
        "vr-mobius-zoom" => "ocx-vr-mobius-zoom",
        "vr-random-blocks" => "ocx-vr-random-blocks",
        "vr-spherical-blur" => "ocx-vr-spherical-blur",
        "vr_chroma_leaks" => "ocx-vr-chroma-leaks",
        "vr_gradient_wipe" => "ocx-vr-gradient-wipe",
        "vr_iris_wipe" => "ocx-vr-iris-wipe",
        "vr_light_leaks" => "ocx-vr-light-leaks",
        "vr_light_rays" => "ocx-vr-light-rays",
        "vr_mobius_zoom" => "ocx-vr-mobius-zoom",
        "vr_random_blocks" => "ocx-vr-random-blocks",
        "vr_spherical_blur" => "ocx-vr-spherical-blur",
        "wave" => "ocx-wave",
        "wedge-wipe" => "ocx-wedge-wipe",
        "whip" => "ocx-whip",
        "whip-legacy" => "ocx-whip-legacy",
        "whip_legacy" => "ocx-whip-legacy",
        "zoom-blur" => "ocx-zoom-blur",
        "zoom_blur" => "ocx-zoom-blur",
        other => other,
    }
}

/// Returns true if this transition kind is PARITY-VERIFIED (faithful native
/// port with Preview-vs-Native MSE <= threshold evidence) and therefore
/// exportable. This is the EXPORT gate: implemented-but-unverified kinds are
/// deliberately excluded so an old project can never silently export a
/// best-effort approximation or a cross-dissolve substitution.
pub fn is_exportable_transition_kind(kind: &str) -> bool {
    VERIFIED_TRANSITION_KINDS.contains(&kind)
}

/// Validates that the native runtime can render `kind` with PARITY evidence.
/// Returns an error message carrying the kind and its family when the kind is
/// not parity-verified, so the export job fails loudly with
/// UNSUPPORTED_TRANSITION (instead of silently degrading).
pub fn validate_transition_supported(kind: &str) -> Result<(), String> {
    let kind = resolve_donor_transition_alias(kind);
    if is_exportable_transition_kind(kind) {
        Ok(())
    } else {
        let family = family_of(kind).unwrap_or("unknown");
        Err(format!(
            "UNSUPPORTED_TRANSITION kind='{}' family='{}' — not parity-verified for native export (Preview-vs-Native MSE gate); export must not silently degrade. stage=capability/parity",
            kind, family
        ))
    }
}

/// The single fail-closed export gate for transitions (PRA-03).
///
/// Given `(id, kind, timeline_location_ms)` for every transition in a
/// project/snapshot, returns one blocker string per transition that
/// [`validate_transition_supported`] rejects. Export preflight in BOTH
/// runtime paths (shell pipeline + WS job) must abort on any blocker before
/// rendering: an unverified kind must never reach dispatch, where
/// [`normalize_transition_kind`] would silently substitute cross-dissolve.
/// Preview does not use this gate (preview approximation is a display
/// choice; export substitution would corrupt the delivered file).
pub fn export_transition_blockers<'a>(
    transitions: impl IntoIterator<Item = (&'a str, &'a str, Option<f64>)>,
) -> Vec<String> {
    transitions
        .into_iter()
        .filter_map(|(id, kind, location_ms)| match validate_transition_supported(kind) {
            Ok(()) => None,
            Err(msg) => {
                let whereabouts = location_ms
                    .map(|ms| format!("at {ms:.0}ms"))
                    .unwrap_or_else(|| "at unknown timeline position".to_string());
                Some(format!(
                    "transition '{id}' (kind='{kind}') {whereabouts}: {msg}"
                ))
            }
        })
        .collect()
}

/// Transition kinds implemented by the CPU renderer's
/// `ner_renderer::apply_transition_pixel` (the per-pixel CPU fallback used
/// when the GPU path is unavailable). This is the single source of truth for
/// CPU transition coverage — the preflight/backend-selection registries and
/// the CI parity gate both derive from it, so a kind added to the editor
/// panel without a CPU implementation fails coverage checks instead of
/// silently degrading to cross-dissolve at export time.
///
/// IMPORTANT: a kind absent here still exports — `apply_transition_pixel`
/// logs a diagnostic and renders `FALLBACK_TRANSITION_KIND` (cross-dissolve).
/// Exports must never abort because of an unsupported transition.
pub const CPU_IMPLEMENTED_TRANSITION_KINDS: &[&str] = &[
    "ocx-additive-dissolve",
    "circle",
    "clockWipe",
    "ocx-cross-dissolve",
    "ocx-dip-to-black",
    "ocx-dip-to-white",
    "fade",
    "ocx-iris-box",
    "ocx-iris-cross",
    "ocx-iris-diamond",
    "iris-round",
    "ocx-page-peel",
    "ocx-page-turn",
    "ocx-push",
    "rectangle",
    "slide",
    "star",
    "wipe",
    "ocx-band-slide",
    "ocx-center-split",
    "ocx-checkerboard",
    "ocx-cross-zoom",
    "ocx-film-dissolve",
    "ocx-inset",
    "ocx-non-additive-dissolve",
    "ocx-pinwheel",
    "ocx-radial-wipe",
    "ocx-random-blocks",
    "ocx-random-wipe",
    "ocx-spiral-boxes",
    "ocx-wedge-wipe",
    "ocx-whip",
    "ocx-burn-alpha",
    "ocx-dip-to-color",
    "ocx-luma-fade",
    "ocx-linear-wipe",
    "ocx-soft-wipe",
    "ocx-star-wipe",
    "ocx-panel-wipe",
    "ocx-plateau-wipe",
    "ocx-stretch-wipe",
    "ocx-neon-wipe",
    "ocx-barn-doors",
    "ocx-vr-iris-wipe",
    "ocx-chaos",
    "ocx-earthquake",
    "ocx-flicker",
    "ocx-glass",
    "ocx-glitch",
    "ocx-grunge",
    "ocx-kaleidoscope",
    "ocx-liquid-distortion",
    "ocx-tv-power",
    "ocx-vhs-damage",
    "ocx-vr-chroma-leaks",
    "ocx-vr-light-leaks",
    "ocx-vr-gradient-wipe",
    "ocx-vr-light-rays",
    "ocx-vr-mobius-zoom",
    "ocx-vr-random-blocks",
    "ocx-vr-spherical-blur",
    "ocx-shape-dissolve",
    "ocx-shape-flow",
    "ocx-text-animator",
    "ocx-typewriter",
    "ocx-burn-chroma",
    "ocx-chroma-leak",
    "ocx-light-leak",
    "ocx-zoom-blur",
    "ocx-directional-blur-transition",
    "ocx-flare",
    "ocx-flash",
    "ocx-glow",
    "ocx-lens-blur",
    "ocx-light-sweep",
    "ocx-phosphor",
    "ocx-radial-blur",
    "ocx-ray",
    "ocx-solarize",
    "ocx-stripe",
    "ocx-venetian-blinds",
    "ocx-checker-wipe",
    "ocx-gradient-wipe",
    "ocx-split-legacy",
    "ocx-flip-over",
    "ocx-cube-spin",
    "ocx-blur-dissolve",
    "ocx-mosaic-transition",
    "ocx-cross-dissolve-legacy",
    "ocx-additive-dissolve-legacy",
    "ocx-film-dissolve-legacy",
    "ocx-dip-to-black-legacy",
    "ocx-dip-to-white-legacy",
    "ocx-clock-wipe-legacy",
    "ocx-radial-wipe-legacy",
    "ocx-push-legacy",
    "ocx-whip-legacy",
    "ocx-slide-legacy",
    "ocx-cross-zoom-legacy",
    "ocx-split",
    "ocx-roll",
    "ocx-roll-3d",
    "ocx-film-roll",
    "ocx-stretch",
    "ocx-block-motion",
    "ocx-flip-motion",
    "ocx-spin-3d",
    "ocx-spinback-3d",
    "ocx-fold-motion",
    "ocx-pop-motion",
    "ocx-pull-motion",
    "ocx-spin-motion",
    "ocx-spring-motion",
    "ocx-travel-motion",
    "ocx-frame",
    "ocx-louver",
    "ocx-mirror-transition",
    "ocx-slice",
    "ocx-wave",
    "ocx-motion-camera",
    "ocx-motion-tween",
];

/// Transition kinds that have a native CPU kernel but NO WGSL shader.
///
/// WHY THIS TIER EXISTS
/// -------------------
/// A donor transition can be ported faithfully to the CPU long before it has
/// a GPU counterpart. Such a kind is a FIRST-CLASS citizen, not a gap: the
/// export detects it and produces the donor's result, drawing the frames that
/// carry it on the CPU compositor while the rest of the timeline stays on the
/// GPU (see `renderer::pipeline::cpu_only_transition_in_frame`).
///
/// The list is the machine-checkable statement of "this kind is CPU-only".
/// It must be a SUBSET of [`CPU_IMPLEMENTED_TRANSITION_KINDS`] and
/// DISJOINT from `SUPPORTED_TRANSITION_KINDS` (which is the GPU-renderable
/// list). The CI gate `cpu_implemented_kinds_exist_in_gpu_lists` enforces
/// both invariants, so a kind cannot silently claim GPU support it does not
/// have, and cannot be CPU-only without saying so.
pub const CPU_ONLY_TRANSITION_KINDS: &[&str] = &[
    "ocx-burn-alpha",
    "ocx-dip-to-color",
    "ocx-luma-fade",
    "ocx-star-wipe",
                "ocx-barn-doors",
    "circle",
    "ocx-iris-box",
    "ocx-iris-diamond",
    "ocx-iris-cross",
    "ocx-inset",
    "ocx-radial-wipe",
    "clockWipe",
    "ocx-vr-iris-wipe",
                "ocx-glass",
    "ocx-glitch",
    "ocx-grunge",
    "ocx-kaleidoscope",
        "ocx-tv-power",
        "ocx-vr-chroma-leaks",
    "ocx-vr-light-leaks",
    "ocx-vr-gradient-wipe",
    "ocx-vr-light-rays",
    "ocx-vr-mobius-zoom",
    "ocx-vr-random-blocks",
    "ocx-vr-spherical-blur",
    "ocx-shape-dissolve",
        "ocx-text-animator",
    "ocx-typewriter",
        "ocx-chroma-leak",
    "ocx-light-leak",
    "ocx-cross-zoom",
    "ocx-zoom-blur",
    "ocx-directional-blur-transition",
    "ocx-flare",
    "ocx-flash",
    "ocx-glow",
    "ocx-lens-blur",
    "ocx-light-sweep",
    "ocx-phosphor",
    "ocx-radial-blur",
    "ocx-ray",
    "ocx-solarize",
    "ocx-stripe",
    "ocx-film-dissolve",
    "ocx-additive-dissolve",
    "ocx-dip-to-black",
    "ocx-dip-to-white",
    "wipe",
    "ocx-venetian-blinds",
    "ocx-checker-wipe",
    "ocx-gradient-wipe",
    "ocx-center-split",
    "ocx-split-legacy",
    "ocx-band-slide",
    "ocx-flip-over",
    "ocx-cube-spin",
    "ocx-page-turn",
    "ocx-blur-dissolve",
    "ocx-mosaic-transition",
    "ocx-non-additive-dissolve",
    "ocx-cross-dissolve-legacy",
    "ocx-additive-dissolve-legacy",
    "ocx-film-dissolve-legacy",
    "ocx-dip-to-black-legacy",
    "ocx-dip-to-white-legacy",
    "ocx-clock-wipe-legacy",
    "ocx-radial-wipe-legacy",
    "ocx-push-legacy",
    "ocx-whip-legacy",
    "ocx-slide-legacy",
    "ocx-cross-zoom-legacy",
    "ocx-push",
    "slide",
    "ocx-split",
    "ocx-whip",
    "ocx-roll",
    "ocx-roll-3d",
        "ocx-stretch",
            "ocx-spin-3d",
    "ocx-spinback-3d",
                        "ocx-travel-motion",
    "ocx-frame",
        "ocx-mirror-transition",
    "ocx-page-peel",
        "ocx-wave",
        ];

/// FX-3: map a Octavius panel kind (`fi-*`) to the donor/CPU spelling
/// the CPU coverage list uses (`fi-chaos` → `chaos`, `fi-mosaic-impact` →
/// `mosaic-transition`). Generic rule: strip the `fi-` prefix and the
/// `-impact` suffix; irregular names are tabled. `fi-blur-to-color` has
/// NO donor equivalent (GPU bespoke only) and maps to a spelling absent
/// from the CPU list, so coverage correctly reports it unimplemented.
/// Keep in sync with `ner_renderer::vendor::transitions::donor_id`.
pub fn fi_cpu_spelling(kind: &str) -> &str {
    match kind {
        "ocx-mosaic-impact" => "ocx-mosaic-transition",
        "ocx-glitch-2" => "ocx-glitch",
        "ocx-3d-roll" => "ocx-roll-3d",
        "ocx-3d-spin" => "ocx-spin-3d",
        "ocx-mirror-impact" => "ocx-mirror-transition",
        other => {
            let base = other.strip_prefix("fi-").unwrap_or(other);
            base.strip_suffix("-impact").unwrap_or(base)
        }
    }
}

/// Returns true if the CPU renderer has a dedicated implementation
/// for this transition kind (i.e. it does NOT degrade to cross-dissolve).
/// FX-3: `fi-*` kinds count when their donor spelling is CPU-implemented,
/// matching the renderer donor dispatch.
pub fn is_cpu_implemented_transition_kind(kind: &str) -> bool {
    CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&kind)
        || CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&fi_cpu_spelling(kind))
}

/// Returns true if the kind is CPU-only: it has a CPU kernel and no GPU
/// shader, so the frames carrying it are drawn by the CPU compositor
/// (`RenderPipeline` routes them per frame; the rest of the timeline stays on
/// the GPU).
pub fn is_cpu_only_transition_kind(kind: &str) -> bool {
    CPU_ONLY_TRANSITION_KINDS.contains(&kind)
}

/// Returns true when ONLY the CPU compositor can draw this kind.
///
/// Resolves the donor `_legacy` alias first, because the lists are keyed by the
/// canonical spelling while snapshots can carry the donor's.
pub fn transition_requires_cpu_renderer(kind: &str) -> bool {
    is_cpu_only_transition_kind(resolve_donor_transition_alias(kind))
}

pub use crate::transition_catalog::{capability_report, family_of, TransitionCapabilityReport};
