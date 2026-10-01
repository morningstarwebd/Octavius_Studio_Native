/**
 * Agent task transaction runtime.
 *
 * One agent request = ONE logical task = ONE undoable engine operation.
 * - The first mutating tool call opens an engine batch (beginBatch).
 * - Task end commits the batch as a single LOAD_PROJECT history entry.
 * - A separate task history enables /undo-agent and /redo-agent at task
 *   granularity, independent of (and never evicting) the editor's history.
 */
import { type Project, engineStore } from "@/features/editor/engine";
import type { ToolSet } from "ai";
import {
	type PendingCandidate,
	type PendingKind,
	createPending,
} from "./pending-tasks";

export type AgentToolMetadata = {
	mutatesEditor: boolean;
	mutatesBrowser: boolean;
	requiresFreshObservation: boolean;
};

export interface AgentTaskOp {
	tool: string;
	ok: boolean;
	at: number;
}

export interface AgentTaskRecord {
	id: string;
	runId: string | null;
	description: string;
	model: string | null;
	provider: string | null;
	startedAt: number;
	endedAt: number | null;
	status: "open" | "completed" | "aborted" | "error";
	ops: AgentTaskOp[];
	/** State reference captured before the first mutation (reducer-immutability makes refs safe). */
	before: Project | null;
	after: Project | null;
	inputTokens: number;
	outputTokens: number;
}

export interface AgentRunRecord {
	id: string;
	request: string;
	model: string | null;
	provider: string | null;
	startedAt: number;
	endedAt: number | null;
	status: "open" | "completed" | "aborted" | "error";
	inputTokens: number;
	outputTokens: number;
	steps: number;
	toolCalls: number;
	taskIds: string[];
}

const MAX_TASK_HISTORY = 50;
const MAX_RUN_HISTORY = 100;

interface RuntimeState {
	activeTask: AgentTaskRecord | null;
	activeRun: AgentRunRecord | null;
	batchOpen: boolean;
	editorMutated: boolean;
	taskHistory: AgentTaskRecord[];
	taskRedoStack: AgentTaskRecord[];
	runHistory: AgentRunRecord[];
}

const runtime: RuntimeState = {
	activeTask: null,
	activeRun: null,
	batchOpen: false,
	editorMutated: false,
	taskHistory: [],
	taskRedoStack: [],
	runHistory: [],
};

let internalUndoOp = false;

// Any non-agent dispatch invalidates the task redo stack (state diverged).
engineStore.subscribe(() => {
	if (internalUndoOp) return;
	if (runtime.taskRedoStack.length) runtime.taskRedoStack = [];
});

