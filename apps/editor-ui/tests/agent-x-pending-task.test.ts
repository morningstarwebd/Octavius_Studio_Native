import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-pending-task.test.ts — INVARIANT E + F (locked plan 04, 10 §Phase 5).
 *
 * E: no mutation before clarification. A missing required/user-choice value
 *    produces a PendingTask + question, never a silent default.
 * F: a PendingTask survives the next user message and resumes the SAME task.
 *
 * The `kind` discriminator is what lets "aggressive" (parameter) and "the
 * second one" (object) resolve unambiguously.
 */
import {
	__resetPendingTasksForTests,
	clearPendingForRun,
	consumePending,
	createPending,
	getLatestPending,
	getPendingById,
	getPendingForRun,
	hasPending,
	resolvePendingAnswer,
} from "../src/features/editor/ai/runtime/pending-tasks";

function reset() {
	__resetPendingTasksForTests();
}

test("PendingTask: a parameter clarification is resumable by value", () => {
	reset();
	const p = createPending({
		runId: "run-1",
		kind: "clarification",
		tool: "remove_silence",
		intent: "remove_silence",
		resolved: { clipId: "clip_42" },
		missing: ["mode"],
		choices: ["conservative", "balanced", "aggressive"],
		question: "How aggressively should I remove silence?",
	});
	assert.equal(p.kind, "clarification");
	assert.deepEqual(p.missing, ["mode"]);
	assert.equal(p.candidates, undefined, "a parameter ask has no object candidates");

	const found = getPendingForRun("run-1");
	assert.ok(found);
	assert.equal(found.id, p.id);
	assert.equal(consumePending(p.id)?.tool, "remove_silence");
	assert.equal(getPendingForRun("run-1"), null, "consume clears it");
	reset();
});

test("PendingTask: a selection carries candidates and resumes by ordinal", () => {
	reset();
	const p = createPending({
		runId: "run-2",
		kind: "selection",
		tool: "import_media",
		intent: "import_media",
		resolved: {},
		missing: ["assetId"],
		candidates: [
			{ id: "a1", name: "interview.mp4" },
			{ id: "a2", name: "broll.mp4" },
			{ id: "a3", name: "sunset.mp4" },
		],
		question: "I found three video files. Which one should I use?",
	});
	assert.equal(p.kind, "selection");
	assert.equal(p.candidates?.length, 3);

	// "the second one" → the candidate's REAL id, never the display index.
	const r = resolvePendingAnswer(p, "the second one");
	assert.ok(r);
	assert.equal(r.kind, "selection");
	assert.equal(r.value, "a2", "ordinal resolves to the real asset id");
	reset();
});

test("PendingTask: ordinal out of range does NOT resolve (no mutation)", () => {
	reset();
	const p = createPending({
		runId: "run-3",
		kind: "selection",
		tool: "import_media",
		intent: "import_media",
		resolved: {},
		missing: ["assetId"],
		candidates: [
			{ id: "a1", name: "one.mp4" },
			{ id: "a2", name: "two.mp4" },
			{ id: "a3", name: "three.mp4" },
		],
		question: "Which one?",
	});
	// Only three exist, so "the seventh one" must not resolve.
	assert.equal(resolvePendingAnswer(p, "the seventh one"), null);
	assert.equal(resolvePendingAnswer(p, "blue"), null);
	// The pending task is untouched so the agent can ask again.
	assert.equal(getPendingForRun("run-3")?.id, p.id);
	reset();
});

test("PendingTask: free-form (non-enum) answers still resolve a parameter", () => {
	reset();
	const p = createPending({
		runId: "run-4",
		kind: "clarification",
		tool: "remove_silence",
		intent: "remove_silence",
		resolved: { clipId: "c1" },
		missing: ["mode"],
		choices: ["conservative", "balanced", "aggressive"],
		question: "How aggressively?",
	});
	// Typed enum word.
	assert.equal(resolvePendingAnswer(p, "aggressive")?.value, "aggressive");
	// Free-form phrasings the LLM can map (the tool re-validates).
	assert.ok(resolvePendingAnswer(p, "remove anything longer than half a second"));
	assert.ok(resolvePendingAnswer(p, "keep natural pauses, only remove dead air"));
	reset();
});

