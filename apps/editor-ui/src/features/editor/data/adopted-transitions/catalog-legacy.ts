// Adopted Transitions — donor legacy-kernel ports (transitions/legacy.rs; CPU-ONLY tiers).
// Entries 28-43 of the 112-row catalogue, in the donor's build order.
// Split from the original adopted-transitions.ts (the re-export facade file keeps the import path stable).

import { partial, pending, ready } from "./defs";
import type { AdoptedTransitionDef } from "./types";

export const ADT_CAT_LEGACY: AdoptedTransitionDef[] = [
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
];
