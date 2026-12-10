/**
 * tests/reducer-input-validation.test.ts
 *
 * Timeline register batch 1 (document 24):
 * - D26: MOVE_CLIP to a track that does not exist must leave state intact
 *   (it used to throw while updating the missing lane's clip list).
 * - D27: keyframe-track writes for a nonexistent clip are refused, and an
 *   identical write is a no-op (no phantom bag, no history entry).
 *
 * The Rust reducer enforces the same rules (regression tests in
 * octavius-core reducer tests), because the facade mirrors commands even
 * when the TS leg declines.
 *
 * RUN: node --import tsx --test tests/reducer-input-validation.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	EngineStoreClass,
	createEmptyProject,
	type Clip,
} from "../src/features/editor/engine/engine-core";
import { moveClip, setKeyframeTrack } from "../src/features/editor/engine/commands";

function clip(id: string, trackId: string): Clip {
	return {
		id,
		type: "video",
		trackId,
		name: id,
		display: { from: 0, to: 1000 },
		trim: { from: 0, to: 1000 },
		transform: {
			x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
			flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
		},
		details: {},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
	} as unknown as Clip;
}

function storeWithClip() {
	const base = createEmptyProject();
	const v1 = Object.values(base.tracks).find((t) => t.type === "video")!.id;
	const store = new EngineStoreClass({
		...base,
		clips: { ...base.clips, c1: clip("c1", v1) },
	});
	return { store, v1 };
}

test("moving a clip to a track that does not exist leaves state intact", () => {
	const { store } = storeWithClip();
	const before = store.getState();
	store.dispatch(moveClip("c1", 500, "missing-track"));
	assert.equal(store.getState(), before, "a refused move must not change state");
	assert.equal(store.getState().clips.c1.display.from, 0);
});

test("keyframe writes for a missing clip are refused", () => {
	const { store } = storeWithClip();
	store.dispatch(setKeyframeTrack("ghost", "transform.x", { keyframes: [] } as never));
	assert.equal(store.getState().keyframesByClip.ghost, undefined, "no phantom keyframe bag");
});

test("an identical keyframe-track write is a no-op (no history entry)", () => {
	const { store } = storeWithClip();
	store.dispatch(setKeyframeTrack("c1", "transform.x", { keyframes: [{ t: 0, v: 1 }] } as never));
	const afterFirst = store.getState();
	store.dispatch(setKeyframeTrack("c1", "transform.x", { keyframes: [{ t: 0, v: 1 }] } as never));
	assert.equal(store.getState(), afterFirst, "the same value must not push a history entry");
});
