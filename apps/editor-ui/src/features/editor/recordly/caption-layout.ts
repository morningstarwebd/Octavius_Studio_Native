/**
 * Caption page composition: optimal line breaking, page slicing and the
 * resolved layout for the block visible at a given time.
 *
 * Word sources, coverage and animation state live in `captions.ts`; this module
 * only lays them out. `measureText` is injected so the browser preview can use
 * canvas metrics and the Rust renderer can use its own font metrics while
 * sharing the same line-breaking rules.
 */

import {
	CAPTION_ENTER_MS,
	CAPTION_EXIT_MS,
	flattenCaptionWords,
	getActiveCaptionCue,
	getCaptionAnimationState,
	isWithinCaptionCoverage,
} from "./captions";
import type {
	ActiveCaptionLayout,
	CaptionLineLayout,
	CaptionPageLayout,
	CaptionWordLayout,
} from "./captions";
import { clamp, clamp01 } from "./easing";
import type { AutoCaptionSettings, CaptionCue } from "./types";

export function buildCaptionPages(options: {
	lines: CaptionLineLayout[];
	words: CaptionWordLayout[];
	maxRows: number;
	hasWordTimings: boolean;
	cue: CaptionCue;
}): CaptionPageLayout[] {
	const pages: CaptionPageLayout[] = [];
	const totalPages = Math.max(
		1,
		Math.ceil(options.lines.length / options.maxRows),
	);
	let lineIndex = 0;
	let remainingLines = options.lines.length;

	for (let pageIndex = 0; pageIndex < totalPages; pageIndex += 1) {
		const remainingPages = totalPages - pageIndex;
		const pageSize = Math.min(
			options.maxRows,
			Math.max(1, Math.ceil(remainingLines / remainingPages)),
		);
		const pageLines = options.lines.slice(lineIndex, lineIndex + pageSize);
		if (pageLines.length === 0) continue;

		lineIndex += pageLines.length;
		remainingLines -= pageLines.length;

		if (options.hasWordTimings) {
			const firstWord = options.words[pageLines[0].startWordIndex];
			const lastWord =
				options.words[pageLines[pageLines.length - 1].endWordIndex];
			pages.push({
				lines: pageLines,
				startMs: firstWord?.startMs ?? options.cue.startMs,
				endMs: lastWord?.endMs ?? options.cue.endMs,
			});
			continue;
		}
		pages.push({ lines: pageLines, startMs: 0, endMs: 0 });
	}

	if (!options.hasWordTimings) {
		const totalWords = Math.max(1, options.words.length);
		const cueDuration = Math.max(1, options.cue.endMs - options.cue.startMs);
		let elapsedMs = options.cue.startMs;
		pages.forEach((page, pageIndex) => {
			const pageWordCount = page.lines.reduce(
				(count, line) => count + line.words.length,
				0,
			);
			const proportionalDuration = Math.round(
				(cueDuration * pageWordCount) / totalWords,
			);
			const nextElapsed =
				pageIndex === pages.length - 1
					? options.cue.endMs
					: Math.min(
							options.cue.endMs,
							elapsedMs + Math.max(1, proportionalDuration),
						);
			page.startMs = elapsedMs;
			page.endMs = Math.max(elapsedMs + 1, nextElapsed);
			elapsedMs = page.endMs;
		});
	}

	for (let index = 0; index < pages.length - 1; index += 1) {
		pages[index].endMs = Math.max(
			pages[index].startMs + 1,
			pages[index + 1].startMs,
		);
	}
	if (pages.length > 0) {
		const last = pages[pages.length - 1];
		last.endMs = Math.max(last.startMs + 1, options.cue.endMs);
	}
	return pages;
}

/**
 * Optimal line breaking (right-to-left DP) with a raggedness penalty and a
 * stronger penalty for very under-full non-final lines.
 */
