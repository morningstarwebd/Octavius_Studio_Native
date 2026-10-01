import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-run-states.test.ts — locked plan 04 §4.4.
 *
 * Agent X needs a real state machine so the UI (and the loop) can tell apart:
 *   awaiting-approval      sensitive action awaiting approval (SDK parts)
 *   awaiting-clarification a parameter decision is missing
 *   awaiting-selection     an object choice is missing
 *   awaiting-user-auth     the human must act in the browser (login)
 *   verifying              postcondition re-read in progress
 *
 * Terminal states (done / cancelled) must remain terminal — that invariant is
 * what makes Stop mean Stop.
 */
import {
	__resetAgentRunForTests,
	beginRun,
	cancelRun,
	getRunTelemetry,
	isCurrentRun,
	onTransition,
	useAgentRunState,
} from "../src/features/editor/ai/runtime/agent-run";

test("run enters awaiting-clarification and returns to streaming", () => {
	__resetAgentRunForTests();
	const { runId } = beginRun();
	assert.equal(onTransition(runId, "awaiting-clarification"), true);
	assert.equal(onTransition(runId, "streaming"), true);
	__resetAgentRunForTests();
});

test("run enters awaiting-selection and awaiting-user-auth", () => {
	__resetAgentRunForTests();
	const a = beginRun();
	assert.equal(onTransition(a.runId, "awaiting-selection"), true);
	assert.equal(onTransition(a.runId, "awaiting-user-auth"), true);
	assert.equal(onTransition(a.runId, "verifying"), true);
	assert.equal(onTransition(a.runId, "done"), true);
	__resetAgentRunForTests();
});

test("terminal states have no exits (Stop means Stop)", () => {
	__resetAgentRunForTests();
	const { runId } = beginRun();
	assert.equal(onTransition(runId, "cancelled"), true);
	for (const to of [
		"planning",
		"streaming",
		"tool-executing",
		"awaiting-clarification",
		"awaiting-selection",
		"awaiting-user-auth",
		"verifying",
		"done",
	] as const) {
		assert.equal(onTransition(runId, to), false, `cancelled must not exit to ${to}`);
	}
	__resetAgentRunForTests();
});

test("a cancelled run is never current and never transmittable", () => {
	__resetAgentRunForTests();
	const { runId, generation } = beginRun();
	assert.equal(isCurrentRun(generation), true);
	assert.ok(getRunTelemetry());
	cancelRun("user-stop");
	assert.equal(isCurrentRun(generation), false, "Stop kills the generation");
	assert.equal(getRunTelemetry(), null, "no further provider calls");
	assert.equal(onTransition(runId, "streaming"), false);
	__resetAgentRunForTests();
});

test("pending question keeps the run alive (not cancelled) until answered", () => {
	__resetAgentRunForTests();
	const { runId, generation } = beginRun();
	onTransition(runId, "awaiting-clarification");
	// An awaiting-* run is still the live run: the next user message resumes it.
	assert.equal(isCurrentRun(generation), true);
	assert.ok(getRunTelemetry());
	__resetAgentRunForTests();
});
