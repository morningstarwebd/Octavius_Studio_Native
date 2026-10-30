"use client";

/**
 * Zoom-region authoring for the Screen Recording panel.
 *
 * Regions live in clip-local milliseconds. Every write goes through a camera
 * command so the Octavius reducer, undo stack and native mirror stay the only
 * authorities over the data.
 */

import React, { useCallback, useMemo, useState } from "react";
import { setPlayhead } from "../../engine/commands";
import { nanoid } from "../../engine/engine-core";
import { useEngineSelector } from "../../engine/engine-provider";
import { selectPlayheadTime } from "../../engine/selectors";
import { useShortcut } from "../../hooks/use-shortcuts";
import { buildInteractionZoomSuggestions } from "../auto-zoom";
import {
	SUGGESTED_ZOOM_DEPTH,
	fitZoomRegion,
	suggestedZoomRegions,
} from "../auto-zoom-apply";
import {
	addZoomRegionCommand,
	deleteZoomRegionCommand,
	setZoomRegionsCommand,
	updateZoomRegionCommand,
} from "../commands";
import { ZOOM_DEPTH_SCALES } from "../defaults";
import { normalizeZoomRegions } from "../normalize";
import type { ZoomDepth, ZoomRegion } from "../types";
import { ActionButton, EmptyHint, OptionRow, SliderRow } from "./controls";
import type { RecordlyClipBridge } from "./use-recordly-clip";

const DEFAULT_REGION_LENGTH_MS = 1200;

const DEPTH_OPTIONS = ([1, 2, 3, 4, 5, 6] as const).map((depth) => ({
	value: String(depth),
	label: `${depth} · ${ZOOM_DEPTH_SCALES[depth]}×`,
}));

const SUGGESTION_HINTS: Record<string, string> = {
	"no-telemetry":
		"No pointer data in this clip, so there is nothing to zoom on.",
	"no-interactions": "No clicks were recorded in this clip.",
	"no-slots": "Every detected click is already covered by a zoom region.",
};