test("PendingTask: selection matches a candidate by name too", () => {
	reset();
	const p = createPending({
		runId: "run-5",
		kind: "selection",
		tool: "import_media",
		intent: "import_media",
		resolved: {},
		missing: ["assetId"],
		candidates: [
			{ id: "x", name: "sunset.mp4" },
			{ id: "y", name: "interview.mp4" },
		],
		question: "Which video?",
	});
	assert.equal(resolvePendingAnswer(p, "the video called sunset")?.value, "x");
	assert.equal(resolvePendingAnswer(p, "sunset.mp4")?.value, "x");
	assert.equal(resolvePendingAnswer(p, "interview")?.value, "y");
	reset();
});

test("PendingTask: an auth pending is distinct from clarification/selection", () => {
	reset();
	const p = createPending({
		runId: "run-6",
		kind: "auth",
		tool: "browser_download",
		intent: "browser_media",
		resolved: { url: "https://example.com/clip" },
		missing: ["user_auth"],
		question: "Please log in in the browser window, then tell me to continue.",
	});
	assert.equal(p.kind, "auth");
	assert.ok(hasPending("run-6"));
	// Auth resumes on a plain "continue"/"done" acknowledgement.
	assert.ok(resolvePendingAnswer(p, "continue"));
	reset();
});

test("PendingTask: only one pending per run; a new ask replaces the old", () => {
	reset();
	createPending({
		runId: "run-7",
		kind: "clarification",
		tool: "remove_silence",
		intent: "remove_silence",
		resolved: {},
		missing: ["mode"],
		choices: ["conservative"],
		question: "How aggressively?",
	});
	const second = createPending({
		runId: "run-7",
		kind: "selection",
		tool: "import_media",
		intent: "import_media",
		resolved: {},
		missing: ["assetId"],
		candidates: [{ id: "z", name: "z.mp4" }],
		question: "Which?",
	});
	assert.equal(getPendingForRun("run-7")?.id, second.id, "latest ask wins");
	clearPendingForRun("run-7");
	assert.equal(getPendingForRun("run-7"), null);
	reset();
});

test("P0-3: a pending survives into the next run (latest lookup is run-id independent)", () => {
	reset();
	const p = createPending({
		runId: "tasks-run-1",
		kind: "clarification",
		tool: "remove_silence",
		intent: "remove_silence",
		resolved: { clipId: "c1" },
		missing: ["mode"],
		choices: ["conservative", "aggressive"],
		question: "How aggressively?",
	});
	// The answer arrives as a NEW run: both the agent-tasks id and the
	// telemetry id differ from the run that asked. Per-run lookup (the old
	// resume path) can never find the question — latest-pending must.
	assert.equal(getPendingForRun("tasks-run-2"), null);
	assert.equal(getPendingForRun("telemetry-9"), null);
	const found = getLatestPending();
	assert.ok(found, "the next run must find the agent's live question");
	assert.equal(found.id, p.id);
	assert.equal(resolvePendingAnswer(found, "aggressive")?.value, "aggressive");
	assert.equal(consumePending(found.id)?.tool, "remove_silence");
	assert.equal(getLatestPending(), null, "consumed question is gone");
	reset();
});

test("P0-3: a newer ask supersedes a live pending from an older run", () => {
	reset();
	const first = createPending({
		runId: "run-a",
		kind: "clarification",
		tool: "remove_silence",
		intent: "remove_silence",
		resolved: {},
		missing: ["mode"],
		choices: ["aggressive"],
		question: "How aggressively?",
	});
	const second = createPending({
		runId: "run-b",
		kind: "selection",
		tool: "import_media",
		intent: "import_media",
		resolved: {},
		missing: ["assetId"],
		candidates: [{ id: "z", name: "z.mp4" }],
		question: "Which?",
	});
	assert.equal(getLatestPending()?.id, second.id, "only the newest question is live");
	assert.equal(getPendingById(first.id), null, "stale question cannot resurrect");
	reset();
});
