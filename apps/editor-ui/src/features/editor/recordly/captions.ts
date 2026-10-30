/**
 * Caption word sources: flattening, gap coverage and entrance/exit animation
 * state.
 *
 * Clean-room port of the reference caption layout algorithm. Line breaking and
 * page composition build on these and live in `caption-layout.ts`.
 */

import type { CaptionEditTarget } from "./caption-edit";
import { clamp01 } from "./easing";
import type { AutoCaptionAnimation, CaptionCue, CaptionCueWord } from "./types";

export type CaptionWordState = "spoken" | "active" | "upcoming";

export interface CaptionWordLayout {
	cueId: string;
	cueWordIndex: number;
	text: string;
	index: number;
	forcedBreakBefore: boolean;
	leadingSpace: boolean;
	startMs: number;
	endMs: number;
	hasRealTiming: boolean;
	state: CaptionWordState;
}

export interface CaptionLineLayout {
	words: CaptionWordLayout[];
	width: number;
	startWordIndex: number;
	endWordIndex: number;
}

export interface CaptionPageLayout {
	lines: CaptionLineLayout[];
	startMs: number;
	endMs: number;
}

export interface ActiveCaptionLayout {
	cue: CaptionCue;
	blockKey: string;
	visibleLines: CaptionLineLayout[];
	hasWordTimings: boolean;
	activeWordIndex: number;
	activeWordProgress: number;
	editTarget: CaptionEditTarget;
	visiblePageIndex: number;
	opacity: number;
	translateY: number;
	scale: number;
}

export interface FlattenedCaptionWord {
	cueId: string;
	cueWordIndex: number;
	text: string;
	forcedBreakBefore: boolean;
	leadingSpace: boolean;
	startMs: number;
	endMs: number;
	hasRealTiming: boolean;
}

interface CaptionSourceWord {
	cueId: string;
	cueWordIndex: number;
	text: string;
	forcedBreakBefore: boolean;
	leadingSpace?: boolean;
	startMs?: number;
	endMs?: number;
}

export const CAPTION_ENTER_MS = 180;
export const CAPTION_EXIT_MS = CAPTION_ENTER_MS;
export const CAPTION_BLOCK_GAP_BREAK_MS = 500;

function isFiniteNumber(value: unknown): value is number {
	return typeof value === "number" && Number.isFinite(value);
}

function splitCaptionWordsFromText(text: string): CaptionSourceWord[] {
	const sourceLines = text
		.split(/\r?\n/)
		.map((line) => line.trim())
		.filter((line) => line.length > 0);
	const words: CaptionSourceWord[] = [];
	sourceLines.forEach((line, lineIndex) => {
		line
			.split(/\s+/)
			.filter(Boolean)
			.forEach((word, wordIndex) => {
				words.push({
					cueId: "",
					cueWordIndex: words.length,
					text: word,
					forcedBreakBefore: lineIndex > 0 && wordIndex === 0,
				});
			});
	});
	return words;
}

function splitCaptionWords(cue: CaptionCue): CaptionSourceWord[] {
	if (Array.isArray(cue.words) && cue.words.length > 0) {
		const words = cue.words
			.filter((word): word is CaptionCueWord =>
				Boolean(word && typeof word.text === "string"),
			)
			.map((word, cueWordIndex) => ({
				cueId: cue.id,
				cueWordIndex,
				text: word.text.trim(),
				forcedBreakBefore: false,
				leadingSpace: Boolean(word.leadingSpace),
				startMs: word.startMs,
				endMs: word.endMs,
			}))
			.filter((word) => word.text.length > 0);
		if (words.length > 0) return words;
	}
	return splitCaptionWordsFromText(cue.text).map((word) => ({
		...word,
		cueId: cue.id,
	}));
}

export function getActiveCaptionCue(
	cues: CaptionCue[],
	timeMs: number,
): CaptionCue | null {
	for (const cue of cues) {
		if (timeMs >= cue.startMs && timeMs <= cue.endMs) return cue;
	}
	return null;
}

/** True while captions should be on screen, bridging sub-500ms gaps. */
export function isWithinCaptionCoverage(
	cues: CaptionCue[],
	timeMs: number,
): boolean {
	const sorted = [...cues].sort((left, right) => left.startMs - right.startMs);
	for (let index = 0; index < sorted.length; index += 1) {
		const cue = sorted[index];
		if (timeMs < cue.startMs) return false;
		const next = sorted[index + 1];
		const bridgesGap =
			next !== undefined &&
			next.startMs - cue.endMs < CAPTION_BLOCK_GAP_BREAK_MS;
		const effectiveEndMs = bridgesGap
			? Math.max(cue.endMs, next.startMs)
			: cue.endMs;
		if (timeMs <= effectiveEndMs) return true;
	}
	return false;
}

/**
 * Flatten every cue into one word stream. Each cue is its own phrase, so a cue
 * boundary always forces a new line/page even when the gap is tiny.
 */
export function flattenCaptionWords(
	cues: CaptionCue[],
): FlattenedCaptionWord[] {
	const flattened: FlattenedCaptionWord[] = [];

	cues.forEach((cue, cueIndex) => {
		const sourceWords = splitCaptionWords(cue);
		if (sourceWords.length === 0) return;

		const cueHasRealWordTimings = sourceWords.every(
			(word) =>
				isFiniteNumber(word.startMs) &&
				isFiniteNumber(word.endMs) &&
				word.endMs > word.startMs,
		);
		const cueDuration = Math.max(1, cue.endMs - cue.startMs);
		const fallbackWordDuration = cueDuration / sourceWords.length;
		const shouldForceCueBreak = cueIndex > 0;

		sourceWords.forEach((word, wordIndex) => {
			const fallbackStartMs = cue.startMs + fallbackWordDuration * wordIndex;
			const fallbackEndMs =
				wordIndex === sourceWords.length - 1
					? cue.endMs
					: cue.startMs + fallbackWordDuration * (wordIndex + 1);
			const startsMergedCue =
				wordIndex === 0 && !word.forcedBreakBefore && !shouldForceCueBreak;
			const leadingSpace =
				wordIndex === 0
					? flattened.length > 0 && startsMergedCue
					: (word.leadingSpace ?? true);

			flattened.push({
				cueId: cue.id,
				cueWordIndex: word.cueWordIndex,
				text: word.text,
				forcedBreakBefore:
					word.forcedBreakBefore || (wordIndex === 0 && shouldForceCueBreak),
				leadingSpace,
				startMs: cueHasRealWordTimings
					? (word.startMs as number)
					: fallbackStartMs,
				endMs: cueHasRealWordTimings
					? (word.endMs as number)
					: Math.max(fallbackStartMs + 1, fallbackEndMs),
				hasRealTiming: cueHasRealWordTimings,
			});
		});
	});

	return flattened;
}

export function getCaptionAnimationState(
	animationStyle: AutoCaptionAnimation,
	enterProgress: number,
	exitProgress: number,
): { opacity: number; translateY: number; scale: number } {
	const visibility = Math.min(clamp01(enterProgress), clamp01(exitProgress));
	switch (animationStyle) {
		case "none":
			return { opacity: 1, translateY: 0, scale: 1 };
		case "fade":
			return { opacity: 0.3 + visibility * 0.7, translateY: 0, scale: 1 };
		case "rise":
			return {
				opacity: 0.25 + visibility * 0.75,
				translateY: (1 - visibility) * 18,
				scale: 0.985 + visibility * 0.015,
			};
		default:
			return {
				opacity: 0.35 + visibility * 0.65,
				translateY: (1 - visibility) * 8,
				scale: 0.94 + visibility * 0.06,
			};
	}
}
