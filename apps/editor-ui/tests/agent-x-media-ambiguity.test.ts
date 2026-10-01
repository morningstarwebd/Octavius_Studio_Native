import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-media-ambiguity.test.ts — locked plan 05.4 (Phase 9).
 *
 * "Import the video into the timeline" with three videos must NOT answer
 * "Media asset not found." It must produce a SELECTION ask listing the real
 * candidates, so "the second one" can resolve to an actual asset id.
 */
import { resolveUploadCandidates } from "../src/features/editor/ai/tools/resolve";

/** Narrow to the selection-ask branch (fails the test when absent). */
function askOf(
	uploads: Array<{ id: string; fileName?: string }>,
	selected: string | null = null,
) {
	const ask = resolveUploadCandidates(uploads, selected);
	assert.ok(ask, "expected a selection question");
	return ask;
}

test("three candidate videos produce a selection ask, not a dead end", () => {
	const uploads = [
		{ id: "u1", fileName: "interview.mp4" },
		{ id: "u2", fileName: "broll.mp4" },
		{ id: "u3", fileName: "sunset.mp4" },
	];
	const ask = askOf(uploads);
	assert.equal(ask.kind, "selection");
	assert.equal(ask.candidates.length, 3);
	assert.deepEqual(
		ask.candidates.map((c) => c.id),
		["u1", "u2", "u3"],
	);
	assert.match(ask.question, /which one/i);
	// Names must be real so the agent can name them out loud.
	assert.match(ask.question, /interview\.mp4/);
});

test("exactly one video is unambiguous — no question needed", () => {
	const uploads = [{ id: "only", fileName: "solo.mp4" }];
	assert.equal(resolveUploadCandidates(uploads, null), null);
});

test("a single SELECTED upload resolves without asking", () => {
	const uploads = [
		{ id: "u1", fileName: "a.mp4" },
		{ id: "u2", fileName: "b.mp4" },
	];
	assert.equal(resolveUploadCandidates(uploads, "u2"), null);
});

test("zero candidates is a genuine not-found, not a selection", () => {
	assert.equal(resolveUploadCandidates([], null), null);
});

test("candidate list is bounded so the question stays readable", () => {
	const many = Array.from({ length: 50 }, (_, i) => ({
		id: `u${i}`,
		fileName: `clip_${i}.mp4`,
	}));
	const ask = resolveUploadCandidates(many, null);
	assert.ok(ask);
	assert.ok(ask.candidates.length <= 10, "bounded candidate list");
	// It must say how many exist in total, even when it only lists some.
	assert.match(ask.question, /50/);
});
