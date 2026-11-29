/**
 * Pure caption-timeline construction.
 *
 * The native engine returns word timings grouped into sentence/segment layers.
 * The old editor path flattened those layers and re-grouped words by a fixed
 * count, which crossed speaker turns and silence gaps and produced overlapping
 * or misplaced captions. This module keeps layer boundaries, honours pauses,
 * and enforces a strict non-overlap invariant on every emitted caption and
 * every word inside it.
 *
 * All times are absolute timeline milliseconds on output.
 */

export interface CaptionWordTiming {
	word: string;
	startMs: number;
	endMs: number;
	isPower: boolean;
	isKeyword?: boolean;
	alignment?: string;
	timingConfidence?: number | null;
}

export interface CaptionLayerInput {
	startMs: number;
	endMs: number;
	words: ReadonlyArray<{
		text: string;
		startMs: number;
		endMs: number;
		bold?: boolean;
		alignment?: string;
		timingConfidence?: number | null;
	}>;
}

export interface CaptionClipSpec {
	id: string;
	from: number;
	to: number;
	text: string;
	words: CaptionWordTiming[];
}

export interface RangeLike {
	from: number;
	to: number;
	minDurationMs?: number;
}

export interface ResolvedRange {
	from: number;
	to: number;
	/** Forward shift applied to the item. Callers must shift contained words by this. */
	shift: number;
	/** Minimum length this range must keep when an earlier neighbour is trimmed. */
	minDuration: number;
}

/** Strict gap between neighbouring captions. Non-zero means never touching. */
export const CAPTION_GAP_MS = 20;
/** Strict gap between neighbouring words inside a caption. */
const WORD_GAP_MS = 1;
const MIN_CAPTION_DURATION_MS = 120;
const MIN_WORD_DURATION_MS = 20;
/** A pause at least this long starts a new caption, even inside one sentence. */
export const SILENCE_GAP_MS = 500;

/**
 * Resolve a list of ranges so that no two overlap. Prefer trimming the earlier
 * range's tail (keeps start times in sync with the audio); shift the later
 * range forward only when trimming would make the earlier one too short.
 * Input order is preserved; caller should sort chronologically first.
 */
export function resolveNonOverlappingRanges(
	ranges: ReadonlyArray<RangeLike>,
	gapMs: number = CAPTION_GAP_MS,
): ResolvedRange[] {
	const out: ResolvedRange[] = [];
	for (const raw of ranges) {
		let from = Math.round(raw.from);
		let to = Math.round(raw.to);
		const minDuration = Math.max(1, Math.round(raw.minDurationMs ?? MIN_CAPTION_DURATION_MS));
		if (!Number.isFinite(from) || !Number.isFinite(to)) continue;
		if (to < from) { const swap = from; from = to; to = swap; }
		if (to - from < minDuration) to = from + minDuration;

		const prev = out[out.length - 1];
		let shift = 0;
		if (prev && from < prev.to + gapMs) {
			// Trimming is only safe if the earlier range can still honour its
			// OWN minimum duration and end strictly before this one starts.
			const lowestPrevEnd = prev.from + prev.minDuration;
			const trimmedEnd = from - gapMs;
			if (prev.from < from && trimmedEnd >= lowestPrevEnd) {
				prev.to = trimmedEnd;
			} else {
				shift = prev.to + gapMs - from;
				from += shift;
				to += shift;
			}
		}
		out.push({ from, to, shift, minDuration });
	}
	return out;
}

function normalizeLayerWords(
	words: CaptionLayerInput["words"],
	offsetMs: number,
): CaptionWordTiming[] {
	const clean = words
		.filter((w) => !!w.text?.trim() && Number.isFinite(w.startMs) && Number.isFinite(w.endMs))
		.map((w) => ({
			word: w.text,
			startMs: w.startMs + offsetMs,
			endMs: w.endMs + offsetMs,
			isPower: !!w.bold,
			isKeyword: !!w.bold,
			alignment: w.alignment,
			timingConfidence: w.timingConfidence,
		}));
	for (const w of clean) {
		if (w.endMs < w.startMs) { const swap = w.startMs; w.startMs = w.endMs; w.endMs = swap; }
		if (w.endMs - w.startMs < WORD_GAP_MS) w.endMs = w.startMs + WORD_GAP_MS;
	}
	return clean.sort((a, b) => a.startMs - b.startMs || a.endMs - b.endMs);
}

