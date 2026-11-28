/**
 * Contract test for Source Monitor Insert/Overwrite placement.
 * Exact placement must use the sequence edit point even when no target lane
 * is supplied — otherwise Insert appends and Overwrite silently does nothing.
 * Run with: node --import tsx --test tests/source-monitor-edit-contract.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
	engineStore, createEmptyProject, type UploadedFile,
} from "../src/features/editor/engine/engine-core";
import { addClip } from "../src/features/editor/engine/commands";
import { addFileToTimeline } from "../src/store/upload-store";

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

test("exact placement honours the edit point without a target track", async () => {
	const trackId = resetProject();
	engineStore.dispatch(addClip(makeClip("existing", trackId, 0, 5000), trackId));
	const result = await addFileToTimeline(upload("source-exact"), undefined, 2000, undefined, "exact");
	assert.equal(result.success, true, result.error ?? "placement failed");
	const placed = Object.values(engineStore.getState().clips).find((clip) => clip.assetId === "source-exact");
	assert.ok(placed, "the source clip must be in the timeline");
	assert.equal(placed.display.from, 2000, "exact placement must not append to the lane end");
	assert.equal(placed.display.to, 12000);
});

test("gap-fit placement still appends to the lane end", async () => {
	const trackId = resetProject();
	engineStore.dispatch(addClip(makeClip("existing", trackId, 0, 5000), trackId));
	const result = await addFileToTimeline(upload("source-gapfit"), undefined, 2000, undefined, "gapFit");
	assert.equal(result.success, true, result.error ?? "placement failed");
	const appended = Object.values(engineStore.getState().clips).find((clip) => clip.assetId === "source-gapfit");
	assert.ok(appended);
	assert.equal(appended.display.from, 5000);
});
