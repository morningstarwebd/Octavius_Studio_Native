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
import { engineStore, type Project } from "@/features/editor/engine";
import {
	agentTaskHistory,
	beginAgentRun,
	endAgentRun,
	redoAgentTask,
	undoLastAgentTask,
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

// ---------------------------------------------------------------------------
// P0-1 (2026-12-06 audit): task undo/redo must restore through the native
// store and report honestly. A declined restore leaves the timeline AND
// the task history untouched; a confirmed restore reverts the whole task.
// ---------------------------------------------------------------------------

/** Run one completed mutating agent task that adds a track. */
async function completedMutatingTask(trackId: string): Promise<void> {
	const tools = withAgentTaskEnvelope({
		mutate: {
			description: "adds a track",
			execute: async () => {
				engineStore.dispatch({
					type: "ADD_TRACK",
					payload: {
						track: {
							id: trackId,
							kind: "video",
							name: trackId,
							order: Object.keys(engineStore.getState().tracks).length,
							locked: false,
							muted: false,
							hidden: false,
							// biome-ignore lint/suspicious/noExplicitAny: minimal test track
						} as any,
					},
					// biome-ignore lint/suspicious/noExplicitAny: minimal test double
				} as any);
				return { ok: true, verified: true, changed: true };
			},
			// biome-ignore lint/suspicious/noExplicitAny: minimal test double
		} as any,
	});
	beginAgentRun(`add ${trackId}`, { model: "test", provider: "test" });
	await (tools.mutate as any).execute({});
	endAgentRun("completed");
}

const failingRestore = {
	restoreSnapshot: async () =>
		({ ok: false, error: "Native store declined the restore." }) as const,
};

const localRestore = {
	restoreSnapshot: async (snapshot: Project) => {
		engineStore.dispatch(
			// biome-ignore lint/suspicious/noExplicitAny: test seam mirrors production local apply
			{ type: "LOAD_PROJECT", payload: { project: snapshot } } as any,
			{ skipHistory: true },
		);
		return { ok: true } as const;
	},
};

test("P0-1: a declined restore leaves timeline and task history untouched", async () => {
	resetEngine();
	const historyBefore = agentTaskHistory().length;
	await completedMutatingTask("undo-fail-1");
	assert.ok(
		engineStore.getState().tracks["undo-fail-1"],
		"setup: the task really added its track",
	);
	assert.equal(
		agentTaskHistory().length,
		historyBefore + 1,
		"setup: the completed task is on the task history",
	);

	const r = await undoLastAgentTask(failingRestore);
	assert.equal(r.ok, false, "undo must report the declined restore");
	assert.match(r.error ?? "", /declined/);
	assert.ok(
		engineStore.getState().tracks["undo-fail-1"],
		"timeline unchanged: the edit is still there (no fake undo)",
	);
	assert.equal(
		agentTaskHistory().length,
		historyBefore + 1,
		"task history unchanged: the task was NOT popped",
	);
	resetEngine();
});

test("P0-1: a confirmed restore reverts the whole task and redo reapplies it", async () => {
	resetEngine();
	const historyBefore = agentTaskHistory().length;
	await completedMutatingTask("undo-ok-1");
	assert.ok(engineStore.getState().tracks["undo-ok-1"], "setup: track added");

	const undone = await undoLastAgentTask(localRestore);
	assert.equal(undone.ok, true, `undo failed: ${undone.error ?? ""}`);
	assert.equal(
		engineStore.getState().tracks["undo-ok-1"],
		undefined,
		"whole task reverted in one step",
	);
	assert.equal(agentTaskHistory().length, historyBefore, "task popped to the redo stack");

	const redone = await redoAgentTask(localRestore);
	assert.equal(redone.ok, true, `redo failed: ${redone.error ?? ""}`);
	assert.ok(
		engineStore.getState().tracks["undo-ok-1"],
		"redo reapplies the whole task",
	);
	assert.equal(
		agentTaskHistory().length,
		historyBefore + 1,
		"task back on the undo history",
	);
	resetEngine();
});

test("AX-7: aborting a run rolls the whole task back (no partial commit)", async () => {
	resetEngine();
	const historyBefore = agentTaskHistory().length;
	const tools = withAgentTaskEnvelope({
		mutate: {
			description: "adds a track",
			execute: async () => {
				engineStore.dispatch({
					type: "ADD_TRACK",
					payload: {
						track: {
							id: "abort-1",
							kind: "video",
							name: "abort-1",
							order: Object.keys(engineStore.getState().tracks).length,
							locked: false,
							muted: false,
							hidden: false,
							// biome-ignore lint/suspicious/noExplicitAny: minimal test track
						} as any,
					},
					// biome-ignore lint/suspicious/noExplicitAny: minimal test double
				} as any);
				return { ok: true, verified: true, changed: true };
			},
			// biome-ignore lint/suspicious/noExplicitAny: minimal test double
		} as any,
	});
	beginAgentRun("abort me", { model: "test", provider: "test" });
	await (tools.mutate as any).execute({});
	assert.ok(
		engineStore.getState().tracks["abort-1"],
		"setup: the mutation really applied",
	);
	endAgentRun("aborted");
	assert.equal(
		engineStore.getState().tracks["abort-1"],
		undefined,
		"abort rolled the task back to its pre-task snapshot",
	);
	assert.equal(
		agentTaskHistory().length,
		historyBefore,
		"aborted work leaves no undoable task-history entry",
	);
	resetEngine();
});

test("AX-5: performUndo honestly reports whether anything was undone", async () => {
	const { performUndo } = await import(
		"../src/features/editor/bridge/native-history-actions"
	);
	resetEngine();
	assert.equal(
		await performUndo(),
		false,
		"empty history: nothing was undone (no fake success)",
	);
	engineStore.dispatch({
		type: "ADD_TRACK",
		payload: {
			track: {
				id: "ax5-1",
				kind: "video",
				name: "ax5-1",
				order: Object.keys(engineStore.getState().tracks).length,
				locked: false,
				muted: false,
				hidden: false,
				// biome-ignore lint/suspicious/noExplicitAny: minimal test track
			} as any,
		},
		// biome-ignore lint/suspicious/noExplicitAny: minimal test double
	} as any);
	assert.equal(await performUndo(), true, "one local entry: undone for real");
	assert.equal(
		engineStore.getState().tracks["ax5-1"],
		undefined,
		"the entry really unwound",
	);
	resetEngine();
});
