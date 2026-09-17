/**
 * Caption layout evaluation — extracts semantic layout from clip details.
 *
 * Output is semantic only — no pixels, no font metrics.
 * Preview DOM renders words using CSS layout engine.
 * Export Canvas renders words by measuring text with ctx.measureText().
 */

import type { EvaluatedCaptionLayout, EvaluatedLine, EvaluatedWord } from "./evaluated-scene";
import type { EvaluableClip } from "./evaluation-input";

// ─── Types (mirroring caption-word-renderer.tsx) ───────────────────────────

interface WordData {
  word: string;
  start: number;
  end: number;
  is_keyword?: boolean;
  is_power?: boolean;
}

interface WordBehavior {
  mode: string;
  layoutMode?: "straight" | "break";
  breakMode?: "splash" | "centre";
  breakRowScale?: number;
  isolatePower?: boolean;
  balance?: boolean;
  activeWordColor?: string;
  inactiveWordOpacity?: number;
  highlightBackground?: string;
}

// ─── Empty Layout ──────────────────────────────────────────────────────────

const EMPTY_LAYOUT: EvaluatedCaptionLayout = {
  lines: [],
  totalLineCount: 0,
  layoutMode: "straight",
  wordBehavior: "plain",
  perWordStaggerMs: 0,
  animationDuration: 0.3,
};

// ─── Line Break Computation ────────────────────────────────────────────────

function computeBreakLineBreaks(words: WordData[], _wb: WordBehavior): number[] {
  if (words.length <= 1) return [];

  const powerIdx = words.findIndex((w) => w.is_power || w.is_keyword);
  if (powerIdx < 0) return [];

  const beforeCount = powerIdx;
  const afterCount = words.length - powerIdx - 1;

  if (beforeCount === 0 && afterCount === 0) return [];

  const breaks: number[] = [];
  if (beforeCount > 0) breaks.push(powerIdx);
  if (afterCount > 0) breaks.push(powerIdx + 1);

  return breaks;
}

function computeLineBreaks(
  words: WordData[],
  details: Record<string, unknown>,
): number[] {
  const manualBreaks = (details.lineBreaks as number[]) || [];
  const wb = details.wordBehavior as WordBehavior | undefined;

  if (wb?.layoutMode === "break" && manualBreaks.length === 0) {
    return computeBreakLineBreaks(words, wb);
  }

  return manualBreaks;
}

// ─── Word Row Splitting ────────────────────────────────────────────────────

function splitIntoRows(
  words: WordData[],
  lineBreaks: number[],
): { words: WordData[]; startIndex: number }[] {
  if (!lineBreaks || lineBreaks.length === 0) {
    return [{ words, startIndex: 0 }];
  }

  const rows: { words: WordData[]; startIndex: number }[] = [];
  let lastIdx = 0;

  for (const breakAfter of lineBreaks) {
    rows.push({
      words: words.slice(lastIdx, breakAfter),
      startIndex: lastIdx,
    });
    lastIdx = breakAfter;
  }

  rows.push({ words: words.slice(lastIdx), startIndex: lastIdx });
  return rows.filter((r) => r.words.length > 0);
}

export interface ResolvedLineAlign {
  align: "left" | "center" | "right" | "justify";
  alignSource: "global" | "per-word";
  alignWord: number | undefined;
}

/**
 * Resolve the effective horizontal alignment for a row of words.
 *
 * Per-word overrides stored in `details.wordTextAligns` (keyed by absolute word
 * index) take precedence over the global `details.textAlign`. The lowest word
 * index wins when multiple words in the same row carry overrides.
 */
export function resolveLineAlignment(
  details: Record<string, unknown>,
  wordIndices: readonly number[],
): ResolvedLineAlign {
  const wordTextAligns = (details.wordTextAligns as
    | Record<number, string>
    | undefined) ?? {};
  for (const idx of wordIndices) {
    const override = wordTextAligns[idx];
    if (
      override === "left" ||
      override === "center" ||
      override === "right" ||
      override === "justify"
    ) {
      return { align: override, alignSource: "per-word", alignWord: idx };
    }
  }
  const global = (details.textAlign as string) ?? "center";
  const align =
    global === "left" ||
    global === "center" ||
    global === "right" ||
    global === "justify"
      ? global
      : "center";
  return { align, alignSource: "global", alignWord: undefined };
}

/** Map a semantic alignment to the CSS flex `justifyContent` value. */
export function justifyContentForAlign(
  align: "left" | "center" | "right" | "justify",
): string {
  switch (align) {
    case "center":
      return "center";
    case "right":
      return "flex-end";
    case "justify":
      return "space-between";
    default:
      return "flex-start";
  }
}

// ─── Main Evaluation ───────────────────────────────────────────────────────

/**
 * Evaluate caption layout for a clip.
 *
 * Returns semantic-only data: line breaks, word order, alignment.
 * No pixels, no font metrics.
 */
export function evaluateCaptionLayout(
  clip: EvaluableClip,
  timeMs: number,
  _canvasWidth: number,
  _canvasHeight: number,
): EvaluatedCaptionLayout | null {
  if (clip.type !== "caption") return null;

  const words = clip.details.words as WordData[] | undefined;
  if (!words || words.length === 0) return EMPTY_LAYOUT;

  const details = clip.details;
  const wordBehavior = details.wordBehavior as WordBehavior | undefined;
  const layoutMode = wordBehavior?.layoutMode ?? "straight";
  const perWordStaggerMs = (details.perWordStaggerMs as number) ?? 0;
  const animationDuration = ((details.animationDuration as number) ?? 200) / 1000;

  // Compute line breaks
  const lineBreaks = computeLineBreaks(words, details);

  // Split into rows
  const rows = splitIntoRows(words, lineBreaks);

  // Build EvaluatedLine[] with semantic word data
  const lines: EvaluatedLine[] = rows.map((row, lineIndex) => {
    const evaluatedWords: EvaluatedWord[] = row.words.map((wordData, positionInLine) => {
      const wordIndex = row.startIndex + positionInLine;
      const isActive = timeMs >= wordData.start && timeMs < wordData.end;
      const isAppeared = timeMs >= wordData.start;

      return {
        index: wordIndex,
        text: wordData.word,
        startMs: wordData.start,
        endMs: wordData.end,
        isActive,
        isAppeared,
        isKeyword: wordData.is_keyword ?? false,
        isPower: wordData.is_power ?? false,
        lineIndex,
        positionInLine,
        lineWordCount: row.words.length,
        color: "#ffffff",
        opacity: isActive ? 1 : (wordBehavior?.inactiveWordOpacity ?? 0.4),
        scale: 1,
        rotation: 0,
        translateX: 0,
        translateY: 0,
        textShadow: "none",
        stroke: "none",
        gradient: null,
        fontFamily: (details.fontFamily as string) || "Inter",
        fontWeight: (details.fontWeight as string | number) || "normal",
        fontStyle: (details.fontStyle as string) || "normal",
        fontSize: (details.fontSize as number) ?? 32,
      };
    });

    const resolvedAlign = resolveLineAlignment(
      details,
      row.words.map((_, positionInLine) => row.startIndex + positionInLine),
    );

    return {
      lineIndex,
      words: evaluatedWords,
      alignment: resolvedAlign.align,
      alignSource: resolvedAlign.alignSource,
      alignWord: resolvedAlign.alignWord,
    };
  });

  return {
    lines,
    totalLineCount: lines.length,
    layoutMode,
    wordBehavior: wordBehavior?.mode ?? "plain",
    perWordStaggerMs,
    animationDuration,
  };
}
