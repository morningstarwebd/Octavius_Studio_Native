/**
 * render/shared/presentation-cache.ts — Cache for expensive presentation objects
 *
 * Caches typography, effects, masks, shaders, gradients, patterns, fonts.
 * Prevents recreating these every frame.
 */

import type { EvaluatedTypography, EvaluatedEffects } from "./preview-evaluation";

// ─── Types ──────────────────────────────────────────────────────────────────

export interface CachedMask {
  readonly clipPath: string;
  readonly svgMask: string | null;
}

export interface PresentationCache {
  readonly typography: Map<string, EvaluatedTypography>;
  readonly effects: Map<string, EvaluatedEffects>;
  readonly masks: Map<string, CachedMask>;
}

// ─── Factory ────────────────────────────────────────────────────────────────

export function createPresentationCache(): PresentationCache {
  return {
    typography: new Map(),
    effects: new Map(),
    masks: new Map(),
  };
}

// ─── Typography Cache ───────────────────────────────────────────────────────

export function getTypography(
  cache: PresentationCache,
  clipId: string,
  details: Record<string, unknown>,
  evaluate: (details: Record<string, unknown>) => EvaluatedTypography
): EvaluatedTypography {
  const cached = cache.typography.get(clipId);
  if (cached) return cached;

  const typography = evaluate(details);
  cache.typography.set(clipId, typography);
  return typography;
}

// ─── Effects Cache ──────────────────────────────────────────────────────────

export function getEffects(
  cache: PresentationCache,
  clipId: string,
  effects: EvaluatedEffects
): EvaluatedEffects {
  const cached = cache.effects.get(clipId);
  if (cached) return cached;

  cache.effects.set(clipId, effects);
  return effects;
}

// ─── Mask Cache ─────────────────────────────────────────────────────────────

export function getMask(
  cache: PresentationCache,
  clipId: string,
  mask: CachedMask
): CachedMask {
  const cached = cache.masks.get(clipId);
  if (cached) return cached;

  cache.masks.set(clipId, mask);
  return mask;
}
