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
    "Plain linear mix (donor transitions/legacy.rs). Also in the Transitions tab.",
  ),
  ready(
    "dip_to_black",
    "Dip to Black",
    "Dissolve",
    "dip-to-black",
    "Identical opaque timing/curve (donor legacy.rs). Also in the Transitions tab.",
  ),

  // ── Partial: applicable via the host kind, documented approximations ──
  partial(
    "linear_wipe",
    "Wipe (donor Linear Wipe)",
    "Wipe",
    "wipe",
    "Edge position matches; host softness≈feather but drops border color/AA/angle.",
  ),
  partial(
    "clock_wipe",
    "Clock Wipe",
    "Wipe",
    "clockWipe",
    "Sweep geometry matches; host has no feather/border.",
  ),
  partial(
    "iris_round",
    "Iris Round",
    "Wipe",
    "circle",
    "Radius law matches; host is hard-edged with fixed center, no aspect/AA/border. Paneled as Circle.",
  ),
  partial(
    "push",
    "Push",
    "Slide",
    "push",
    "Boundary motion matches; host CPU ignores scroll offset/ease/blur (GPU path renders the offset).",
  ),
  partial(
    "slide",
    "Slide",
    "Slide",
    "slide",
    "Coverage matches; host drops ease_in_out.",
  ),
  partial(
    "film_dissolve",
    "Film Dissolve",
    "Dissolve",
    "film-dissolve",
    "Gamma-2.2 core matches; host adds printer lift/warmth/desat/exposure the donor lacks.",
  ),
  partial(
    "whip",
    "Whip",
    "Slide",
    "whip",
    "Push+blur concept matches; easing (sigmoid vs cubic) and kernel differ.",
  ),
  partial(
    "cross_zoom",
    "Cross Zoom",
    "Lights",
    "cross-zoom",
    "DIVERGENT: different zoom law plus host-only CA/exposure/dual-buffer blur. Donor port or rename queued.",
  ),
  partial(
    "star_wipe",
    "Star Wipe",
    "Wipe",
    "star",
    "DIVERGENT: host fixes a 5-point cosine star; donor takes points/inner/rotation. Donor params queued. No Transitions-tab entry — this panel supplies the duration-only def (the kernel consumes no other params).",
  ),
  partial(
    "page_peel",
    "Page Peel",
    "Transformers",
    "page-peel",
    "DIVERGENT: host is a square split + fake shadow; donor is a cylinder roll with corner/radius/back-face. Donor port queued.",
  ),

  // ── Pending kernels: disabled until the donor implementation lands ──
  // Dissolve
  pending("additive_dissolve", "Additive Dissolve", "Dissolve", "In Transitions tab; donor-faithful kernel not yet verified."),
  pending("blur_dissolve", "Blur Dissolve", "Dissolve", "Needs kernel: single-source zoom-blur dissolve (donor transitions/legacy.rs)."),
  ready(
    "burn_alpha",
    "Burn Alpha",
    "Dissolve",
    "burn-alpha",
    "Donor-faithful: vendor/transitions/dissolve.rs (donor transitions/dissolve.rs:24-42). The dark areas of A and an fbm noise field burn through first, the burnt edge glows in burn_color, and B is revealed behind.",
  ),
  ready(
    "dip_to_color",
    "Dip to Color",
    "Dissolve",
    "dip-to-color",
    "Donor-faithful: vendor/transitions/dissolve.rs (donor transitions/dissolve.rs:43-56). A holds the colour for a moment in the middle, dipping through it on the way in and out.",
  ),
  ready(
    "luma_fade",
    "Luma Fade",
    "Dissolve",
    "luma-fade",
    "Donor-faithful: vendor/transitions/dissolve.rs (donor transitions/dissolve.rs:57-68). The wipe boundary follows the PERCEPTUAL LUMA of one of the two frames, with a soft edge.",
  ),
  pending("morph_cut", "Morph Cut", "Dissolve", "Needs kernel: face/morph interpolation — research-grade, donor path is a blend."),
  pending("mosaic_transition", "Mosaic", "Dissolve", "Needs kernel: block-mosaic dissolve."),
  // Wipe
  pending("neon_wipe", "Neon Wipe", "Wipe", "Needs kernel: glowing-edge wipe."),
  pending("panel_wipe", "Panel Wipe", "Wipe", "Needs kernel: multi-panel wipe."),
  pending("plateau_wipe", "Plateau Wipe", "Wipe", "Needs kernel: plateau-field wipe."),
  pending("soft_wipe", "Soft Wipe", "Wipe", "Needs kernel: feathered field wipe (donor wipe.rs field_wipe)."),
  pending("stretch_wipe", "Stretch Wipe", "Wipe", "Needs kernel: stretch-field wipe."),
  // Slide
  pending("film_roll", "Film Roll", "Slide", "Needs kernel: rolling-film slide."),
  pending("roll", "Roll", "Slide", "Needs kernel: roll slide."),
  pending("roll_3d", "3D Roll", "Slide", "Needs kernel: 3D roll (donor motion.rs cards)."),
  pending("split", "Split", "Slide", "Needs kernel: split slide."),
  pending("stretch", "Stretch", "Slide", "Needs kernel: stretch slide."),
  // Lights (16-family; donor transitions/*, needs kernels)
  pending("burn_chroma", "Burn Chroma", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("chroma_leak", "Chroma Leak", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("directional_blur_transition", "Directional Blur", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("flare", "Flare", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("flash", "Flash", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("glow", "Glow", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("lens_blur", "Lens Blur", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("light_leak", "Light Leak", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("light_sweep", "Light Sweep", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("phosphor", "Phosphor", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("radial_blur", "Radial Blur", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("ray", "Ray", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("solarize", "Solarize", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("stripe", "Stripe", "Lights", "Needs kernel: Lights family not yet adopted."),
  pending("zoom_blur", "Zoom Blur", "Lights", "Needs kernel: Lights family not yet adopted."),
  // Text
  pending("text_animator", "Text Animator", "Text", "Needs kernel: Text family not yet adopted (text renderer exists; transition port queued)."),
  pending("typewriter", "Typewriter", "Text", "Needs kernel: Text family not yet adopted."),
  // Grunge
  pending("chaos", "Chaos", "Grunge", "Needs kernel: Grunge family not yet adopted."),
  pending("earthquake", "Earthquake", "Grunge", "Needs kernel: Grunge family not yet adopted."),
  pending("flicker", "Flicker", "Grunge", "Needs kernel: Grunge family not yet adopted."),
  pending("glass", "Glass", "Grunge", "Needs kernel: Grunge family not yet adopted."),
  pending("glitch", "Glitch", "Grunge", "Needs kernel: Grunge family not yet adopted."),
  pending("grunge", "Grunge", "Grunge", "Needs kernel: Grunge family not yet adopted."),
  pending("kaleidoscope", "Kaleidoscope", "Grunge", "Needs kernel: Grunge family not yet adopted."),
  pending("liquid_distortion", "Liquid Distortion", "Grunge", "Needs kernel: Grunge family not yet adopted."),
  pending("tv_power", "TV Power", "Grunge", "Needs kernel: Grunge family not yet adopted."),
  pending("vhs_damage", "VHS Damage", "Grunge", "Needs kernel: Grunge family not yet adopted."),
  // Animation
  pending("block_motion", "Block Motion", "Animation", "Needs kernel: Animation family not yet adopted."),
  pending("flip_motion", "Flip Motion", "Animation", "Needs kernel: Animation family not yet adopted."),
  pending("fold_motion", "Fold Motion", "Animation", "Needs kernel: Animation family not yet adopted."),
  pending("pop_motion", "Pop Motion", "Animation", "Needs kernel: Animation family not yet adopted."),
  pending("pull_motion", "Pull Motion", "Animation", "Needs kernel: Animation family not yet adopted."),
  pending("spin_motion", "Spin Motion", "Animation", "Needs kernel: Animation family not yet adopted."),
  pending("spring_motion", "Spring Motion", "Animation", "Needs kernel: Animation family not yet adopted."),
  pending("travel_motion", "Travel Motion", "Animation", "Needs kernel: Animation family not yet adopted."),
  // Transformers
  pending("frame", "Frame", "Transformers", "Needs kernel: Transformers family not yet adopted."),
  pending("louver", "Louver", "Transformers", "Needs kernel: Transformers family not yet adopted."),
  pending("mirror_transition", "Mirror", "Transformers", "Needs kernel: Transformers family not yet adopted."),
  pending("slice", "Slice", "Transformers", "Needs kernel: Transformers family not yet adopted."),
  pending("spin_3d", "3D Spin", "Transformers", "Needs kernel: Transformers family not yet adopted."),
  pending("spinback_3d", "3D Spinback", "Transformers", "Needs kernel: Transformers family not yet adopted."),
  pending("wave", "Wave", "Transformers", "Needs kernel: Transformers family not yet adopted."),
  // Smart
  pending("motion_camera", "Motion Camera", "Smart", "Needs kernel: Smart family not yet adopted (analysis infra, Phase 6)."),
  pending("motion_tween", "Motion Tween", "Smart", "Needs kernel: Smart family not yet adopted (analysis infra, Phase 6)."),
  pending("shape_dissolve", "Shape Dissolve", "Smart", "Needs kernel: Smart family not yet adopted."),
  pending("shape_flow", "Shape Flow", "Smart", "Needs kernel: Smart family not yet adopted."),
  // Immersive (donor transitions missing from the panel)
  pending("vr_light_leaks", "VR Light Leaks", "Immersive", "Needs kernel + 360 projection plumbing (Phase 8)."),
  pending("vr_light_rays", "VR Light Rays", "Immersive", "Needs kernel + 360 projection plumbing (Phase 8)."),
  pending("vr_mobius_zoom", "VR Mobius Zoom", "Immersive", "Needs kernel + 360 projection plumbing (Phase 8)."),
  // Legacy-family but real (not aliases): queued behind the families above
  pending("barn_doors", "Barn Doors", "Wipe", "Donor legacy family; kernel queued with the Wipe ports."),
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
