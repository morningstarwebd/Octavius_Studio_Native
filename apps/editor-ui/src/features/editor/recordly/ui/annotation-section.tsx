"use client";

/**
 * Annotations section: author the recording's overlay annotations.
 *
 * Regions are canonical in `details.recordly.annotations` and every edit is one
 * editor command, so undo, persistence and the native mirror behave exactly like
 * any other clip property. The "Add timeline carriers" action mirrors the regions
 * onto real clips (see `annotation-to-clip.ts`) so they can be selected and
 * dragged with the normal timeline tools; the carrier stays transparent and the
 * overlay pass remains the only renderer of annotation pixels.
 *
 * The per-field editing rows live in `annotation-rows.tsx`.
 */

import React, { useCallback, useMemo, useState } from "react";
import {
	addClip,
	addTrack,
	deleteClips,
	moveClip,
	updateClipProperties,
} from "../../engine/commands";
import { createTrack, type EditorCommand } from "../../engine/engine-core";
import { useEngineSelector } from "../../engine/engine-provider";
import {
	selectAllClips,
	selectOrderedTracks,
	selectPlayheadTime,
	selectUploads,
} from "../../engine/selectors";
import { useShortcut } from "../../hooks/use-shortcuts";
import {
	ANNOTATION_CARRIER_DETAILS_KEY,
	annotationLabel,
	annotationRowTrackName,
	createAnnotationRegion,
	nextAnnotationTrackIndex,
	reconcileAnnotationCarriers,
} from "../annotation-to-clip";
import {
	addAnnotationCommand,
	deleteAnnotationCommand,
	updateAnnotationCommand,
} from "../commands";
import { normalizeAnnotations } from "../normalize";
import type {
	AnnotationRegion,
	AnnotationTextStyle,
	AnnotationType,
} from "../types";
import AnnotationRows from "./annotation-rows";
import { ActionButton, EmptyHint, OptionRow, Section } from "./controls";
import type { RecordlyClipBridge } from "./use-recordly-clip";

const DEFAULT_ANNOTATION_LENGTH_MS = 2400;

function nextZIndex(annotations: AnnotationRegion[]): number {
	return annotations.reduce((max, item) => Math.max(max, item.zIndex), 0) + 1;
}

