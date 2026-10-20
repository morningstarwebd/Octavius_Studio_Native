/**
 * color-workspace/native-compare-capability.ts
 *
 * Whether the Program Monitor can currently produce an UNGRADED render.
 *
 * The compare view needs two rasters of the SAME source frame: one with the
 * grade as authored and one without it. The browser render path can do that
 * (`grade="original"` drops the grade stack). The NATIVE path cannot: the
 * monitor draws `NativePreviewSurface` — the Rust renderer's output — and
 * there is no second, ungraded raster behind it. The `comparisonView` flag
 * is declared in TypeScript AND in the Rust effect registry and read by
 * NEITHER, so there is no shell-side switch either.
 *
 * The honest consequence: on the native path an "Original" half would show
 * the GRADED pixels under an "Original" label. A comparison that silently
 * compares nothing is worse than no comparison, so the compare view says
 * so instead.
 *
 * This module is the ONE place that answers the question, so the compare
 * view and its test cannot disagree about it.
 */

import { useEffect, useState } from "react";

import {
	getVisibleSharedPreviewActive,
	subscribeNativePreviewChange,
} from "../../player/native-preview";

/**
 * Is the native preview the monitor's sole raster right now?
 *
 * True means: the monitor shows native pixels, so no ungraded half can be
 * produced from it.
 */
export function nativePreviewIsSoleRaster(): boolean {
	return getVisibleSharedPreviewActive();
}

/**
 * The reactive form: re-renders when the native preview publishes or
 * clears a frame, so the indication appears and disappears with it.
 */
export function useNativePreviewIsSoleRaster(): boolean {
	const [active, setActive] = useState(nativePreviewIsSoleRaster);

	useEffect(() => {
		const sync = () => setActive(nativePreviewIsSoleRaster());
		sync();
		return subscribeNativePreviewChange(sync);
	}, []);

	return active;
}

/**
 * The message shown on an "Original" half that the current renderer cannot
 * produce.
 *
 * It names the CAUSE (the native preview is the only raster) and the
 * EFFECT (the half shows the graded picture), so the user is not left
 * guessing whether the grade did nothing.
 */
export const ORIGINAL_UNAVAILABLE_MESSAGE =
	"Original — unavailable in the native preview (this half shows the graded picture)";
