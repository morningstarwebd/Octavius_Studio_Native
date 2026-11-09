// Adopted Transitions — base kinds (dissolve/wipe/iris/slide/zoom/page-peel/VR immersive).
// Entries 1-27 of the 112-row catalogue, in the donor's build order.
// Split from the original adopted-transitions.ts (the re-export facade file keeps the import path stable).

import { partial, pending, ready } from "./defs";
import type { AdoptedTransitionDef } from "./types";

export const ADT_CAT_BASE: AdoptedTransitionDef[] = [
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
];