export function buildCaptionLines(options: {
	words: CaptionWordLayout[];
	maxWidthPx: number;
	measureText: (text: string) => number;
}): CaptionLineLayout[] {
	const wordCount = options.words.length;
	const segmentWidths = options.words.map((word, index) =>
		index === 0
			? options.measureText(word.text)
			: options.measureText(`${word.leadingSpace ? " " : ""}${word.text}`),
	);
	const plainWordWidths = options.words.map((word) =>
		options.measureText(word.text),
	);
	const bestCost = new Array<number>(wordCount + 1).fill(
		Number.POSITIVE_INFINITY,
	);
	const nextBreak = new Array<number>(wordCount).fill(wordCount);
	bestCost[wordCount] = 0;

	for (let startIndex = wordCount - 1; startIndex >= 0; startIndex -= 1) {
		let lineWidth = plainWordWidths[startIndex];
		for (let endIndex = startIndex; endIndex < wordCount; endIndex += 1) {
			if (endIndex > startIndex) {
				if (options.words[endIndex].forcedBreakBefore) break;
				lineWidth += segmentWidths[endIndex];
			}
			if (lineWidth > options.maxWidthPx && endIndex > startIndex) break;

			const slack = Math.max(0, options.maxWidthPx - lineWidth);
			const fullness =
				options.maxWidthPx <= 0 ? 1 : lineWidth / options.maxWidthPx;
			const isLastLine = endIndex === wordCount - 1;
			const linePenalty = isLastLine
				? slack * slack * 0.18
				: slack * slack + (fullness < 0.72 ? (0.72 - fullness) * 26000 : 0);
			const candidateCost = linePenalty + bestCost[endIndex + 1];
			if (candidateCost < bestCost[startIndex]) {
				bestCost[startIndex] = candidateCost;
				nextBreak[startIndex] = endIndex + 1;
			}
		}
	}

	const lines: CaptionLineLayout[] = [];
	let startIndex = 0;
	while (startIndex < wordCount) {
		const endIndexExclusive = Math.max(startIndex + 1, nextBreak[startIndex]);
		const lineWords = options.words
			.slice(startIndex, endIndexExclusive)
			.map((word, index) => ({
				...word,
				leadingSpace: index === 0 ? false : word.leadingSpace,
			}));
		const width = lineWords.reduce(
			(total, word, index) =>
				total +
				options.measureText(
					`${index === 0 ? "" : word.leadingSpace ? " " : ""}${word.text}`,
				),
			0,
		);
		lines.push({
			words: lineWords,
			width,
			startWordIndex: lineWords[0].index,
			endWordIndex: lineWords[lineWords.length - 1].index,
		});
		startIndex = endIndexExclusive;
	}
	return lines;
}

export function getVisibleCaptionPageIndex(
	pages: CaptionPageLayout[],
	timeMs: number,
): number {
	for (let index = 0; index < pages.length; index += 1) {
		const page = pages[index];
		// Half-open intervals: a page boundary (`endMs` of one page ==
		// `startMs` of the next, set in buildCaptionPages) belongs to the
		// NEXT page. The last page keeps an inclusive end so the final
		// instant of the cue still resolves inside its page.
		const isLast = index === pages.length - 1;
		const withinEnd = isLast ? timeMs <= page.endMs : timeMs < page.endMs;
		if (timeMs >= page.startMs && withinEnd) return index;
	}
	return -1;
}

export function getVisibleCaptionText(lines: CaptionLineLayout[]): string {
	return lines
		.map((line) =>
			line.words
				.map(
					(word, index) =>
						`${index > 0 && word.leadingSpace ? " " : ""}${word.text}`,
				)
				.join("")
				.trim(),
		)
		.filter(Boolean)
		.join(" ");
}

/**
 * Resolve the caption block visible at `timeMs`, including the visible page,
 * active word, animation state and the edit target used by inline editing.
 */
