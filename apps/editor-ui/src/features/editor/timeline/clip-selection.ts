/**
 * clip-selection.ts
 *
 * D23: modifier-click selection treats a linked clip group as one unit when
 * ADDING (the whole group is selected), but toggle-off removed only the
 * clicked clip - leaving the linked companion selected. Both directions now
 * operate on the same group.
 */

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
