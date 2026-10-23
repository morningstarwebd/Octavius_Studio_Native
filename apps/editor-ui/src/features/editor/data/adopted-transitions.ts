/**
 * adopted-transitions.ts
 * ─────────────────────────────────────────────────────────────
 * The Adopted Transitions catalog (FINAL_PLAN_FOR_INTEGRATION.md Phase 4):
 * FilmCraft donor transitions browsable beside the existing Transitions
 * panel. Statuses are honest integration states, not marketing:
 *
 * - "ready": donor-faithful kernel vendored, dispatched on CPU, preflight
 *   covered, preview + export render it. Applicable from this panel.
 * - "partial": applicable today through its host kind, but the kernel is a
 *   documented approximation of the donor (`gap` says exactly what).
 * - "pending-kernel": no donor-faithful kernel yet. Disabled with the reason.
 *   Never applicable until the kernel lands — no silent substitution.
 *
 * Donor `_legacy` aliases and OBSOLETE families are folded into their base
 * kinds (see DONOR_MATRIX.md) and intentionally absent here.
 *
 * A transition joins "ready" only with: vendored donor source + dispatch +
 * preflight + tests + preview/export proof. Registry presence never counts.
 */

export type AdoptedTransitionStatus = "ready" | "partial" | "pending-kernel";

export interface AdoptedTransitionDef {
  /** FilmCraft donor id (`filmcraft-main/crates/project/src/vtransition.rs`). */
  donorId: string;
  name: string;
  /** Donor family. */
  group:
    | "Dissolve"
    | "Wipe"
    | "Slide"
    | "Lights"
    | "Text"
    | "Grunge"
    | "Animation"
    | "Transformers"
    | "Smart"
    | "Immersive";
  status: AdoptedTransitionStatus;
  /**
   * Host kind to apply for ready/partial rows. Ready rows name the adopted
   * kernel kind; partial rows name the existing panel kind.
   */
  hostKind?: string;
  /** For partial: exactly what differs from the donor. For pending: why. */
  note: string;
  defaultDurationMs?: number;
}

function ready(
  donorId: string,
  name: string,
  group: AdoptedTransitionDef["group"],
  hostKind: string,
  note: string,
  defaultDurationMs = 500,
): AdoptedTransitionDef {
  return { donorId, name, group, status: "ready", hostKind, note, defaultDurationMs };
}

function partial(
  donorId: string,
  name: string,
  group: AdoptedTransitionDef["group"],
  hostKind: string,
  note: string,
  defaultDurationMs = 500,
): AdoptedTransitionDef {
  return { donorId, name, group, status: "partial", hostKind, note, defaultDurationMs };
}

function pending(
  donorId: string,
  name: string,
  group: AdoptedTransitionDef["group"],
  note: string,
): AdoptedTransitionDef {
  return { donorId, name, group, status: "pending-kernel", note };
}

