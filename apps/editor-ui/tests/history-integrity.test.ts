/**
 * tests/history-integrity.test.ts
 *
 * Timeline register batch 2 (document 24):
 * - D19: a batch that changed an effect param AND something else must undo as
 *   a whole; collapsing to a param-diff would silently drop the other edit.
 * - D6: UI-only commands never pollute history, and under native authority the
 *   local history stack does not grow (Rust owns undo there).
 *
 * RUN: node --import tsx --test tests/history-integrity.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	EngineStoreClass,
	createEmptyProject,
	type Clip,
} from "../src/features/editor/engine/engine-core";
import {
	moveClip,
	setPlayhead,
	setTool,
	setZoom,
	updateEffectParams,
} from "../src/features/editor/engine/commands";

function clipWithEffect(id: string, trackId: string): Clip {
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
		appliedEffects: [{ id: "e1", kind: "brightness", params: { v: 1 }, enabled: true }],
		effectIds: ["e1"],
		keyframeIds: [],
	} as unknown as Clip;
}

function storeWithClip(): EngineStoreClass {
	const base = createEmptyProject();
	const v1 = Object.values(base.tracks).find((t) => t.type === "video")!.id;
	return new EngineStoreClass({
		...base,
		clips: { ...base.clips, c1: clipWithEffect("c1", v1) },
	});
}

const effectValue = (store: EngineStoreClass): unknown =>
	(store.getState().clips.c1.appliedEffects[0].params as Record<string, unknown>).v;

test("D19: a mixed batch is undone as a whole, never only its effect params", () => {
	const store = storeWithClip();
	store.beginBatch();
	store.dispatch(moveClip("c1", 500));
	store.dispatch(updateEffectParams("c1", "e1", { v: 2 }));
	store.endBatch("mixed");

	assert.equal(store.getState().clips.c1.display.from, 500);
	assert.equal(effectValue(store), 2);

	store.undo();
	assert.equal(store.getState().clips.c1.display.from, 0, "the move must be restored too");
	assert.equal(effectValue(store), 1);
});

test("D19: a pure effect-param batch still collapses to a param diff", () => {
	const store = storeWithClip();
	store.beginBatch();
	store.dispatch(updateEffectParams("c1", "e1", { v: 2 }));
	store.endBatch("params");

	store.undo();
	assert.equal(effectValue(store), 1);
});

test("D6: UI-only commands do not pollute history", () => {
	const store = storeWithClip();
	assert.equal(store.canUndo, false);
	store.dispatch(setZoom(2));
	store.dispatch(setTool("hand"));
	store.dispatch(setPlayhead(500));
	assert.equal(store.canUndo, false, "zoom/tool/playhead are not edits");

	store.dispatch(moveClip("c1", 100));
	assert.equal(store.canUndo, true, "a real edit is recorded");
});

test("D6: endBatch does not grow local history when native authority owns it", () => {
	const store = storeWithClip();
	store.setHistoryRecording(false);
	store.beginBatch();
	store.dispatch(moveClip("c1", 500));
	store.endBatch("Move clip");

	assert.equal(store.canUndo, false, "the local stack is a preview mirror under native authority");
	assert.equal(store.getState().clips.c1.display.from, 500, "the optimistic state still applies");
});

test("D22: the boot project load is not an undo entry", () => {
	const store = storeWithClip();
	const restored = createEmptyProject();
	store.dispatch({ type: "LOAD_PROJECT", payload: { project: restored } } as never, {
		skipHistory: true,
	});
	assert.equal(store.canUndo, false, "booting must not become the first undo step");
});
