/**
 * timeline/timeline-constants.ts — the canonical timeline geometry.
 *
 * The ruler's height used to be declared TWICE: `RULER_HEIGHT` in
 * `ruler.tsx` and `RULER_H` in `playhead.tsx`. Two constants for one
 * number is two numbers the day one of them changes — and the playhead's
 * copy was not even used.
 *
 * Everything that positions itself relative to the ruler imports from here.
 */

/** The height of the timeline ruler, in CSS pixels. */
export const TIMELINE_RULER_HEIGHT = 28;

/** The height of the ruler when it is collapsed. */
export const TIMELINE_RULER_COLLAPSED_HEIGHT = 0;

/**
 * The ruler's RENDERED height.
 *
 * A collapsed ruler has no height: the ruler is collapsed so the track
 * workspace gets the space back.
 */
export function timelineRulerHeight(visible: boolean): number {
	return visible ? TIMELINE_RULER_HEIGHT : TIMELINE_RULER_COLLAPSED_HEIGHT;
}
