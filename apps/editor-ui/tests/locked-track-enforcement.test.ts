/**
 * locked-track-enforcement.test.ts
 *
 * A locked track is a PROMISE that its contents do not move. The lock used
 * to be honoured by exactly one code path (the ripple-delete scope), so a
 * drag, a trim, a paste, a drop, a split, a delete or a transition edit could
 * rewrite a locked track anyway — and the AI tools dispatch the same
 * commands, so the interaction layer alone could never be the guard.
 *
 * The guard therefore lives in the REDUCER, and this test drives the
 * reducer through the real `EngineStore` for every mutation family.
 */

import { test, describe } from "node:test";
import assert from "node:assert/strict";
import {
	EngineStoreClass,
	createEmptyProject,
	type Clip,
	type Track,
	type Project,
} from "../src/features/editor/engine/engine-core";
import {
	moveClip,
	trimClip,
	addClip,
	deleteClips,
	splitClip,
	updateTransition,
	applyTransition,
	updateTrack,
} from "../src/features/editor/engine/commands";

function makeTrack(id: string, name: string, order: number, locked = false): Track {
	return {
		id,
		type: name.startsWith("V") ? "video" : "audio",
		group: name.startsWith("A") ? "audio" : "video",
		name,
		order,
		locked,
		muted: false,
		hidden: false,
		clipIds: [],
	} as unknown as Track;
}

function makeClip(
	over: Partial<Clip> & { id: string; trackId: string; display: { from: number; to: number } },
): Clip {
	return {
		type: "video",
		name: over.id,
		trim: { from: 0, to: over.display.to - over.display.from },
		transform: {
			x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
			flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
		},
		details: {},
		appliedEffects: [],
		effectIds: [],
		keyframeIds: [],
		sourceDuration: 60,
		...over,
	} as unknown as Clip;
}

function projectWith(tracks: Track[], clips: Clip[]): Project {
	const base = createEmptyProject();
	const proj: Project = {
		...base,
		tracks: {},
		clips: {},
		sequences: { ...base.sequences },
		timelineMarkers: [],
		keyframesByClip: {},
	};
	const seq = proj.sequences[proj.rootSequenceId];
	seq.trackIds = tracks.map((t) => t.id);
	seq.fps = 30;
	seq.duration = 120_000;
	for (const t of tracks) proj.tracks[t.id] = { ...t, clipIds: [] };
	for (const c of clips) {
		proj.clips[c.id] = c;
		const t = proj.tracks[c.trackId];
		if (t) t.clipIds.push(c.id);
	}
	return proj;
}

/** A locked video track with one clip, plus an unlocked track to move to. */
function lockedSetup() {
	const v1 = makeTrack("v1", "V1", 0, true);
	const v2 = makeTrack("v2", "V2", 1, false);
	const c = makeClip({ id: "c1", trackId: "v1", display: { from: 0, to: 10_000 } });
	const store = new EngineStoreClass(projectWith([v1, v2], [c]));
	return { store, clipId: "c1" };
}

describe("locked tracks reject every clip mutation family", () => {
	test("a drag (MOVE_CLIP) cannot move a clip on a locked track", () => {
		const { store, clipId } = lockedSetup();
		store.dispatch(moveClip(clipId, 5_000));
		assert.equal(store.getState().clips[clipId].display.from, 0, "the clip must not move");
	});

	test("a drag cannot move a clip ONTO a locked track", () => {
		const v1 = makeTrack("v1", "V1", 0, false);
		const v2 = makeTrack("v2", "V2", 1, true);
		const c = makeClip({ id: "c1", trackId: "v1", display: { from: 0, to: 10_000 } });
		const store = new EngineStoreClass(projectWith([v1, v2], [c]));
		store.dispatch(moveClip("c1", 0, "v2"));
		assert.equal(store.getState().clips["c1"].trackId, "v1", "the clip must not change track");
	});

	test("a trim cannot change a clip on a locked track", () => {
		const { store, clipId } = lockedSetup();
		store.dispatch(trimClip(clipId, { from: 0, to: 5_000 }));
		assert.equal(store.getState().clips[clipId].display.to, 10_000, "the trim must not apply");
	});

	test("a paste or drop cannot add a clip to a locked track", () => {
		const { store } = lockedSetup();
		const pasted = makeClip({ id: "new", trackId: "v1", display: { from: 20_000, to: 30_000 } });
		store.dispatch(addClip(pasted));
		assert.equal(store.getState().clips["new"], undefined, "the clip must not be added");
	});

	test("a delete cannot remove a clip on a locked track", () => {
		const { store, clipId } = lockedSetup();
		store.dispatch(deleteClips([clipId]));
		assert.ok(store.getState().clips[clipId], "the clip must survive");
	});

	test("a split cannot split a clip on a locked track", () => {
		const { store, clipId } = lockedSetup();
		store.dispatch(splitClip(clipId, 5_000));
		assert.equal(
			Object.keys(store.getState().clips).length,
			1,
			"the clip must not be split into two",
		);
	});

	test("a transition edit cannot change a transition joined to a locked track", () => {
		// Create the transition while the track is UNLOCKED: applying a
		// transition to a locked track is itself a locked-content mutation
		// and is refused (correctly). The scenario under test is the EDIT of
		// an existing transition after the track is locked.
		const v1 = makeTrack("v1", "V1", 0, false);
		const c = makeClip({ id: "c1", trackId: "v1", display: { from: 0, to: 10_000 } });
		const store = new EngineStoreClass(projectWith([v1], [c]));
		store.dispatch(applyTransition("c1", null, "cross-dissolve", 500));
		const transitionId = Object.keys(store.getState().transitions)[0];
		assert.ok(transitionId, "the transition exists");
		// Locking is allowed (it is the way in and out of the lock).
		store.dispatch(updateTrack("v1", { locked: true }));
		assert.equal(store.getState().tracks["v1"].locked, true);
		const before = store.getState().transitions[transitionId].durationMs;
		store.dispatch(updateTransition(transitionId, { durationMs: 900 }));
		assert.equal(
			store.getState().transitions[transitionId].durationMs,
			before,
			"the duration must not change on a locked track",
		);
	});
});

describe("unlocked tracks are unaffected", () => {
	test("the same mutations still apply on an unlocked track", () => {
		const v1 = makeTrack("v1", "V1", 0, false);
		const c = makeClip({ id: "c1", trackId: "v1", display: { from: 0, to: 10_000 } });
		const store = new EngineStoreClass(projectWith([v1], [c]));

		store.dispatch(moveClip("c1", 5_000));
		assert.equal(store.getState().clips["c1"].display.from, 5_000, "the move applies");

		const pasted = makeClip({ id: "new", trackId: "v1", display: { from: 20_000, to: 30_000 } });
		store.dispatch(addClip(pasted));
		assert.ok(store.getState().clips["new"], "the add applies");

		store.dispatch(deleteClips(["new"]));
		assert.equal(store.getState().clips["new"], undefined, "the delete applies");
	});
});
