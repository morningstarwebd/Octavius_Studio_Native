/**
 * Pure key-decision for sequence-marker shortcuts (NAV-02).
 *
 * Menu labels are the contract: `M` adds a marker at the playhead,
 * `Shift+M` goes to the next marker, `Ctrl+Shift+M` goes to the previous
 * marker. Anything else (plain Ctrl/Alt/Meta chords, other keys) is not a
 * marker shortcut. Kept React/DOM-free so the binding table is unit-testable;
 * surface/text-target arbitration stays in `canHandleSurfaceShortcut` and
 * the hook that consumes this decision.
 */

export type MarkerShortcutAction = "add" | "next" | "previous";

export interface MarkerShortcutKeyEvent {
	key: string;
	shiftKey: boolean;
	ctrlKey: boolean;
	metaKey: boolean;
	altKey: boolean;
}

export function markerShortcutAction(e: MarkerShortcutKeyEvent): MarkerShortcutAction | null {
	if (e.metaKey || e.altKey) return null;
	if (e.key !== "m" && e.key !== "M") return null;
	if (e.ctrlKey) return e.shiftKey ? "previous" : null;
	return e.shiftKey ? "next" : "add";
}
