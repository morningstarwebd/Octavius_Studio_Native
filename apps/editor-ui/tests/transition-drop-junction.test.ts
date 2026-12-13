/**
 * tests/transition-drop-junction.test.ts
 *
 * D31: the transition drop resolves a junction from a globally sorted list of
 * every video clip, so "consecutive" entries could be clips on DIFFERENT
 * tracks. The reducer refuses cross-track transitions, which made the drop a
 * silent no-op. These tests pin the junction identity, not the toast layer.
 *
 * RUN: node --import tsx --test tests/transition-drop-junction.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import { handleTransitionDrop } from "../src/features/editor/timeline/timeline-drop-helpers";

interface Dispatched {
	payload: { outgoingClipId: string; incomingClipId: string | null };
}

function videoClip(id: string, trackId: string, from: number, to: number) {
	return { id, trackId, type: "video", display: { from, to } };
}

function dropAt(allClips: ReturnType<typeof videoClip>[], clientX: number): Dispatched[] {
	const dispatched: Dispatched[] = [];
	handleTransitionDrop({
		e: { currentTarget: { getBoundingClientRect: () => ({ left: 0 }) }, clientX } as never,
		dragData: { kind: "ocx-cross-dissolve", duration: 1 },
		pixelsPerMs: 1,
		allClips: allClips as never,
		dispatch: (cmd) => dispatched.push(cmd as Dispatched),
		setDragOverTime: () => {},
		clearDragData: () => {},
	});
	return dispatched;
}

test("D31: a junction is never paired across tracks", () => {
	// `a` ends at 1000 on v1; `b` starts at 0 on v2. The global sort makes them
	// consecutive, but they are not a junction.
	const dispatched = dropAt(
		[videoClip("a", "v1", 0, 1000), videoClip("b", "v2", 0, 2000)],
		1000,
	);
	assert.equal(dispatched.length, 1);
	assert.equal(dispatched[0].payload.outgoingClipId, "a");
	assert.notEqual(
		dispatched[0].payload.incomingClipId,
		"b",
		"cross-track pair must not become a BETWEEN transition",
	);
});

test("a real same-track junction still receives the transition", () => {
	const dispatched = dropAt(
		[videoClip("a", "v1", 0, 1000), videoClip("b", "v1", 1000, 2000)],
		1000,
	);
	assert.equal(dispatched.length, 1);
	assert.equal(dispatched[0].payload.outgoingClipId, "a");
	assert.equal(dispatched[0].payload.incomingClipId, "b");
});
