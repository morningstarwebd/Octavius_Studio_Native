"use client";

/**
 * scene/monitor-grid.tsx — Preview monitor reference grid (spec §4-6)
 *
 * A subtle alignment/reference layer that belongs to the MONITOR STAGE —
 * rendered BEHIND the video canvas (DOM order: grid layer first, player
 * container second), so the footage stays dominant and the grid shows in the
 * monitor workspace around it.
 *
 * Modes (different grid types, per user request):
 *   none   — no overlay
 *   thirds — rule-of-thirds lines (33/66%, both axes)
 *   center — central axis cross (portrait/landscape/square all share it)
 *   grid   — full cell grid (both directions)
 *
 * Lines are 1px at very low opacity — visible when looking for them,
 * invisible during normal use (spec §19). Pointer-events: none.
 */

import React from "react";

export type MonitorGridMode = "none" | "thirds" | "center" | "grid";

/** Cycle order for the transport grid toggle button. */
export const GRID_MODE_ORDER: MonitorGridMode[] = [
	"none",
	"thirds",
	"center",
	"grid",
];

export function nextGridMode(mode: MonitorGridMode): MonitorGridMode {
	const i = GRID_MODE_ORDER.indexOf(mode);
	return GRID_MODE_ORDER[(i + 1) % GRID_MODE_ORDER.length];
}

const LINE = "rgba(255,255,255,0.05)";
const LINE_STRONG = "rgba(255,255,255,0.065)";

const MonitorGrid: React.FC<{ mode: MonitorGridMode }> = ({ mode }) => {
	if (mode === "none") return null;

	return (
		<div
			className="pointer-events-none absolute inset-0"
			style={{ zIndex: 0 }}
			aria-hidden
		>
			{mode === "grid" && (
				<div
					className="absolute inset-0"
					style={{
						backgroundImage: [
							"repeating-linear-gradient(0deg, rgba(255,255,255,0.03) 0px, rgba(255,255,255,0.03) 1px, transparent 1px, transparent 48px)",
							"repeating-linear-gradient(90deg, rgba(255,255,255,0.03) 0px, rgba(255,255,255,0.03) 1px, transparent 1px, transparent 48px)",
						].join(", "),
					}}
				/>
			)}

			{mode === "thirds" && (
				<>
					<div
						className="absolute top-0 bottom-0 w-px"
						style={{ left: "33.333%", background: LINE }}
					/>
					<div
						className="absolute top-0 bottom-0 w-px"
						style={{ left: "66.666%", background: LINE }}
					/>
					<div
						className="absolute left-0 right-0 h-px"
						style={{ top: "33.333%", background: LINE }}
					/>
					<div
						className="absolute left-0 right-0 h-px"
						style={{ top: "66.666%", background: LINE }}
					/>
				</>
			)}

			{mode === "center" && (
				<>
					{/* Central axis — portrait/landscape/square share this center */}
					<div
						className="absolute top-0 bottom-0 w-px"
						style={{ left: "50%", background: LINE_STRONG }}
					/>
					<div
						className="absolute left-0 right-0 h-px"
						style={{ top: "50%", background: LINE_STRONG }}
					/>
				</>
			)}
		</div>
	);
};

export default MonitorGrid;
