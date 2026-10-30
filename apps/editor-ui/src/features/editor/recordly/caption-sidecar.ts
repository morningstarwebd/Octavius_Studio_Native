/**
 * caption-sidecar.ts
 *
 * Caption cues → SRT / WebVTT text.
 *
 * Sidecars are derived, never authoritative: they are written on demand from
 * the clip's canonical cue list, so nothing can drift from what the preview
 * paints. Both formats share one time formatter family — SRT uses a comma
 * before the milliseconds, VTT a dot — and both need cues sorted by start,
 * which the cue list is allowed not to be.
 *
 * Non-finite or negative times are clamped instead of rejected: a sidecar is a
 * courtesy export, and dropping a line silently would be worse than emitting a
 * zero-length cue the user can see and fix.
 */

import type { CaptionCue } from "./types";

export type CaptionSidecarFormat = "srt" | "vtt";

/** `HH:MM:SS,mmm` (SRT) or `HH:MM:SS.mmm` (VTT). */
export function formatSidecarTimestamp(
	timeMs: number,
	separator: "," | ".",
): string {
	const clamped = Number.isFinite(timeMs) ? Math.max(0, Math.round(timeMs)) : 0;
	const hours = Math.floor(clamped / 3_600_000);
	const minutes = Math.floor(clamped / 60_000) % 60;
	const seconds = Math.floor(clamped / 1000) % 60;
	const millis = clamped % 1000;
	const pad = (value: number, width = 2) => String(value).padStart(width, "0");
	return `${pad(hours)}:${pad(minutes)}:${pad(seconds)}${separator}${pad(millis, 3)}`;
}

function orderedCues(cues: readonly CaptionCue[]): CaptionCue[] {
	return [...cues].sort((a, b) => {
		const left = Number.isFinite(a.startMs) ? a.startMs : 0;
		const right = Number.isFinite(b.startMs) ? b.startMs : 0;
		return left - right;
	});
}

function cueSpan(cue: CaptionCue): { startMs: number; endMs: number } {
	const startMs = Number.isFinite(cue.startMs) ? Math.max(0, cue.startMs) : 0;
	const rawEnd = Number.isFinite(cue.endMs) ? cue.endMs : startMs;
	// A zero-length cue is invalid in both formats; one millisecond keeps it
	// visible rather than silently dropping the line.
	const endMs = rawEnd > startMs ? rawEnd : startMs + 1;
	return { startMs, endMs };
}

function cueText(cue: CaptionCue): string {
	return cue.text.replace(/\r\n?/g, "\n").trim();
}

/** SubRip: numbered blocks, comma timestamps, one blank line between cues. */
export function cuesToSrt(cues: readonly CaptionCue[]): string {
	const blocks = orderedCues(cues).map((cue, index) => {
		const { startMs, endMs } = cueSpan(cue);
		return `${index + 1}\n${formatSidecarTimestamp(startMs, ",")} --> ${formatSidecarTimestamp(endMs, ",")}\n${cueText(cue)}`;
	});
	return blocks.length > 0 ? `${blocks.join("\n\n")}\n` : "";
}

/** WebVTT: header, dot timestamps, one blank line between cues. */
export function cuesToVtt(cues: readonly CaptionCue[]): string {
	const blocks = orderedCues(cues).map((cue) => {
		const { startMs, endMs } = cueSpan(cue);
		return `${formatSidecarTimestamp(startMs, ".")} --> ${formatSidecarTimestamp(endMs, ".")}\n${cueText(cue)}`;
	});
	return blocks.length > 0 ? `WEBVTT\n\n${blocks.join("\n\n")}\n` : "WEBVTT\n";
}

export function captionSidecar(
	cues: readonly CaptionCue[],
	format: CaptionSidecarFormat,
	baseName = "captions",
): { filename: string; content: string; mime: string } {
	return format === "srt"
		? {
				filename: `${baseName}.srt`,
				content: cuesToSrt(cues),
				mime: "application/x-subrip",
			}
		: {
				filename: `${baseName}.vtt`,
				content: cuesToVtt(cues),
				mime: "text/vtt",
			};
}
