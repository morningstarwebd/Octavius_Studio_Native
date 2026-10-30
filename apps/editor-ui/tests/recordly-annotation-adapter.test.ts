/**
 * Annotation region ↔ timeline carrier adapter.
 *
 * Annotation spans are clip-local (the clock the preview overlay samples) while
 * carriers live on the absolute timeline, so the offset handling is the part
 * most likely to drift — it is pinned here together with the reconciliation
 * rules the panel depends on.
 */

import assert from "node:assert/strict";
import { describe, it } from "node:test";
import type { Clip } from "../src/features/editor/engine/engine-core";
import {
	ANNOTATION_CARRIER_DETAILS_KEY,
	annotationLabel,
	annotationRowTrackName,
	annotationToClip,
	annotationToTransform,
	carrierClipPositionToAnnotation,
	carrierClipToAnnotation,
	createAnnotationRegion,
	nextAnnotationTrackIndex,
	reconcileAnnotationCarriers,
} from "../src/features/editor/recordly/annotation-to-clip";
import { DEFAULT_ANNOTATION_STYLE } from "../src/features/editor/recordly/defaults";
import type { AnnotationRegion } from "../src/features/editor/recordly/types";

const CTX = {
	trackId: "track-top",
	canvasWidth: 1920,
	canvasHeight: 1080,
	clipStartMs: 1000,
};

const TEXT: AnnotationRegion = {
	id: "annotation-1",
	startMs: 500,
	endMs: 2500,
	type: "text",
	content: "Look here",
	textContent: "Look here",
	position: { x: 50, y: 50 },
	size: { width: 30, height: 20 },
	style: { ...DEFAULT_ANNOTATION_STYLE },
	zIndex: 3,
};

function carrier(clip: Partial<Clip> & { id: string }): Clip {
	return {
		trackId: CTX.trackId,
		type: "shape",
		name: "carrier",
		display: { from: 1500, to: 3500 },
		trim: { from: 0, to: 2000 },
		transform: {
			x: 288,
			y: 108,
			scaleX: 1,
			scaleY: 1,
			rotate: 0,
			opacity: 1,
			flipX: false,
			flipY: false,
			anchorX: 0.5,
			anchorY: 0.5,
		},
		details: { [ANNOTATION_CARRIER_DETAILS_KEY]: "annotation-1" },
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
		...clip,
	} as Clip;
}

describe("annotationToTransform", () => {
	it("maps the percentage box centre onto engine units", () => {
		// position 50/50 with a 30×20 box centres at 65%/60% of the canvas.
		assert.deepEqual(annotationToTransform(TEXT, 1920, 1080), {
			x: 288,
			y: 108,
		});
	});
});

describe("annotationToClip", () => {
	it("offsets the clip-local span by the owning clip start", () => {
		const clip = annotationToClip(TEXT, CTX);
		assert.equal(clip.id, TEXT.id);
		assert.equal(clip.type, "shape");
		assert.deepEqual(clip.display, { from: 1500, to: 3500 });
		assert.deepEqual(clip.trim, { from: 0, to: 2000 });
		assert.equal(clip.name, "Look here");
		assert.equal(
			clip.details?.[ANNOTATION_CARRIER_DETAILS_KEY],
			"annotation-1",
		);
	});

	it("keeps the carrier invisible in every renderer", () => {
		const clip = annotationToClip(TEXT, CTX);
		assert.equal(clip.details?.backgroundColor, "#00000000");
		assert.equal(clip.details?.shapeFill, "#00000000");
	});

	it("never builds a zero-length span", () => {
		const flat = { ...TEXT, startMs: 100, endMs: 100 };
		const clip = annotationToClip(flat, CTX);
		assert.equal(clip.display.to - clip.display.from, 1);
	});
});

describe("carrier back to region", () => {
	it("round-trips the span through the clip offset", () => {
		const clip = annotationToClip(TEXT, CTX);
		const back = carrierClipToAnnotation(clip, { ...TEXT, startMs: 0, endMs: 1 }, 1000);
		assert.equal(back.startMs, TEXT.startMs);
		assert.equal(back.endMs, TEXT.endMs);
	});

	it("round-trips a dragged position back to the percentage box", () => {
		const clip = annotationToClip(TEXT, CTX);
		const back = carrierClipPositionToAnnotation(clip, TEXT, 1920, 1080, 1000);
		assert.deepEqual(back.position, TEXT.position);
	});

	it("clamps a carrier dragged outside the canvas", () => {
		const clip = carrier({
			id: TEXT.id,
			transform: {
				...annotationToClip(TEXT, CTX).transform,
				x: 5000,
				y: -4000,
			},
		});
		const back = carrierClipPositionToAnnotation(clip, TEXT, 1920, 1080, 1000);
		assert.deepEqual(back.position, { x: 100, y: 0 });
	});
});

