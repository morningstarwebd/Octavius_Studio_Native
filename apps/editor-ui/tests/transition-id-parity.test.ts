/**
 * tests/transition-id-parity.test.ts
 *
 * THE TRANSITION ID MUST BE THE SAME IN BOTH STORES.
 *
 * THE REGRESSION
 * -------------
 * The TS reducer minted the transition id (`nanoid()`) and the Rust reducer
 * minted its own (`uuid::Uuid::new_v4()`) for the SAME logical transition.
 * Two ids, one transition.
 *
 * The consequence was not a cosmetic mismatch. A REMOVE_TRANSITION carries
 * the TS id, so the Rust reducer's `project.transitions.remove(&id)` found
 * nothing and returned false - "native declined REMOVE_TRANSITION". The
 * transition then SURVIVED in the native project, the native preview kept
 * rendering it, and the facade's decline reconcile re-hydrated the TS store
 * from Rust truth - so the deleted transition REAPPEARED in the UI.
 *
 * The fix puts the id on the wire: the command boundary mints it once and
 * both reducers adopt it.
 *
 * RUN: node --import tsx --test tests/transition-id-parity.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { engineStore, createTrack } from "../src/features/editor/engine/engine-core";
import {
	addClip,
	addTrack,
	applyTransition,
	removeTransition,
} from "../src/features/editor/engine/commands";

const makeVideoClip = (id: string, trackId: string, from: number, to: number) => ({
	id,
	type: "video" as const,
	trackId,
	name: "Clip",
	display: { from, to },
	trim: { from: 0, to: to - from },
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
	details: {},
	appliedEffects: [],
	effectIds: [],
	keyframeIds: [],
});

function seedTwoClips(): { trackId: string; outgoingId: string; incomingId: string } {
	// A dedicated VIDEO track: transitions attach to visual clips only.
	const track = createTrack("video", { id: "tr_vid_track" });
	engineStore.dispatch(addTrack(track));
	const trackId = track.id;
	const outgoingId = `tr_out_${Date.now()}_${Math.floor(Math.random() * 1e6)}`;
	const incomingId = `tr_in_${Date.now()}_${Math.floor(Math.random() * 1e6)}`;
	engineStore.dispatch(
		addClip(makeVideoClip(outgoingId, trackId, 0, 2000) as any, trackId),
	);
	engineStore.dispatch(
		addClip(makeVideoClip(incomingId, trackId, 2000, 4000) as any, trackId),
	);
	return { trackId, outgoingId, incomingId };
}

test("the APPLY_TRANSITION command carries a transition id on the wire", () => {
	const { outgoingId, incomingId } = seedTwoClips();
	const command = applyTransition(outgoingId, incomingId, "ocx-cross-dissolve", 500);
	assert.equal(command.type, "APPLY_TRANSITION");
	const id = (command.payload as any).transitionId;
	assert.equal(
		typeof id,
		"string",
		"the command must carry a transition id - the native reducer needs the SAME one",
	);
	assert.ok(id.length > 0, "the id must not be empty");
});

test("the reducer adopts the id from the command, not a fresh one", () => {
	const { outgoingId, incomingId } = seedTwoClips();
	const command = applyTransition(outgoingId, incomingId, "ocx-cross-dissolve", 500);
	const wireId = (command.type === "APPLY_TRANSITION" ? command.payload.transitionId : "") || "";

	engineStore.dispatch(command);

	const state = engineStore.getState();
	const stored = state.transitions[wireId];
	assert.ok(
		stored,
		`the transition must be stored under the WIRE id (${wireId}); the store has ${Object.keys(
			state.transitions,
		).join(", ")}`,
	);
	assert.equal(
		stored.id,
		wireId,
		"the stored transition must carry the same id the native side receives",
	);
});

test("two transitions never share an id", () => {
	const { outgoingId, incomingId } = seedTwoClips();
	const first = applyTransition(outgoingId, incomingId, "ocx-cross-dissolve", 500);
	const second = applyTransition(outgoingId, incomingId, "ocx-cross-dissolve", 500);
	assert.notEqual(
		first.type === "APPLY_TRANSITION" ? first.payload.transitionId : "1",
		second.type === "APPLY_TRANSITION" ? second.payload.transitionId : "2",
		"each transition needs its own id",
	);
});

test("an explicit id is honoured", () => {
	const { outgoingId, incomingId } = seedTwoClips();
	const explicit = "explicit-transition-id";
	engineStore.dispatch(
		applyTransition(outgoingId, incomingId, "ocx-cross-dissolve", 500, {}, {
			transitionId: explicit,
		}),
	);
	const state = engineStore.getState();
	assert.ok(
		state.transitions[explicit],
		"the caller's id must be adopted verbatim - that is what makes the two stores agree",
	);
});

test("a transition can be removed by the id that was applied", () => {
	const { outgoingId, incomingId } = seedTwoClips();
	const command = applyTransition(outgoingId, incomingId, "ocx-cross-dissolve", 500);
	const wireId = (command.type === "APPLY_TRANSITION" ? command.payload.transitionId : "") || "";
	engineStore.dispatch(command);
	assert.ok(engineStore.getState().transitions[wireId], "applied first");

	engineStore.dispatch(removeTransition(wireId));

	assert.equal(
		engineStore.getState().transitions[wireId],
		undefined,
		"the removal must find the transition by the applied id - this is the call the native reducer used to decline",
	);
});
