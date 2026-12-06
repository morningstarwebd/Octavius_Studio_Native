/**
 * PRA-05: timeline drop placement correctness.
 *
 * Contract: source range (trim) and timeline insertion position are
 * independent axes. Scroll/zoom change only the px→ms conversion of the
 * drop point; they must never change the intended source range. Empty and
 * newly-created tracks must honor the drop position (regression: gap-fit
 * fell through to 0 on empty tracks, so a drop at +400px landed at the
 * origin — the runtime-reproduced half of the §9.8 anomaly).
 *
 * Run with: node --import tsx --test tests/timeline-drop-placement.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	engineStore,
	createEmptyProject,
	type UploadedFile,
} from "../src/features/editor/engine/engine-core";
import { addClip } from "../src/features/editor/engine/commands";
import { addFileToTimeline, resolveGapFitStartMs } from "../src/store/upload-store";
import { prepareMediaDrop } from "../src/features/editor/timeline/timeline-media-drop";

function resetProject(): string {
	const project = createEmptyProject();
	engineStore.dispatch({ type: "LOAD_PROJECT", payload: { project } } as any);
	return Object.values(project.tracks).find((track) => track.type === "video")!.id;
}

function makeClip(id: string, trackId: string, from: number, to: number) {
	return {
		id, type: "video" as const, trackId, name: "Existing", assetId: "existing",
		display: { from, to }, trim: { from: 0, to: to - from },
		transform: { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 },
		details: { src: "asset://localhost/existing.mp4", width: 1920, height: 1080, name: "Existing" },
		appliedEffects: [], effectIds: [], keyframeIds: [],
	} as any;
}

const upload = (id: string): UploadedFile => ({
	id, fileName: "source.mov", filePath: "source.mov", fileSize: 1024,
	contentType: "video/mp4", type: "video", objectUrl: "asset://localhost/source.mov",
	status: "completed", progress: 100, createdAt: Date.now(), duration: 10,
	width: 1920, height: 1080, fps: 30,
});

const placedByAsset = (assetId: string) =>
	Object.values(engineStore.getState().clips).find((clip) => clip.assetId === assetId);

test("gapFit on an empty target track honors the drop position and preserves trim", async () => {
	const trackId = resetProject();
	const result = await addFileToTimeline(
		upload("pra05-empty-target"),
		trackId,
		4000,
		{ sourceInMs: 2000, sourceOutMs: 8000 },
		"gapFit",
	);
	assert.equal(result.success, true, result.error ?? "placement failed");
	const placed = placedByAsset("pra05-empty-target");
	assert.ok(placed);
	assert.equal(placed.display.from, 4000, "drop position must be honored on an empty track");
	assert.equal(placed.display.to, 10000);
	assert.deepEqual(placed.trim, { from: 2000, to: 8000 }, "source range must be preserved verbatim");
	assert.equal((placed as any).insertionIn, 2000);
	assert.equal((placed as any).insertionOut, 8000);
});

test("gapFit without a target track honors the drop position on an empty lane", async () => {
	resetProject();
	const result = await addFileToTimeline(
		upload("pra05-empty-best"),
		undefined,
		4000,
		{ sourceInMs: 2000, sourceOutMs: 8000 },
		"gapFit",
	);
	assert.equal(result.success, true, result.error ?? "placement failed");
	const placed = placedByAsset("pra05-empty-best");
	assert.ok(placed);
	assert.equal(placed.display.from, 4000);
	assert.deepEqual(placed.trim, { from: 2000, to: 8000 });
});

test("gapFit into a fitting gap between clips lands at the drop time", async () => {
	const trackId = resetProject();
	engineStore.dispatch(addClip(makeClip("pre", trackId, 0, 1000), trackId));
	engineStore.dispatch(addClip(makeClip("post", trackId, 20000, 25000), trackId));
	const result = await addFileToTimeline(
		upload("pra05-gap"),
		trackId,
		6000,
		{ sourceInMs: 0, sourceOutMs: 6000 },
		"gapFit",
	);
	assert.equal(result.success, true, result.error ?? "placement failed");
	const placed = placedByAsset("pra05-gap");
	assert.ok(placed);
	assert.equal(placed.display.from, 6000);
});

test("gapFit with no fitting gap appends after the last clip (unchanged semantics)", async () => {
	const trackId = resetProject();
	engineStore.dispatch(addClip(makeClip("existing", trackId, 0, 5000), trackId));
	const result = await addFileToTimeline(upload("pra05-append"), trackId, 2000, undefined, "gapFit");
	assert.equal(result.success, true, result.error ?? "placement failed");
	assert.equal(placedByAsset("pra05-append")?.display.from, 5000);
});

test("gapFit without a drop time appends to the lane end (+ button path)", async () => {
	const trackId = resetProject();
	engineStore.dispatch(addClip(makeClip("existing", trackId, 0, 5000), trackId));
	const result = await addFileToTimeline(upload("pra05-append2"), trackId, undefined, undefined, "gapFit");
	assert.equal(result.success, true, result.error ?? "placement failed");
	assert.equal(placedByAsset("pra05-append2")?.display.from, 5000);
});

test("resolveGapFitStartMs pure contract: empty, before-first, after-last, overlap, poisoned", () => {
	const clips = [
		{ display: { from: 10000, to: 15000 } },
		{ display: { from: 0, to: 5000 } },
	];
	assert.equal(resolveGapFitStartMs([], 4000, 6000), 4000, "empty track honors drop");
	assert.equal(resolveGapFitStartMs([], undefined, 6000), 0, "empty + no drop appends at 0");
	assert.equal(resolveGapFitStartMs(clips, 6000, 3000), 6000, "fits in the gap");
	assert.equal(resolveGapFitStartMs(clips, 16000, 3000), 16000, "after last honors drop");
	assert.equal(resolveGapFitStartMs(clips, 4000, 3000), 15000, "overlap appends after last");
	assert.equal(resolveGapFitStartMs(clips, undefined, 3000), 15000, "no drop appends");
	const poisoned = [{ display: { from: Number.NaN, to: Number.NaN } }];
	assert.equal(resolveGapFitStartMs(poisoned as any, 7000, 1000), 7000, "non-finite clips ignored like append path");
});

test("save/reload and undo preserve the placed source range and position", async () => {
	const trackId = resetProject();
	const result = await addFileToTimeline(
		upload("pra05-persist"),
		trackId,
		4000,
		{ sourceInMs: 2000, sourceOutMs: 8000 },
		"gapFit",
	);
	assert.equal(result.success, true, result.error ?? "placement failed");
	const before = placedByAsset("pra05-persist")!;
	assert.ok(before);
	// Serialize → reload round-trip (the persistence boundary).
	const snapshot = JSON.parse(JSON.stringify(engineStore.getState()));
	engineStore.dispatch({ type: "LOAD_PROJECT", payload: { project: snapshot } } as any);
	const reloaded = placedByAsset("pra05-persist");
	assert.ok(reloaded);
	assert.deepEqual(reloaded.display, before.display);
	assert.deepEqual(reloaded.trim, before.trim);
	// Undo (walking the placement batch's history entries) removes the
	// placement; redo restores it identically.
	for (let i = 0; i < 5 && placedByAsset("pra05-persist"); i += 1) {
		(engineStore as any).undo();
	}
	assert.equal(placedByAsset("pra05-persist"), undefined, "undo must remove the placed clip");
	for (let i = 0; i < 5 && !placedByAsset("pra05-persist"); i += 1) {
		(engineStore as any).redo();
	}
	const redone = placedByAsset("pra05-persist");
	assert.ok(redone, "redo must restore the placed clip");
	assert.deepEqual(redone.display, before.display);
	assert.deepEqual(redone.trim, before.trim);
});

test("prepareMediaDrop converts scroll+zoom to drop time without touching the source range", () => {
	const trackId = resetProject();
	const state = engineStore.getState();
	const TL_LEFT = 573;
	const SCROLL_PX = 4000;
	const fakeLane = {
		dataset: { trackId },
		closest: (sel: string) =>
			sel === "[data-track-id]" ? fakeLane : sel === "[data-timeline]" ? fakeLane : null,
		getAttribute: () => null,
	} as any;
	const fakeTimeline = { querySelector: () => null } as any;
	const contentRef = {
		current: {
			getBoundingClientRect: () => ({
				left: TL_LEFT - SCROLL_PX, right: 0, top: 0, bottom: 600, width: 100000, height: 600, x: TL_LEFT - SCROLL_PX, y: 0,
				toJSON: () => ({}),
			}),
		},
	} as any;
	const dragData = {
		kind: "media", type: "video", id: "u1", name: "clip.mp4",
		src: "http://asset.localhost/media/clip.mp4", nativePath: "/media/clip.mp4",
		duration: 663, sourceInMs: 60000, sourceOutMs: 90000,
	};
	const run = (clientX: number, pixelsPerMs: number) =>
		prepareMediaDrop({
			e: { clientX, clientY: 200, target: fakeLane, currentTarget: fakeTimeline } as any,
			dragData,
			tracks: Object.values(state.tracks) as any,
			displayTracks: Object.values(state.tracks) as any,
			segmentHeights: {},
			pixelsPerMs,
			previewState: { active: false, collapsing: false },
			timelineContentRef: contentRef,
			dispatch: () => undefined,
			setDropError: () => undefined,
			snapEnabled: false,
		});
	// 120px into the viewport, scrolled 4000px: dropX = 4120px.
	const atZoom1 = run(TL_LEFT + 120, 0.1);
	assert.equal(atZoom1.dropTimeMs, 41200, "scroll offset must be included (4120px @ 0.1px/ms)");
	assert.deepEqual(atZoom1.sourceRange, { sourceInMs: 60000, sourceOutMs: 90000 });
	const atZoomOut = run(TL_LEFT + 120, 0.01);
	assert.equal(atZoomOut.dropTimeMs, 412000, "zoom scales ms/px, range unchanged");
	assert.deepEqual(atZoomOut.sourceRange, { sourceInMs: 60000, sourceOutMs: 90000 });
	const unscrolled = run(TL_LEFT + 120, 0.1);
	assert.equal(unscrolled.dropTimeMs, 41200);
});
