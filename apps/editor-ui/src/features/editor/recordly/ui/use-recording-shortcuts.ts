"use client";

/**
 * Editor shortcuts for a recording being edited in the Screen Recording panel.
 *
 * They are registered only while the panel is mounted, so a bare key can never
 * act on a clip the user is not looking at. Every binding goes through the
 * central registry, which means it is listed in Keyboard Shortcuts and can be
 * rebound like any other action.
 */

import { useCallback } from "react";
import {
	addMarker,
	deleteClips,
	setPlaying,
	splitClip,
} from "../../engine/commands";
import { nanoid } from "../../engine/engine-core";
import {
	useEngineDispatch,
	useEngineSelector,
} from "../../engine/engine-provider";
import type { Project } from "../../engine/engine-core";
import {
	selectPlayheadTime,
	selectTimelineMarkers,
} from "../../engine/selectors";
import { useShortcut } from "../../hooks/use-shortcuts";
import { usePanelSelection } from "../../layout/editor-context";
import { driveNativeTransport, isNativeTransportDriving } from "../../player/native-transport-driver";
import { driveNativeAudio } from "../../player/native-audio-driver";
import type { RecordlyClipBridge } from "./use-recordly-clip";

const selectIsPlaying = (project: Project): boolean =>
	project.ui?.isPlaying === true;

export function useRecordingShortcuts(bridge: RecordlyClipBridge): void {
	const dispatch = useEngineDispatch();
	const playheadMs = useEngineSelector(selectPlayheadTime);
	const playing = useEngineSelector(selectIsPlaying);
	const markers = useEngineSelector(selectTimelineMarkers);
	const { selectedPanel } = usePanelSelection();
	const { clip, durationMs } = bridge;

	const splitAtPlayhead = useCallback(() => {
		if (!clip) return;
		const start = clip.display.from;
		const end = start + durationMs;
		// A split needs a frame on both sides of the playhead.
		if (playheadMs <= start + 1 || playheadMs >= end - 1) return;
		dispatch(splitClip(clip.id, playheadMs));
	}, [clip, dispatch, durationMs, playheadMs]);

	const removeClip = useCallback(() => {
		if (!clip) return;
		dispatch(deleteClips([clip.id]));
	}, [clip, dispatch]);

	const togglePlayback = useCallback(() => {
		// This registry listener runs in the CAPTURE phase, before the source
		// monitor can claim the key. Without this guard, Space while Source is
		// selected also toggles the Program store behind its back.
		if (selectedPanel === "source") return;
		if (!isNativeTransportDriving()) dispatch(setPlaying(!playing));
		driveNativeTransport({ type: "toggle", currentlyPlaying: playing });
		driveNativeAudio(playing ? { type: "pause" } : { type: "play" });
	}, [dispatch, playing, selectedPanel]);

	// The reference editor's keyframe marker is a plain time mark; Octavius's
	// persisted timeline marker is the equivalent, and it survives reloads.
	const addMarkerAtPlayhead = useCallback(() => {
		if (selectedPanel === "source") return;
		if (markers.some((marker) => Math.abs(marker.timeMs - playheadMs) < 1)) {
			return;
		}
		dispatch(
			addMarker({
				id: nanoid(),
				timeMs: playheadMs,
				label: "Marker",
				color: "color1",
				type: "sequence",
			}),
		);
	}, [dispatch, markers, playheadMs, selectedPanel]);

	useShortcut("c", splitAtPlayhead, {
		id: "recording.splitClip",
		bindable: true,
		description: "Split recording at playhead",
	});
	useShortcut("mod+d", removeClip, {
		id: "recording.deleteSelected",
		bindable: true,
		description: "Delete recording clip",
	});
	useShortcut("space", togglePlayback, {
		id: "recording.playPause",
		bindable: true,
		description: "Play or pause",
	});
	useShortcut("f", addMarkerAtPlayhead, {
		id: "recording.addKeyframe",
		bindable: true,
		description: "Add marker at playhead",
	});
}
