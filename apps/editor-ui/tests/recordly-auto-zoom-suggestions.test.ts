/**
 * Auto-zoom suggestions (the "Suggest from clicks" action in the panel).
 *
 * Pinned here because `ui/camera-regions-panel.tsx` appends exactly this result
 * set through `setZoomRegionsCommand` — the numbers below are what lands on the
 * timeline.
 */

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { CursorInteractionCandidate } from "../src/features/editor/recordly/auto-zoom-detection";
import {
	CLICK_CLUSTER_MERGE_GAP_MS,
	CLICK_CLUSTER_PAD_MS,
	buildClickClusters,
	buildInteractionZoomSuggestions,
} from "../src/features/editor/recordly/auto-zoom-suggestions";
import type { CursorTelemetryPoint } from "../src/features/editor/recordly/types";

function move(timeMs: number, cx: number, cy: number): CursorTelemetryPoint {
	return { timeMs, cx, cy, interactionType: "move" };
}

function click(timeMs: number, cx: number, cy: number): CursorTelemetryPoint {
	return { timeMs, cx, cy, interactionType: "click" };
}

function cand(
	centerTimeMs: number,
	cx: number,
	cy: number,
	strength = 900,
): CursorInteractionCandidate {
	return {
		kind: "click-like",
		source: "explicit",
		centerTimeMs,
		focus: { cx, cy },
		strength,
	};
}

const TEN_SECONDS = 10_000;

