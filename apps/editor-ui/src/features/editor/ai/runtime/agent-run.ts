/**
 * agent-run.ts — P0-B FRONTEND: Stop as an AgentRun lifecycle primitive.
 *
 * One user send = one run. The run carries a monotonically increasing
 * generation so stale async work (a previous `prepareStep`, a queued vision
 * drain, an auto-resume) can recognise it no longer owns the loop and abort
 * instead of transmitting.
 *
 * States mirror what the Stop button must cover: planning → streaming →
 * tool-executing ↔ awaiting-approval → done, with cancelled as a terminal
 * sink. `cancelled` (and `done`) are terminal: any transition OUT is refused
 * and returns false — the invariant the unit tests pin.
 *
 * Dependency-light reactivity: a module-level version counter plus
 * `useSyncExternalStore`. Components already read chat `status`; subscribing
 * to this store as well is what makes the Stop button flip the moment
 * `cancelRun` lands instead of waiting for the SDK status round-trip.
 */

import { useSyncExternalStore } from "react";

export type AgentRunState =
	| "planning"
	| "streaming"
	| "tool-executing"
	| "awaiting-approval"
	| "done"
	| "cancelled";

export interface AgentRun {
	runId: string;
	generation: number;
	state: AgentRunState;
	aborted: boolean;
}

/** Legal transitions. Terminal states (`done`, `cancelled`) have no exits. */
const TRANSITIONS: Record<AgentRunState, readonly AgentRunState[]> = {
	planning: [
		"streaming",
		"tool-executing",
		"awaiting-approval",
		"done",
		"cancelled",
	],
	streaming: ["tool-executing", "awaiting-approval", "done", "cancelled"],
	"tool-executing": ["streaming", "awaiting-approval", "done", "cancelled"],
	"awaiting-approval": ["streaming", "tool-executing", "done", "cancelled"],
	done: [],
	cancelled: [],
};

let current: AgentRun | null = null;
let generationCounter = 0;
let lastCancelReason: string | null = null;

type Listener = () => void;
const listeners = new Set<Listener>();

function notify(): void {
	for (const listener of listeners) listener();
}

function subscribe(listener: Listener): () => void {
	listeners.add(listener);
	return () => {
		listeners.delete(listener);
	};
}

function genRunId(generation: number): string {
	return `run-${Date.now().toString(36)}-${generation}-${Math.random()
		.toString(36)
		.slice(2, 8)}`;
}

/**
 * Begin a new run. Bumps the module generation counter, replaces any live
 * run, and returns its identity. Callers stash `generation` and pass it back
 * to `isCurrentRun` to detect staleness.
 */
export function beginRun(): { runId: string; generation: number } {
	generationCounter += 1;
	const generation = generationCounter;
	const run: AgentRun = {
		runId: genRunId(generation),
		generation,
		state: "planning",
		aborted: false,
	};
	current = run;
	lastCancelReason = null;
	notify();
	return { runId: run.runId, generation: run.generation };
}

/**
 * Cancel the live run (user pressed Stop). Moves it to the terminal
 * `cancelled` state with `aborted: true`. Returns false when there is no
 * live run or it is already terminal.
 */
export function cancelRun(reason?: string): boolean {
	if (!current) return false;
	if (current.state === "cancelled" || current.state === "done") return false;
	lastCancelReason = reason ?? "stop";
	current = { ...current, state: "cancelled", aborted: true };
	notify();
	return true;
}

/**
 * Enforce the legal-transition map for the live run. Returns true when the
 * transition applied, false when refused (unknown runId, terminal state, or
 * illegal edge). Transitions OUT of `cancelled` (or `done`) always refuse.
 */
export function onTransition(runId: string, to: AgentRunState): boolean {
	if (!current) return false;
	if (current.runId !== runId) return false;
	if (current.state === "cancelled" || current.state === "done") return false;
	const allowed = TRANSITIONS[current.state];
	if (!allowed.includes(to)) return false;
	current = {
		...current,
		state: to,
		aborted: to === "cancelled" ? true : current.aborted,
	};
	if (to === "cancelled" && lastCancelReason == null) {
		lastCancelReason = "transition";
	}
	notify();
	return true;
}

/**
 * True only when `generation` still owns the loop: it matches the live run
 * and the run is neither cancelled nor done. Stale generations (superseded
 * by a newer `beginRun`) and post-Stop generations both read false, which is
 * what makes `prepareStep` throw and the vision drain skip.
 */
export function isCurrentRun(generation: number): boolean {
	if (!current) return false;
	if (current.generation !== generation) return false;
	if (current.aborted) return false;
	if (current.state === "cancelled" || current.state === "done") return false;
	return true;
}

/**
 * Identity of the live, non-terminal run, or null when idle/cancelled/done.
 * Null is the "do not transmit" signal for the vision drain and the
 * auto-resume gate.
 */
export function getRunTelemetry(): {
	runId: string;
	generation: number;
} | null {
	if (!current) return null;
	if (current.state === "cancelled" || current.state === "done") return null;
	return { runId: current.runId, generation: current.generation };
}

/** Last cancel reason (debugging/telemetry only). */
export function getCancelReason(): string | null {
	return lastCancelReason;
}

/**
 * Reactive snapshot of the live run (null when none). Subscribing is what
 * keeps the Stop button in sync with `cancelRun` independent of the SDK
 * status round-trip.
 */
export function useAgentRunState(): AgentRun | null {
	return useSyncExternalStore(
		subscribe,
		() => current,
		() => null,
	);
}

/** Test-only reset: clears the live run without touching the generation counter's monotonicity. */
export function __resetAgentRunForTests(): void {
	current = null;
	lastCancelReason = null;
	notify();
}
