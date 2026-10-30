/**
 * render/shared/preview-evaluation-clip-at-time.ts — per-clip evaluation entry.
 *
 * The single source of truth for Preview and Export: Preview calls this via
 * calculateContainerStyles/calculateTextStyles, Export via the scene walker.
 * Split from `preview-evaluation.ts` (plan §437) so the scene walker, the clip
 * adapter and the style helpers do not import each other cyclically.
 */

import type { ExportClip, ExportSnapshot } from "../export/types";
import { evaluateEffects, evaluateTransform } from "./preview-evaluation-transform";
import { evaluateTypography } from "./preview-evaluation-typography";
import type { PreviewEvaluation } from "./preview-evaluation-types";

/**
 * Evaluate a clip at a given time, producing the same result as Preview.
 */
export function evaluateClipAtTime(
  clip: ExportClip,
  timeMs: number,
  snapshot: ExportSnapshot
): PreviewEvaluation {
  const canvasWidth = snapshot.width;
  const canvasHeight = snapshot.height;

  // Evaluate transform
  const transform = evaluateTransform(clip, canvasWidth, canvasHeight, timeMs, snapshot);

  // Evaluate effects
  const { effects, filter, opacity, clipPath } = evaluateEffects(clip, timeMs, snapshot);

  // Evaluate typography (only for text/caption types)
  const isTextType = clip.type === "text" || clip.type === "caption";
  const typography = isTextType ? evaluateTypography(clip.details) : null;

  return {
    transform,
    typography,
    effects,
    opacity,
    filter,
    clipPath,
  };
}
