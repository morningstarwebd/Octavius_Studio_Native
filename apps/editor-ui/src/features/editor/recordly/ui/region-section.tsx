"use client";

/**
 * Regions section: time-ranged edits (speed ramps, source re-slices, audio beds).
 *
 * These all share one shape — a clip-local span plus a payload — so they are
 * edited with one generic row per list and the region arrays stay
 * replace-only, the way the command builders expect. The lists themselves live
 * in `region-lists.tsx` (line-cap split); this file owns the state and the
 * command builders.
 */

import React, { useCallback, useMemo, useState } from "react";
import { engineStore, nanoid } from "../../engine/engine-core";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectUploads } from "../../engine/selectors";
import { planAudioBeds } from "../audio-bed-plan";
import { planClipSpeedChange } from "../clip-regions";
import {
	setAudioRegionsCommand,
	setClipRegionsCommand,
	setSpeedRegionsCommand,
	setZoomRegionsCommand,
} from "../commands";
import type {
	AudioRegion,
	ClipRegion,
	SpeedRegion,
} from "../types";
import { ActionButton, EmptyHint, Section } from "./controls";
import {
	AudioRegionList,
	ClipRegionList,
	type RegionListPatch,
	SpeedRegionList,
} from "./region-lists";
import type { RecordlyClipBridge } from "./use-recordly-clip";

