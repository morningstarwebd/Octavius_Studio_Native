import assert from "node:assert/strict";
import { test } from "node:test";
import {
	__resetAgentRunForTests,
	beginRun,
	cancelRun,
	getRunTelemetry,
	isCurrentRun,
	onTransition,
} from "../src/features/editor/ai/runtime/agent-run";

test("beginRun bumps generation and exposes live telemetry", () => {
	__resetAgentRunForTests();
	const first = beginRun();
	assert.ok(first.runId.length > 0);
	assert.equal(typeof first.generation, "number");
	const telemetry = getRunTelemetry();
	assert.deepEqual(telemetry, first);
	assert.equal(isCurrentRun(first.generation), true);

	const second = beginRun();
	assert.ok(second.generation > first.generation);
	assert.notEqual(second.runId, first.runId);
	// Generation discard: the superseded generation no longer owns the loop.
	assert.equal(isCurrentRun(first.generation), false);
	assert.equal(isCurrentRun(second.generation), true);
	assert.deepEqual(getRunTelemetry(), second);
	__resetAgentRunForTests();
});

test("legal transitions apply; illegal edges refuse", () => {
	__resetAgentRunForTests();
	const { runId, generation } = beginRun();
	assert.equal(onTransition(runId, "streaming"), true);
	assert.equal(onTransition(runId, "tool-executing"), true);
	assert.equal(onTransition(runId, "awaiting-approval"), true);
	assert.equal(onTransition(runId, "streaming"), true);
	assert.equal(isCurrentRun(generation), true);
	// Unknown runId never applies.
	assert.equal(onTransition("run-does-not-exist", "streaming"), false);
	// Self-transition is not a legal edge.
	assert.equal(onTransition(runId, "streaming"), false);
	// Done is terminal: further transitions refuse.
	assert.equal(onTransition(runId, "done"), true);
	assert.equal(getRunTelemetry(), null);
	assert.equal(isCurrentRun(generation), false);
	assert.equal(onTransition(runId, "streaming"), false);
	__resetAgentRunForTests();
});

test("cancelled is terminal — any transition out is refused", () => {
	__resetAgentRunForTests();
	const { runId, generation } = beginRun();
	assert.equal(onTransition(runId, "streaming"), true);
	assert.equal(cancelRun("user-stop"), true);
	// Post-cancel gates read idle: no telemetry, no current run.
	assert.equal(getRunTelemetry(), null);
	assert.equal(isCurrentRun(generation), false);
	// Every exit from cancelled refuses, including back to done.
	for (const to of [
		"planning",
		"streaming",
		"tool-executing",
		"awaiting-approval",
		"done",
		"cancelled",
	] as const) {
		assert.equal(onTransition(runId, to), false, `expected ${to} to refuse`);
	}
	// Double cancel refuses as well.
	assert.equal(cancelRun("again"), false);
	__resetAgentRunForTests();
});

test("stale runId cannot transition the live run", () => {
	__resetAgentRunForTests();
	const old = beginRun();
	const live = beginRun();
	assert.equal(isCurrentRun(old.generation), false);
	assert.equal(onTransition(old.runId, "streaming"), false);
	assert.equal(onTransition(live.runId, "streaming"), true);
	__resetAgentRunForTests();
});

test("cancel with no live run refuses", () => {
	__resetAgentRunForTests();
	assert.equal(getRunTelemetry(), null);
	assert.equal(cancelRun("nothing-live"), false);
	assert.equal(isCurrentRun(9999), false);
});
