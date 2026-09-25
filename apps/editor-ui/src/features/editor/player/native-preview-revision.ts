/**
 * player/native-preview-revision.ts
 *
 * Paused-preview freshness: the native render worker only streams while the
 * transport is playing, so a content edit made while paused would otherwise
 * leave the previous revision's pixels on screen (e.g. removing clip A and
 * adding clip B keeps showing A's first frame).
 *
 * This module subscribes to native `project-changed` revisions and schedules
 * one debounced on-demand refresh for render-relevant changes. Transport
 * mirrors (`ui`, selection, zoom) never qualify, and while playing the live
 * stream self-heals from the invalidated snapshot, so nothing is scheduled.
 *
 * Lives in its own module because `native-preview-scrub.ts` is structurally
 * forbidden from owning timers.
 */

import {
	isRenderRelevantChange,
	refreshNativePreviewNow,
} from "./native-preview-scrub";
import { getNativeTransport } from "./native-transport";

/** Trailing-edge debounce so a burst of edits costs one refresh, not N. */
export const REVISION_REFRESH_DEBOUNCE_MS = 120;

let revisionRefreshTimer: ReturnType<typeof setTimeout> | null = null;

/**
 * React to a native `project-changed` revision while paused. Safe to call
 * for every revision — irrelevant ones return before touching timers.
 */
export function noteNativeProjectRevision(changed: readonly string[]): void {
	if (!isRenderRelevantChange(changed)) return;
	if (getNativeTransport()?.playing === true) return;
	if (revisionRefreshTimer !== null) return;
	revisionRefreshTimer = setTimeout(() => {
		revisionRefreshTimer = null;
		refreshNativePreviewNow();
	}, REVISION_REFRESH_DEBOUNCE_MS);
}

/** Test-only reset for the debounce timer. */
export function __resetRevisionRefreshForTests(): void {
	if (revisionRefreshTimer !== null) {
		clearTimeout(revisionRefreshTimer);
		revisionRefreshTimer = null;
	}
}