export const ADOPTED_TRANSITIONS: AdoptedTransitionDef[] = [
  // ── Ready: donor-faithful kernels, preview + export render them ──
    ready(
    "cross_dissolve",
    "Cross Dissolve",
    "Dissolve",
    "cross-dissolve",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - a plain mix in the donor's linear-light space. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "dip_to_black",
    "Dip to Black",
    "Dissolve",
    "dip-to-black",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - both clips fade through an opaque black. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),

  ready(
    "non_additive_dissolve",
    "Non-Additive Dissolve",
    "Dissolve",
    "non-additive-dissolve",
    "Donor-faithful: vendor/transitions/dissolve.rs (donor transitions/dissolve.rs:89-96). " +
      "A is scaled by 2(1-p), B by 2p, and the BRIGHTER one wins. The donor registers the id " +
      "in its Legacy list but ships a MODERN kernel, so it is a base kind, not an alias. " +
      "Also in the Transitions tab.",
  ),

  ready(
    "burn_alpha",
    "Burn Alpha",
    "Dissolve",
    "burn-alpha",
    "Donor-faithful: vendor/transitions/dissolve.rs (donor transitions/dissolve.rs:24-42). The dark areas of A and an fbm noise field burn through first, the burnt edge glows in burn_color, and B is revealed behind. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet. The export detects this (ner_evaluation::CPU_ONLY_TRANSITION_KINDS) and runs the project on the CPU backend, so the result is the donor's. The donor's definition defaults apply when the panel sends no params: burn_color [1.0, 0.45, 0.1], softness 25 %, seed 1.",
  ),
  ready(
    "dip_to_color",
    "Dip to Color",
    "Dissolve",
    "dip-to-color",
    "Donor-faithful: vendor/transitions/dissolve.rs (donor transitions/dissolve.rs:43-56). A holds the colour for a moment in the middle, dipping through it on the way in and out. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet. The export detects this (ner_evaluation::CPU_ONLY_TRANSITION_KINDS) and runs the project on the CPU backend, so the result is the donor's. The donor's definition defaults apply when the panel sends no params: color [0.85, 0.2, 0.2], hold 0 %.",
  ),
  ready(
    "luma_fade",
    "Luma Fade",
    "Dissolve",
    "luma-fade",
    "Donor-faithful: vendor/transitions/dissolve.rs (donor transitions/dissolve.rs:57-68). The wipe boundary follows the PERCEPTUAL LUMA of one of the two frames, with a soft edge. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet. The export detects this (ner_evaluation::CPU_ONLY_TRANSITION_KINDS) and runs the project on the CPU backend, so the result is the donor's. The donor's definition defaults apply when the panel sends no params: source 0 (Outgoing), softness 20 %, invert false.",
  ),

  // ── Partial: applicable via the host kind, documented approximations ──
    ready(
    "linear_wipe",
    "Linear Wipe",
    "Wipe",
    "linear-wipe",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) - the incoming clip appears where `field(x, y) < T(p)`, with the donor's feather, BORDER and anti-aliasing. The host's own `wipe` kind is a DIFFERENT transition (a directional reveal with no border), so this row names the donor's own kind.",
  ),
    ready(
    "clock_wipe",
    "Clock Wipe",
    "Wipe",
    "clockWipe",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) - a radial sweep from the `start` angle, with the donor's feather, BORDER and anti-aliasing. The host's own arm had a hard edge and no border.",
  ),
    ready(
    "iris_round",
    "Iris Round",
    "Wipe",
    "circle",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) - a circular reveal with the donor's feather, BORDER and anti-aliasing. NOTE the deliberate difference from the host's old arm: the donor's field is in PIXEL space, so on a 16:9 frame the reveal is an ellipse. That is the donor's behaviour and is kept.",
  ),
    ready(
    "push",
    "Push",
    "Transformers",
    "push",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Push. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "slide",
    "Slide",
    "Transformers",
    "slide",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Slide. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "film_dissolve",
    "Film Dissolve",
    "Dissolve",
    "film-dissolve",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - a mix in a gamma-2.2-like space, for a filmic, less-dippy dissolve. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "whip",
    "Whip",
    "Transformers",
    "whip",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Whip. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "cross_zoom",
    "Cross Zoom",
    "Lights",
    "cross-zoom",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Cross Zoom. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "star_wipe",
    "Star Wipe",
    "Wipe",
    "star-wipe",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) with the donor's star metric - `points` (3..24), `inner` (the inner radius as a percent) and `rotation`. The host's own `star` kind is a fixed 5-point cosine star and is a DIFFERENT transition, so this row names the donor's own kind.",
  ),
    ready(
    "page_peel",
    "Page Peel",
    "Transformers",
    "page-peel",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Page Peel. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),

  // ── The donor's remaining WIPE family ──
  ready(
    "radial_wipe",
    "Radial Wipe",
    "Wipe",
    "radial-wipe",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) - a radial sweep from a `corner`, with the donor's feather, BORDER and anti-aliasing.",
  ),
  ready(
    "iris_box",
    "Iris Box",
    "Wipe",
    "iris-box",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) - a rectangular reveal, with the donor's feather, BORDER and anti-aliasing.",
  ),
  ready(
    "iris_diamond",
    "Iris Diamond",
    "Wipe",
    "iris-diamond",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) - a diamond reveal, with the donor's feather, BORDER and anti-aliasing.",
  ),
  ready(
    "iris_cross",
    "Iris Cross",
    "Wipe",
    "iris-cross",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) - a cross-shaped reveal, with the donor's feather, BORDER and anti-aliasing.",
  ),
  ready(
    "inset",
    "Inset",
    "Wipe",
    "inset",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) - the frame contracts towards a `corner`, with the donor's feather, BORDER and anti-aliasing.",
  ),
  ready(
    "vr_iris_wipe",
    "VR Iris Wipe",
    "Wipe",
    "vr-iris-wipe",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) - a GREAT-CIRCLE reveal on the equirectangular sphere, with the donor's `softness` and `invert`.",
  ),

  // ── The donor's ported transitions ──
  ready(
    "vr_chroma_leaks",
    "VR Chroma Leaks",
    "Immersive",
    "vr-chroma-leaks",
    "Donor-faithful: the donor's IMMERSIVE VIDEO / SMART TOOLS / TEXT kernel (vendor/transitions/special.rs; donor transitions/special.rs) - VR Chroma Leaks. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),

  ready(
    "vr_gradient_wipe",
    "VR Gradient Wipe",
    "Immersive",
    "vr-gradient-wipe",
    "Donor-faithful: the donor's IMMERSIVE VIDEO / SMART TOOLS / TEXT kernel (vendor/transitions/special.rs; donor transitions/special.rs) - VR Gradient Wipe. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),

  ready(
    "vr_random_blocks",
    "VR Random Blocks",
    "Immersive",
    "vr-random-blocks",
    "Donor-faithful: the donor's IMMERSIVE VIDEO / SMART TOOLS / TEXT kernel (vendor/transitions/special.rs; donor transitions/special.rs) - VR Random Blocks. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),

  ready(
    "vr_spherical_blur",
    "VR Spherical Blur",
    "Immersive",
    "vr-spherical-blur",
    "Donor-faithful: the donor's IMMERSIVE VIDEO / SMART TOOLS / TEXT kernel (vendor/transitions/special.rs; donor transitions/special.rs) - VR Spherical Blur. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),

  // ── The donor's remaining transitions (every id the donor registers) ──
    ready(
    "dip_to_white",
    "Dip to White",
    "Dissolve",
    "dip-to-white",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - both clips fade through an opaque white. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "additive_dissolve_legacy",
    "Additive Dissolve (Legacy)",
    "Dissolve",
    "additive-dissolve-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) for `additive_dissolve`. The donor's legacy arm renders DIFFERENTLY from the modern one - the donor's own test asserts it - so this is its own kind, not an alias of `additive_dissolve`. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "clock_wipe_legacy",
    "Clock Wipe (Legacy)",
    "Transformers",
    "clock-wipe-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) for `clock_wipe`. The donor's legacy arm renders DIFFERENTLY from the modern one - the donor's own test asserts it - so this is its own kind, not an alias of `clock_wipe`. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "cross_dissolve_legacy",
    "Cross Dissolve (Legacy)",
    "Dissolve",
    "cross-dissolve-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) for `cross_dissolve`. The donor's legacy arm renders DIFFERENTLY from the modern one - the donor's own test asserts it - so this is its own kind, not an alias of `cross_dissolve`. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "cross_zoom_legacy",
    "Cross Zoom (Legacy)",
    "Transformers",
    "cross-zoom-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) for `cross_zoom`. The donor's legacy arm renders DIFFERENTLY from the modern one - the donor's own test asserts it - so this is its own kind, not an alias of `cross_zoom`. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "dip_to_black_legacy",
    "Dip to Black (Legacy)",
    "Dissolve",
    "dip-to-black-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) for `dip_to_black`. The donor's legacy arm renders DIFFERENTLY from the modern one - the donor's own test asserts it - so this is its own kind, not an alias of `dip_to_black`. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "dip_to_white_legacy",
    "Dip to White (Legacy)",
    "Dissolve",
    "dip-to-white-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) for `dip_to_white`. The donor's legacy arm renders DIFFERENTLY from the modern one - the donor's own test asserts it - so this is its own kind, not an alias of `dip_to_white`. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "film_dissolve_legacy",
    "Film Dissolve (Legacy)",
    "Dissolve",
    "film-dissolve-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) for `film_dissolve`. The donor's legacy arm renders DIFFERENTLY from the modern one - the donor's own test asserts it - so this is its own kind, not an alias of `film_dissolve`. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "push_legacy",
    "Push (Legacy)",
    "Transformers",
    "push-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) for `push`. The donor's legacy arm renders DIFFERENTLY from the modern one - the donor's own test asserts it - so this is its own kind, not an alias of `push`. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "radial_wipe_legacy",
    "Radial Wipe (Legacy)",
    "Transformers",
    "radial-wipe-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) for `radial_wipe`. The donor's legacy arm renders DIFFERENTLY from the modern one - the donor's own test asserts it - so this is its own kind, not an alias of `radial_wipe`. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "slide_legacy",
    "Slide (Legacy)",
    "Transformers",
    "slide-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) for `slide`. The donor's legacy arm renders DIFFERENTLY from the modern one - the donor's own test asserts it - so this is its own kind, not an alias of `slide`. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "whip_legacy",
    "Whip (Legacy)",
    "Transformers",
    "whip-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) for `whip`. The donor's legacy arm renders DIFFERENTLY from the modern one - the donor's own test asserts it - so this is its own kind, not an alias of `whip`. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),

    ready(
    "center_split",
    "Center Split",
    "Transformers",
    "center-split",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - the frame splits and the quadrants pull inwards. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "split_legacy",
    "Split (Legacy)",
    "Transformers",
    "split-legacy",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - the donor's LEGACY split - the donor's modern `split` is a different transition, so this alias is adopted as its own kind. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "wipe",
    "Wipe",
    "Transformers",
    "wipe",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - a directional reveal with an anti-aliased edge. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "band_slide",
    "Band Slide",
    "Transformers",
    "band-slide",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - alternating bands slide across the cut. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "checker_wipe",
    "Checker Wipe",
    "Transformers",
    "checker-wipe",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - a checkerboard of alternating blocks. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "cube_spin",
    "Cube Spin",
    "Transformers",
    "cube-spin",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - the frame swings in on a spinning cube. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "flip_over",
    "Flip Over",
    "Transformers",
    "flip-over",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - the frame flips over. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "gradient_wipe",
    "Gradient Wipe",
    "Transformers",
    "gradient-wipe",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - a diagonal gradient sweep. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "page_turn",
    "Page Turn",
    "Transformers",
    "page-turn",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - the frame folds away diagonally. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "venetian_blinds",
    "Venetian Blinds",
    "Transformers",
    "venetian-blinds",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - the frame opens like venetian blinds. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "neon_wipe",
    "Neon Wipe",
    "Wipe",
    "neon-wipe",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) plus a neon core and halo tinted with `color`, at `glow` width and `amount`. The donor's own kind - the host has no equivalent.",
  ),
    ready(
    "panel_wipe",
    "Panel Wipe",
    "Wipe",
    "panel-wipe",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) with the frame split into `panels` across the direction of travel. The donor's own kind - the host has no equivalent.",
  ),
    ready(
    "plateau_wipe",
    "Plateau Wipe",
    "Wipe",
    "plateau-wipe",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) over `plateaus` stepped bands. The donor's own kind - the host has no equivalent.",
  ),
    ready(
    "soft_wipe",
    "Soft Wipe",
    "Wipe",
    "soft-wipe",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) with the donor's 300 px default feather. The donor's own kind - the host has no equivalent.",
  ),
    ready(
    "stretch_wipe",
    "Stretch Wipe",
    "Wipe",
    "stretch-wipe",
    "Donor-faithful: the donor's own STRETCH kernel (vendor/transitions/wipe.rs; donor transitions/wipe.rs:198-215) - it smears the outgoing frame across a `stretch` band instead of revealing the incoming one. The donor's own kind - the host has no equivalent.",
  ),
    ready(
    "burn_chroma",
    "Burn Chroma",
    "Lights",
    "burn-chroma",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Burn Chroma. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "chroma_leak",
    "Chroma Leak",
    "Lights",
    "chroma-leak",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Chroma Leak. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "directional_blur_transition",
    "Directional Blur",
    "Lights",
    "directional-blur-transition",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Directional Blur. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "flare",
    "Flare",
    "Lights",
    "flare",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Flare. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "flash",
    "Flash",
    "Lights",
    "flash",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Flash. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "glow",
    "Glow",
    "Lights",
    "glow",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Glow. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "lens_blur",
    "Lens Blur",
    "Lights",
    "lens-blur",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Lens Blur. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "light_leak",
    "Light Leak",
    "Lights",
    "light-leak",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Light Leak. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "light_sweep",
    "Light Sweep",
    "Lights",
    "light-sweep",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Light Sweep. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "phosphor",
    "Phosphor",
    "Lights",
    "phosphor",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Phosphor. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "radial_blur",
    "Radial Blur",
    "Lights",
    "radial-blur",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Radial Blur. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "ray",
    "Ray",
    "Lights",
    "ray",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Ray. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "solarize",
    "Solarize",
    "Lights",
    "solarize",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Solarize. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "stripe",
    "Stripe",
    "Lights",
    "stripe",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Stripe. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "zoom_blur",
    "Zoom Blur",
    "Lights",
    "zoom-blur",
    "Donor-faithful: the donor's LIGHTS & BLURS kernel (vendor/transitions/lights.rs; donor transitions/lights.rs) - Zoom Blur. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "text_animator",
    "Text Animator",
    "Immersive",
    "text-animator",
    "Donor-faithful: the donor's IMMERSIVE VIDEO / SMART TOOLS / TEXT kernel (vendor/transitions/special.rs; donor transitions/special.rs) - Text Animator. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "typewriter",
    "Typewriter",
    "Immersive",
    "typewriter",
    "Donor-faithful: the donor's IMMERSIVE VIDEO / SMART TOOLS / TEXT kernel (vendor/transitions/special.rs; donor transitions/special.rs) - Typewriter. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "chaos",
    "Chaos",
    "Grunge",
    "chaos",
    "Donor-faithful: the donor's GRUNGE & DISTORT kernel (vendor/transitions/grunge.rs; donor transitions/grunge.rs) - Chaos. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "earthquake",
    "Earthquake",
    "Grunge",
    "earthquake",
    "Donor-faithful: the donor's GRUNGE & DISTORT kernel (vendor/transitions/grunge.rs; donor transitions/grunge.rs) - Earthquake. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "flicker",
    "Flicker",
    "Grunge",
    "flicker",
    "Donor-faithful: the donor's GRUNGE & DISTORT kernel (vendor/transitions/grunge.rs; donor transitions/grunge.rs) - Flicker. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "glass",
    "Glass",
    "Grunge",
    "glass",
    "Donor-faithful: the donor's GRUNGE & DISTORT kernel (vendor/transitions/grunge.rs; donor transitions/grunge.rs) - Glass. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "glitch",
    "Glitch",
    "Grunge",
    "glitch",
    "Donor-faithful: the donor's GRUNGE & DISTORT kernel (vendor/transitions/grunge.rs; donor transitions/grunge.rs) - Glitch. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "grunge",
    "Grunge",
    "Grunge",
    "grunge",
    "Donor-faithful: the donor's GRUNGE & DISTORT kernel (vendor/transitions/grunge.rs; donor transitions/grunge.rs) - Grunge. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "kaleidoscope",
    "Kaleidoscope",
    "Grunge",
    "kaleidoscope",
    "Donor-faithful: the donor's GRUNGE & DISTORT kernel (vendor/transitions/grunge.rs; donor transitions/grunge.rs) - Kaleidoscope. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "liquid_distortion",
    "Liquid Distortion",
    "Grunge",
    "liquid-distortion",
    "Donor-faithful: the donor's GRUNGE & DISTORT kernel (vendor/transitions/grunge.rs; donor transitions/grunge.rs) - Liquid Distortion. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "tv_power",
    "TV Power",
    "Grunge",
    "tv-power",
    "Donor-faithful: the donor's GRUNGE & DISTORT kernel (vendor/transitions/grunge.rs; donor transitions/grunge.rs) - TV Power. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "vhs_damage",
    "VHS Damage",
    "Grunge",
    "vhs-damage",
    "Donor-faithful: the donor's GRUNGE & DISTORT kernel (vendor/transitions/grunge.rs; donor transitions/grunge.rs) - VHS Damage. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "shape_dissolve",
    "Shape Dissolve",
    "Immersive",
    "shape-dissolve",
    "Donor-faithful: the donor's IMMERSIVE VIDEO / SMART TOOLS / TEXT kernel (vendor/transitions/special.rs; donor transitions/special.rs) - Shape Dissolve. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "shape_flow",
    "Shape Flow",
    "Immersive",
    "shape-flow",
    "Donor-faithful: the donor's IMMERSIVE VIDEO / SMART TOOLS / TEXT kernel (vendor/transitions/special.rs; donor transitions/special.rs) - Shape Flow. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "vr_light_leaks",
    "VR Light Leaks",
    "Immersive",
    "vr-light-leaks",
    "Donor-faithful: the donor's IMMERSIVE VIDEO / SMART TOOLS / TEXT kernel (vendor/transitions/special.rs; donor transitions/special.rs) - VR Light Leaks. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "vr_light_rays",
    "VR Light Rays",
    "Immersive",
    "vr-light-rays",
    "Donor-faithful: the donor's IMMERSIVE VIDEO / SMART TOOLS / TEXT kernel (vendor/transitions/special.rs; donor transitions/special.rs) - VR Light Rays. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "vr_mobius_zoom",
    "VR Mobius Zoom",
    "Immersive",
    "vr-mobius-zoom",
    "Donor-faithful: the donor's IMMERSIVE VIDEO / SMART TOOLS / TEXT kernel (vendor/transitions/special.rs; donor transitions/special.rs) - VR Mobius Zoom. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "barn_doors",
    "Barn Doors",
    "Wipe",
    "barn-doors",
    "Donor-faithful: the donor's FIELD WIPE (vendor/transitions/wipe.rs; donor transitions/wipe.rs) - the reveal opens from the centre outwards along the `orientation` axis. The donor's own kind - the host has no equivalent.",
  ),
    ready(
    "additive_dissolve",
    "Additive Dissolve",
    "Dissolve",
    "additive-dissolve",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - A is attenuated to 2(1-p) and B is boosted to 2p, so the overlap accumulates the highlights. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "blur_dissolve",
    "Blur Dissolve",
    "Dissolve",
    "blur-dissolve",
    "Donor-faithful: the donor's DISSOLVE kernel (vendor/transitions/dissolve.rs; donor transitions/dissolve.rs) - a single-source zoom-blur dissolve. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "morph_cut",
    "Morph Cut",
    "Dissolve",
    "cross-dissolve",
    "Donor-faithful: the donor's LEGACY kernel (vendor/transitions/legacy.rs; donor transitions/legacy.rs) - the donor's morph_cut IS a plain cross dissolve (donor transitions/legacy.rs:96; donor transitions/mod.rs:21 says so outright). CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "mosaic_transition",
    "Mosaic",
    "Dissolve",
    "mosaic-transition",
    "Donor-faithful: the donor's DISSOLVE kernel (vendor/transitions/dissolve.rs; donor transitions/dissolve.rs) - a block-mosaic dissolve. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),

    ready(
    "film_roll",
    "Film Roll",
    "Transformers",
    "film-roll",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Film Roll. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "roll",
    "Roll",
    "Transformers",
    "roll",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Roll. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "roll_3d",
    "3D Roll",
    "Transformers",
    "roll-3d",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - 3D Roll. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "split",
    "Split",
    "Transformers",
    "split",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Split. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "stretch",
    "Stretch",
    "Transformers",
    "stretch",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Stretch. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
  // Lights (16-family; donor transitions/*, needs kernels)
  // Text
  // Grunge
  // Animation
    ready(
    "block_motion",
    "Block Motion",
    "Transformers",
    "block-motion",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Block Motion. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "flip_motion",
    "Flip Motion",
    "Transformers",
    "flip-motion",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Flip Motion. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "fold_motion",
    "Fold Motion",
    "Transformers",
    "fold-motion",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Fold Motion. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "pop_motion",
    "Pop Motion",
    "Transformers",
    "pop-motion",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Pop Motion. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "pull_motion",
    "Pull Motion",
    "Transformers",
    "pull-motion",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Pull Motion. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "spin_motion",
    "Spin Motion",
    "Transformers",
    "spin-motion",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Spin Motion. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "spring_motion",
    "Spring Motion",
    "Transformers",
    "spring-motion",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Spring Motion. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "travel_motion",
    "Travel Motion",
    "Transformers",
    "travel-motion",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Travel Motion. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
  // Transformers
    ready(
    "frame",
    "Frame",
    "Transformers",
    "frame",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Frame. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "louver",
    "Louver",
    "Transformers",
    "louver",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Louver. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "mirror_transition",
    "Mirror",
    "Transformers",
    "mirror-transition",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Mirror. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "slice",
    "Slice",
    "Transformers",
    "slice",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Slice. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "spin_3d",
    "3D Spin",
    "Transformers",
    "spin-3d",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - 3D Spin. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "spinback_3d",
    "3D Spinback",
    "Transformers",
    "spinback-3d",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - 3D Spinback. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "wave",
    "Wave",
    "Transformers",
    "wave",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Wave. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
  // Smart
    ready(
    "motion_camera",
    "Motion Camera",
    "Transformers",
    "motion-camera",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Motion Camera. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
    ready(
    "motion_tween",
    "Motion Tween",
    "Transformers",
    "motion-tween",
    "Donor-faithful: the donor's MOTION kernel (vendor/transitions/motion.rs; donor transitions/motion.rs) - Motion Tween. CPU-ONLY tier: a donor-faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
  ),
  // Immersive (donor transitions missing from the panel)
  // Legacy-family but real (not aliases): queued behind the families above
];

export const ADOPTED_TRANSITION_GROUPS: AdoptedTransitionDef["group"][] = [
  "Dissolve",
  "Wipe",
  "Slide",
  "Lights",
  "Text",
  "Grunge",
  "Animation",
  "Transformers",
  "Smart",
  "Immersive",
];

export function getAdoptedTransition(donorId: string): AdoptedTransitionDef | undefined {
  return ADOPTED_TRANSITIONS.find((t) => t.donorId === donorId);
}

export function getAdoptedByGroup(
  group: AdoptedTransitionDef["group"],
): AdoptedTransitionDef[] {
  return ADOPTED_TRANSITIONS.filter((t) => t.group === group);
}

export function adoptedReadyCount(): { ready: number; partial: number; pending: number } {
  return {
    ready: ADOPTED_TRANSITIONS.filter((t) => t.status === "ready").length,
    partial: ADOPTED_TRANSITIONS.filter((t) => t.status === "partial").length,
    pending: ADOPTED_TRANSITIONS.filter((t) => t.status === "pending-kernel").length,
  };
}
