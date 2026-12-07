/**
 * Pure edit planning for the caption "Words" panel.
 *
 * Extracted from the component so the identity-preservation behaviour is
 * executable in the node test runner (the UI has no component harness and the
 * programme forbids adding a new automation framework).
 */

export interface CaptionLike {
  id: string;
  details: Record<string, unknown>;
}

export type CaptionWordsPerLineMode = "punctuationOrPause" | "time" | "singleWord";

export type CaptionWordsEditPlan =
  | {
      kind: "in-place";
      /** One entry per caption, in the original order: same id, only the edited key. */
      patches: Array<{ id: string; details: Record<string, unknown> }>;
    }
  | { kind: "restructure"; type: "linesPerCaption"; linesPerCaption: number }
  | { kind: "restructure"; type: "wordsPerLine"; wordsPerLine: CaptionWordsPerLineMode }
  | { kind: "noop" };

/**
 * Decide how a Words-panel edit is applied.
 *
 * `showObject` is a plain per-caption detail edit and must stay in place.
 * Regrouping changes the caption count, so it is returned as a restructure
 * intent for the caller (which still needs semantic split/merge commands).
 */
export function planCaptionWordsEdit(
  type: string,
  value: unknown,
  captions: readonly CaptionLike[],
): CaptionWordsEditPlan {
  if (type === "showObject") {
    return {
      kind: "in-place",
      patches: captions.map((caption) => ({
        id: caption.id,
        details: { showObject: value },
      })),
    };
  }
  if (type === "linesPerCaption") {
    return { kind: "restructure", type, linesPerCaption: Number(value) };
  }
  if (type === "wordsPerLine") {
    return { kind: "restructure", type, wordsPerLine: String(value) as CaptionWordsPerLineMode };
  }
  return { kind: "noop" };
}