export const CameraRegionsPanel: React.FC<{
	bridge: RecordlyClipBridge;
}> = ({ bridge }) => {
	const data = bridge.data;
	const clipId = bridge.clipId;
	const playheadMs = useEngineSelector(selectPlayheadTime);
	const [hint, setHint] = useState<string | null>(null);
	const clipStart = bridge.clip?.display.from ?? 0;
	const localPlayhead = Math.max(0, playheadMs - clipStart);
	const regions = useMemo(
		() =>
			data ? normalizeZoomRegions(data.camera.regions, bridge.durationMs) : [],
		[data, bridge.durationMs],
	);
	const coveredMs = useMemo(
		() =>
			regions.reduce(
				(total, region) => total + Math.max(0, region.endMs - region.startMs),
				0,
			),
		[regions],
	);

	const patchRegion = useCallback(
		(region: ZoomRegion, patch: Partial<ZoomRegion>) => {
			if (!data || !clipId) return;
			bridge.dispatch(
				updateZoomRegionCommand(
					clipId,
					data,
					region.id,
					fitZoomRegion({ ...region, ...patch }, bridge.durationMs),
				),
			);
		},
		[bridge, clipId, data],
	);

	const addAtPlayhead = useCallback(() => {
		if (!data || !clipId) return;
		const startMs = Math.max(
			0,
			Math.min(
				localPlayhead,
				Math.max(
					0,
					(bridge.durationMs || DEFAULT_REGION_LENGTH_MS) -
						DEFAULT_REGION_LENGTH_MS,
				),
			),
		);
		const endMs = Math.min(
			bridge.durationMs || startMs + DEFAULT_REGION_LENGTH_MS,
			startMs + DEFAULT_REGION_LENGTH_MS,
		);
		setHint(null);
		bridge.dispatch(
			addZoomRegionCommand(
				clipId,
				data,
				fitZoomRegion(
					{
						id: `zoom-${nanoid()}`,
						startMs,
						endMs,
						depth: SUGGESTED_ZOOM_DEPTH,
						focus: { cx: 0.5, cy: 0.5 },
						mode: "manual",
					},
					bridge.durationMs,
				),
			),
		);
	}, [bridge, clipId, data, localPlayhead]);

	// Same action as the button, bound while this panel is mounted so the key
	// cannot add a region to a clip the user is not editing.
	useShortcut("z", addAtPlayhead, {
		id: "recording.addZoom",
		bindable: true,
		description: "Add zoom at playhead",
	});

	/** Region starts in project time; the playhead is the only seek authority. */
	const regionStarts = useMemo(
		() =>
			regions.map((region) => clipStart + region.startMs).sort((a, b) => a - b),
		[regions, clipStart],
	);
	const previousStart = [...regionStarts]
		.reverse()
		.find((start) => start < playheadMs - 1);
	const nextStart = regionStarts.find((start) => start > playheadMs + 1);
	const seekTo = (start: number | undefined) => {
		if (start === undefined) return;
		bridge.dispatch(setPlayhead(start));
	};

	/**
	 * Place a zoom over every recorded click that no region already covers, as a
	 * single command so one click of this button is one undo entry.
	 */
	const addSuggested = useCallback(() => {
		if (!data || !clipId) return;
		const result = buildInteractionZoomSuggestions({
			cursorTelemetry: data.cursor.telemetry,
			totalMs: bridge.durationMs,
			defaultDurationMs: DEFAULT_REGION_LENGTH_MS,
			reservedSpans: data.camera.regions.map((region) => ({
				start: region.startMs,
				end: region.endMs,
			})),
		});
		if (result.status !== "ok") {
			setHint(SUGGESTION_HINTS[result.status] ?? "No zoom could be suggested.");
			return;
		}
		setHint(null);
		const appended = suggestedZoomRegions(
			result.suggestions,
			bridge.durationMs,
			() => `zoom-${nanoid()}`,
		);
		bridge.dispatch(
			setZoomRegionsCommand(clipId, data, [
				...data.camera.regions,
				...appended,
			]),
		);
	}, [bridge, clipId, data]);

	if (!data || !clipId) return null;

	return (
		<>
			<div className="flex items-center justify-between gap-2">
				<span className="text-[10px] text-muted-foreground">
					{regions.length} region{regions.length === 1 ? "" : "s"} ·{" "}
					{(coveredMs / 1000).toFixed(1)}s zoomed
				</span>
				<div className="flex gap-1.5">
					<ActionButton onClick={addSuggested}>
						Suggest from clicks
					</ActionButton>
					<ActionButton onClick={addAtPlayhead}>Add at playhead</ActionButton>
				</div>
			</div>

			{regions.length > 0 ? (
				<div className="flex items-center justify-between gap-2">
					<span className="text-[10px] text-muted-foreground">
						Jump to zoom
					</span>
					<div className="flex gap-1.5">
						<ActionButton
							variant="ghost"
							disabled={previousStart === undefined}
							onClick={() => seekTo(previousStart)}
						>
							◀ Prev
						</ActionButton>
						<ActionButton
							variant="ghost"
							disabled={nextStart === undefined}
							onClick={() => seekTo(nextStart)}
						>
							Next ▶
						</ActionButton>
					</div>
				</div>
			) : null}

			{hint ? (
				<p className="text-[10px] leading-relaxed text-muted-foreground">
					{hint}
				</p>
			) : null}

			{regions.length === 0 ? (
				<EmptyHint>No zoom regions. Move the playhead and add one.</EmptyHint>
			) : (
				<ul className="space-y-2">
					{regions.map((region, index) => (
						<li
							key={region.id}
							className="rounded-md border border-border/50 p-2"
						>
							<div className="mb-1.5 flex items-center justify-between">
								<span className="text-[11px] font-medium">
									Zoom {index + 1} · {Math.round(region.startMs)}–
									{Math.round(region.endMs)} ms ·{" "}
									{ZOOM_DEPTH_SCALES[region.depth]}×
								</span>
								<ActionButton
									variant="ghost"
									onClick={() =>
										bridge.dispatch(
											deleteZoomRegionCommand(clipId, data, region.id),
										)
									}
								>
									Remove
								</ActionButton>
							</div>
							<OptionRow
								label="Depth"
								value={String(region.depth)}
								options={DEPTH_OPTIONS}
								onChange={(next) =>
									patchRegion(region, { depth: Number(next) as ZoomDepth })
								}
							/>
							<div className="h-1.5" />
							<SliderRow
								label="Focus X"
								value={region.focus.cx}
								min={0}
								max={1}
								step={0.01}
								onChange={(next) =>
									patchRegion(region, { focus: { ...region.focus, cx: next } })
								}
							/>
							<SliderRow
								label="Focus Y"
								value={region.focus.cy}
								min={0}
								max={1}
								step={0.01}
								onChange={(next) =>
									patchRegion(region, { focus: { ...region.focus, cy: next } })
								}
							/>
							<div className="h-1" />
							<SliderRow
								label="Start"
								value={region.startMs}
								min={0}
								max={Math.max(1, bridge.durationMs)}
								step={10}
								unit="ms"
								onChange={(next) =>
									bridge.coalesce(`region.${region.id}.start`, () =>
										patchRegion(region, { startMs: next }),
									)
								}
							/>
							<SliderRow
								label="End"
								value={region.endMs}
								min={0}
								max={Math.max(1, bridge.durationMs)}
								step={10}
								unit="ms"
								onChange={(next) =>
									bridge.coalesce(`region.${region.id}.end`, () =>
										patchRegion(region, { endMs: next }),
									)
								}
							/>
						</li>
					))}
				</ul>
			)}
		</>
	);
};

export default CameraRegionsPanel;