function genId(prefix: string): string {
	return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

// ── Task lifecycle ────────────────────────────────────────────────────────────

export function beginAgentTask(
	description: string,
	meta?: {
		runId?: string | null;
		model?: string | null;
		provider?: string | null;
	},
): AgentTaskRecord {
	if (runtime.activeTask) return runtime.activeTask;
	const task: AgentTaskRecord = {
		id: genId("task"),
		runId: meta?.runId ?? null,
		description,
		model: meta?.model ?? null,
		provider: meta?.provider ?? null,
		startedAt: Date.now(),
		endedAt: null,
		status: "open",
		ops: [],
		before: null,
		after: null,
		inputTokens: 0,
		outputTokens: 0,
	};
	runtime.activeTask = task;
	runtime.editorMutated = false;
	return task;
}

export function endAgentTask(
	status: "completed" | "aborted" | "error",
	usage?: { inputTokens?: number; outputTokens?: number },
): AgentTaskRecord | null {
	const task = runtime.activeTask;
	if (!task) return null;
	if (runtime.batchOpen) {
		try {
			engineStore.endBatch(
				status === "completed" ? `Agent: ${task.description}` : undefined,
			);
		} finally {
			runtime.batchOpen = false;
		}
	}
	task.status = status;
	task.endedAt = Date.now();
	if (usage) {
		task.inputTokens = usage.inputTokens ?? task.inputTokens;
		task.outputTokens = usage.outputTokens ?? task.outputTokens;
	}
	const after = engineStore.getState();
	task.after = after;
	if (runtime.editorMutated && task.before && after !== task.before && status !== "aborted") {
		runtime.taskHistory.push(task);
		if (runtime.taskHistory.length > MAX_TASK_HISTORY)
			runtime.taskHistory.shift();
	}
	runtime.activeTask = null;
	syncRunFromTask(task);
	return task;
}

export function getActiveAgentTask(): AgentTaskRecord | null {
	return runtime.activeTask;
}

export function agentTaskHistory(): readonly AgentTaskRecord[] {
	return runtime.taskHistory;
}

// ── Task-level undo/redo ──────────────────────────────────────────────────────

export function undoLastAgentTask(): {
	ok: boolean;
	description?: string;
	error?: string;
} {
	if (runtime.activeTask)
		return { ok: false, error: "An agent task is still running." };
	const last = runtime.taskHistory[runtime.taskHistory.length - 1];
	if (!last || !last.before)
		return { ok: false, error: "No completed agent task to undo." };
	internalUndoOp = true;
	try {
		engineStore.dispatch(
			{ type: "LOAD_PROJECT", payload: { project: last.before } } as never,
			{
				skipHistory: true,
			},
		);
	} finally {
		internalUndoOp = false;
	}
	runtime.taskHistory.pop();
	runtime.taskRedoStack.push(last);
	return { ok: true, description: last.description };
}

export function redoAgentTask(): {
	ok: boolean;
	description?: string;
	error?: string;
} {
	if (runtime.activeTask)
		return { ok: false, error: "An agent task is still running." };
	const next = runtime.taskRedoStack[runtime.taskRedoStack.length - 1];
	if (!next || !next.after)
		return { ok: false, error: "No agent task to redo." };
	internalUndoOp = true;
	try {
		engineStore.dispatch(
			{ type: "LOAD_PROJECT", payload: { project: next.after } } as never,
			{
				skipHistory: true,
			},
		);
	} finally {
		internalUndoOp = false;
	}
	runtime.taskRedoStack.pop();
	runtime.taskHistory.push(next);
	return { ok: true, description: next.description };
}

// ── Run ledger ────────────────────────────────────────────────────────────────

export function beginAgentRun(
	request: string,
	meta?: { model?: string | null; provider?: string | null },
): AgentRunRecord {
	if (runtime.activeRun) endAgentRun("aborted");
	const run: AgentRunRecord = {
		id: genId("run"),
		request,
		model: meta?.model ?? null,
		provider: meta?.provider ?? null,
		startedAt: Date.now(),
		endedAt: null,
		status: "open",
		inputTokens: 0,
		outputTokens: 0,
		steps: 0,
		toolCalls: 0,
		taskIds: [],
	};
	runtime.activeRun = run;
	return run;
}

export function endAgentRun(
	status: "completed" | "aborted" | "error",
): AgentRunRecord | null {
	const run = runtime.activeRun;
	if (!run) return null;
	if (runtime.activeTask) {
		endAgentTask(status, {});
	}
	run.status = status;
	run.endedAt = Date.now();
	runtime.runHistory.push(run);
	if (runtime.runHistory.length > MAX_RUN_HISTORY) runtime.runHistory.shift();
	runtime.activeRun = null;
	return run;
}

export function recordAgentStep(usage?: {
	inputTokens?: number;
	outputTokens?: number;
}): void {
	const run = runtime.activeRun;
	const task = runtime.activeTask;
	if (run) {
		run.steps += 1;
		if (usage?.inputTokens) run.inputTokens += usage.inputTokens;
		if (usage?.outputTokens) run.outputTokens += usage.outputTokens;
	}
	if (task && usage) {
		task.inputTokens += usage.inputTokens ?? 0;
		task.outputTokens += usage.outputTokens ?? 0;
	}
}

function syncRunFromTask(task: AgentTaskRecord): void {
	const run = runtime.activeRun;
	if (!run) return;
	run.toolCalls += task.ops.length;
	if (!run.taskIds.includes(task.id)) run.taskIds.push(task.id);
}

export function agentRunHistory(): readonly AgentRunRecord[] {
	return runtime.runHistory;
}

export function getActiveAgentRun(): AgentRunRecord | null {
	return runtime.activeRun;
}

/** Session aggregate for the /usage surface. */
export function agentSessionUsage(): {
	runs: number;
	toolCalls: number;
	inputTokens: number;
	outputTokens: number;
	tasks: number;
} {
	let runs = 0;
	let toolCalls = 0;
	let inputTokens = 0;
	let outputTokens = 0;
	for (const r of runtime.runHistory) {
		runs += 1;
		toolCalls += r.toolCalls;
		inputTokens += r.inputTokens;
		outputTokens += r.outputTokens;
	}
	return {
		runs,
		toolCalls,
		inputTokens,
		outputTokens,
		tasks: runtime.taskHistory.length,
	};
}

// ── Tool envelope (the only mutation gateway) ─────────────────────────────────

const TASK_BOUNDARY_TOOLS = new Set([
	"undo",
	"redo",
	"undo_agent_task",
	"redo_agent_task",
]);

const READ_ONLY_TOOLS = new Set([
	"get_project_summary",
	"get_media_assets",
	"search_clips",
	"get_clip",
	"get_track",
	"get_available_effects",
	"list_markers",
	"list_transitions",
	"get_agent_usage",
	"get_context",
	"get_vision_status",
	"list_skills",
]);

export const TOOL_METADATA: Record<string, AgentToolMetadata> = {
	browser_open: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: true },
	browser_close: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: false },
	browser_navigate: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: true },
	browser_back: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: true },
	browser_forward: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: true },
	browser_reload: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: true },
	browser_observe: { mutatesEditor: false, mutatesBrowser: false, requiresFreshObservation: true },
	browser_click: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: true },
	browser_type: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: false },
	browser_press: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: false },
	browser_scroll: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: false },
	browser_wait: { mutatesEditor: false, mutatesBrowser: false, requiresFreshObservation: false },
	browser_take_control: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: true },
	browser_resume: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: true },
	browser_pause: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: false },
	browser_stop: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: false },
	browser_new_tab: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: true },
	browser_switch_tab: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: true },
	browser_close_tab: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: true },
	browser_authorize_action: { mutatesEditor: false, mutatesBrowser: false, requiresFreshObservation: false },
	browser_download: { mutatesEditor: false, mutatesBrowser: true, requiresFreshObservation: false },
	browser_import: { mutatesEditor: true, mutatesBrowser: false, requiresFreshObservation: false },
	browser_add_to_timeline: { mutatesEditor: true, mutatesBrowser: false, requiresFreshObservation: false },
	research_extract: { mutatesEditor: false, mutatesBrowser: false, requiresFreshObservation: false },
};

