/**
 * caption-text.ts
 *
 * Pure helpers for editing caption text in the Subtitle Edit panel.
 *
 * The textarea in the Subtitle Edit panel lets the user freely type text,
 * including pressing Enter for line breaks. The `details.words` array that
 * drives the player is structured (each word carries start/end timestamps)
 * and must be regenerated every time the text changes. This module is the
 * single source of truth for that regeneration so we can unit-test it.
 */

export interface CaptionWord {
	word: string;
	start: number;
	end: number;
	is_keyword?: boolean;
	is_power?: boolean;
}

export interface RetokenizedCaption {
	words: CaptionWord[];
	/** Indices in `words` AFTER which a `<br />` should be inserted. */
	lineBreaks: number[];
}

/**
 * Tokenize a string into word tokens.
 * Splits on any run of whitespace, drops empty results.
 */
export const tokenize = (text: string): string[] => {
	return text.split(/\s+/).filter(Boolean);
};

/** Absolute caption window used to place brand-new words (see below). */
export interface CaptionTextWindow {
	from: number;
	to: number;
}

/**
 * Given a freshly-edited text and the previous `words` array, return a
 * fresh `words` array + a fresh `lineBreaks` array.
 *
 * Rules:
 *   - Words are re-tokenized from the new text via `tokenize()`.
 *   - Timestamps are preserved from the previous array by *position* when
 *     the previous word at that position has finite timing. Positions
 *     without usable timing (word count grew, or a legacy project stored
 *     NaN there) take neighbour timing instead: they chain after the last
 *     usable word at that word's duration, or — when no previous word is
 *     usable — distribute evenly across `window`. Timestamps are NEVER
 *     NaN (CP-3): NaN used to persist into project state on every
 *     keystroke and permanently broke word highlighting.
 *   - A `\n` in the source text always produces a line break in the result.
 *   - Multiple blank lines collapse to a single break (the player renderer
 *     does not need to know about empty lines).
 */
export const retokenizeCaptionText = (
	newText: string,
	previousWords: ReadonlyArray<CaptionWord>,
	window?: CaptionTextWindow,
): RetokenizedCaption => {
	const lines = newText.split("\n");
	const tokens: string[] = [];
	for (const line of lines) tokens.push(...tokenize(line));
	const total = tokens.length;

	const usable = (w: CaptionWord | undefined): w is CaptionWord =>
		!!w && Number.isFinite(w.start) && Number.isFinite(w.end) && w.end > w.start;

	let lastUsableIdx = -1;
	for (let i = previousWords.length - 1; i >= 0; i -= 1) {
		if (usable(previousWords[i])) { lastUsableIdx = i; break; }
	}
	const lastUsablePrev = lastUsableIdx >= 0 ? previousWords[lastUsableIdx] : undefined;
	const chainDuration = lastUsablePrev
		? Math.max(1, Math.round(lastUsablePrev.end - lastUsablePrev.start))
		: 1;
	const hasWindow = !!window && Number.isFinite(window.from) && Number.isFinite(window.to) && window.to > window.from;
	const windowDuration = hasWindow && total > 0 ? (window.to - window.from) / total : 0;

	// Timing for a position with no usable previous word. With a usable
	// neighbour, appended words chain after it at its cadence and earlier
	// timing holes (legacy NaN) reuse its slot; with no neighbour at all
	// we spread evenly over the caption window when one is known, else
	// over sequential 1 ms slots from zero.
	const fallbackTiming = (index: number): { start: number; end: number } => {
		if (!lastUsablePrev) {
			if (hasWindow) {
				const start = window.from + windowDuration * index;
				return { start, end: Math.max(start + 1, start + windowDuration) };
			}
			return { start: index, end: index + 1 };
		}
		if (index <= lastUsableIdx) {
			return { start: lastUsablePrev.start, end: lastUsablePrev.end };
		}
		const start = lastUsablePrev.end + chainDuration * (index - lastUsableIdx - 1);
		return { start, end: start + chainDuration };
	};

	const words: CaptionWord[] = [];
	const lineBreaks: number[] = [];
	let prevIdx = 0;

	for (let lineIdx = 0; lineIdx < lines.length; lineIdx++) {
		const lineWords = tokenize(lines[lineIdx] ?? "");
		for (const w of lineWords) {
			const fallbackIndex = words.length;
			const prev = previousWords[prevIdx];
			if (usable(prev)) {
				words.push({
					word: w,
					start: prev.start,
					end: prev.end,
					...(prev.is_keyword ? { is_keyword: true } : {}),
					...(prev.is_power ? { is_power: true } : {}),
				});
			} else {
				const timing = fallbackTiming(fallbackIndex);
				words.push({
					word: w,
					start: timing.start,
					end: timing.end,
				});
			}
			prevIdx += 1;
		}
		// Push a line break after every non-trailing line that has at
		// least one word. The renderer will draw the break after the
		// last word of this line.
		if (lineIdx < lines.length - 1 && lineWords.length > 0) {
			lineBreaks.push(words.length);
		}
	}

	return { words, lineBreaks };
};
