// Query helpers over the Adopted Transitions catalogue.
// Split from the original adopted-transitions.ts.

import { ADOPTED_TRANSITIONS } from "./catalog";
import type { AdoptedTransitionDef } from "./types";

export function getAdoptedTransition(
	donorId: string,
): AdoptedTransitionDef | undefined {
	return ADOPTED_TRANSITIONS.find((t) => t.donorId === donorId);
}

export function getAdoptedByGroup(
	group: AdoptedTransitionDef["group"],
): AdoptedTransitionDef[] {
	return ADOPTED_TRANSITIONS.filter((t) => t.group === group);
}

export function adoptedReadyCount(): {
	ready: number;
	partial: number;
	pending: number;
} {
	return {
		ready: ADOPTED_TRANSITIONS.filter((t) => t.status === "ready").length,
		partial: ADOPTED_TRANSITIONS.filter((t) => t.status === "partial").length,
		pending: ADOPTED_TRANSITIONS.filter((t) => t.status === "pending-kernel")
			.length,
	};
}
