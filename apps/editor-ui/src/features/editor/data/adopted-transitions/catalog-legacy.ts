// Adopted Transitions — original legacy-kernel ports (transitions/legacy.rs; CPU-ONLY tiers).
// Entries 28-43 of the 112-row catalogue, in the original build order.
// Split from the original adopted-transitions.ts (the re-export facade file keeps the import path stable).

import { partial, pending, ready } from "./defs";
import type { AdoptedTransitionDef } from "./types";

export const ADT_CAT_LEGACY: AdoptedTransitionDef[] = [
	ready(
		"ocx-tr-clock-wipe-legacy",
		"Clock Wipe (Legacy)",
		"Transformers",
		"ocx-clock-wipe-legacy",
		"The original legacy arm renders DIFFERENTLY from the modern one - the original own test asserts it - so this is its own kind, not an alias of `clock_wipe`. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-cross-dissolve-legacy",
		"Cross Dissolve (Legacy)",
		"Dissolve",
		"ocx-cross-dissolve-legacy",
		"The original legacy arm renders DIFFERENTLY from the modern one - the original own test asserts it - so this is its own kind, not an alias of `cross_dissolve`. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-cross-zoom-legacy",
		"Cross Zoom (Legacy)",
		"Transformers",
		"ocx-cross-zoom-legacy",
		"The original legacy arm renders DIFFERENTLY from the modern one - the original own test asserts it - so this is its own kind, not an alias of `cross_zoom`. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-dip-to-black-legacy",
		"Dip to Black (Legacy)",
		"Dissolve",
		"ocx-dip-to-black-legacy",
		"The original legacy arm renders DIFFERENTLY from the modern one - the original own test asserts it - so this is its own kind, not an alias of `dip_to_black`. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-dip-to-white-legacy",
		"Dip to White (Legacy)",
		"Dissolve",
		"ocx-dip-to-white-legacy",
		"The original legacy arm renders DIFFERENTLY from the modern one - the original own test asserts it - so this is its own kind, not an alias of `dip_to_white`. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-film-dissolve-legacy",
		"Film Dissolve (Legacy)",
		"Dissolve",
		"ocx-film-dissolve-legacy",
		"The original legacy arm renders DIFFERENTLY from the modern one - the original own test asserts it - so this is its own kind, not an alias of `film_dissolve`. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-push-legacy",
		"Push (Legacy)",
		"Transformers",
		"ocx-push-legacy",
		"The original legacy arm renders DIFFERENTLY from the modern one - the original own test asserts it - so this is its own kind, not an alias of `push`. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-radial-wipe-legacy",
		"Radial Wipe (Legacy)",
		"Transformers",
		"ocx-radial-wipe-legacy",
		"The original legacy arm renders DIFFERENTLY from the modern one - the original own test asserts it - so this is its own kind, not an alias of `radial_wipe`. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-slide-legacy",
		"Slide (Legacy)",
		"Transformers",
		"ocx-slide-legacy",
		"The original legacy arm renders DIFFERENTLY from the modern one - the original own test asserts it - so this is its own kind, not an alias of `slide`. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-whip-legacy",
		"Whip (Legacy)",
		"Transformers",
		"ocx-whip-legacy",
		"The original legacy arm renders DIFFERENTLY from the modern one - the original own test asserts it - so this is its own kind, not an alias of `whip`. CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),

	ready(
		"ocx-tr-center-split",
		"Center Split",
		"Transformers",
		"ocx-center-split",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-split-legacy",
		"Split (Legacy)",
		"Transformers",
		"ocx-split-legacy",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-wipe",
		"Wipe",
		"Transformers",
		"wipe",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-band-slide",
		"Band Slide",
		"Transformers",
		"ocx-band-slide",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
	ready(
		"ocx-tr-checker-wipe",
		"Checker Wipe",
		"Transformers",
		"ocx-checker-wipe",
		"CPU-ONLY tier: a faithful CPU kernel with no WGSL shader yet, so the export runs the project on the CPU backend and the preview and the export render the SAME algorithm.",
	),
];
