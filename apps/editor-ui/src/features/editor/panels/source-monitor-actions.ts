/**
 * Source-monitor-actions.ts — frame-accurate playback and mark actions.
 *
 * The HTMLMediaElement remains the time authority. Every action reads the
 * element at call time and derives frames with the same floor(t*fps+1e-7)
 * rule the React panel has always used, so a one-frame edit stays distinct.
 * `stepFrame` is the exception: it routes through `steppedTime`, because a
 * paused element commonly sits an epsilon BELOW a frame boundary
 * (t*fps = 150.99996), where floor()+1 targets the current time itself and
 * forward stepping wedges permanently (found in shell qualification).
 */
import { useCallback, type Dispatch, type MutableRefObject, type SetStateAction } from "react";
import { nanoid } from "nanoid";
import { SOURCE_MARKER_COLORS, addSourceMarker, isUsableInOut } from "./source-monitor-model";

/**
 * Target media time for a ±1 frame step from `currentTimeSec`.
 * A position within 0.01 frame of a boundary counts as that boundary
 * (media timestamps land a hair under frame edges after play/pause);
 * otherwise the containing frame is the base. Clamped to [0, durationSec].
 */
export function steppedTime(currentTimeSec: number, fps: number, direction: number, durationSec: number): number {
	if (!(fps > 0) || !(durationSec >= 0)) return 0;
	const f = currentTimeSec * fps;
	const nearest = Math.round(f);
	const base = Math.abs(f - nearest) < 0.01 ? nearest : Math.floor(f);
	const frame = Math.max(0, Math.min(base + direction, Math.ceil(durationSec * fps)));
	return frame / fps;
}

export interface SourceMonitorActionsParams {
	mediaRef: MutableRefObject<HTMLMediaElement | null>;
	sourceFps: number;
	duration: number;
	totalFrames: number;
	inFrameClamped: number | null;
	outFrameClamped: number | null;
	syncMediaPosition: (element: HTMLMediaElement) => void;
	setPlaying: Dispatch<SetStateAction<boolean>>;
	setMuted: Dispatch<SetStateAction<boolean>>;
	setInFrame: Dispatch<SetStateAction<number | null>>;
	setOutFrame: Dispatch<SetStateAction<number | null>>;
	setMarkers: Dispatch<SetStateAction<import("./source-monitor-model").SourceMarker[]>>;
}

export function useSourceMonitorActions(params: SourceMonitorActionsParams) {
	const {
		mediaRef, sourceFps, duration, totalFrames, inFrameClamped, outFrameClamped,
		syncMediaPosition, setPlaying, setMuted, setInFrame, setOutFrame, setMarkers,
	} = params;

	const toggleMute = useCallback(() => {
		const el = mediaRef.current;
		if (!el) return;
		const next = !el.muted;
		el.muted = next;
		setMuted(next);
	}, [mediaRef, setMuted]);

	const playMedia = useCallback((element: HTMLMediaElement) => {
		void element.play().catch((error: unknown) => {
			if (!(error instanceof DOMException && error.name === "AbortError")) console.error("Source playback failed", error);
		});
	}, []);

	const handlePause = useCallback((element: HTMLMediaElement) => {
		setPlaying(false);
		syncMediaPosition(element);
	}, [setPlaying, syncMediaPosition]);

	const handleEnded = useCallback((element: HTMLMediaElement) => {
		if (isUsableInOut(inFrameClamped, outFrameClamped)) {
			// Restarting an In/Out loop must keep `playing` true: the timecode
			// RAF loop is keyed on that flag and would otherwise freeze while
			// the media element keeps playing.
			element.currentTime = inFrameClamped! / sourceFps;
			syncMediaPosition(element);
			setPlaying(true);
			playMedia(element);
			return;
		}
		handlePause(element);
	}, [handlePause, inFrameClamped, outFrameClamped, playMedia, setPlaying, sourceFps, syncMediaPosition]);

	const togglePlay = useCallback(() => {
		const element = mediaRef.current;
		if (!element) return;
		if (!element.paused) { element.pause(); return; }
		if (isUsableInOut(inFrameClamped, outFrameClamped)) {
			const start = inFrameClamped! / sourceFps;
			const loopEnd = Math.min((outFrameClamped! + 1) / sourceFps, duration);
			if (element.currentTime < start || element.currentTime >= loopEnd) {
				element.currentTime = start;
				syncMediaPosition(element);
			}
		}
		playMedia(element);
	}, [mediaRef, inFrameClamped, outFrameClamped, playMedia, sourceFps, duration, syncMediaPosition]);

	const stepFrame = useCallback((direction: number) => {
		const element = mediaRef.current;
		if (!element) return;
		element.pause();
		element.currentTime = steppedTime(element.currentTime, sourceFps, direction, duration);
		syncMediaPosition(element);
	}, [mediaRef, sourceFps, duration, syncMediaPosition]);

	const setIn = useCallback(() => {
		const element = mediaRef.current;
		if (!element) return;
		const frame = Math.floor(element.currentTime * sourceFps + 1e-7);
		setInFrame(frame);
		// An inverted pair has no visible band and no usable edit range. Clear
		// the stale opposite mark instead of leaving an inert selection.
		if (outFrameClamped !== null && outFrameClamped < frame) setOutFrame(null);
	}, [mediaRef, sourceFps, outFrameClamped, setInFrame, setOutFrame]);

	const setOut = useCallback(() => {
		const element = mediaRef.current;
		if (!element) return;
		const frame = Math.floor(element.currentTime * sourceFps + 1e-7);
		setOutFrame(frame);
		if (inFrameClamped !== null && inFrameClamped > frame) setInFrame(null);
	}, [mediaRef, sourceFps, inFrameClamped, setInFrame, setOutFrame]);

	const clearInOut = useCallback(() => { setInFrame(null); setOutFrame(null); }, [setInFrame, setOutFrame]);

	const goToFrame = useCallback((frame: number) => {
		const element = mediaRef.current;
		if (!element) return;
		const time = Math.max(0, Math.min(frame, totalFrames)) / sourceFps;
		if (element.currentTime !== time) element.currentTime = time;
		syncMediaPosition(element);
	}, [mediaRef, totalFrames, sourceFps, syncMediaPosition]);

	const goToIn = useCallback(() => goToFrame(inFrameClamped ?? 0), [goToFrame, inFrameClamped]);
	const goToOut = useCallback(() => goToFrame(outFrameClamped ?? totalFrames), [goToFrame, outFrameClamped, totalFrames]);

	const addMarker = useCallback(() => {
		if (!mediaRef.current) return;
		const frame = Math.floor(mediaRef.current.currentTime * sourceFps + 1e-7);
		setMarkers((current) => addSourceMarker(current, {
			id: nanoid(), frame, label: `Marker ${current.length + 1}`,
			color: SOURCE_MARKER_COLORS[current.length % SOURCE_MARKER_COLORS.length],
		}));
	}, [mediaRef, sourceFps, setMarkers]);

	return {
		toggleMute, handlePause, handleEnded, togglePlay, stepFrame,
		setIn, setOut, clearInOut, goToFrame, goToIn, goToOut, addMarker,
	};
}
