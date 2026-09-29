/**
 * `isBusy` for the AI panel (Audit Bug 5, Stop button).
 *
 * The old predicate was derived from the SDK `status` plus a scan of message
 * tool parts:
 *
 *   hasPendingTool = parts.some(type.startsWith("tool-")
 *                     && state ∈ {input-streaming, input-available, approval-requested})
 *
 * `AbstractChat.stop()` only aborts the fetch — `runUpdateMessageJob`
 * early-returns on abort, so a partially-written tool part stays parked in
 * `input-available` forever. The SDK status flips back to `ready`, but
 * `hasPendingTool` never clears, so the panel stayed "busy" (Stop rendered,
 * input locked, spinner spinning) for the rest of the session.
 *
 * The AgentRun lifecycle is the authority instead: one send = one run, and a
 * run is over the moment it reaches a terminal state (`done` / `cancelled`).
 * A terminal run therefore wins over every stale signal — including a
 * still-streaming SDK status left over from the aborted request.
 */

export interface BusyRun {
	state: string;
}

export interface BusyInput {
	/** Live AgentRun, or null before the first send / after reset. */
	run: BusyRun | null;
	/** Chat SDK status: "ready" | "submitted" | "streaming" | "error". */
	status: string;
}

const TERMINAL = new Set(["done", "cancelled"]);

/** True when this run has reached a terminal state. */
export function isTerminalRun(run: BusyRun | null): boolean {
	return run != null && TERMINAL.has(run.state);
}

/**
 * Should the panel show the busy/Stop affordance?
 *
 *  1. A TERMINAL run always answers false — Stop must clear the instant
 *     `cancelRun` lands, and `onFinish` must never leave a stuck spinner.
 *  2. A live run (planning / streaming / tool-executing / awaiting-approval)
 *     always answers true, so tool-execution and approval waits stay covered
 *     even when the SDK status reads `ready` between steps.
 *  3. With no run at all, fall back to the SDK status (first paint, or a
 *     status-driven render before `beginRun` lands).
 */
export function isAgentBusy(input: BusyInput): boolean {
	const { run, status } = input;
	if (isTerminalRun(run)) return false;
	if (run) return true;
	return status === "streaming" || status === "submitted";
}
