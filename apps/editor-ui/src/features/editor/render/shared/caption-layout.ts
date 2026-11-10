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