export const AnnotationSection: React.FC<{ bridge: RecordlyClipBridge }> = ({
	bridge,
}) => {
	const data = bridge.data;
	const tracks = useEngineSelector(selectOrderedTracks);
	const clips = useEngineSelector(selectAllClips);
	const uploads = useEngineSelector(selectUploads);
	const playheadMs = useEngineSelector(selectPlayheadTime);
	const [activeId, setActiveId] = useState<string | null>(null);

	const annotations = useMemo(
		() =>
			data ? normalizeAnnotations(data.annotations, bridge.durationMs) : [],
		[data, bridge.durationMs],
	);

	const imageSources = useMemo(
		() =>
			(uploads ?? [])
				.filter((item) => item.type === "image" && item.status === "completed")
				.map((item) => ({
					value: item.filePath || item.objectUrl,
					label: item.fileName,
				})),
		[uploads],
	);

	const patch = useCallback(
		(id: string, next: Partial<AnnotationRegion>) => {
			if (!data || !bridge.clipId) return;
			bridge.dispatch(updateAnnotationCommand(bridge.clipId, data, id, next));
		},
		[bridge, data],
	);

	const patchStyle = useCallback(
		(
			id: string,
			annotation: AnnotationRegion,
			next: Partial<AnnotationTextStyle>,
		) => {
			patch(id, { style: { ...annotation.style, ...next } });
		},
		[patch],
	);

	const add = useCallback(
		(type: AnnotationType) => {
			if (!data || !bridge.clipId) return;
			const clipStart = bridge.clip?.display.from ?? 0;
			const local = Math.max(
				0,
				Math.min(bridge.durationMs - 1, playheadMs - clipStart),
			);
			const annotation = createAnnotationRegion({
				startMs: local,
				endMs: local + DEFAULT_ANNOTATION_LENGTH_MS,
				type,
				zIndex: nextZIndex(annotations),
				trackIndex: nextAnnotationTrackIndex(annotations),
			});
			bridge.dispatch(addAnnotationCommand(bridge.clipId, data, annotation));
			setActiveId(annotation.id);
		},
		[annotations, bridge, data, playheadMs],
	);

	const remove = useCallback(
		(id: string) => {
			if (!data || !bridge.clipId) return;
			bridge.dispatch(deleteAnnotationCommand(bridge.clipId, data, id));
			if (activeId === id) setActiveId(null);
		},
		[activeId, bridge, data],
	);

	// Same action as the "Text" button, through the central registry so it is
	// listed and rebindable like any other shortcut.
	useShortcut(
		"a",
		() => {
			add("text");
		},
		{
			id: "recording.addAnnotation",
			bindable: true,
			description: "Add annotation at playhead",
		},
	);

	/**
	 * Mirror the canonical regions onto transparent carrier clips. The planner is
	 * pure, so this stays one undo entry whatever the diff size is. Each
	 * annotation row gets its own lane: row 0 stays on the footage's video track,
	 * higher rows reuse (or create) a dedicated "Annotations n" track.
	 */
	const syncCarriers = useCallback(() => {
		const owner = bridge.clip;
		if (!data || !owner) return;
		const videoTracks = tracks.filter((track) => track.group === "video");
		const topVideoTrack = videoTracks[0];
		const commands: EditorCommand[] = [];
		const rowTrackIds = new Map<number, string>();
		rowTrackIds.set(0, topVideoTrack?.id ?? owner.trackId);

		let nextOrder =
			videoTracks.reduce((max, track) => Math.max(max, track.order), -1) + 1;
		const rows = [...new Set(annotations.map((a) => a.trackIndex ?? 0))].sort(
			(a, b) => a - b,
		);
		for (const row of rows) {
			if (row <= 0) continue;
			const name = annotationRowTrackName(row);
			const existing = videoTracks.find((track) => track.name === name);
			if (existing) {
				rowTrackIds.set(row, existing.id);
				continue;
			}
			const track = createTrack("video", { name, order: nextOrder });
			nextOrder += 1;
			rowTrackIds.set(row, track.id);
			commands.push(addTrack(track));
		}

		const rowZeroTrackId = rowTrackIds.get(0) ?? owner.trackId;
		const ctx = {
			trackId: rowZeroTrackId,
			resolveTrackId: (row: number) => rowTrackIds.get(row) ?? rowZeroTrackId,
			canvasWidth: bridge.canvas.width,
			canvasHeight: bridge.canvas.height,
			clipStartMs: owner.display.from,
		};
		const carriers = clips.filter(
			(clip) =>
				typeof clip.details?.[ANNOTATION_CARRIER_DETAILS_KEY] === "string",
		);
		const carrierTracks = new Map(
			carriers.map((clip) => [clip.id, clip.trackId]),
		);
		const plan = reconcileAnnotationCarriers(annotations, carriers, ctx);
		commands.push(
			...plan.add.map((clip) => addClip(clip, clip.trackId)),
			...plan.update.flatMap((clip) => [
				...(carrierTracks.get(clip.id) !== clip.trackId
					? [moveClip(clip.id, clip.display.from, clip.trackId)]
					: []),
				updateClipProperties(clip.id, {
					name: clip.name,
					display: clip.display,
					trim: clip.trim,
					transform: { x: clip.transform.x, y: clip.transform.y },
				}),
			]),
			...(plan.remove.length > 0 ? [deleteClips(plan.remove)] : []),
		);
		if (commands.length === 0) return;
		bridge.dispatchAll(commands, "screen recording.sync annotations");
	}, [annotations, bridge, clips, data, tracks]);

	if (!data) return null;
	const selected =
		annotations.find((annotation) => annotation.id === activeId) ??
		annotations[0] ??
		null;
	const maxRow = annotations.reduce(
		(max, annotation) => Math.max(max, annotation.trackIndex ?? 0),
		0,
	);

	return (
		<Section title="Annotations">
			<div className="flex items-center justify-between gap-2">
				<span className="text-[10px] text-muted-foreground">
					{annotations.length} annotation{annotations.length === 1 ? "" : "s"}
				</span>
				<div className="flex gap-1">
					<ActionButton onClick={() => add("text")}>Text</ActionButton>
					<ActionButton onClick={() => add("figure")}>Arrow</ActionButton>
					<ActionButton variant="ghost" onClick={() => add("blur")}>
						Blur
					</ActionButton>
					<ActionButton variant="ghost" onClick={() => add("image")}>
						Image
					</ActionButton>
				</div>
			</div>

			{annotations.length === 0 ? (
				<EmptyHint>Add an annotation to overlay the recording.</EmptyHint>
			) : null}

			{annotations.length > 0 ? (
				<OptionRow
					label="Selected"
					value={selected?.id ?? annotations[0].id}
					options={annotations.map((annotation) => ({
						value: annotation.id,
						label: annotationLabel(annotation),
					}))}
					onChange={setActiveId}
				/>
			) : null}

			{selected ? (
				<AnnotationRows
					annotation={selected}
					imageSources={imageSources}
					durationMs={bridge.durationMs}
					maxRow={maxRow}
					onPatch={(next) => patch(selected.id, next)}
					onPatchStyle={(next) => patchStyle(selected.id, selected, next)}
					onDelete={() => remove(selected.id)}
				/>
			) : null}

			{annotations.length > 0 ? (
				<ActionButton onClick={syncCarriers}>
					Add timeline carriers
				</ActionButton>
			) : null}
		</Section>
	);
};

export default AnnotationSection;
