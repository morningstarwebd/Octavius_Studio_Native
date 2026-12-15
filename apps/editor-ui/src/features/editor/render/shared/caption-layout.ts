/**
 * Caption alignment helpers — shared by the subtitle preview DOM renderer.
 *
 * Only the alignment primitives remain: the semantic layout evaluator moved
 * to the native Rust pipeline. Preview DOM renders words using the CSS layout
 * engine.
 */

// ─── Types (mirroring caption-word-renderer.tsx) ─────────────────────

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

export interface CaptionLayoutRow<T> {
  words: T[];
  startIndex: number;
}

/**
 * TXT-043: break words into rendered rows at the caption BOX width
 * (not the host panel width). Authored `lineBreaks` are mandatory
 * segment boundaries; within a segment, greedy wrap at maxWidthPx
 * using the injected measurer. A single word wider than the box
 * stays intact on its own row (overflow is handled by fit-scaling,
 * never by mid-word splitting). Shared by dock now and the browser
 * compositor later (TXT-041 R9) so layout decisions cannot diverge.
 */
export function breakWordsIntoRows<T extends { word: string }>(
  words: readonly T[],
  lineBreaks: readonly number[],
  maxWidthPx: number,
  measure: (text: string, word?: T) => number,
): CaptionLayoutRow<T>[] {
  if (words.length === 0) return [];
  const segments: { words: T[]; startIndex: number }[] = [];
  let lastIdx = 0;
  for (const b of lineBreaks) {
    if (b > lastIdx && b <= words.length) {
      segments.push({ words: words.slice(lastIdx, b), startIndex: lastIdx });
      lastIdx = b;
    }
  }
  if (lastIdx < words.length) {
    segments.push({ words: words.slice(lastIdx), startIndex: lastIdx });
  }
  const spaceW = measure(" ");
  const rows: CaptionLayoutRow<T>[] = [];
  for (const seg of segments) {
    let cur: T[] = [];
    let curStart = seg.startIndex;
    let curW = 0;
    seg.words.forEach((w, i) => {
      const ww = measure(w.word, w);
      if (cur.length === 0) {
        cur = [w];
        curStart = seg.startIndex + i;
        curW = ww;
      } else if (curW + spaceW + ww <= maxWidthPx) {
        cur.push(w);
        curW += spaceW + ww;
      } else {
        rows.push({ words: cur, startIndex: curStart });
        cur = [w];
        curStart = seg.startIndex + i;
        curW = ww;
      }
    });
    if (cur.length > 0) rows.push({ words: cur, startIndex: curStart });
  }
  return rows.filter((r) => r.words.length > 0);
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
