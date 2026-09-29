/**
 * Cancellation-state cleanup for the message transcript.
 *
 * `AbstractChat.stop()` aborts the response controller, and
 * `runUpdateMessageJob` early-returns when that signal is aborted
 * (`if (response.abortController.signal.aborted) return Promise.resolve()`),
 * so the last snapshot written before the abort survives in `messages`
 * unchanged. When that snapshot froze a tool part mid-flight, the part keeps
 * reading as running to every consumer that scans part state
 * (`extractApprovals`, `toLegacyMessages`, the auto-resume gate).
 *
 * `isAgentBusy` already covers the run-level half of the same defect; this
 * covers the message-level half by making the frozen parts INERT.
 *
 * Inert means terminal `output-error` carrying `CANCELLED_TOOL_ERROR` —
 * NOT deletion. The transcript still shows that a tool was started and did
 * not complete, while no consumer can mistake it for an active run.
 */
export const CANCELLED_TOOL_ERROR = "Stopped before this tool finished.";

/** Tool states that still describe work the cancelled run was performing. */
const ACTIVE_TOOL_STATES: ReadonlySet<string> = new Set([
	"input-streaming",
	"input-available",
	"approval-requested",
]);

type PartLike = { type?: unknown; state?: unknown } & Record<string, unknown>;

function isActiveToolPart(part: unknown): part is PartLike {
	if (typeof part !== "object" || part === null) return false;
	const p = part as PartLike;
	const type = p.type;
	const state = p.state;
	if (typeof state !== "string" || !ACTIVE_TOOL_STATES.has(state)) return false;
	return (
		type === "dynamic-tool" ||
		(typeof type === "string" && type.startsWith("tool-"))
	);
}

/**
 * Returns a transcript in which no tool part is still parked in an active
 * state. Referentially transparent: when nothing needs to change the input
 * array is returned unchanged, so repeated calls are free and idempotent.
 */
export function inertCancelledParts<T>(messages: readonly T[]): T[] {
	let changed = false;
	const next = messages.map((message) => {
		const parts = (message as { parts?: unknown }).parts;
		if (!Array.isArray(parts)) return message;
		let partsChanged = false;
		const mapped = parts.map((part) => {
			if (!isActiveToolPart(part)) return part;
			partsChanged = true;
			return {
				...part,
				state: "output-error",
				errorText: CANCELLED_TOOL_ERROR,
			};
		});
		if (!partsChanged) return message;
		changed = true;
		return { ...(message as object), parts: mapped } as T;
	});
	return changed ? next : (messages as T[]);
}
