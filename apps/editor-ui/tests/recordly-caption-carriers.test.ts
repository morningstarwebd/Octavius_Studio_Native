/**
 * Caption cue ↔ timeline carrier adapter.
 *
 * Cue spans are clip-local (the clock the caption overlay samples) while
 * carriers live on the absolute timeline, so the offset handling is the part
 * most likely to drift. It is pinned here together with the reconciliation
 * rules the Captions panel depends on.
 */

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { Clip } from "../src/features/editor/engine/engine-core";
import {
	CAPTION_CARRIER_DETAILS_KEY,
	CAPTION_TRACK_NAME,
	DEFAULT_CUE_LENGTH_MS,
	captionLabel,
	captionToClip,
	cueAtPlayhead,
	reconcileCaptionCarriers,
} from "../src/features/editor/recordly/caption-to-clip";
import type { CaptionCue } from "../src/features/editor/recordly/types";

const CTX = { trackId: "track-captions", clipStartMs: 1000 };

const CUE: CaptionCue = {
	id: "caption-1",
	startMs: 500,
	endMs: 2500,
	text: "Hello\nworld",
};

function carrier(clip: Partial<Clip> & { id: string }): Clip {
	return {
		trackId: CTX.trackId,
		type: "shape",
		name: "carrier",
		display: { from: 1500, to: 3500 },
		trim: { from: 0, to: 2000 },
		transform: {
			x: 0,
			y: 0,
			scaleX: 1,
			scaleY: 1,
			rotate: 0,
			opacity: 1,
			flipX: false,
			flipY: false,
			anchorX: 0.5,
			anchorY: 0.5,
		},
		details: { [CAPTION_CARRIER_DETAILS_KEY]: CUE.id },
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
		...clip,
	} as Clip;
}

describe("cueAtPlayhead", () => {
	it("converts the absolute playhead into a clip-local span", () => {
		assert.deepEqual(cueAtPlayhead(2000, 1000, 10_000), {
			startMs: 1000,
			endMs: 1000 + DEFAULT_CUE_LENGTH_MS,
		});
	});

	it("clamps a playhead before the clip to its first millisecond", () => {
		assert.deepEqual(cueAtPlayhead(0, 5000, 10_000), {
			startMs: 0,
			endMs: DEFAULT_CUE_LENGTH_MS,
		});
	});

	it("keeps the span inside the clip duration near the end", () => {
		assert.deepEqual(cueAtPlayhead(19_900, 10_000, 10_000), {
			startMs: 9900,
			endMs: 10_000,
		});
	});

	it("never produces a zero-length span on a flat clip", () => {
		assert.deepEqual(cueAtPlayhead(0, 0, 1), { startMs: 0, endMs: 1 });
	});
});

describe("captionLabel", () => {
	it("uses the first line for the timeline strip", () => {
		assert.equal(captionLabel(CUE), "Hello");
	});

	it("falls back and truncates so the strip stays readable", () => {
		assert.equal(captionLabel({ ...CUE, text: "  \n " }), "Caption");
		const long = captionLabel({ ...CUE, text: "x".repeat(80) });
		assert.equal(long.length, 40);
		assert.ok(long.endsWith("..."));
	});
});

describe("captionToClip", () => {
	it("offsets the clip-local span by the owning clip start", () => {
		const clip = captionToClip(CUE, CTX);
		assert.equal(clip.id, CUE.id);
		assert.equal(clip.type, "shape");
		assert.equal(clip.trackId, CTX.trackId);
		assert.deepEqual(clip.display, { from: 1500, to: 3500 });
		assert.deepEqual(clip.trim, { from: 0, to: 2000 });
		assert.equal(clip.name, "Hello");
		assert.equal(clip.details?.[CAPTION_CARRIER_DETAILS_KEY], CUE.id);
	});

	it("keeps the carrier invisible and flagged in every renderer", () => {
		const clip = captionToClip(CUE, CTX);
		assert.equal(clip.details?.backgroundColor, "#00000000");
		assert.equal(clip.details?.shapeFill, "#00000000");
		assert.equal(clip.details?.recordlyCarrier, true);
	});

	it("never builds a zero-length span", () => {
		const flat = { ...CUE, startMs: 100, endMs: 100 };
		const clip = captionToClip(flat, CTX);
		assert.equal(clip.display.to - clip.display.from, 1);
	});
});

describe("reconcileCaptionCarriers", () => {
	it("adds a carrier for every cue that has none", () => {
		const plan = reconcileCaptionCarriers([CUE], [], CTX);
		assert.equal(plan.add.length, 1);
		assert.equal(plan.add[0].trackId, CTX.trackId);
		assert.deepEqual(plan.update, []);
		assert.deepEqual(plan.remove, []);
	});

	it("is idempotent when the carrier already matches", () => {
		const existing = carrier({ id: CUE.id, name: "Hello" });
		const plan = reconcileCaptionCarriers([CUE], [existing], CTX);
		assert.equal(plan.add.length, 0);
		assert.equal(plan.update.length, 0);
		assert.equal(plan.remove.length, 0);
	});

	it("updates in place when the cue was retimed or renamed", () => {
		const existing = carrier({ id: CUE.id });
		const moved = { ...CUE, startMs: 800, endMs: 2800, text: "Reworded" };
		const plan = reconcileCaptionCarriers([moved], [existing], CTX);
		assert.equal(plan.update.length, 1);
		assert.equal(plan.update[0].id, CUE.id);
		assert.deepEqual(plan.update[0].display, { from: 1800, to: 3800 });
		assert.equal(plan.update[0].name, "Reworded");
	});

	it("moves a carrier onto the caption lane", () => {
		const existing = carrier({ id: CUE.id, trackId: "track-footage" });
		const plan = reconcileCaptionCarriers([CUE], [existing], CTX);
		assert.equal(plan.update.length, 1);
		assert.equal(plan.update[0].trackId, CTX.trackId);
	});

	it("removes carriers whose cue disappeared", () => {
		const orphan = carrier({ id: "caption-gone" });
		const plan = reconcileCaptionCarriers([], [orphan], CTX);
		assert.deepEqual(plan.remove, ["caption-gone"]);
	});

	it("ignores clips that are not caption carriers", () => {
		const shape = carrier({
			id: "plain-shape",
			details: { backgroundColor: "#ff0000" },
		});
		const plan = reconcileCaptionCarriers([], [shape], CTX);
		assert.deepEqual(plan.remove, []);
	});
});

describe("caption lane", () => {
	it("has a stable name that does not collide with annotation lanes", () => {
		assert.equal(CAPTION_TRACK_NAME, "Captions");
	});
});
