/**
 * Task context (locked plan 07.1).
 *
 * Without this the agent has to reconstruct "what was happening" from chat
 * history on every turn, which is exactly what breaks multi-step work:
 *
 *   User: Find me a cinematic sunset video online.
 *   User: The second one.              ← which "second one"?
 *   User: Put it on V2 at the end.     ← "it" = the download, from where?
 *
 * The context is explicit, task-scoped state. It is injected into the prompt
 * as readable facts (never internal profile names), and it is released when
 * the task ends.
 */
import type { PendingCandidate } from "./pending-tasks";

/** Structured placement, mirroring the browser_add_to_timeline contract. */
export interface TaskPlacement {
	targetTrackId?: string;
	placement?: "playhead" | "end" | "time";
	dropTimeMs?: number;
}

export interface TaskContext {
	taskId: string;
	intent: string;
	query?: string;
	candidates?: PendingCandidate[];
	selectedCandidate?: PendingCandidate;
	downloadId?: string;
	placement?: TaskPlacement;
	pageStateId?: string;
	browserSession?: string;
	tab?: string;
	updatedAt: number;
}

const contexts = new Map<string, TaskContext>();

export function beginTaskContext(taskId: string, intent: string): TaskContext {
	const ctx: TaskContext = {
		taskId,
		intent,
		updatedAt: Date.now(),
	};
	contexts.set(taskId, ctx);
	return ctx;
}

export function getTaskContext(taskId: string | null): TaskContext | null {
	if (!taskId) return null;
	return contexts.get(taskId) ?? null;
}

/** Mutate a context in place, stamping `updatedAt`. No-op for unknown tasks. */
function update(
	taskId: string,
	patch: Partial<TaskContext>,
): TaskContext | null {
	const ctx = contexts.get(taskId);
	if (!ctx) return null;
	Object.assign(ctx, patch, { updatedAt: Date.now() });
	return ctx;
}

export function recordBrowserCandidates(
	taskId: string,
	query: string,
	candidates: PendingCandidate[],
): void {
	update(taskId, { query, candidates });
}

export function recordSelection(
	taskId: string,
	candidate: PendingCandidate,
): void {
	update(taskId, { selectedCandidate: candidate });
}

export function recordDownload(taskId: string, downloadId: string): void {
	update(taskId, { downloadId });
}

export function recordPlacement(
	taskId: string,
	placement: TaskPlacement,
): void {
	update(taskId, { placement });
}

export function recordTab(
	taskId: string,
	tab: { sessionId?: string; tabId?: string; pageStateId?: string },
): void {
	update(taskId, {
		browserSession: tab.sessionId ?? undefined,
		tab: tab.tabId ?? undefined,
		pageStateId: tab.pageStateId ?? undefined,
	});
}

export function endTaskContext(taskId: string | null): void {
	if (!taskId) return;
	contexts.delete(taskId);
}

/**
 * Render the context for the prompt.
 *
 * Only facts, in plain language — no capability/profile vocabulary, no
 * internal ids the model cannot use.
 */
export function renderTaskContextBlock(ctx: TaskContext | null): string {
	if (!ctx) return "";
	const lines: string[] = [`TASK CONTEXT (current task, use it instead of guessing):`];
	lines.push(`- intent: ${ctx.intent}`);
	if (ctx.query) lines.push(`- current search: "${ctx.query}"`);
	if (ctx.candidates?.length) {
		lines.push(
			`- results found (${ctx.candidates.length}): ${ctx.candidates
				.map((c, i) => `${i + 1}. ${c.name}`)
				.join("; ")}`,
		);
	}
	if (ctx.selectedCandidate)
		lines.push(`- chosen result: ${ctx.selectedCandidate.name}`);
	if (ctx.downloadId)
		lines.push(`- downloaded file id: ${ctx.downloadId} (opaque id, never a path)`);
	if (ctx.placement?.targetTrackId)
		lines.push(
			`- placement: track ${ctx.placement.targetTrackId}${
				ctx.placement.placement
					? `, ${ctx.placement.placement}${
							ctx.placement.dropTimeMs != null
								? ` at ${Math.round(ctx.placement.dropTimeMs / 100) / 10}s`
								: ""
						}`
					: ""
			}`,
		);
	return lines.join("\n");
}

/** Test-only reset. */
export function __resetTaskContextsForTests(): void {
	contexts.clear();
}
