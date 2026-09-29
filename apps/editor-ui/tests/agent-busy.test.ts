/**
 * AI panel busy/Stop predicate (Audit Bug 5).
 *
 * Pins the failure mode that used to be unreproducible in tests: Stop
 * aborts the fetch, the SDK status returns to `ready`, but a tool part stays
 * frozen in `input-available` forever — so any predicate derived from part
 * state stayed busy for the rest of the session.
 *
 * Run with: node --import tsx --test tests/agent-busy.test.ts
 */
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	isAgentBusy,
	isTerminalRun,
} from "../src/features/editor/ai/ui/agent-busy";

test("BUSY-LIVE: every non-terminal run state is busy", () => {
	for (const state of [
		"planning",
		"streaming",
		"tool-executing",
		"awaiting-approval",
	]) {
		assert.equal(
			isAgentBusy({ run: { state }, status: "ready" }),
			true,
			`${state} must be busy even when the SDK status reads ready`,
		);
	}
});

test("BUSY-STOP: a cancelled run clears busy immediately", () => {
	// The instant `cancelRun` lands the Stop affordance must go away, even
	// though the aborted request's status may still read streaming.
	for (const status of ["streaming", "submitted", "ready"]) {
		assert.equal(
			isAgentBusy({ run: { state: "cancelled" }, status }),
			false,
			`cancelled + ${status} must not be busy`,
		);
	}
});

test("BUSY-STOP: frozen tool parts after Stop cannot pin busy forever", () => {
	// Regression for the reported bug: tool part parked in `input-available`
	// + SDK back to `ready` + run cancelled ⇒ idle. The old predicate read
	// hasPendingTool=true here and never recovered.
	assert.equal(
		isAgentBusy({ run: { state: "cancelled" }, status: "ready" }),
		false,
	);
});

test("BUSY-FINISH: a completed run is not busy", () => {
	assert.equal(isAgentBusy({ run: { state: "done" }, status: "ready" }), false);
	// …even if a stale status lingers for a frame after onFinish.
	assert.equal(
		isAgentBusy({ run: { state: "done" }, status: "streaming" }),
		false,
	);
});

test("BUSY-NO-RUN: falls back to the SDK status", () => {
	assert.equal(isAgentBusy({ run: null, status: "streaming" }), true);
	assert.equal(isAgentBusy({ run: null, status: "submitted" }), true);
	assert.equal(isAgentBusy({ run: null, status: "ready" }), false);
	assert.equal(isAgentBusy({ run: null, status: "error" }), false);
});

test("BUSY-TERMINAL: only done and cancelled are terminal", () => {
	assert.equal(isTerminalRun(null), false);
	assert.equal(isTerminalRun({ state: "planning" }), false);
	assert.equal(isTerminalRun({ state: "tool-executing" }), false);
	assert.equal(isTerminalRun({ state: "awaiting-approval" }), false);
	assert.equal(isTerminalRun({ state: "done" }), true);
	assert.equal(isTerminalRun({ state: "cancelled" }), true);
});
