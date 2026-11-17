/**
 * history/historical-preview.ts
 *
 * The VCS Preview boundary. Stage 1 containment: historical preview must
 * never hydrate the live editor, reset undo history, or touch the live
 * playback clock / audio session. The isolated renderer is built in stage 2;
 * until then the action is gated off.
 *
 * Restore / Switch Branch / Rollback are deliberately NOT routed through
 * this module — they remain explicit, authoritative project transitions.
 */

/** Flipped only when the isolated historical renderer is wired in stage 3. */
export const HISTORICAL_PREVIEW_AVAILABLE = false;

export interface HistoricalPreviewDeps {
  /** Native VCS read — pure, must not mutate the active project. */
  previewVersion: (commitId: string) => Promise<Record<string, unknown> | null>;
  notify: (message: string) => void;
}

export type HistoricalPreviewResult =
  | { kind: "unavailable" }
  | { kind: "previewing"; project: Record<string, unknown> };

export async function requestHistoricalPreview(
  commitId: string,
  deps: HistoricalPreviewDeps,
): Promise<HistoricalPreviewResult> {
  if (!HISTORICAL_PREVIEW_AVAILABLE || !commitId) {
    deps.notify("Historical preview is not available yet.");
    return { kind: "unavailable" };
  }
  // Stage 3 replaces this with beginHistoricalPreview(). Even then the native
  // read stays authoritative and the live editor is never a render target.
  const project = await deps.previewVersion(commitId);
  if (!project) {
    deps.notify("Historical version could not be loaded.");
    return { kind: "unavailable" };
  }
  return { kind: "previewing", project };
}