/** Split one layer into lines: max `wordsPerLine` words, or at a silence gap. */
export function splitLayerIntoLines(
	words: readonly CaptionWordTiming[],
	wordsPerLine: number,
): CaptionWordTiming[][] {
	const limit = Math.max(1, Math.min(8, Math.floor(wordsPerLine) || 3));
	const lines: CaptionWordTiming[][] = [];
	let current: CaptionWordTiming[] = [];
	for (const word of words) {
		if (current.length > 0) {
			const gap = word.startMs - current[current.length - 1].endMs;
			if (current.length >= limit || gap >= SILENCE_GAP_MS) {
				lines.push(current);
				current = [];
			}
		}
		current.push({ ...word });
	}
	if (current.length > 0) lines.push(current);
	return lines;
}

/** Place words inside a caption window, strictly ordered and non-overlapping. */
function fitWordsToRange(
	words: readonly CaptionWordTiming[],
	range: ResolvedRange,
	previousCaptionEndMs: number,
): CaptionWordTiming[] {
	const fitted: CaptionWordTiming[] = [];
	let cursor = Math.max(range.from, previousCaptionEndMs + WORD_GAP_MS);
	for (const source of words) {
		let start = Math.round(Math.max(source.startMs + range.shift, cursor));
		let end = Math.round(Math.max(source.endMs + range.shift, start + MIN_WORD_DURATION_MS));
		if (end > range.to) end = range.to;
		if (start >= end) start = Math.max(cursor, end - MIN_WORD_DURATION_MS);
		if (start >= end || start >= range.to) continue;
		fitted.push({ ...source, startMs: start, endMs: end });
		cursor = end + WORD_GAP_MS;
	}
	return fitted;
}

export interface BuildCaptionClipsArgs {
	layers: ReadonlyArray<CaptionLayerInput>;
	wordsPerLine: number;
	/** Timeline position of the video/audio clip the words came from. */
	timelineOffsetMs: number;
	makeId: () => string;
}

/**
 * Build caption clips with a hard no-overlap guarantee:
 *  - engine layer boundaries are never crossed;
 *  - pauses start a new caption;
 *  - every caption and every word is clamped into a strictly increasing range.
 */
export function buildCaptionClips(args: BuildCaptionClipsArgs): CaptionClipSpec[] {
	const offset = Number.isFinite(args.timelineOffsetMs) ? args.timelineOffsetMs : 0;
	const lines: CaptionWordTiming[][] = [];
	for (const layer of args.layers) {
		const words = normalizeLayerWords(layer.words, offset);
		if (words.length > 0) lines.push(...splitLayerIntoLines(words, args.wordsPerLine));
	}
	if (lines.length === 0) return [];

	lines.sort((a, b) => a[0].startMs - b[0].startMs || a[0].endMs - b[0].endMs);

	const ranges = resolveNonOverlappingRanges(lines.map((group) => {
		const from = Math.min(...group.map((w) => w.startMs));
		const to = Math.max(...group.map((w) => w.endMs));
		return {
			from,
			to,
			minDurationMs: Math.max(MIN_CAPTION_DURATION_MS, group.length * MIN_WORD_DURATION_MS),
		};
	}));

	const out: CaptionClipSpec[] = [];
	let previousCaptionEnd = -Infinity;
	for (let i = 0; i < lines.length; i++) {
		const range = ranges[i];
		const words = fitWordsToRange(lines[i], range, previousCaptionEnd);
		if (words.length === 0) continue;
		out.push({
			id: args.makeId(),
			from: range.from,
			to: range.to,
			text: words.map((w) => w.word).join(" "),
			words,
		});
		previousCaptionEnd = range.to;
	}
	return out;
}
