"use client";

/**
 * Shared row shell for the time-ranged regions edited in the panel.
 *
 * Speed, source-clip and audio-bed regions all carry the same span, so the span
 * controls live here once and each region type only supplies its payload
 * fields as children.
 */

import React from "react";
import { ActionButton, SliderRow } from "./controls";

export interface RegionRowProps {
	label: string;
	region: { id: string; startMs: number; endMs: number };
	durationMs: number;
	onPatch: (patch: { startMs?: number; endMs?: number }) => void;
	onDelete: () => void;
	children?: React.ReactNode;
}

export const RegionRow: React.FC<RegionRowProps> = ({
	label,
	region,
	durationMs,
	onPatch,
	onDelete,
	children,
}) => (
	<li className="rounded-md border border-border/50 p-2">
		<div className="mb-1.5 flex items-center justify-between">
			<span className="text-[11px] font-medium">
				{label} · {Math.round(region.startMs)}–{Math.round(region.endMs)} ms
			</span>
			<ActionButton variant="ghost" onClick={onDelete}>
				Remove
			</ActionButton>
		</div>
		{children}
		<SliderRow
			label="Start"
			value={region.startMs}
			min={0}
			max={Math.max(1, durationMs)}
			step={10}
			unit="ms"
			onChange={(next) => onPatch({ startMs: next })}
		/>
		<SliderRow
			label="End"
			value={region.endMs}
			min={0}
			max={Math.max(1, durationMs)}
			step={10}
			unit="ms"
			onChange={(next) => onPatch({ endMs: next })}
		/>
	</li>
);

export default RegionRow;
