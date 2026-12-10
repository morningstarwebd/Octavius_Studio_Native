/**
 * tests/keyframe-undo-rehydration.test.ts
 *
 * D3 runtime reproduction: the keyframe store adopts engine truth through a
 * subscription that SKIPS any `keyframesByClip` map it once produced/adopted
 * (the `_ours` identity check). Local history stores state objects by
 * reference, so undo restores the EXACT map object adopted earlier - the
 * check then skips it and the store keeps the newer, undone value.
 *
 * RUN: node --import tsx --test tests/keyframe-undo-rehydration.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { engineStore } from "../src/features/editor/engine/engine-core";
import type { Clip } from "../src/features/editor/engine/engine-core";
import { setKeyframeTrack } from "../src/features/editor/engine/commands";
import {
	hydrateFromProject,
	getKeyframesDirect,
} from "../src/features/editor/store/use-keyframe-store";

function trackAt(time: number) {
	return { keyframes: [{ id: "k1", time, value: 0, interpolation: "linear" }] };
}

test("D3: undo restores an adopted keyframe map that the subscription skips", () => {
	// Setup only: the subject is the keyframe subscription, not clip creation.
	(engineStore.getState().clips as Record<string, Clip>)["c1"] = {
		id: "c1",
		trackId: "t1",
		type: "video",
	} as Clip;

	// Engine map A; the store adopts it and marks it as its own.
	engineStore.dispatch(setKeyframeTrack("c1", "transform.x", trackAt(0) as never));
	const mapA = engineStore.getState().keyframesByClip;
	assert.ok(mapA, "engine exposes keyframesByClip");
	hydrateFromProject(mapA as never);
	assert.equal(getKeyframesDirect(), mapA);

	// An edit produces map B; the subscription adopts it.
	engineStore.dispatch(setKeyframeTrack("c1", "transform.x", trackAt(100) as never));
	const mapB = engineStore.getState().keyframesByClip;
	assert.notEqual(mapB, mapA);
	assert.equal(getKeyframesDirect(), mapB);

	// Undo restores the exact pre-edit state object, whose map is A.
	engineStore.undo();
	assert.equal(
		engineStore.getState().keyframesByClip,
		mapA,
		"undo restores A by reference",
	);

	// The store must reflect engine truth A.
	assert.equal(
		getKeyframesDirect(),
		mapA,
		"undo must re-adopt the restored map",
	);

	// Redo re-adopts B, and a second undo lands on A again.
	engineStore.redo();
	assert.equal(getKeyframesDirect(), engineStore.getState().keyframesByClip);
	engineStore.undo();
	assert.equal(getKeyframesDirect(), mapA);
});
