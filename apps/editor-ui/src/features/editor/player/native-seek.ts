/**
 * player/native-seek.ts
 *
 * PLAY-001A — the one authoritative seek pathway.
 *
 * THE DEFECT THIS CLOSES
 * ----------------------
 * Many surfaces moved the playhead by dispatching `setPlayhead` alone. The
 * store (and therefore the timeline timecode) moved, but nothing asked the
 * native transport to seek — and paused still frames are driven by the
 * applied native transport snapshot (`noteNativePreviewTransport`), not by
 * store changes. Result: paused seeks left the Program Monitor on the old
 * frame until playback happened to refresh it.
 *
 * THE PATHWAY (explicit semantics, applied by every seek surface)
 * ---------------------------------------------------------------
 *   1. dispatch `setPlayhead(timeMs)` through the caller's normal dispatch
 *      (facade dispatch mirror-syncs the Rust store; direct-store callers
 *      keep their store write via an adapter — see `SeekDispatch`);
 *   2. `driveNativeTransport({ type: "seek", timeMs })` — the native clock
 *      owns position; its paused response is what triggers the on-demand
 *      still via the scrubber;
 *   3. `driveNativeAudio({ type: "seek", timeMs })` — audio follows the same
 *      position.
 *
 * Steps run synchronously in that order; the transport/audio legs are
 * fire-and-forget exactly as the original correct surfaces (keyframe panel,
 * ruler, playhead drag) did them. This module does NOT subscribe to the
 * store: invoking it is the explicit act of seeking, with paused-scrub,
 * programmatic-position and (by composition with the caller's own play
 * intent) playback semantics left to the caller. The playback clock stays
 * authoritative — this pathway only ever asks it to seek.
 */

import { useCallback } from "react";
import type { EditorCommand } from "../engine/engine-core/commands";
import { setPlayhead } from "../engine/commands";
import { useEngineDispatch } from "../engine/engine-provider";
import { driveNativeAudio } from "./native-audio-driver";
import { driveNativeTransport } from "./native-transport-driver";

/** Any dispatch that accepts an editor command (facade, AI runtime, store). */
export type SeekDispatch = (command: EditorCommand) => void;

export interface SeekPathwayDeps {
	/** Move the store playhead (synchronously, before any native leg). */
	dispatchSetPlayhead: (timeMs: number) => void;
	/** Seek the native transport clock; its paused snapshot drives stills. */
	driveTransportSeek: (timeMs: number) => void;
	/** Seek native audio to the same position. */
	driveAudioSeek: (timeMs: number) => void;
}

export type SeekToTime = (timeMs: number) => void;

/** Build a seek pathway over injected legs (the production one is below). */
export function createSeekToTime(deps: SeekPathwayDeps): SeekToTime {
	return (timeMs: number) => {
		deps.dispatchSetPlayhead(timeMs);
		deps.driveTransportSeek(timeMs);
		deps.driveAudioSeek(timeMs);
	};
}

/**
 * Seek through the pathway using a caller-provided dispatch. For surfaces
 * that cannot use hooks (AI tools, engine helpers, gesture handlers that
 * already hold a dispatch).
 */
export function seekToTimeMs(dispatch: SeekDispatch, timeMs: number): void {
	createSeekToTime({
		dispatchSetPlayhead: (ms) => dispatch(setPlayhead(ms)),
		driveTransportSeek: (ms) => {
			void driveNativeTransport({ type: "seek", timeMs: ms });
		},
		driveAudioSeek: (ms) => {
			void driveNativeAudio({ type: "seek", timeMs: ms });
		},
	})(timeMs);
}

/** React hook form for components/seek handlers: `const seekToTime = useSeekToTime()`. */
export function useSeekToTime(): SeekToTime {
	const dispatch = useEngineDispatch();
	return useCallback((timeMs: number) => seekToTimeMs(dispatch, timeMs), [dispatch]);
}
