/**
 * compare-view-native-capability.test.ts
 *
 * The compare view must not LABEL the graded picture "Original".
 *
 * The Program Monitor draws `NativePreviewSurface` — the Rust renderer's
 * output — and there is no second, ungraded raster behind it. The
 * `comparisonView` flag is declared in TypeScript AND in the Rust effect
 * registry and read by NEITHER, so there is no shell-side switch either.
 *
 * A comparison that silently compares nothing is worse than no comparison:
 * the user drags the divider, sees two identical pictures, and concludes
 * the grade does nothing. So on the native path the compare view SAYS the
 * ungraded half is unavailable, and names the cause.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";

import {
	ORIGINAL_UNAVAILABLE_MESSAGE,
} from "../src/features/editor/panels/color-workspace/native-compare-capability";

const SRC = join(
	process.cwd(),
	"src/features/editor/panels/color-workspace",
);

function source(file: string): string {
	return readFileSync(join(SRC, file), "utf8");
}

test("the unavailable message names the cause and the effect", () => {
	assert.match(
		ORIGINAL_UNAVAILABLE_MESSAGE,
		/unavailable in the native preview/i,
		"the message must say WHY the half is unavailable",
	);
	assert.match(
		ORIGINAL_UNAVAILABLE_MESSAGE,
		/graded picture/i,
		"the message must say what the half actually shows",
	);
});

test("the compare view renders the badge when the native path is the sole raster", () => {
	const surface = source("preview-surface.tsx");
	assert.match(
		surface,
		/useNativePreviewIsSoleRaster\(\)/,
		"the compare view must ask whether the native preview is the sole raster",
	);
	assert.match(
		surface,
		/originalUnavailable/,
		"the compare view must compute whether the ungraded half is unavailable",
	);
	assert.match(
		surface,
		/data-testid="original-unavailable-badge"/,
		"the badge must be identifiable by a test",
	);
	assert.match(
		surface,
		/ORIGINAL_UNAVAILABLE_MESSAGE/,
		"the badge must use the canonical message",
	);
});

test("the badge appears on EVERY compare mode that needs an ungraded half", () => {
	const surface = source("preview-surface.tsx");
	// "original", "sbs", "split" and "wipe" all show an "Original" half;
	// "grade" does not. The badge must be reachable from all four.
	const badgeUses = surface.match(/\{originalUnavailable && \(\s*<OriginalUnavailableBadge \/>/g);
	assert.ok(
		badgeUses !== null && badgeUses.length >= 4,
		`every compare mode with an Original half must carry the badge, found ${badgeUses?.length ?? 0}`,
	);
});

test("the capability question has ONE home", () => {
	// The question "can this renderer produce an ungraded half?" must not be
	// re-derived in the compare view — it lives in one module so the view
	// and its test cannot disagree.
	const capability = source("native-compare-capability.ts");
	assert.match(capability, /getVisibleSharedPreviewActive/);
	assert.match(capability, /subscribeNativePreviewChange/);

	const surface = source("preview-surface.tsx");
	assert.doesNotMatch(
		surface,
		/getVisibleSharedPreviewActive\(/,
		"the compare view must not reach past the capability module",
	);
});