export const RegionSection: React.FC<{ bridge: RecordlyClipBridge }> = ({
	bridge,
}) => {
	const data = bridge.data;
	const clipId = bridge.clipId;
	const uploads = useEngineSelector(selectUploads);
	const [blocked, setBlocked] = useState<string | null>(null);

	const audioSources = useMemo(
		() =>
			(uploads ?? [])
				.filter((item) => item.type === "audio" && item.status === "completed")
				.map((item) => ({
					value: item.filePath || item.objectUrl,
					label: item.fileName,
				})),
		[uploads],
	);

	const setSpeed = useCallback(
		(regions: SpeedRegion[]) => {
			if (!data || !bridge.clipId) return;
			bridge.dispatch(setSpeedRegionsCommand(bridge.clipId, data, regions));
		},
		[bridge, data],
	);

	const setClip = useCallback(
		(regions: ClipRegion[]) => {
			if (!data || !bridge.clipId) return;
			bridge.dispatch(setClipRegionsCommand(bridge.clipId, data, regions));
		},
		[bridge, data],
	);

	const setAudio = useCallback(
		(regions: AudioRegion[]) => {
			if (!data || !bridge.clipId) return;
			bridge.dispatch(setAudioRegionsCommand(bridge.clipId, data, regions));
		},
		[bridge, data],
	);

	/** Slider drags carry a coalesce key so one drag is one undo entry. */
	const patchSpeed = useCallback(
		({ id, next, coalesceKey }: RegionListPatch<SpeedRegion>) => {
			if (!data) return;
			const apply = () =>
				setSpeed(
					data.speedRegions.map((candidate) =>
						candidate.id === id ? { ...candidate, ...next } : candidate,
					),
				);
			if (coalesceKey) bridge.coalesce(coalesceKey, apply);
			else apply();
		},
		[bridge, data, setSpeed],
	);

	const patchClip = useCallback(
		({ id, next, coalesceKey }: RegionListPatch<ClipRegion>) => {
			if (!data) return;
			const apply = () =>
				setClip(
					data.clipRegions.map((candidate) =>
						candidate.id === id ? { ...candidate, ...next } : candidate,
					),
				);
			if (coalesceKey) bridge.coalesce(coalesceKey, apply);
			else apply();
		},
		[bridge, data, setClip],
	);

	const patchAudio = useCallback(
		({ id, next, coalesceKey }: RegionListPatch<AudioRegion>) => {
			if (!data) return;
			const apply = () =>
				setAudio(
					data.audioRegions.map((candidate) =>
						candidate.id === id ? { ...candidate, ...next } : candidate,
					),
				);
			if (coalesceKey) bridge.coalesce(coalesceKey, apply);
			else apply();
		},
		[bridge, data, setAudio],
	);

	if (!data) return null;
	const horizon = Math.max(1, bridge.durationMs);

	const addSpeedRegion = () =>
		setSpeed([
			...data.speedRegions,
			{
				id: `speed-${nanoid()}`,
				startMs: 0,
				endMs: Math.min(horizon, 2000),
				speed: 1.5,
			},
		]);

	const addClipRegion = () =>
		setClip([
			...data.clipRegions,
			{
				id: `clip-${nanoid()}`,
				startMs: 0,
				endMs: Math.min(horizon, 2000),
				sourceStartMs: 0,
				speed: 1,
			},
		]);

	const addAudioRegion = () => {
		if (audioSources.length === 0) return;
		setAudio([
			...data.audioRegions,
			{
				id: `audio-${nanoid()}`,
				startMs: 0,
				endMs: Math.min(horizon, 4000),
				audioPath: audioSources[0].value,
				volume: 1,
			},
		]);
	};

	/**
	 * Audio beds only sound once they are ordinary clips. The planner reconciles
	 * the region list against already-placed beds, so pressing this twice does
	 * not duplicate anything.
	 */
	const placeAudioBeds = () => {
		if (!data || !bridge.clipId) return;
		const state = engineStore.getState();
		const plan = planAudioBeds({
			regions: data.audioRegions,
			clips: Object.values(state.clips),
			tracks: Object.values(state.tracks),
		});
		if (!plan || plan.commands.length === 0) return;
		bridge.dispatchAll(plan.commands, `audio.beds.${bridge.clipId}`);
		setBlocked(null);
	};

	/**
	 * A rate change rewrites the clip's timeline length and every zoom that lives
	 * inside it, so it goes through the planner; a blocked plan is surfaced rather
	 * than silently dropped.
	 */
	const applyClipSpeed = useCallback(
		(targetId: string, speed: number) => {
			if (!data || !clipId) return;
			const outcome = planClipSpeedChange({
				clipRegions: data.clipRegions,
				zoomRegions: data.camera.regions,
				selectedClipId: targetId,
				speed,
			});
			if (outcome == null) return;
			if ("blockedReason" in outcome) {
				setBlocked(outcome.blockedReason);
				return;
			}
			setBlocked(null);
			bridge.dispatchAll(
				[
					setClipRegionsCommand(clipId, data, outcome.clipRegions),
					setZoomRegionsCommand(
						clipId,
						{ ...data, clipRegions: outcome.clipRegions },
						outcome.zoomRegions,
					),
				],
				`clip.${clipId}.speed`,
			);
		},
		[bridge, clipId, data],
	);

	const changeClipRate = (targetId: string, speed: number) =>
		bridge.coalesce(`clip.${targetId}.speed`, () =>
			applyClipSpeed(targetId, speed),
		);

	return (
		<Section title="Time regions">
			<div className="flex items-center justify-between">
				<span className="text-[11px] font-medium text-muted-foreground">
					Speed
				</span>
				<ActionButton onClick={addSpeedRegion}>Add</ActionButton>
			</div>
			<SpeedRegionList
				regions={data.speedRegions}
				horizon={horizon}
				onPatch={patchSpeed}
				onDelete={(id) =>
					setSpeed(data.speedRegions.filter((candidate) => candidate.id !== id))
				}
			/>

			<div className="flex items-center justify-between pt-2">
				<span className="text-[11px] font-medium text-muted-foreground">
					Source clips
				</span>
				<ActionButton onClick={addClipRegion}>Add</ActionButton>
			</div>
			{blocked ? (
				<p className="text-[10px] text-destructive">
					Rate change blocked:{" "}
					{blocked === "clip-overlap"
						? "it would overlap the next clip"
						: "it would overlap another zoom"}
					.
				</p>
			) : null}
			<ClipRegionList
				regions={data.clipRegions}
				horizon={horizon}
				onPatch={patchClip}
				onDelete={(id) =>
					setClip(data.clipRegions.filter((candidate) => candidate.id !== id))
				}
				onRateChange={changeClipRate}
			/>

			<div className="flex items-center justify-between pt-2">
				<span className="text-[11px] font-medium text-muted-foreground">
					Audio beds
				</span>
				<div className="flex items-center gap-2">
					<ActionButton
						onClick={placeAudioBeds}
						disabled={data.audioRegions.length === 0}
					>
						Place on timeline
					</ActionButton>
					<ActionButton
						onClick={addAudioRegion}
						disabled={audioSources.length === 0}
					>
						Add
					</ActionButton>
				</div>
			</div>
			{data.audioRegions.length === 0 ? (
				<EmptyHint>
					{audioSources.length === 0
						? "Import an audio file to add a bed."
						: "No audio beds on this recording."}
				</EmptyHint>
			) : (
				<EmptyHint>Beds play after you place them on the timeline.</EmptyHint>
			)}
			<AudioRegionList
				regions={data.audioRegions}
				sources={audioSources}
				horizon={horizon}
				onPatch={patchAudio}
				onDelete={(id) =>
					setAudio(data.audioRegions.filter((candidate) => candidate.id !== id))
				}
			/>
		</Section>
	);
};
