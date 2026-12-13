// Adopted Transitions — base kinds (dissolve/wipe/iris/slide/zoom/page-peel/VR immersive).
// Entries 1-27 of the 112-row catalogue, in the original build order.
// Split from the original adopted-transitions.ts (the re-export facade file keeps the import path stable).

import { partial, pending, ready } from "./defs";
import type { AdoptedTransitionDef } from "./types";

export const ADT_CAT_BASE: AdoptedTransitionDef[] = [
	// ── Ready: original-faithful kernels, preview + export render them ──
	ready(
		"ocx-tr-cross-dissolve",
		"Cross Dissolve",
		"Dissolve",
		"ocx-cross-dissolve",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-dip-to-black",
		"Dip to Black",
		"Dissolve",
		"ocx-dip-to-black",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),

	ready(
		"ocx-tr-non-additive-dissolve",
		"Non-Additive Dissolve",
		"Dissolve",
		"ocx-non-additive-dissolve",
		"" +
			"A is scaled by 2(1-p), B by 2p, and the BRIGHTER one wins. The original registers the id " +
			"in its Legacy list but ships a MODERN kernel, so it is a base kind, not an alias. " +
			"Also in the Transitions tab.",
	),

	ready(
		"ocx-tr-burn-alpha",
		"Burn Alpha",
		"Dissolve",
		"ocx-burn-alpha",
		"The dark areas of A and an fbm noise field burn through first, the burnt edge glows in burn_color, and B is revealed behind. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet. The export detects this (ner_evaluation::CPU_ONLY_TRANSITION_KINDS) and runs the project on the CPU backend, so the result is the original. The original definition defaults apply when the panel sends no params: burn_color [1.0, 0.45, 0.1], softness 25 %, seed 1.",
	),
	ready(
		"ocx-tr-dip-to-color",
		"Dip to Color",
		"Dissolve",
		"ocx-dip-to-color",
		"A holds the colour for a moment in the middle, dipping through it on the way in and out. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet. The export detects this (ner_evaluation::CPU_ONLY_TRANSITION_KINDS) and runs the project on the CPU backend, so the result is the original. The original definition defaults apply when the panel sends no params: color [0.85, 0.2, 0.2], hold 0 %.",
	),
	ready(
		"ocx-tr-luma-fade",
		"Luma Fade",
		"Dissolve",
		"ocx-luma-fade",
		"The wipe boundary follows the PERCEPTUAL LUMA of one of the two frames, with a soft edge. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet. The export detects this (ner_evaluation::CPU_ONLY_TRANSITION_KINDS) and runs the project on the CPU backend, so the result is the original. The original definition defaults apply when the panel sends no params: source 0 (Outgoing), softness 20 %, invert false.",
	),

	// ── Partial: applicable via the host kind, documented approximations ──
	ready(
		"ocx-tr-linear-wipe",
		"Linear Wipe",
		"Wipe",
		"ocx-linear-wipe",
		"The host's own `wipe` kind is a DIFFERENT transition (a directional reveal with no border), so this row names the original own kind.",
	),
	ready(
		"ocx-tr-clock-wipe",
		"Clock Wipe",
		"Wipe",
		"clockWipe",
		"The host's own arm had a hard edge and no border.",
	),
	ready(
		"ocx-tr-iris-round",
		"Iris Round",
		"Wipe",
		"circle",
		"NOTE the deliberate difference from the host's old arm: the original field is in PIXEL space, so on a 16:9 frame the reveal is an ellipse. That is the original behaviour and is kept.",
	),
	ready(
		"ocx-tr-push",
		"Push",
		"Transformers",
		"ocx-push",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-slide",
		"Slide",
		"Transformers",
		"slide",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-film-dissolve",
		"Film Dissolve",
		"Dissolve",
		"ocx-film-dissolve",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-whip",
		"Whip",
		"Transformers",
		"ocx-whip",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-cross-zoom",
		"Cross Zoom",
		"Lights",
		"ocx-cross-zoom",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-star-wipe",
		"Star Wipe",
		"Wipe",
		"ocx-star-wipe",
		"The host's own `star` kind is a fixed 5-point cosine star and is a DIFFERENT transition, so this row names the original own kind.",
	),
	ready(
		"ocx-tr-page-peel",
		"Page Peel",
		"Transformers",
		"ocx-page-peel",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),

	// ── The original remaining WIPE family ──
	ready(
		"ocx-tr-radial-wipe",
		"Radial Wipe",
		"Wipe",
		"ocx-radial-wipe",
		"Field wipe: a radial sweep from a corner, with feather, border and anti-aliasing.",
	),
	ready(
		"ocx-tr-iris-box",
		"Iris Box",
		"Wipe",
		"ocx-iris-box",
		"Field wipe: a rectangular reveal, with feather, border and anti-aliasing.",
	),
	ready(
		"ocx-tr-iris-diamond",
		"Iris Diamond",
		"Wipe",
		"ocx-iris-diamond",
		"Field wipe: a diamond reveal, with feather, border and anti-aliasing.",
	),
	ready(
		"ocx-tr-iris-cross",
		"Iris Cross",
		"Wipe",
		"ocx-iris-cross",
		"Field wipe: a cross-shaped reveal, with feather, border and anti-aliasing.",
	),
	ready(
		"ocx-tr-inset",
		"Inset",
		"Wipe",
		"ocx-inset",
		"Field wipe: the frame contracts towards a corner, with feather, border and anti-aliasing.",
	),
	ready(
		"ocx-tr-vr-iris-wipe",
		"VR Iris Wipe",
		"Wipe",
		"ocx-vr-iris-wipe",
		"Field wipe: a great-circle reveal on the equirectangular sphere, with softness and invert controls.",
	),

	// ── The original ported transitions ──
	ready(
		"ocx-tr-vr-chroma-leaks",
		"VR Chroma Leaks",
		"Immersive",
		"ocx-vr-chroma-leaks",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),

	ready(
		"ocx-tr-vr-gradient-wipe",
		"VR Gradient Wipe",
		"Immersive",
		"ocx-vr-gradient-wipe",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),

	ready(
		"ocx-tr-vr-random-blocks",
		"VR Random Blocks",
		"Immersive",
		"ocx-vr-random-blocks",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),

	ready(
		"ocx-tr-vr-spherical-blur",
		"VR Spherical Blur",
		"Immersive",
		"ocx-vr-spherical-blur",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),

	// ── The original remaining transitions (every id the original registers) ──
	ready(
		"ocx-tr-dip-to-white",
		"Dip to White",
		"Dissolve",
		"ocx-dip-to-white",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-additive-dissolve-legacy",
		"Additive Dissolve (Legacy)",
		"Dissolve",
		"ocx-additive-dissolve-legacy",
		"The original legacy arm renders DIFFERENTLY from the modern one - the original own test asserts it - so this is its own kind, not an alias of `additive_dissolve`. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
];
