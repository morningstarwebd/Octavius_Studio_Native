import assert from "node:assert/strict";
/**
 * agent-plan-telemetry.test.ts — GATE 7: per-step capability telemetry.
 *
 * Every agent step records which tool profiles were granted and how many
 * tools the provider request carried, so oversized requests are diagnosable
 * from the session ledger (not just Rust traces).
 */
import { test } from "node:test";
import {
	recordAgentPlan,
	useUsageStore,
} from "../src/features/editor/ai/runtime/usage-store";

function resetUsage() {
	useUsageStore.setState({
		session: { inputTokens: 0, outputTokens: 0, steps: 0 },
		lastRun: null,
		lastRunModel: null,
		planHistory: [],
		lastPlan: null,
		bump: 0,
	});
}

test("GATE7: recordAgentPlan stores profiles + tool count per step", () => {
	resetUsage();
	recordAgentPlan(["editor_core", "media"], 22);
	recordAgentPlan(["editor_core"], 19);
	const state = useUsageStore.getState();
	assert.equal(state.planHistory.length, 2);
	assert.deepEqual(state.planHistory[0]?.profiles, ["editor_core", "media"]);
	assert.equal(state.planHistory[0]?.toolCount, 22);
	assert.deepEqual(state.lastPlan?.profiles, ["editor_core"]);
	assert.equal(state.lastPlan?.toolCount, 19);
	resetUsage();
});

test("GATE7: plan history is bounded", () => {
	resetUsage();
	for (let i = 0; i < 70; i++) {
		recordAgentPlan(["editor_core"], i);
	}
	const state = useUsageStore.getState();
	assert.ok(state.planHistory.length <= 50);
	assert.equal(state.lastPlan?.toolCount, 69);
	resetUsage();
});
