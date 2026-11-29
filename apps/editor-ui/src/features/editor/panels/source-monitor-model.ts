/**
 * source-monitor-model.ts
 *
 * Pure logic for the Source Monitor (donor: FilmCraft `panels/monitor*.rs`).
 *
 * The React panel owns playback (the media element is the time authority) and
 * this module owns the frame/zoom/guide/waveform maths. Nothing here touches
 * the project store, so every rule is unit-testable in isolation.
 *
 * Honest-adaptation note: the donor's playback/paused resolution selects a
 * *decode* resolution. A browser cannot reconfigure its decoder, so the keys
 * below drive the resolution at which frames are DRAWN to the preview canvas;
 * decoding remains browser-controlled. The UI labels this "preview resolution"
 * rather than claiming donor decode behaviour.
 */

import { formatFrameTimecode } from "../../../lib/format/time";

export const DEFAULT_FPS = 30;
export const SOURCE_TIMECODE_EMPTY = "--:--:--:--";
export const MARKER_INTERVAL_DIVISOR = 20;

export type SourceMediaType = "video" | "audio" | "image" | "adjustment" | "colormatte";

export const SOURCE_DISPLAY_MODES = [
	"composite",
	"alpha",
	"red",
	"green",
	"blue",
	"audioWaveform",
	"videoAndWaveform",
] as const;
export type SourceDisplayMode = (typeof SOURCE_DISPLAY_MODES)[number];

export const SOURCE_DISPLAY_LABELS: Record<SourceDisplayMode, string> = {
	composite: "Composite Video",
	alpha: "Alpha",
	red: "Red",
	green: "Green",
	blue: "Blue",
	audioWaveform: "Audio Waveform",
	videoAndWaveform: "Video and Audio Waveform Split",
};

/** `null` is FilmCraft's "Fit". */
export const SOURCE_ZOOMS = [
	null, 0.1, 0.25, 0.5, 0.75, 1, 1.5, 2, 4, 8, 16,
] as const;
export type SourceZoom = (typeof SOURCE_ZOOMS)[number];

export function zoomLabel(zoom: SourceZoom): string {
	return zoom === null ? "Fit" : `${Math.round(zoom * 100)}%`;
}

/** Fit is bounded by the picture's natural size when the media size is known. */
export function effectiveZoom(
	zoom: SourceZoom,
	mediaSize: { width: number; height: number } | null,
	viewport: { width: number; height: number },
): number {
	if (zoom !== null) return zoom > 0 && Number.isFinite(zoom) ? zoom : 1;
	if (!mediaSize || mediaSize.width <= 0 || mediaSize.height <= 0) return 1;
	if (viewport.width <= 0 || viewport.height <= 0) return 1;
	return Math.min(viewport.width / mediaSize.width, viewport.height / mediaSize.height);
}

export const SOURCE_RESOLUTIONS = {
	full: 1,
	half: 0.5,
	quarter: 0.25,
	eighth: 0.125,
	sixteenth: 0.0625,
} as const;
export type SourceResolutionKey = keyof typeof SOURCE_RESOLUTIONS;

export const SOURCE_RESOLUTION_LABELS: Record<SourceResolutionKey, string> = {
	full: "Full",
	half: "1/2",
	quarter: "1/4",
	eighth: "1/8",
	sixteenth: "1/16",
};

export function resolutionScale(key: SourceResolutionKey): number {
	return SOURCE_RESOLUTIONS[key];
}

export function displayedResolution(
	playing: boolean,
	playbackResolution: SourceResolutionKey,
	pausedResolution: SourceResolutionKey,
	highQualityPlayback: boolean,
): SourceResolutionKey {
	if (playing && !highQualityPlayback) return playbackResolution;
	return pausedResolution;
}

export interface SourceMarker {
	id: string;
	frame: number;
	label: string;
	/** Tailwind-friendly hex, kept explicit so the scrub bar is deterministic. */
	color: string;
}

export const SOURCE_MARKER_COLORS = [
	"#facc15",
	"#4ade80",
	"#60a5fa",
	"#f472b6",
	"#fb923c",
] as const;

/**
 * Insert a marker at a frame, sorted by frame then id (deterministic ordering).
 * The id is supplied by the caller: this module never invents identity.
 */
export function addSourceMarker(
	markers: readonly SourceMarker[],
	marker: SourceMarker,
): SourceMarker[] {
	return [...markers.filter((m) => m.id !== marker.id), marker].sort(
		(a, b) => a.frame - b.frame || a.id.localeCompare(b.id),
	);
}

export function removeSourceMarker(
	markers: readonly SourceMarker[],
	id: string,
): SourceMarker[] {
	return markers.filter((m) => m.id !== id);
}

