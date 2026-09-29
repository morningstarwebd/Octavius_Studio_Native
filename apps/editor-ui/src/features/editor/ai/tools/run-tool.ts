/**
 * Shared tool executor.
 *
 * This is the ONE place that turns a (toolName, args) pair into an executed
 * editor action. Both the natural-language path (the Vercel AI SDK agent) and
 * the slash-command path route through here, so they provably use the same
 * tool objects and the same approval policy (APPROVAL_REQUIRED_TOOLS).
 */
import type { ToolSet } from "ai";
import {
	beginAgentRun,
	endAgentRun,
	withAgentTaskEnvelope,
} from "../runtime/agent-tasks";
import { requiresApproval } from "./approval-policy";
import { buildEditorTools } from "./registry";

export interface ToolExecutionResult {
	ok: boolean;
	/** The raw tool result object (already normalized by the tool). */
	result?: unknown;
	error?: string;
	/** Whether this tool is in the approval-gated set. */
	needsApproval?: boolean;
}

/** Whether a tool name requires explicit approval before executing. */
export function isToolApprovalRequired(toolName: string): boolean {
	return requiresApproval(toolName);
}

/** Resolve a registered tool by name (same object the LLM agent uses). */
export function getEditorTool(toolName: string): ToolSet[string] | undefined {
	return withAgentTaskEnvelope(buildEditorTools())[toolName];
}

/**
 * Execute an editor tool by name + args.
 *
 * This is the exact function the LLM agent's tool calls resolve to (the SDK
 * invokes `buildEditorTools()[name].execute`). Slash commands call it directly,
 * so there is a single execution path and a single approval policy.
 *
 * IMPORTANT: args are validated + normalized through the tool's own inputSchema
 * before execute() runs. The AI SDK does this automatically for model tool
 * calls, but the slash path used to bypass it — which let malformed args
 * (e.g. "/track audio" sending {kind} instead of {type}) fall through to
 * silent engine fallbacks. Parsing here guarantees both paths see identical,
 * schema-valid args with defaults applied.
 */
export async function executeEditorTool(
	toolName: string,
	args: Record<string, unknown>,
	opts: { label?: string; managed?: boolean; abortSignal?: AbortSignal } = {},
): Promise<ToolExecutionResult> {
	const tool = getEditorTool(toolName);
	if (!tool) {
		return { ok: false, error: `Unknown tool: ${toolName}` };
	}
	// Only the slash path brackets the run. The natural-language path is already
	// owned by `useAgentChat`'s begin/endAgentRun, and double-bracketing would
	// end the live agent run on the first tool call.
	const runId = opts.managed
		? beginAgentRun(opts.label ?? `slash: ${toolName}`, {
				model: null,
				provider: null,
			})
		: null;
	try {
		let safeArgs = args ?? {};
		const schema = (tool as any).inputSchema;
		if (schema && typeof schema.validate === "function") {
			const parsed = await schema.validate(safeArgs);
			if (!parsed?.success) {
				const issues = (parsed?.error as any)?.issues ?? [];
				const detail = issues
					.map(
						(i: any) =>
							`${(i.path ?? []).join(".") || "arguments"}: ${i.message}`,
					)
					.join("; ");
				return {
					ok: false,
					error: `Invalid arguments for ${toolName}. ${detail}`,
				};
			}
			safeArgs = parsed.value ?? {};
		}
		// P0-B: forward the SDK abort signal into execute options instead of
		// dropping it. Absent signal preserves the happy-path `{}` shape.
		const execOptions = opts.abortSignal
			? { abortSignal: opts.abortSignal }
			: {};
		const result = (await (tool as any).execute(safeArgs, execOptions)) ?? null;
		const ok = result === null ? true : (result as any).ok === true;
		// Tools report semantic failures as `{ok:false, error|note}` rather than
		// throwing. Lifting that message is what stops every failure in the system
		// from surfacing as the literal string "unknown error".
		const message = ok
			? undefined
			: String(
					(result as any)?.error ??
						(result as any)?.note ??
						(result as any)?.reason ??
						"Tool reported failure without a message.",
				);
		return {
			ok,
			result,
			error: message,
			needsApproval: isToolApprovalRequired(toolName),
		};
	} catch (err) {
		return {
			ok: false,
			error: err instanceof Error ? err.message : String(err),
		};
	} finally {
		// The tool envelope opens an engine batch; without this the batch stayed
		// open forever, which froze engine history (no undo entry, subsequent
		// edits swallowed) and made `/undo-agent` always report a running task.
		if (runId) endAgentRun("completed");
	}
}
