/**
 * Behavioral tests for the pure Source Monitor insert planner.
 * Run: node --import tsx --test tests/source-insert.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { planInsertCommands } from "../src/features/editor/timeline/source-insert";

function clip(id: string, trackId: string, from: number, to: number, extra: any = {}) {
	return {
		id,
		type: trackId.startsWith("a") ? "audio" : "video",
		trackId,
		display: { from, to },
		trim: { from, to },
		...extra,
	} as any;
}

function project(): any {
	return {
		clips: {
			c1: clip("c1", "v1", 0, 1000),
			c2: clip("c2", "v1", 1000, 2000),
			ac: clip("ac", "a1", 1000, 2000),
		},
		tracks: {
			v1: { id: "v1", type: "video", name: "V1", locked: false },
			a1: { id: "a1", type: "audio", name: "A1", locked: true },
			a2: { id: "a2", type: "audio", name: "A2", locked: false },
		},
		transitions: {
			t1: {
				id: "t1",
				kind: "cross-dissolve",
				outgoingClipId: "c1",
				incomingClipId: "c2",
				placement: "BETWEEN",
				durationMs: 200,
				alignment: "center",
			},
		},
	};
}

test("insert shifts downstream clips and removes straddling BETWEEN transition", () => {
	const p = project();
	const incoming = clip("new", "v1", 1000, 1500);
	const plan = planInsertCommands(p, [incoming], 1000);
	assert.ok(plan.ok);
	if (!plan.ok) return;
	const updates = plan.commands.filter((c: any) => c.type === "UPDATE_CLIP" && c.payload.display);
	assert.deepEqual(
		updates.map((c: any) => [c.payload.clipId, c.payload.display.from]),
		[["c2", 1500]],
	);
	assert.deepEqual(plan.removedTransitionIds, ["t1"]);
	assert.deepEqual(plan.shiftedLockedTrackIds, ["a1"]);
	assert.ok(plan.commands.some((c: any) => c.type === "ADD_CLIP" && c.payload.clip.id === "new"));
});

test("insert rejects locked destination with zero commands", () => {
	const p = project();
	const incoming = clip("new", "a1", 1000, 1500);
	const plan = planInsertCommands(p, [incoming], 1000);
	assert.ok(!plan.ok);
	if (!plan.ok) assert.match(plan.error, /^TrackLocked:/);
});

test("insert rejects empty and mismatched-duration placements", () => {
	const p = project();
	assert.ok(!planInsertCommands(p, [], 0).ok);
	const a = clip("n1", "v1", 0, 500);
	const b = clip("n2", "a2", 0, 700);
	const plan = planInsertCommands(p, [a, b], 0);
	assert.ok(!plan.ok);
	if (!plan.ok) assert.match(plan.error, /^DurationMismatch:/);
});
