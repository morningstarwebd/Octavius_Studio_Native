/**
 * render/shared/clip-box.ts — Canonical clip box resolution
 *
 * Single source of truth for deriving a clip's layout box from the frozen
 * v2 contract. Per TRANSFORM_CONTRACT.md §2: the stored transform carries
 * NO size — the box comes from details (text/caption) or the canvas (media).
 */

import type { EvaluableClip } from "./evaluation-input";

export interface ClipBox {
  readonly width: number;
  readonly height: number;
}

/**
 * Resolve the canonical clip box for any consumer (preview evaluator,
 * SceneIR compiler). Text/caption clips use their details box with a
 * fontSize-derived height fallback; every other clip type fills the canvas.
 */
export function resolveClipBox(
  clip: Pick<EvaluableClip, "type" | "details">,
  canvasWidth: number,
  canvasHeight: number,
): ClipBox {
  const isTextType = clip.type === "text" || clip.type === "caption";
  const width = isTextType
    ? Number(clip.details.width) || canvasWidth
    : canvasWidth;
  const height = isTextType
    ? Number(clip.details.height) || Number(clip.details.fontSize) || canvasHeight
    : canvasHeight;
  return { width, height };
}
