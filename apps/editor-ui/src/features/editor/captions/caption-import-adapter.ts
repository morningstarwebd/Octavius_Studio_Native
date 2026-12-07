/**
 * Cue → caption import adapter.
 *
 * Pure mapping from parsed caption-file cues to caption clip specs in
 * absolute timeline milliseconds. It reuses the caption timeline's
 * non-overlap resolver so imported captions obey the same invariant as
 * generated ones. No editor state, no native calls, no new store.
 */

import { resolveNonOverlappingRanges } from "./caption-timeline";
import type { ImportedCue } from "./caption-file-import";

export interface ImportedWord {
  word: string;
  start: number;
  end: number;
}

export interface CaptionImportSpec {
  from: number;
  to: number;
  text: string;
  words: ImportedWord[];
  /** File formats carry no word timings: these are derived, not speech-aligned. */
  wordTimingSource: "synthetic";
}

export interface CaptionImportOptions {
  /** Added to every cue time (e.g. the parent clip's timeline offset). */
  offsetMs?: number;
  /** Minimum caption length enforced by the range resolver. */
  minDurationMs?: number;
  /** Gap between neighbouring captions; defaults to the timeline constant. */
  gapMs?: number;
}

const MIN_WORD_MS = 1; // retained for callers that need an integer floor

function tokenize(text: string): string[] {
  return text.split(/\s+/).filter(Boolean);
}

/**
 * Deterministic fallback timing when a file carries no word timings: split the
 * caption span proportionally to word length, guaranteeing every word at least
 * one millisecond and the last word ending exactly at the caption end.
 */
export function distributeWordTimings(text: string, from: number, to: number): ImportedWord[] {
  const tokens = tokenize(text);
  if (tokens.length === 0) return [];
  // Invalid span: fall back to sequential 1 ms slots rather than zero-length words.
  if (!(to > from)) {
    return tokens.map((word, i) => ({ word, start: from + i, end: from + i + 1 }));
  }
  const span = to - from;
  const weights = tokens.map((t) => Math.max(1, t.length));
  const total = weights.reduce((n, w) => n + w, 0);
  let consumed = 0;
  return tokens.map((word, i) => {
    const start = from + (consumed / total) * span;
    consumed += weights[i];
    const end = i === tokens.length - 1 ? to : from + (consumed / total) * span;
    return { word, start, end };
  });
}

export function cuesToCaptionImport(
  cues: readonly ImportedCue[],
  options: CaptionImportOptions = {},
): CaptionImportSpec[] {
  const offset = Number.isFinite(options.offsetMs) ? (options.offsetMs as number) : 0;
  const valid = cues
    .filter((c) => Number.isFinite(c.startMs) && Number.isFinite(c.endMs))
    .map((c) => ({
      from: Math.max(0, Math.round(c.startMs + offset)),
      to: Math.max(0, Math.round(c.endMs + offset)),
      text: c.text,
    }))
    .filter((c) => c.to > c.from && c.text.trim().length > 0)
    .sort((a, b) => a.from - b.from || a.to - b.to);

  const ranges = resolveNonOverlappingRanges(
    valid.map((c) => ({
      from: c.from,
      to: c.to,
      // Authored timing wins: unlike generated captions, an imported 50 ms
      // cue must not be stretched to the 120 ms caption minimum.
      minDurationMs: options.minDurationMs ?? 1,
    })),
    // Import preserves the authored timing: no gap is inserted by default.
    // For genuine overlaps the resolver trims the earlier cue's tail when it
    // can keep its minimum duration, otherwise it shifts the later cue forward.
    options.gapMs ?? 0,
  );

  const out: CaptionImportSpec[] = [];
  valid.forEach((cue, i) => {
    const range = ranges[i];
    if (!range || range.placeholder || range.to <= range.from) return;
    out.push({
      from: range.from,
      to: range.to,
      text: cue.text,
      words: distributeWordTimings(cue.text, range.from, range.to),
      wordTimingSource: "synthetic",
    });
  });
  return out;
}
