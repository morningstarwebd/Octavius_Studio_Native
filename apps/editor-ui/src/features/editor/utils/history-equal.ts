/**
 * history-equal.ts
 *
 * D35: the engine store notifies on every content change and
 * `getRecentHistory` rebuilds its array each call. Without an identity guard,
 * every notification re-renders the history panel even when the history did
 * not change.
 */

export interface RecentHistoryEntry {
	commandType: string;
	description?: string;
	detail?: string;
}

/** True when both arrays describe the same history entries. */
export function recentHistoryEqual(
	a: readonly RecentHistoryEntry[],
	b: readonly RecentHistoryEntry[],
): boolean {
	if (a.length !== b.length) return false;
	for (let i = 0; i < a.length; i++) {
		if (
			a[i].commandType !== b[i].commandType ||
			a[i].description !== b[i].description ||
			a[i].detail !== b[i].detail
		) {
			return false;
		}
	}
	return true;
}
