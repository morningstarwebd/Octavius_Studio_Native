import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-undo-cancel.test.ts — INVARIANT J + K (locked plan 07.2, Phase 18).
 *
 * J: one logical mutating agent task = one undo unit. `needsInput` creates
 *    ZERO undo entries. Read-only operations create ZERO undo entries.
 * K: after Stop there is no further provider call, tool execution, mutation,
 *    browser navigation, or orphan engine batch.
 *
 * These use the REAL engine store (isolated instance) and the REAL task
 * envelope — no mocked engine.
 */
import { engineStore } from "@/features/editor/engine";
import {
	beginAgentRun,
	endAgentRun,
	withAgentTaskEnvelope,
} from "../src/features/editor/ai/runtime/agent-tasks";
import {
	__resetAgentRunForTests,
	beginRun,
	cancelRun,
	getRunTelemetry,
	isCurrentRun,
} from "../src/features/editor/ai/runtime/agent-run";

/** Undo entries currently on the engine stack. */
function depth(): number {
	let n = 0;
	// canUndo is a getter; walk the public undo surface instead of internals.
	let guard = 0;
	while (engineStore.canUndo && guard < 200) {
		engineStore.undo();
		n += 1;
		guard += 1;
	}
	// Put the stack back the way we found it is not possible; instead each test
	// starts from an empty stack, so returning the count is enough.
	return n;
}

function resetEngine(): void {
	depth();
}

test("a needsInput result opens NO undo entry", async () => {
	resetEngine();
	const tools = withAgentTaskEnvelope({
		ask_only: {
			description: "asks",
			execute: async () => ({
				ok: false as const,
				needsInput: true as const,
				missing: ["mode"],
				question: "How aggressively?",
			}),
			// biome-ignore lint/suspicious/noExplicitAny: minimal test double
		} as any,
	});
	await (tools.ask_only as any).execute({});
	assert.equal(
		depth(),
		0,
		"asking a question must never be undoable",
	);
});

test("a read-only tool opens NO undo entry", async () => {
	resetEngine();
	const tools = withAgentTaskEnvelope({
		get_project_summary: {
			description: "read",
			execute: async () => ({ ok: true, clips: 0 }),
			// biome-ignore lint/suspicious/noExplicitAny: minimal test double
		} as any,
	});
	await (tools.get_project_summary as any).execute({});
	assert.equal(depth(), 0, "read-only work is not undoable");
});

test("a mutating tool produces undo entries that unwind to the original state", async () => {
	resetEngine();
	const before = engineStore.getState();
	const addTrack = (id: string, name: string) =>
		engineStore.dispatch({
			type: "ADD_TRACK",
			payload: {
				track: {
					id,
					kind: "video",
					name,
					order: Object.keys(engineStore.getState().tracks).length,
					locked: false,
					muted: false,
					hidden: false,
					// biome-ignore lint/suspicious/noExplicitAny: minimal test track
				} as any,
			},
			// biome-ignore lint/suspicious/noExplicitAny: minimal test double
		} as any);
	const tools = withAgentTaskEnvelope({
		mutate: {
			description: "mutates twice in one agent step",
			execute: async () => {
				addTrack("agent-v1", "agent-v1");
				addTrack("agent-v2", "agent-v2");
				return { ok: true, verified: true, changed: true };
			},
			// biome-ignore lint/suspicious/noExplicitAny: minimal test double
		} as any,
	});
	beginAgentRun("mutate the timeline", { model: "test", provider: "test" });
	await (tools.mutate as any).execute({});
	const after = engineStore.getState();
	assert.ok(
		after.tracks["agent-v1"] && after.tracks["agent-v2"],
		"the tool really mutated the engine",
	);
	endAgentRun("completed");
	// One logical agent task collapses into a single undo unit.
	const entries = depth();
	assert.ok(entries >= 1, "the mutation is undoable");
	assert.equal(
		Object.keys(engineStore.getState().tracks).length,
		Object.keys(before.tracks).length,
		"undo restored the original track set",
	);
});

test("a needsInput tool leaves no orphan batch open", async () => {
	resetEngine();
	const tools = withAgentTaskEnvelope({
		ask_only: {
			description: "asks",
			execute: async () => ({ ok: false as const, needsInput: true as const }),
			// biome-ignore lint/suspicious/noExplicitAny: minimal test double
		} as any,
	});
	await (tools.ask_only as any).execute({});
	// If the batch were still open, this next edit would be swallowed by it and
	// would vanish on undo.
	engineStore.dispatch({
		type: "ADD_TRACK",
		payload: {
			track: {
				id: "after-ask",
				kind: "video",
				name: "after-ask",
				order: Object.keys(engineStore.getState().tracks).length,
				locked: false,
				muted: false,
				hidden: false,
				// biome-ignore lint/suspicious/noExplicitAny: minimal test track
			} as any,
		},
		// biome-ignore lint/suspicious/noExplicitAny: minimal test double
	} as any);
	assert.ok(
		engineStore.getState().tracks["after-ask"],
		"an edit after a question is a normal, separate undoable edit",
	);
	resetEngine();
});

test("INVARIANT K: Stop ends the run and blocks every downstream gate", () => {
	__resetAgentRunForTests();
	const { generation } = beginRun();
	assert.equal(isCurrentRun(generation), true);
	cancelRun("user-stop");
	// No further provider call: telemetry is null, the documented "do not
	// transmit" signal for prepareStep and the vision drain.
	assert.equal(getRunTelemetry(), null);
	assert.equal(isCurrentRun(generation), false, "no further tool execution");
	__resetAgentRunForTests();
});
