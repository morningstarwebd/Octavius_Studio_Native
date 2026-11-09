// The three builders used to declare Adopted Transitions rows.
// Split from the original adopted-transitions.ts; rows are constructed through these at module init.

import type { AdoptedTransitionDef } from "./types";

export function ready(
	donorId: string,
	name: string,
	group: AdoptedTransitionDef["group"],
	hostKind: string,
	note: string,
	defaultDurationMs = 500,
): AdoptedTransitionDef {
	return {
		donorId,
		name,
		group,
		status: "ready",
		hostKind,
		note,
		defaultDurationMs,
	};
}

export function partial(
	donorId: string,
	name: string,
	group: AdoptedTransitionDef["group"],
	hostKind: string,
	note: string,
	defaultDurationMs = 500,
): AdoptedTransitionDef {
	return {
		donorId,
		name,
		group,
		status: "partial",
		hostKind,
		note,
		defaultDurationMs,
	};
}

export function pending(
	donorId: string,
	name: string,
	group: AdoptedTransitionDef["group"],
	note: string,
): AdoptedTransitionDef {
	return { donorId, name, group, status: "pending-kernel", note };
}
