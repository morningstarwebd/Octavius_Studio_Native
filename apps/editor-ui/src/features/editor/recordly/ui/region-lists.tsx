"use client";

/**
 * Region list rows for the Sections container.
 *
 * `region-section.tsx` owns the region arrays and the command builders; these
 * components only render one list each and report edits upward. They exist so
 * the section file stays inside the 400-line cap.
 */

import React from "react";
import { formatClipSpeedLabel } from "../clip-regions";
import { SPEED_OPTIONS } from "../defaults";
import type {
	AudioRegion,
	ClipRegion,
	PlaybackSpeed,
	SpeedRegion,
} from "../types";
import { EmptyHint, OptionRow, SliderRow, ToggleRow } from "./controls";
import { RegionRow } from "./region-row";

const SPEED_CHOICES = SPEED_OPTIONS.map((option) => ({
	value: String(option.speed),
	label: option.label,
}));

export interface RegionListPatch<Region> {
	id: string;
	next: Partial<Region>;
	/** Groups rapid edits (slider drags) into one undo entry. */
	coalesceKey?: string;
}

export const SpeedRegionList: React.FC<{
	regions: SpeedRegion[];
	horizon: number;
	onPatch: (patch: RegionListPatch<SpeedRegion>) => void;
	onDelete: (id: string) => void;
}> = ({ regions, horizon, onPatch, onDelete }) => {
	if (regions.length === 0) return <EmptyHint>No speed regions.</EmptyHint>;
	return (
		<ul className="space-y-2">
			{regions.map((region) => (
				<RegionRow
					key={region.id}
					label={`${region.speed}×`}
					region={region}
					durationMs={horizon}
					onPatch={(next) => onPatch({ id: region.id, next })}
					onDelete={() => onDelete(region.id)}
				>
					<OptionRow
						label="Speed"
						value={String(region.speed)}
						options={SPEED_CHOICES}
						onChange={(next) =>
							onPatch({
								id: region.id,
								next: { speed: Number(next) as PlaybackSpeed },
							})
						}
					/>
				</RegionRow>
			))}
		</ul>
	);
};

export const ClipRegionList: React.FC<{
	regions: ClipRegion[];
	horizon: number;
	onPatch: (patch: RegionListPatch<ClipRegion>) => void;
	onDelete: (id: string) => void;
	/**
	 * A rate change rewrites the clip's timeline length and the zooms inside it,
	 * so it goes through the planner rather than a plain region replace.
	 */
	onRateChange: (id: string, speed: number) => void;
}> = ({ regions, horizon, onPatch, onDelete, onRateChange }) => {
	if (regions.length === 0) {
		return (
			<EmptyHint>No source-clip regions. The whole recording is used.</EmptyHint>
		);
	}
	return (
		<ul className="space-y-2">
			{regions.map((region) => (
				<RegionRow
					key={region.id}
					label={
						formatClipSpeedLabel(region.speed) ??
						`${(region.endMs - region.startMs) / 1000}s`
					}
					region={region}
					durationMs={horizon}
					onPatch={(next) => onPatch({ id: region.id, next })}
					onDelete={() => onDelete(region.id)}
				>
					<SliderRow
						label="Source start"
						value={region.sourceStartMs ?? 0}
						min={0}
						max={Math.max(1, horizon)}
						step={10}
						unit="ms"
						onChange={(next) =>
							onPatch({ id: region.id, next: { sourceStartMs: next } })
						}
					/>
					<SliderRow
						label="Rate"
						value={region.speed}
						min={0.0625}
						max={8}
						step={0.0625}
						unit="×"
						onChange={(next) => onRateChange(region.id, next)}
					/>
					<ToggleRow
						label="Mute source"
						value={Boolean(region.muted)}
						onChange={(next) =>
							onPatch({ id: region.id, next: { muted: next } })
						}
					/>
				</RegionRow>
			))}
		</ul>
	);
};

export const AudioRegionList: React.FC<{
	regions: AudioRegion[];
	sources: Array<{ value: string; label: string }>;
	horizon: number;
	onPatch: (patch: RegionListPatch<AudioRegion>) => void;
	onDelete: (id: string) => void;
}> = ({ regions, sources, horizon, onPatch, onDelete }) => {
	if (regions.length === 0) return null;
	return (
		<ul className="space-y-2">
			{regions.map((region) => (
				<RegionRow
					key={region.id}
					label="Audio"
					region={region}
					durationMs={horizon}
					onPatch={(next) => onPatch({ id: region.id, next })}
					onDelete={() => onDelete(region.id)}
				>
					<OptionRow
						label="Source"
						value={
							sources.some((source) => source.value === region.audioPath)
								? region.audioPath
								: sources[0].value
						}
						options={sources}
						onChange={(next) =>
							onPatch({ id: region.id, next: { audioPath: next } })
						}
					/>
					<SliderRow
						label="Volume"
						value={region.volume}
						min={0}
						max={2}
						step={0.01}
						unit="×"
						onChange={(next) =>
							onPatch({
								id: region.id,
								next: { volume: next },
								coalesceKey: `audio.${region.id}.volume`,
							})
						}
					/>
				</RegionRow>
			))}
		</ul>
	);
};
