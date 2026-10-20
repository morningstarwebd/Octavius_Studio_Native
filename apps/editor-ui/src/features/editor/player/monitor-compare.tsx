"use client";

/**
 * player/monitor-compare.tsx
 *
 * The render input that distinguishes the two halves of a compare view.
 *
 * ── Why this exists ────────────────────────────────────────────────────
 *
 * A compare view (Resolve's "Split" / "Side by Side", Premiere's "Wipe")
 * shows the SAME source frame twice: once as authored (graded) and once
 * without the grade (original). Both halves must therefore be driven by the
 * same frame but by DIFFERENT render inputs — a compare view that renders
 * the same input twice shows the same picture twice and lies about what it
 * is comparing.
 *
 * The render input is carried by CONTEXT rather than by a prop on every
 * clip component because the monitor is composed deep in the tree
 * (`Scene` → surface → render layer) and the side is a property of the
 * SURFACE, not of any single clip.
 *
 * ── What honours it today ──────────────────────────────────────────────
 *
 * The browser render path (`player/items/video.tsx`) reads this context and
 * drops the grading effects from the effect stack it hands to the GPU
 * renderer, so the "original" half is genuinely ungraded there.
 *
 * The native path CANNOT honour it yet: the Rust renderer has no "render
 * this clip ungraded" mode (there is no bypass flag in the CPU renderer or
 * in the WGSL kernel, and the `colorWheelsAndMatch.comparisonView` param is
 * declared but never read by any renderer). Until the shell grows that
 * mode, the native monitor paints the graded raster on both halves. That
 * gap is recorded, not papered over.
 */

import React, { createContext, useContext } from "react";

/** Which grade a monitor surface renders. */
export type MonitorCompareSide = "graded" | "original";

export interface MonitorCompareInput {
	/**
	 * "graded" — the clip's grade as authored.
	 * "original" — the SAME source frame with the grade removed.
	 */
	side: MonitorCompareSide;
}

/**
 * The default is "graded": a surface that is not part of a compare view
 * renders the grade, exactly as before this context existed.
 */
const MonitorCompareContext = createContext<MonitorCompareInput>({
	side: "graded",
});

export const MonitorCompareProvider: React.FC<{
	side: MonitorCompareSide;
	children: React.ReactNode;
}> = ({ side, children }) => (
	<MonitorCompareContext.Provider value={{ side }}>
		{children}
	</MonitorCompareContext.Provider>
);

/** The render input of the surface this component is part of. */
export function useMonitorCompare(): MonitorCompareInput {
	return useContext(MonitorCompareContext);
}

/** True when the current surface must render the UNGRADED source frame. */
export function isUngradedSide(side: MonitorCompareSide): boolean {
	return side === "original";
}
