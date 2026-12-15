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
	/** TXT-044: authored spaces/tabs before this token when >1 (or leading). */
	spacesBefore?: number;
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
interface LineToken {
	word: string;
	spacesBefore: number;
	lineFirst: boolean;
}

function tokenizeLine(line: string): LineToken[] {
	const out: LineToken[] = [];
	let i = 0;
	let first = true;
	while (i < line.length) {
		let spaces = 0;
		while (i < line.length && (line[i] === " " || line[i] === "\t" || line[i] === "\r")) {
			spaces++;
			i++;
		}
		if (i >= line.length) break;
		let j = i;
		while (j < line.length && !/\s/.test(line[j]!)) j++;
		out.push({ word: line.slice(i, j), spacesBefore: spaces, lineFirst: first });
		first = false;
		i = j;
	}
	return out;
}

/** LCS matches (newIndex -> prevIndex) by exact token text, order-stable. */
function lcsMatches(
	next: readonly string[],
	prev: readonly CaptionWord[],
): Map<number, number> {
	const n = next.length;
	const m = prev.length;
	const dp: number[][] = Array.from({ length: n + 1 }, () => new Array(m + 1).fill(0));
	for (let i = n - 1; i >= 0; i--) {
		for (let j = m - 1; j >= 0; j--) {
			dp[i]![j] = next[i] === prev[j]?.word
				? dp[i + 1]![j + 1]! + 1
				: Math.max(dp[i + 1]![j]!, dp[i]![j + 1]!);
		}
	}
	const matches = new Map<number, number>();
	let i = 0;
	let j = 0;
	while (i < n && j < m) {
		if (next[i] === prev[j]?.word) {
			matches.set(i, j);
			i++;
			j++;
		} else if (dp[i + 1]![j]! >= dp[i]![j + 1]!) {
			i++;
		} else {
			j++;
		}
	}
	return matches;
}

export const retokenizeCaptionText = (
	newText: string,
	previousWords: ReadonlyArray<CaptionWord>,
	window?: CaptionTextWindow,
): RetokenizedCaption => {
	const lines = newText.split("\n");
	const tokens: LineToken[] = [];
	const lineBreaks: number[] = [];
	lines.forEach((line, lineIdx) => {
		const lineTokens = tokenizeLine(line);
		tokens.push(...lineTokens);
		if (lineIdx < lines.length - 1 && lineTokens.length > 0) {
			lineBreaks.push(tokens.length);
		}
	});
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

	// TXT-044: identity-matched timing. Exact-match tokens (LCS) keep
	// their previous timing across insertions; unmatched tokens between
	// two matches interpolate/chain in the gap; unmatched tokens outside
	// the matched range keep the legacy by-position inheritance (replace
	// semantics pinned by caption-text.test.ts); no matches at all keeps
	// the original by-position + fallback behaviour verbatim.
	const allMatches = lcsMatches(tokens.map((t) => t.word), previousWords);
	const matches = new Map<number, number>();
	for (const [ni, pj] of allMatches) {
		if (usable(previousWords[pj])) matches.set(ni, pj);
	}
	const matchedIdx = [...matches.keys()].sort((a, b) => a - b);

	const timingFor = (i: number): { start: number; end: number; prev?: CaptionWord } => {
		const mj = matches.get(i);
		if (mj !== undefined) {
			const p = previousWords[mj]!;
			return { start: p.start, end: p.end, prev: p };
		}
		if (matchedIdx.length > 0) {
			const prevMatch = [...matchedIdx].reverse().find((k) => k < i);
			const nextMatch = matchedIdx.find((k) => k > i);
			if (prevMatch !== undefined && nextMatch !== undefined) {
				const a = previousWords[matches.get(prevMatch)!]!;
				const b = previousWords[matches.get(nextMatch)!]!;
				const runLen = nextMatch - prevMatch - 1;
				const pos = i - prevMatch - 1;
				const gap = b.start - a.end;
				if (gap >= runLen && runLen > 0) {
					const slot = gap / runLen;
					const start = a.end + pos * slot;
					return { start, end: Math.min(start + slot, b.start) };
				}
				const start = a.end + pos * chainDuration;
				return { start, end: start + chainDuration };
			}
			// Outside matched range: by-position inheritance if usable.
			const byPos = previousWords[i];
			if (usable(byPos)) return { start: byPos.start, end: byPos.end, prev: byPos };
			return fallbackTiming(i);
		}
		const byPos = previousWords[i];
		if (usable(byPos)) return { start: byPos.start, end: byPos.end, prev: byPos };
		return fallbackTiming(i);
	};

	const words: CaptionWord[] = tokens.map((tok, i) => {
		const t = timingFor(i);
		const w: CaptionWord = {
			word: tok.word,
			start: t.start,
			end: t.end,
			...(t.prev?.is_keyword ? { is_keyword: true } : {}),
			...(t.prev?.is_power ? { is_power: true } : {}),
			...(tok.spacesBefore > 1 || (tok.lineFirst && tok.spacesBefore > 0)
				? { spacesBefore: tok.spacesBefore }
				: {}),
		};
		return w;
	});

	return { words, lineBreaks };
};

/**
 * TXT-044: effective words for renderers when `details.words` is empty:
 * derive ALL tokens from text (with authored breaks) instead of the
 * first token only. Existing words always win when present.
 */
export function deriveEffectiveWords(
	text: string,
	words: ReadonlyArray<CaptionWord>,
): RetokenizedCaption {
	if (words.length > 0) return { words: [...words], lineBreaks: [] };
	const t = (text ?? "").trim();
	if (!t) return { words: [], lineBreaks: [] };
	return retokenizeCaptionText(text, []);
}