export interface SourceGuide {
	id: string;
	orientation: "vertical" | "horizontal";
	/** Position in media pixels, never a percentage of an unknown viewport. */
	framePx: number;
}

export function clampFramePosition(value: number, maxPx: number): number {
	if (!Number.isFinite(value)) return 0;
	if (!Number.isFinite(maxPx) || maxPx <= 0) return 0;
	return Math.min(Math.max(value, 0), maxPx);
}

export function upsertGuide(
	guides: readonly SourceGuide[],
	guide: SourceGuide,
	maxPx: number,
): SourceGuide[] {
	const next: SourceGuide = {
		...guide,
		framePx: clampFramePosition(guide.framePx, maxPx),
	};
	return [...guides.filter((g) => g.id !== next.id), next].sort(
		(a, b) => a.framePx - b.framePx || a.id.localeCompare(b.id),
	);
}

/** A guide dropped outside the picture is removed, as in the donor. */
export function moveGuide(
	guides: readonly SourceGuide[],
	id: string,
	framePx: number,
	maxPx: number,
): SourceGuide[] {
	const guide = guides.find((g) => g.id === id);
	if (!guide) return [...guides];
	const bounded = clampFramePosition(framePx, maxPx);
	if (bounded !== framePx && (framePx < -3 || framePx > maxPx + 3)) {
		return guides.filter((g) => g.id !== id);
	}
	return upsertGuide(guides, { ...guide, framePx: bounded }, maxPx);
}

export interface WaveformPeak {
	min: number;
	max: number;
}

/** Bucket a mono channel into deterministic min/max peak pairs. */
export function buildWaveformPeaks(
	channel: ArrayLike<number>,
	buckets: number,
): WaveformPeak[] {
	if (!Number.isFinite(buckets) || buckets <= 0) return [];
	const count = Math.max(0, Math.floor(channel.length));
	const size = count / Math.floor(buckets);
	const peaks: WaveformPeak[] = [];
	for (let bucket = 0; bucket < Math.floor(buckets); bucket++) {
		const from = Math.floor(bucket * size);
		const to = Math.min(count, Math.floor((bucket + 1) * size));
		if (to <= from) {
			peaks.push({ min: 0, max: 0 });
			continue;
		}
		let min = 1;
		let max = -1;
		for (let i = from; i < to; i++) {
			const raw = channel[i];
			const sample = Number.isFinite(raw) ? Math.min(1, Math.max(-1, raw)) : 0;
			if (sample < min) min = sample;
			if (sample > max) max = sample;
		}
		peaks.push({ min, max });
	}
	return peaks;
}

export function peakAtFraction(
	peaks: readonly WaveformPeak[],
	fraction: number,
): WaveformPeak | null {
	if (peaks.length === 0 || !Number.isFinite(fraction)) return null;
	const index = Math.min(
		peaks.length - 1,
		Math.max(0, Math.floor(fraction * peaks.length)),
	);
	return peaks[index] ?? null;
}

export function clampSourceFrame(frame: number, totalFrames: number): number {
	if (!Number.isFinite(frame) || !Number.isFinite(totalFrames) || totalFrames <= 0) return 0;
	return Math.max(0, Math.min(Math.floor(frame), Math.floor(totalFrames)));
}

/** Donor's `max(1, floor(total/20))` marker ladder. */
export function markerInterval(totalFrames: number): number {
	if (!Number.isFinite(totalFrames) || totalFrames <= 0) return 1;
	return Math.max(1, Math.floor(totalFrames / MARKER_INTERVAL_DIVISOR));
}

export function frameMarkers(totalFrames: number): number[] {
	const interval = markerInterval(totalFrames);
	const markers: number[] = [];
	for (let frame = 0; totalFrames > 0 && frame <= totalFrames; frame += interval) {
		markers.push(frame);
	}
	return markers;
}

export function formatSourceTimecode(frame: number, fps: number): string {
	return formatFrameTimecode(clampSourceFrame(frame, Number.MAX_SAFE_INTEGER), fps);
}

/** In/Out-corrected duration: donor `out + one frame - in`. */
export function selectedDurationFrames(
	totalFrames: number,
	inFrame: number | null,
	outFrame: number | null,
): number {
	const start = clampSourceFrame(inFrame ?? 0, totalFrames);
	const end = outFrame === null
		? totalFrames
		: Math.min(totalFrames, clampSourceFrame(outFrame, totalFrames) + 1);
	return Math.max(0, end - start);
}

export function isUsableInOut(
	inFrame: number | null,
	outFrame: number | null,
): boolean {
	// Marks are inclusive at both ends: In == Out selects exactly one frame.
	return inFrame !== null && outFrame !== null && outFrame >= inFrame;
}
