/**
 * timeline-follow.ts
 *
 * TLPB-001 — Playhead-follow controller for the timeline viewport.
 *
 * The previous follow logic (inline in timeline-scroll-sync-hook) scrolled
 * on every store wake while playing whenever the playhead sat past 75% of
 * the viewport: it jumped on the first tick after Play, overrode manual
 * scrolling within 100 ms, and computed pixels from a private zoom
 * fallback that disagreed with rendering. This controller isolates the
 * decision so it is unit-testable without React/DOM:
 *
 *  1. The first evaluation after Play only records a baseline — no scroll.
 *     Follow engages only on a genuine threshold crossing: the playhead
 *     was inside the viewport at the previous evaluation and playback
 *     progression (bounded by rate × elapsed time — a seek cannot pass)
 *     carried it past the trigger.
 *  2. A non-programmatic scrollLeft change (wheel, scrollbar, hand-pan)
 *     suspends follow. It resumes on pause/reset, or when playback
 *     progression itself takes the playhead completely outside the
 *     viewport. A user scroll that pushes the playhead off-screen does
 *     not reactivate follow: the playhead did not move, so there is no
 *     progression crossing.
 *  3. Zoom is resolved by the caller through selectZoom (the rendering
 *     path); this module receives pixels-per-ms and never falls back.
 *  4. Paging is retained once engaged: playhead repositioned to 25% of
 *     the viewport width.
 */

export interface FollowViewport {
	scrollLeft: number;
	clientWidth: number;
}

export interface FollowInput {
	playing: boolean;
	/** Playhead position in content pixels (timeMs × pixelsPerMs). */
	playheadPx: number;
	/** Pixels per millisecond at the current zoom (from selectZoom). */
	pixelsPerMs: number;
	/** Signed playback rate (ui.playbackRate). */
	playbackRate: number;
	/** Wall-clock ms since the previous evaluation. */
	elapsedMs: number;
	viewport: FollowViewport;
}

export interface FollowController {
	/**
	 * Evaluate one store wake. Returns the target scrollLeft when follow
	 * pages, otherwise null (no scroll write).
	 */
	evaluate(input: FollowInput): number | null;
	/**
	 * Observe a native scroll event. A position that differs from the last
	 * programmatic write is manual navigation and suspends follow.
	 */
	handleScrollEvent(scrollLeft: number): void;
	/** Record a scrollLeft this controller (or the zoom anchor) wrote. */
	noteProgrammaticWrite(scrollLeft: number): void;
	isSuspended(): boolean;
}

interface FollowSnapshot {
	playheadPx: number;
	scrollLeft: number;
	viewportWidth: number;
}

const TRIGGER_FRACTION = 0.75;
const PAGE_FRACTION = 0.25;
/** Progression allowance slack over rate × elapsed — absorbs tick jitter. */
const PROGRESSION_SLACK = 3;

export function createFollowController(): FollowController {
	let suspended = false;
	let prev: FollowSnapshot | null = null;
	let programmaticScrollLeft: number | null = null;

	return {
		evaluate(input) {
			// Pause/reset: fresh baseline on the next Play, suspension cleared.
			if (!input.playing) {
				suspended = false;
				prev = null;
				return null;
			}
			const width = input.viewport.clientWidth;
			const snapshot: FollowSnapshot = {
				playheadPx: input.playheadPx,
				scrollLeft: input.viewport.scrollLeft,
				viewportWidth: width,
			};
			// First tick after Play: baseline only, never a scroll.
			if (prev === null || width <= 0) {
				prev = snapshot;
				return null;
			}
			const before = prev;
			prev = snapshot;

			const trigger = snapshot.scrollLeft + width * TRIGGER_FRACTION;
			const prevTrigger = before.scrollLeft + before.viewportWidth * TRIGGER_FRACTION;
			const wasInside =
				before.playheadPx >= before.scrollLeft &&
				before.playheadPx <= before.scrollLeft + before.viewportWidth;
			const deltaPx = input.playheadPx - before.playheadPx;
			const expectedPx =
				Math.abs(input.playbackRate) * Math.max(0, input.elapsedMs) * input.pixelsPerMs;
			// Floor: a quarter second of progression always counts, so bursts
			// of store wakes inside one 100 ms store-write interval (elapsed
			// ≈ 0) still read as progression, while a seek — orders of
			// magnitude larger — never does.
			const floorPx = Math.abs(input.playbackRate) * 250 * input.pixelsPerMs;
			const progression =
				deltaPx !== 0 && Math.abs(deltaPx) <= Math.max(expectedPx * PROGRESSION_SLACK, floorPx);
			const outsideRight = input.playheadPx > snapshot.scrollLeft + width;
			const outsideLeft = input.playheadPx < snapshot.scrollLeft;
			const pageTarget = Math.max(0, input.playheadPx - width * PAGE_FRACTION);

			if (suspended) {
				const progressedOut =
					wasInside &&
					progression &&
					((deltaPx > 0 && outsideRight) || (deltaPx < 0 && outsideLeft));
				if (!progressedOut) return null;
				suspended = false;
				return pageTarget;
			}

			if (!wasInside || !progression) return null;
			const crossedTrigger = before.playheadPx <= prevTrigger && input.playheadPx > trigger;
			const exitedViewport =
				(deltaPx > 0 && outsideRight) || (deltaPx < 0 && outsideLeft);
			if (!crossedTrigger && !exitedViewport) return null;
			return pageTarget;
		},

		handleScrollEvent(scrollLeft) {
			if (programmaticScrollLeft === null) {
				programmaticScrollLeft = scrollLeft;
				return;
			}
			if (Math.abs(scrollLeft - programmaticScrollLeft) > 0.5) {
				suspended = true;
				programmaticScrollLeft = scrollLeft;
			}
		},

		noteProgrammaticWrite(scrollLeft) {
			programmaticScrollLeft = scrollLeft;
		},

		isSuspended() {
			return suspended;
		},
	};
}
