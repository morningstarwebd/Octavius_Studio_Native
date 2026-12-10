/**
 * timeline-delete-ownership.ts
 *
 * D13: two window-level keydown handlers both react to Delete - the marker
 * layer (plain Delete/Backspace on a selected marker) and the ripple actions
 * (Shift+Delete). Neither stopped the other, so with a marker selected
 * Shift+Delete reached both. This module is the single ownership rule both
 * handlers consult, so the overlap cannot come back independently of one of
 * them:
 *
 *  - Shift+Delete is the canonical ripple delete: the modifier selects the
 *    timeline operation, so a selected marker must not also be removed.
 *  - Plain Delete/Backspace removes the selected marker.
 *
 * The audio workspace's range editor is a capture-phase handler that stops
 * the event when it owns it, and the curve graph is element-scoped with
 * stopPropagation - neither participates in this window-bubble overlap.
 */

export type TimelineDeleteOwner = "marker" | "ripple" | null;

export interface TimelineDeleteKey {
	key: string;
	shiftKey: boolean;
	markerSelected: boolean;
}

/** Single owner decision for the two window-level Delete handlers. */
export function resolveTimelineDeleteOwner(input: TimelineDeleteKey): TimelineDeleteOwner {
	if (input.key !== "Delete" && input.key !== "Backspace") return null;
	if (input.key === "Delete" && input.shiftKey) return "ripple";
	if (input.markerSelected) return "marker";
	return null;
}

/** True when the marker layer owns this key event. */
export function markerDeleteIntent(key: string, shiftKey: boolean, markerSelected: boolean): boolean {
	return resolveTimelineDeleteOwner({ key, shiftKey, markerSelected }) === "marker";
}

/** True when the ripple actions own this key event. */
export function rippleDeleteIntent(key: string, shiftKey: boolean): boolean {
	return resolveTimelineDeleteOwner({ key, shiftKey, markerSelected: false }) === "ripple";
}
