/**
 * caption-word-animations.ts — re-export shim (Phase 2).
 *
 * The single source of truth for caption animation math moved to
 * render/shared/caption-word-evaluator.ts so PREVIEW and EXPORT share ONE
 * headless implementation. This file keeps the previous import surface
 * intact for existing consumers (caption-word.tsx, caption-word-renderer.tsx).
 */

import {
  clampInterpolate,
  createAnimationFunctions,
  createInterpolationHelpers,
  evaluateWordAnimationAtFrame,
  ANIMATION_CONFIGS,
  ANIMATION_FUNCTIONS,
  SETTLED_STATE,
  type WordAnimationState,
  type ResolvedWordAnimation,
} from "../../render/shared/caption-word-evaluator";

export {
  clampInterpolate,
  createAnimationFunctions,
  createInterpolationHelpers,
  evaluateWordAnimationAtFrame,
  ANIMATION_CONFIGS,
  ANIMATION_FUNCTIONS,
  SETTLED_STATE,
  type WordAnimationState,
  type ResolvedWordAnimation,
};
