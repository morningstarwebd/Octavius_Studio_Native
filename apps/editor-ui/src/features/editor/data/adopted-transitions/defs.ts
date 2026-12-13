// The three builders used to declare Adopted Transitions rows.
// Split from the original adopted-transitions.ts; rows are constructed through these at module init.

import type { AdoptedTransitionDef } from "./types";

export function ready(
	id: string,
	name: string,
	group: AdoptedTransitionDef["group"],
	hostKind: string,
	note: string,
	defaultDurationMs = 500,
): AdoptedTransitionDef {
	return {
		id,
		name,
		group,
		status: "ready",
		hostKind,
		note,
		defaultDurationMs,
	};
}

export function partial(
	id: string,
	name: string,
	group: AdoptedTransitionDef["group"],
	hostKind: string,
	note: string,
	defaultDurationMs = 500,
): AdoptedTransitionDef {
	return {
		id,
		name,
		group,
		status: "partial",
		hostKind,
		note,
		defaultDurationMs,
	};
}

export function pending(
	id: string,
	name: string,
	group: AdoptedTransitionDef["group"],
	note: string,
): AdoptedTransitionDef {
	return { id, name, group, status: "pending-kernel", note };
}