export function buildActiveCaptionLayout(options: {
	cues: CaptionCue[];
	timeMs: number;
	settings: AutoCaptionSettings;
	maxWidthPx: number;
	measureText: (text: string) => number;
}): ActiveCaptionLayout | null {
	const sourceWords = flattenCaptionWords(options.cues);
	if (sourceWords.length === 0) return null;
	if (!isWithinCaptionCoverage(options.cues, options.timeMs)) return null;

	let activeWordIndex = sourceWords.findIndex(
		(word) => options.timeMs >= word.startMs && options.timeMs < word.endMs,
	);
	if (activeWordIndex < 0) {
		const nextIndex = sourceWords.findIndex(
			(word) => options.timeMs < word.startMs,
		);
		activeWordIndex =
			nextIndex < 0
				? sourceWords.length - 1
				: clamp(nextIndex - 1, 0, sourceWords.length - 1);
	}
	const maxRows = clamp(Math.round(options.settings.maxRows || 1), 1, 4);

	const words: CaptionWordLayout[] = sourceWords.map((word, index) => ({
		cueId: word.cueId,
		cueWordIndex: word.cueWordIndex,
		text: word.text,
		index,
		forcedBreakBefore: word.forcedBreakBefore,
		leadingSpace: word.leadingSpace,
		startMs: word.startMs,
		endMs: word.endMs,
		hasRealTiming: word.hasRealTiming,
		state:
			index < activeWordIndex
				? "spoken"
				: index === activeWordIndex
					? "active"
					: "upcoming",
	}));

	const lines = buildCaptionLines({
		words,
		maxWidthPx: options.maxWidthPx,
		measureText: options.measureText,
	});

	const pages = buildCaptionPages({
		lines,
		words,
		maxRows,
		// Real aggregate: only when every word carries genuine timing do
		// page windows come from word times; otherwise buildCaptionPages'
		// proportional branch distributes the cue by word count. (This was
		// hardcoded `true`, leaving that branch dead and giving untimed
		// cues page windows from synthesized per-word slots.)
		hasWordTimings: words.every((word) => word.hasRealTiming),
		cue: {
			id: sourceWords[0].cueId,
			startMs: sourceWords[0].startMs,
			endMs: sourceWords[sourceWords.length - 1].endMs,
			text: "",
		},
	});
	const visiblePageIndex = getVisibleCaptionPageIndex(pages, options.timeMs);
	if (visiblePageIndex < 0) return null;

	const visiblePage = pages[visiblePageIndex] ?? null;
	const visibleLines = visiblePage?.lines ?? lines.slice(0, maxRows);
	const activeWord = activeWordIndex >= 0 ? words[activeWordIndex] : null;
	const activeWordProgress = activeWord
		? clamp01(
				(options.timeMs - activeWord.startMs) /
					Math.max(1, activeWord.endMs - activeWord.startMs),
			)
		: 0;

	const animationStartMs = visiblePage?.startMs ?? sourceWords[0].startMs;
	const animationEndMs =
		visiblePage?.endMs ?? sourceWords[sourceWords.length - 1].endMs;
	const pageStartWordIndex = visibleLines[0]?.startWordIndex ?? 0;
	const visibleWords = visibleLines.flatMap((line) => line.words);
	const visibleHasWordTimings = visibleWords.every(
		(word) => word.hasRealTiming,
	);
	const pageCueId =
		sourceWords[pageStartWordIndex]?.cueId ?? sourceWords[0].cueId;
	const activeCue =
		getActiveCaptionCue(options.cues, options.timeMs) ??
		options.cues.find((candidate) => candidate.id === pageCueId) ??
		options.cues[0];

	// The stitched page end reaches across silence into the next cue. When this
	// page really is the last thing before a pause, anchor the exit to the last
	// visible word so the caption fades instead of snapping away.
	const visibleContentEndMs = visibleWords.reduce(
		(latest, word) => Math.max(latest, word.endMs),
		animationStartMs,
	);
	const willDisappear =
		options.settings.animationStyle !== "none" &&
		!isWithinCaptionCoverage(options.cues, visibleContentEndMs + 1);
	const exitAnchorMs = willDisappear ? visibleContentEndMs : animationEndMs;
	const enterProgress = clamp01(
		(options.timeMs - animationStartMs) / CAPTION_ENTER_MS,
	);
	const exitProgress = clamp01(
		(exitAnchorMs - options.timeMs) / CAPTION_EXIT_MS,
	);
	const animation = getCaptionAnimationState(
		options.settings.animationStyle,
		enterProgress,
		exitProgress,
	);
	const opacity = willDisappear
		? animation.opacity * exitProgress
		: animation.opacity;

	return {
		cue: activeCue,
		blockKey: `${Math.round(animationStartMs)}-${Math.round(animationEndMs)}`,
		visibleLines,
		hasWordTimings: visibleHasWordTimings,
		activeWordIndex,
		activeWordProgress,
		editTarget: {
			id: `${Math.round(animationStartMs)}-${Math.round(animationEndMs)}:${visibleWords
				.map((word) => `${word.cueId}:${word.cueWordIndex}`)
				.join("|")}`,
			startMs: animationStartMs,
			endMs: animationEndMs,
			text: getVisibleCaptionText(visibleLines),
			words: visibleWords.map((word) => ({
				cueId: word.cueId,
				cueWordIndex: word.cueWordIndex,
				startMs: word.startMs,
				endMs: word.endMs,
				text: word.text,
				leadingSpace: word.leadingSpace,
			})),
		},
		visiblePageIndex,
		opacity,
		translateY: animation.translateY,
		scale: animation.scale,
	};
}
