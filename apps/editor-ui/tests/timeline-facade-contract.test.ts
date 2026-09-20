/**
 * tests/timeline-facade-contract.test.ts
 *
 * Contract: timeline context-menu commits, transient intents, and the
 * context-menu paste path route through the ONE dispatch facade (plan V2
 * Lock 1 / Phase 2), so the native store stays in step. Static guards in the
 * repo's site-list idiom; converted region by region (region 1: context menu
 * + paste + bake-pause transient).
 *
 * RUN: node --import tsx --test tests/timeline-facade-contract.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const TL_SRC = join(HERE, "../src/features/editor/timeline/timeline.tsx");

function codeOnly(src: string): string {
	return src
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/\/\/.*$/gm, "");
}

test("region 1: bake-pause transient does not bypass the facade", () => {
	const src = codeOnly(readFileSync(TL_SRC, "utf8"));
	assert.ok(
		!src.includes("engineStore.dispatch(setPlaying"),
		"timeline transient setPlaying must go through the facade (native learns transport state)",
	);
});

test("region 1: context-menu commits route through the facade dispatch", () => {
	const src = codeOnly(readFileSync(TL_SRC, "utf8"));
	for (const bypass of [
		'engineStore.dispatch({ type: "DELETE_CLIP"',
		"engineStore.dispatch(linkClips",
		"engineStore.dispatch(unlinkClips",
		'engineStore.dispatch({ type: "UPDATE_CLIP", payload: { clipId: renameTarget.clipId',
		"engineStore.dispatch(setPlaybackRate",
		"engineStore.dispatch(updateTransform",
	]) {
		assert.ok(
			!src.includes(bypass),
			`context-menu commit must not bypass the facade: ${bypass}`,
		);
	}
});

test("region 1: context-menu paste mirrors in ONE native batch", () => {
	const src = readFileSync(TL_SRC, "utf8");
	assert.ok(
		src.includes("batchBegin") && src.includes("batchEnd"),
		"timeline handlePaste must wrap its ADD_CLIP loop in a native batch (one entry, not N)",
	);
	assert.ok(
		src.includes("batchCancel"),
		"timeline handlePaste must cancel (restore) the native batch on failure",
	);
});

test("region 2: drag and trim gestures open/close native batches", () => {
	// Per-move/per-flush dispatches already flow through the facade; without a
	// native batch each would burn its own native history entry while the local
	// gesture costs one. Gesture count: paste + trim + clip-drag = 3 opens.
	const src = readFileSync(TL_SRC, "utf8");
	const opens = src.split("batchBegin()").length - 1;
	const closes = src.split("batchEnd(").length - 1;
	assert.ok(
		opens >= 3,
		`expected native batch opens for paste+trim+drag, found ${opens}`,
	);
	assert.ok(
		closes >= 3,
		`every native batch must be closed, found ${closes} closes for ${opens} opens`,
	);
});

test("region 2: gesture commits route through the facade, not direct store", () => {
	const src = codeOnly(readFileSync(TL_SRC, "utf8"));
	for (const bypass of [
		"engineStore.dispatch(trimClipEdge",
		"engineStore.dispatch(addTrack(newTrack))",
		"engineStore.dispatch(moveClip(dragClipId",
		"engineStore.dispatch(command);",
		"engineStore.dispatch(removeTrack(",
		"engineStore.dispatch(addUploadCmd(",
		"engineStore.dispatch(setRotoscopePanelOpen(",
	]) {
		assert.ok(
			!src.includes(bypass),
			`gesture commit must not bypass the facade: ${bypass}`,
		);
	}
});

test("region 3: drag lane-switch is a destination-lane single pass (Rust commit_move_full)", () => {
	// The old flush dispatched (current from, new lane) and only moved
	// horizontally on the NEXT flush, snapping the switch flush against the
	// ORIGIN lane — one frame of snap jitter plus a wasted dispatch. Parity
	// demands: resolve the lane first, snap on the destination lane, commit
	// position + lane in ONE moveClip.
	const src = codeOnly(readFileSync(TL_SRC, "utf8"));
	assert.ok(
		!src.includes("moveClip(dragClipId, clip.display.from, detectedTrackId)"),
		"lane-switch must not dispatch a lane-only intermediate at the current position",
	);
	assert.ok(
		src.includes("snapLane"),
		"runDragFlush must resolve a snap lane that follows a detected lane switch",
	);
	assert.ok(
		src.includes("moveClip(dragClipId, newStart, moveLane)"),
		"runDragFlush must commit position + lane in one moveClip",
	);
});

test("region 2: drop effect-apply and selection travel with the facade", () => {
	const src = codeOnly(readFileSync(TL_SRC, "utf8"));
	assert.ok(
		!src.includes('engineStore.dispatch({\n        type: "APPLY_EFFECT"'),
		"drop APPLY_EFFECT must travel via the facade (effect STATE stays in step; kernels parked per Lock 8)",
	);
});
