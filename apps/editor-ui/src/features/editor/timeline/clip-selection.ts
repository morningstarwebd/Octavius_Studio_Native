/**
 * clip-selection.ts
 *
 * D23: modifier-click selection treats a linked clip group as one unit when
 * ADDING (the whole group is selected), but toggle-off removed only the
 * clicked clip - leaving the linked companion selected. Both directions now
 * operate on the same group.
 */

export interface SelectionModifierState {
	shiftKey?: boolean;
	ctrlKey?: boolean;
	metaKey?: boolean;
}

/**
 * TXT-008: selection result for a clip click in the non-Select tool
 * fallthrough branch (e.g. Text Tool stays active after placing text).
 * Modifier clicks toggle the clicked clip's linked group exactly like
 * the Select-tool branch; a plain click keeps the existing fallthrough
 * behaviour of selecting only the clicked clip. The active tool is
 * never changed by this helper.
 */
export function selectionAfterClipClick(
	current: string[],
	clickedId: string,
	linkedIds: string[],
	modifiers: SelectionModifierState,
): string[] {
	if (modifiers.shiftKey || modifiers.ctrlKey || modifiers.metaKey) {
		return toggleLinkedSelection(current, clickedId, linkedIds);
	}
	return [clickedId];
}

/** Toggles `clickedId`'s linked group in the current selection. */
export function toggleLinkedSelection(
	current: string[],
	clickedId: string,
	linkedIds: string[],
): string[] {
	const group = linkedIds.length > 0 ? linkedIds : [clickedId];
	if (current.includes(clickedId)) {
		const doomed = new Set(group);
		return current.filter((id) => !doomed.has(id));
	}
	return [...new Set([...current, ...group])];
}
