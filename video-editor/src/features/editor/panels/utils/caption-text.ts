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

/**
 * Given a freshly-edited text and the previous `words` array, return a
 * fresh `words` array + a fresh `lineBreaks` array.
 *
 * Rules:
 *   - Words are re-tokenized from the new text via `tokenize()`.
 *   - Timestamps are preserved from the previous array by *position* when
 *     the count matches; otherwise the new words get `NaN` timestamps to
 *     signal "unknown - re-render the timeline".
 *   - A `\n` in the source text always produces a line break in the result.
 *   - Multiple blank lines collapse to a single break (the player renderer
 *     does not need to know about empty lines).
 */
export const retokenizeCaptionText = (
	newText: string,
	previousWords: ReadonlyArray<CaptionWord>,
): RetokenizedCaption => {
	const lines = newText.split("\n");
	const words: CaptionWord[] = [];
	const lineBreaks: number[] = [];
	let prevIdx = 0;

	for (let lineIdx = 0; lineIdx < lines.length; lineIdx++) {
		const lineWords = tokenize(lines[lineIdx] ?? "");
		for (const w of lineWords) {
			const prev = previousWords[prevIdx];
			if (prev) {
				words.push({
					word: w,
					start: prev.start,
					end: prev.end,
					...(prev.is_keyword ? { is_keyword: true } : {}),
					...(prev.is_power ? { is_power: true } : {}),
				});
			} else {
				// We do not know the timestamps for a brand-new word.
				// Use NaN so callers can detect "needs re-transcription".
				words.push({ word: w, start: Number.NaN, end: Number.NaN });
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
