"use client";

/**
 * Selection bridge for the Screen Recording panel.
 *
 * The panel never owns state: it reads the selected clip's namespaced data and
 * turns every interaction into an ordinary editor command so undo, persistence
 * and the native mirror behave exactly like any other clip property.
 */

import { useCallback, useEffect, useRef } from "react";
import { updateDetails } from "../../engine/commands";
import {
	type Clip,
	type EditorCommand,
	engineStore,
} from "../../engine/engine-core";
import {
	useEngineDispatch,
	useEngineSelector,
} from "../../engine/engine-provider";
import { selectActiveClip, selectCanvasSize } from "../../engine/selectors";
import { createDefaultRecordlyData } from "../commands";
import { readRecordlyData, writeRecordlyData } from "../schema";
import type { RecordlyClipData } from "../types";

/** Idle window that closes a slider drag into a single undo entry. */
const COALESCE_IDLE_MS = 350;

export interface RecordlyClipBridge {
	clip: Clip | null;
	clipId: string | null;
	/** Null when the clip has never carried screen-recording data. */
	data: RecordlyClipData | null;
	durationMs: number;
	canvas: { width: number; height: number };
	dispatch(command: EditorCommand): void;
	/** Dispatch a group of commands as one undo entry. */
	dispatchAll(commands: EditorCommand[], label?: string): void;
	/** Replace the whole namespace atomically. */
	replace(next: RecordlyClipData): void;
	/** Adopt the namespace for a clip that does not have it yet. */
	enable(patch?: Partial<RecordlyClipData>): void;
	/** Edit the namespace, adopting defaults first when the clip has none. */
	update(mutate: (data: RecordlyClipData) => RecordlyClipData): void;
	/** Group a burst of edits (slider drag) into one undo entry. */
	coalesce(label: string, run: () => void): void;
}

export function useRecordlyClipBridge(): RecordlyClipBridge {
	const clip = useEngineSelector(selectActiveClip);
	const canvas = useEngineSelector(selectCanvasSize);
	const dispatch = useEngineDispatch();
	const batchLabel = useRef<string | null>(null);
	const idleTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

	const closeBatch = useCallback(() => {
		const label = batchLabel.current;
		batchLabel.current = null;
		if (idleTimer.current) {
			clearTimeout(idleTimer.current);
			idleTimer.current = null;
		}
		if (label) engineStore.endBatch(label);
	}, []);

	useEffect(() => closeBatch, [closeBatch]);

	const clipId = clip?.id ?? null;
	const data = clip ? readRecordlyData(clip.details) : null;
	const durationMs = clip
		? Math.max(0, clip.display.to - clip.display.from)
		: 0;

	const replace = useCallback(
		(next: RecordlyClipData) => {
			if (!clipId) return;
			dispatch(updateDetails(clipId, writeRecordlyData(next)));
		},
		[clipId, dispatch],
	);

	const enable = useCallback(
		(patch: Partial<RecordlyClipData> = {}) => {
			replace(createDefaultRecordlyData(patch));
		},
		[replace],
	);

	const update = useCallback(
		(mutate: (data: RecordlyClipData) => RecordlyClipData) => {
			if (!clipId) return;
			replace(mutate(data ?? createDefaultRecordlyData()));
		},
		[clipId, data, replace],
	);

	const coalesce = useCallback(
		(label: string, run: () => void) => {
			if (batchLabel.current !== label) {
				closeBatch();
				engineStore.beginBatch();
				batchLabel.current = label;
			}
			run();
			if (idleTimer.current) clearTimeout(idleTimer.current);
			idleTimer.current = setTimeout(closeBatch, COALESCE_IDLE_MS);
		},
		[closeBatch],
	);

	/**
	 * A command group is one edit: `appearanceNativeCommands` emits the namespace
	 * patch plus the mirrored crop/canvas commands, and undo must roll them back
	 * together.
	 */
	const dispatchAll = useCallback(
		(commands: EditorCommand[], label = "screen recording edit") => {
			coalesce(label, () => {
				for (const command of commands) dispatch(command);
			});
		},
		[coalesce, dispatch],
	);

	return {
		clip,
		clipId,
		data,
		durationMs,
		canvas,
		dispatch,
		dispatchAll,
		replace,
		enable,
		update,
		coalesce,
	};
}