function toolMetadata(name: string): AgentToolMetadata {
	return TOOL_METADATA[name] ?? { mutatesEditor: !READ_ONLY_TOOLS.has(name), mutatesBrowser: false, requiresFreshObservation: false };
}

/** The machine-readable shape a tool returns when it needs an answer. */
interface NeedsInputResult {
	ok?: boolean;
	needsInput?: boolean;
	kind?: PendingKind;
	missing?: string[];
	question?: string;
	intent?: string;
	resolved?: Record<string, unknown>;
	choices?: string[];
	candidates?: PendingCandidate[];
}

/**
 * INVARIANT E/F: a tool that answers with `needsInput` opens a PendingTask so
 * the NEXT user message resumes this exact task instead of starting a new one.
 * Registration happens here (the single choke point every tool passes
 * through), so no tool can forget it.
 */
function registerPending(
	runId: string | null,
	tool: string,
	result: NeedsInputResult,
): void {
	if (!runId || !result.question || !result.missing?.length) return;
	createPending({
		runId,
		kind: result.kind ?? "clarification",
		tool,
		intent: result.intent ?? tool,
		resolved: result.resolved ?? {},
		missing: result.missing,
		question: result.question,
		...(result.choices ? { choices: result.choices } : {}),
		...(result.candidates ? { candidates: result.candidates } : {}),
	});
}

/**
 * Wrap a ToolSet so every execute() is tracked by the active task. The first
 * mutating tool opens the engine batch; task end commits it as one undo entry.
 */
export function withAgentTaskEnvelope<T extends ToolSet>(
	tools: T,
	meta?: { model?: string | null; provider?: string | null },
): T {
	const wrapped: Record<string, unknown> = {};
	for (const [name, t] of Object.entries(tools)) {
		const tool = t as { execute?: (...args: unknown[]) => unknown };
		if (typeof tool?.execute !== "function") {
			wrapped[name] = t;
			continue;
		}
		wrapped[name] = {
			...tool,
			execute: async (...args: unknown[]) => {
				const metadata = toolMetadata(name);
				const isBoundary = TASK_BOUNDARY_TOOLS.has(name);
				if (isBoundary && runtime.activeTask) {
					endAgentTask("completed");
				}
				if (!runtime.activeTask) {
					// The run id is read LIVE, not from the memo-time `meta`: the
					// envelope is built once per connection, long before any run
					// exists, so a captured runId would always be null and a
					// PendingTask could never be attached to its run.
					beginAgentTask("Agent edit", {
						...meta,
						runId: runtime.activeRun?.id ?? null,
					});
				}
				const task = runtime.activeTask;
				if (!task) throw new Error("agent-tasks: failed to open a task");
				// INVARIANT J: a mutating tool may open the batch BEFORE it knows
				// whether it will actually mutate (the precondition check lives
				// inside execute). If the tool comes back with needsInput, the
				// batch is CANCELLED so the question the agent asks leaves zero
				// undo entries — asking must never be undoable.
				const openedBatch = metadata.mutatesEditor && !runtime.batchOpen;
				if (openedBatch) {
					engineStore.beginBatch();
					runtime.batchOpen = true;
					runtime.editorMutated = true;
					if (!task.before) task.before = engineStore.getState();
				}
				try {
					const raw = await (
						tool.execute as (a: unknown, b: unknown) => unknown
					)(args[0], args[1]);
					const result = raw as NeedsInputResult | undefined;
					if (openedBatch && result?.needsInput === true) {
						// Nothing was mutated: discard the batch entirely.
						engineStore.cancelBatch(task.before ?? undefined);
						runtime.batchOpen = false;
						runtime.editorMutated = false;
						task.ops.push({ tool: name, ok: true, at: Date.now() });
						registerPending(task.runId, name, result);
						return result as never;
					}
					const ok = result?.ok !== false;
					task.ops.push({ tool: name, ok, at: Date.now() });
					return result as never;
				} catch (err) {
					task.ops.push({ tool: name, ok: false, at: Date.now() });
					throw err;
				}
			},
		};
	}
	return wrapped as T;
}
