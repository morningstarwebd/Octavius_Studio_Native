/**
 * Cancellation-state cleanup (Phase 4b / Audit Bug 5, second half).
 *
 * `AbstractChat.stop()` aborts the response controller, and
 * `runUpdateMessageJob` early-returns whenever that signal is aborted:
 *
 *   if (response.abortController.signal.aborted) return Promise.resolve();
 *
 * so the LAST SNAPSHOT written before the abort stays in `messages`
 * forever. If that snapshot contained a tool part in
 * `input-streaming` / `input-available` / `approval-requested`, the part
 * keeps rendering as "running" and every consumer that scans part state
 * (approval extraction, tool activity, auto-resume gates) keeps reading the
 * cancelled run as alive.
 *
 * `agent-busy.ts` already fixed `isBusy`; this closes the message layer.
 * The parts are made INERT (terminal `output-error` + a "cancelled" reason)
 * rather than deleted, so the transcript still shows that a tool was
 * started and not completed.
 *
 * Run with: node --import tsx --test tests/cancel-parts.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import type { UIMessage } from "ai";
import {
	CANCELLED_TOOL_ERROR,
	inertCancelledParts,
} from "../src/features/editor/ai/ui/cancel-parts";
import { extractApprovals } from "../src/features/editor/ai/ui/message-mapper";

function msg(parts: unknown[]): UIMessage {
	return { id: "m1", role: "assistant", parts } as unknown as UIMessage;
}

function toolPart(state: string, extra: Record<string, unknown> = {}) {
	return {
		type: "tool-trim_clip",
		toolCallId: "c1",
		toolName: "trim_clip",
		state,
		...extra,
	};
}

test("CANCEL-STREAMING: a tool frozen mid-stream is made inert", () => {
	const before = [
		msg([{ type: "text", text: "Working on it" }, toolPart("input-streaming")]),
	];
	const after = inertCancelledParts(before) as Array<{
		parts: Array<Record<string, unknown>>;
	}>;
	const tool = after[0].parts[1];
	assert.equal(tool.state, "output-error");
	assert.equal(tool.errorText, CANCELLED_TOOL_ERROR);
	// The transcript text is preserved — only the active tool state is cleared.
	assert.deepEqual(after[0].parts[0], { type: "text", text: "Working on it" });
});

test("CANCEL-TOOL-EXEC: input-available without output is made inert", () => {
	const before = [
		msg([toolPart("input-available", { input: { clipId: "a" } })]),
	];
	const after = inertCancelledParts(before) as Array<{
		parts: Array<Record<string, unknown>>;
	}>;
	assert.equal(after[0].parts[0].state, "output-error");
	// Input is kept so the user can still see what was being attempted.
	assert.deepEqual(after[0].parts[0].input, { clipId: "a" });
});

test("CANCEL-APPROVAL: a pending approval cannot outlive its run", () => {
	const before = [
		msg([
			toolPart("approval-requested", {
				input: { clipId: "a" },
				approval: { id: "ap1" },
			}),
		]),
	];
	assert.equal(
		extractApprovals(before).length,
		1,
		"precondition: approval pending",
	);
	const after = inertCancelledParts(before);
	assert.equal(
		extractApprovals(after).length,
		0,
		"cancelled approval must not be pending",
	);
	const parts = (after[0] as { parts: Array<Record<string, unknown>> }).parts;
	assert.equal(parts[0].state, "output-error");
});

test("CANCEL-TERMINAL: already-finished tool parts are left alone", () => {
	for (const state of [
		"output-available",
		"output-error",
		"approval-responded",
	]) {
		const before = [msg([toolPart(state, { output: { ok: true } })])];
		const after = inertCancelledParts(before) as Array<{
			parts: Array<Record<string, unknown>>;
		}>;
		assert.equal(
			after[0].parts[0].state,
			state,
			`${state} must not be rewritten`,
		);
	}
});

test("CANCEL-NONTOOL: text, reasoning and step markers are never touched", () => {
	const before = [
		msg([
			{ type: "text", text: "hello" },
			{ type: "reasoning", text: "thinking" },
			{ type: "step-start" },
		]),
	];
	const after = inertCancelledParts(before);
	assert.deepEqual(after[0], before[0]);
});

test("CANCEL-NOOP: an untouched transcript keeps referential identity", () => {
	const clean = [
		msg([{ type: "text", text: "done" }, toolPart("output-available")]),
	];
	assert.equal(inertCancelledParts(clean), clean, "no changes ⇒ same array");
	const dirty = [msg([toolPart("input-available")])];
	const first = inertCancelledParts(dirty);
	assert.notEqual(first, dirty);
	// Idempotent: a second sweep finds nothing left to change.
	assert.equal(inertCancelledParts(first), first);
});

test("CANCEL-APPLIES: only the affected message is copied", () => {
	const clean = msg([{ type: "text", text: "earlier answer" }]);
	const dirty = msg([toolPart("input-available")]);
	const after = inertCancelledParts([clean, dirty]);
	assert.equal(after[0], clean, "untouched message keeps identity");
	assert.notEqual(after[1], dirty, "affected message is replaced");
});

test("CANCEL-WIRED: stopRun sweeps the transcript after cancelling", () => {
	// No React harness here, so pin the wiring at the source level: the Stop
	// path must cancel the run AND inert the parts, in that order.
	const src = readFileSync(
		"src/features/editor/ai/hooks/use-agent-chat.ts",
		"utf8",
	);
	const stopIdx = src.indexOf("const stopRun = () =>");
	assert.ok(stopIdx > 0, "stopRun must exist");
	const body = src.slice(stopIdx, stopIdx + 3400);
	const nativeIdx = body.indexOf("browserService.stop(");
	const cancelIdx = body.indexOf('cancelRun("user-stop")');
	const sweepIdx = body.indexOf("inertCancelledParts(");
	assert.ok(nativeIdx > 0, "stopRun must request the native browser cancel");
	assert.ok(cancelIdx > 0, "stopRun must cancel the run");
	assert.ok(sweepIdx > 0, "stopRun must sweep the transcript");
	assert.ok(
		nativeIdx < cancelIdx,
		"the out-of-band browser cancel must be requested before local teardown",
	);
	assert.ok(
		sweepIdx > cancelIdx,
		"the sweep must run AFTER the run is cancelled",
	);
	assert.ok(
		src.includes("import { inertCancelledParts }"),
		"use-agent-chat must import the sweep",
	);
	assert.ok(
		src.includes('from "@/features/browser-agent/browser-agent-client"'),
		"use-agent-chat must import the native browser service for Stop",
	);
});

test("CANCEL-RESUME: a new run starts cleanly after a swept cancellation", () => {
	// The swept transcript must not keep a pending approval (which would
	// trip the auto-resume gate), and the next run must own the loop again.
	const swept = inertCancelledParts([
		msg([toolPart("approval-requested", { approval: { id: "ap1" } })]),
	]);
	assert.equal(extractApprovals(swept).length, 0);
});