describe("reconcileAnnotationCarriers", () => {
	it("adds a carrier for every region that has none", () => {
		const plan = reconcileAnnotationCarriers([TEXT], [], CTX);
		assert.equal(plan.add.length, 1);
		assert.deepEqual(plan.update, []);
		assert.deepEqual(plan.remove, []);
	});

	it("is a no-op when the carrier already matches", () => {
		const existing = carrier({ ...annotationToClip(TEXT, CTX), id: TEXT.id });
		const plan = reconcileAnnotationCarriers([TEXT], [existing], CTX);
		assert.equal(plan.add.length, 0);
		assert.equal(plan.update.length, 0);
		assert.equal(plan.remove.length, 0);
	});

	it("updates in place when the region moved in time", () => {
		const existing = carrier({ id: TEXT.id });
		const moved = { ...TEXT, startMs: 800, endMs: 2800 };
		const plan = reconcileAnnotationCarriers([moved], [existing], CTX);
		assert.equal(plan.update.length, 1);
		assert.deepEqual(plan.update[0].display, { from: 1800, to: 3800 });
		// In-place update keeps the clip identity, so selection survives the edit.
		assert.equal(plan.update[0].id, TEXT.id);
	});

	it("removes carriers whose region disappeared", () => {
		const orphan = carrier({ id: "annotation-gone" });
		const plan = reconcileAnnotationCarriers([], [orphan], CTX);
		assert.deepEqual(plan.remove, ["annotation-gone"]);
	});

	it("carries the track change into the update", () => {
		const existing = carrier({ id: TEXT.id, trackId: "track-other" });
		const plan = reconcileAnnotationCarriers([TEXT], [existing], CTX);
		assert.equal(plan.update.length, 1);
		assert.equal(plan.update[0].trackId, CTX.trackId);
	});
});

describe("annotation rows", () => {
	it("starts a new row per annotation, like the reference editor", () => {
		assert.equal(nextAnnotationTrackIndex([]), 0);
		assert.equal(nextAnnotationTrackIndex([TEXT]), 1);
		assert.equal(
			nextAnnotationTrackIndex([
				{ ...TEXT, trackIndex: 0 },
				{ ...TEXT, id: "annotation-2", trackIndex: 2 },
			]),
			3,
		);
		assert.equal(nextAnnotationTrackIndex([{ ...TEXT, trackIndex: undefined }]), 1);
	});

	it("names dedicated lanes per row", () => {
		assert.equal(annotationRowTrackName(0), "Annotations 1");
		assert.equal(annotationRowTrackName(2), "Annotations 3");
		assert.equal(annotationRowTrackName(-4), "Annotations 1");
	});

	it("resolves each row to its own carrier track", () => {
		const rowOne = { ...TEXT, id: "annotation-row-1", trackIndex: 1 };
		const ctx = {
			...CTX,
			resolveTrackId: (row: number) =>
				row === 0 ? CTX.trackId : `annotations-${row}`,
		};
		assert.equal(annotationToClip(TEXT, ctx).trackId, CTX.trackId);
		assert.equal(annotationToClip(rowOne, ctx).trackId, "annotations-1");
	});

	it("moves an existing carrier to its row lane during reconcile", () => {
		const rowOne = { ...TEXT, trackIndex: 1 };
		const existing = carrier({ id: TEXT.id, trackId: CTX.trackId });
		const plan = reconcileAnnotationCarriers([rowOne], [existing], {
			...CTX,
			resolveTrackId: (row: number) => (row === 0 ? CTX.trackId : "annotations-1"),
		});
		assert.equal(plan.update.length, 1);
		assert.equal(plan.update[0].trackId, "annotations-1");
	});
});

describe("createAnnotationRegion", () => {
	it("seeds a text annotation with editable content and default style", () => {
		const region = createAnnotationRegion({
			startMs: 10.4,
			endMs: 1000.6,
			zIndex: 2,
		});
		assert.equal(region.type, "text");
		assert.equal(region.startMs, 10);
		assert.equal(region.endMs, 1001);
		assert.equal(region.textContent, "Enter text...");
		assert.deepEqual(region.size, { width: 30, height: 20 });
		assert.equal(region.zIndex, 2);
		assert.equal(region.figureData, undefined);
		assert.equal(region.blurIntensity, undefined);
	});

	it("never builds a zero-length span", () => {
		const region = createAnnotationRegion({ startMs: 500, endMs: 400, zIndex: 1 });
		assert.equal(region.endMs - region.startMs, 1);
	});

	it("adds the per-type payload for arrows and blurs", () => {
		const arrow = createAnnotationRegion({
			startMs: 0,
			endMs: 100,
			type: "figure",
			zIndex: 1,
		});
		assert.equal(arrow.figureData?.arrowDirection, "right");
		const blur = createAnnotationRegion({
			startMs: 0,
			endMs: 100,
			type: "blur",
			zIndex: 1,
		});
		assert.equal(blur.blurIntensity, 20);
	});
});

describe("annotationLabel", () => {
	it("falls back per type so the picker always shows something", () => {
		assert.equal(annotationLabel(TEXT), "Look here");
		assert.equal(
			annotationLabel({ ...TEXT, textContent: "", content: "" }),
			"Text",
		);
		assert.equal(annotationLabel({ ...TEXT, type: "image" }), "Image annotation");
		assert.equal(annotationLabel({ ...TEXT, type: "figure" }), "Arrow");
		assert.equal(annotationLabel({ ...TEXT, type: "blur" }), "Blur");
	});
});
