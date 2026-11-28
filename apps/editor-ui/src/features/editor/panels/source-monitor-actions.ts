/**
 * source-monitor-actions.ts — frame-accurate playback and mark actions.
 *
 * The HTMLMediaElement remains the time authority. Every action reads the
 * element at call time and derives frames with the same floor(t*fps+1e-7)
 * rule the React panel has always used, so a one-frame edit stays distinct.
 */
import { useCallback, type Dispatch, type MutableRefObject, type SetStateAction } from "react";
import { nanoid } from "nanoid";
import { SOURCE_MARKER_COLORS, addSourceMarker, isUsableInOut } from "./source-monitor-model";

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
		handlePause(element);
		if (isUsableInOut(inFrameClamped, outFrameClamped)) {
			element.currentTime = inFrameClamped! / sourceFps;
			syncMediaPosition(element);
			playMedia(element);
		}
	}, [handlePause, inFrameClamped, outFrameClamped, playMedia, sourceFps, syncMediaPosition]);

	const togglePlay = useCallback(() => {
		const element = mediaRef.current;
		if (!element) return;
		if (!element.paused) { element.pause(); return; }
		if (isUsableInOut(inFrameClamped, outFrameClamped)) {
			const start = inFrameClamped! / sourceFps;
			if (element.currentTime < start || element.currentTime >= outFrameClamped! / sourceFps) {
				element.currentTime = start;
				syncMediaPosition(element);
			}
		}
		playMedia(element);
	}, [mediaRef, inFrameClamped, outFrameClamped, playMedia, sourceFps, syncMediaPosition]);

	const stepFrame = useCallback((direction: number) => {
		const element = mediaRef.current;
		if (!element) return;
		element.pause();
		const frame = Math.floor(element.currentTime * sourceFps + 1e-7);
		element.currentTime = Math.max(0, Math.min((frame + direction) / sourceFps, duration));
		syncMediaPosition(element);
	}, [mediaRef, sourceFps, duration, syncMediaPosition]);

	const setIn = useCallback(() => {
		if (mediaRef.current) setInFrame(Math.floor(mediaRef.current.currentTime * sourceFps + 1e-7));
	}, [mediaRef, sourceFps, setInFrame]);

	const setOut = useCallback(() => {
		if (mediaRef.current) setOutFrame(Math.floor(mediaRef.current.currentTime * sourceFps + 1e-7));
	}, [mediaRef, sourceFps, setOutFrame]);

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