describe("buildInteractionZoomSuggestions", () => {
	it("turns each click cluster into a padded window centred on the pointer", () => {
		const result = buildInteractionZoomSuggestions({
			cursorTelemetry: [
				move(0, 0.1, 0.1),
				click(2000, 0.3, 0.4),
				move(5000, 0.5, 0.5),
				click(8000, 0.7, 0.2),
			],
			totalMs: TEN_SECONDS,
			defaultDurationMs: 1200,
		});
		assert.equal(result.status, "ok");
		assert.deepEqual(result.suggestions, [
			{
				start: 2000 - CLICK_CLUSTER_PAD_MS,
				end: 2000 + CLICK_CLUSTER_PAD_MS,
				focus: { cx: 0.3, cy: 0.4 },
			},
			{
				start: 8000 - CLICK_CLUSTER_PAD_MS,
				end: 8000 + CLICK_CLUSTER_PAD_MS,
				focus: { cx: 0.7, cy: 0.2 },
			},
		]);
	});

	it("merges clicks closer than the cluster gap into one window", () => {
		const result = buildInteractionZoomSuggestions({
			cursorTelemetry: [click(2000, 0.3, 0.4), click(2000 + 1000, 0.9, 0.9)],
			totalMs: TEN_SECONDS,
			defaultDurationMs: 1200,
		});
		assert.equal(result.suggestions.length, 1);
		const only = result.suggestions[0];
		assert.equal(only.start, 1500);
		assert.equal(only.end, 3500);
		// Both clicks carry the same base strength, so the first cluster member wins.
		assert.deepEqual(only.focus, { cx: 0.3, cy: 0.4 });
	});

	it("splits clicks further apart than the cluster gap", () => {
		const far = CLICK_CLUSTER_MERGE_GAP_MS + 1;
		const clusters = buildClickClusters(
			[cand(0, 0, 0), cand(far, 1, 1)],
			CLICK_CLUSTER_MERGE_GAP_MS,
		);
		assert.equal(clusters.length, 2);
	});

	it("picks the strongest click in a cluster as the focus", () => {
		const clusters = buildClickClusters(
			[cand(1000, 0.1, 0.1, 900), cand(1500, 0.8, 0.7, 1500), cand(2000, 0.2, 0.2, 1200)],
			CLICK_CLUSTER_MERGE_GAP_MS,
		);
		assert.equal(clusters.length, 1);
		assert.deepEqual(clusters[0].focus, { cx: 0.8, cy: 0.7 });
		assert.deepEqual(
			[clusters[0].firstMs, clusters[0].lastMs],
			[1000, 2000],
		);
	});

	it("clamps the padded window to the clip instead of overflowing it", () => {
		const result = buildInteractionZoomSuggestions({
			cursorTelemetry: [click(100, 0.2, 0.2), click(9900, 0.6, 0.6)],
			totalMs: TEN_SECONDS,
			defaultDurationMs: 1200,
		});
		assert.deepEqual(
			result.suggestions.map((suggestion) => [suggestion.start, suggestion.end]),
			[
				[0, 600],
				[9400, 10_000],
			],
		);
	});

	it("skips a cluster that overlaps a reserved span and reports no slots", () => {
		const reserved = [{ start: 1000, end: 3000 }];
		const result = buildInteractionZoomSuggestions({
			cursorTelemetry: [click(2000, 0.3, 0.4)],
			totalMs: TEN_SECONDS,
			defaultDurationMs: 1200,
			reservedSpans: reserved,
		});
		assert.equal(result.status, "no-slots");
		assert.deepEqual(result.suggestions, []);
	});

	it("keeps the non-overlapping clusters", () => {
		const result = buildInteractionZoomSuggestions({
			cursorTelemetry: [click(2000, 0.3, 0.4), click(6000, 0.5, 0.5)],
			totalMs: TEN_SECONDS,
			defaultDurationMs: 1200,
			reservedSpans: [{ start: 1000, end: 3000 }],
		});
		assert.equal(result.status, "ok");
		assert.equal(result.suggestions.length, 1);
		assert.equal(result.suggestions[0].start, 5500);
	});

	it("reports empty, move-only and zero-length input distinctly", () => {
		const base = { totalMs: TEN_SECONDS, defaultDurationMs: 1200 };
		assert.equal(
			buildInteractionZoomSuggestions({ ...base, cursorTelemetry: [] }).status,
			"no-telemetry",
		);
		assert.equal(
			buildInteractionZoomSuggestions({
				...base,
				cursorTelemetry: [move(0, 0.1, 0.1), move(1000, 0.2, 0.2)],
			}).status,
			"no-interactions",
		);
		assert.equal(
			buildInteractionZoomSuggestions({
				...base,
				totalMs: 0,
				cursorTelemetry: [click(2000, 0.3, 0.3)],
			}).status,
			"no-slots",
		);
	});

	it("accepts a lone click sample as a suggestion source", () => {
		const result = buildInteractionZoomSuggestions({
			cursorTelemetry: [click(4000, 0.25, 0.75)],
			totalMs: TEN_SECONDS,
			defaultDurationMs: 1200,
		});
		assert.equal(result.status, "ok");
		assert.deepEqual(result.suggestions[0].focus, { cx: 0.25, cy: 0.75 });
	});

	it("ignores non-finite samples and clamps coordinates into 0..1", () => {
		const result = buildInteractionZoomSuggestions({
			cursorTelemetry: [
				{ timeMs: Number.NaN, cx: 0.5, cy: 0.5, interactionType: "click" },
				{ timeMs: 3000, cx: 1.8, cy: -0.4, interactionType: "click" },
			],
			totalMs: TEN_SECONDS,
			defaultDurationMs: 1200,
		});
		assert.equal(result.suggestions.length, 1);
		assert.deepEqual(result.suggestions[0].focus, { cx: 1, cy: 0 });
	});

	it("returns clusters sorted by start time", () => {
		const result = buildInteractionZoomSuggestions({
			cursorTelemetry: [click(7000, 0.1, 0.1), click(2000, 0.2, 0.2)],
			totalMs: TEN_SECONDS,
			defaultDurationMs: 1200,
		});
		assert.deepEqual(
			result.suggestions.map((suggestion) => suggestion.start),
			[1500, 6500],
		);
	});
});
