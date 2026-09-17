/**
 * grading/extract.ts
 * ─────────────────────────────────────────────────────────────
 * Canonical math for the Extract effect.
 *
 * Extract is a luminance-threshold masking effect:
 *   1. Compute luminance L from input pixel (Rec.601)
 *   2. Generate a visibility mask from Black/White input thresholds
 *   3. Apply softness for smooth edge transitions
 *   4. Optionally invert the mask
 *
 * Softness formula (smoothstep-based):
 *   alpha = smoothstep(B - S, B + S, L) * (1 - smoothstep(W - S, W + S, L))
 *
 * where:
 *   B = Black Input Level (0..1)
 *   W = White Input Level (0..1)
 *   S = Softness half-width (0..0.5)
 *   L = pixel luminance (0..1)
 *
 * Final output:
 *   Output = Original * alpha
 */

import { clampRGB } from "./color-utils";

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

export interface ExtractParams {
  /** Black Input Level — 0..255, pixels darker than this are removed */
  blackInput: number;
  /** White Input Level — 0..255, pixels brighter than this are removed */
  whiteInput: number;
  /** Softness — 0..100, controls edge smoothness near thresholds */
  softness: number;
  /** Invert — reverses the extraction mask */
  invert: boolean;
}

export interface RGBColor {
  r: number;
  g: number;
  b: number;
}

// ---------------------------------------------------------------------------
// Defaults
// ---------------------------------------------------------------------------

export const EXTRACT_DEFAULTS: ExtractParams = {
  blackInput: 0,
  whiteInput: 255,
  softness: 0,
  invert: false,
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/**
 * GLSL-style smoothstep: smooth Hermite interpolation between 0 and 1.
 * smoothstep(edge0, edge1, x) = t*t*(3 - 2*t) where t = clamp((x - edge0)/(edge1 - edge0), 0, 1)
 */
function smoothstep(edge0: number, edge1: number, x: number): number {
  if (edge0 === edge1) return x >= edge0 ? 1 : 0;
  const t = Math.max(0, Math.min(1, (x - edge0) / (edge1 - edge0)));
  return t * t * (3 - 2 * t);
}

// ---------------------------------------------------------------------------
// CPU Implementation
// ---------------------------------------------------------------------------

/**
 * Apply the Extract effect to a single pixel.
 *
 * @param r  Red channel (0..1)
 * @param g  Green channel (0..1)
 * @param b  Blue channel (0..1)
 * @param params  Extract parameters
 * @returns  Transformed RGB (0..1), clamped
 */
export function applyExtractEffect(
  r: number,
  g: number,
  b: number,
  params: ExtractParams
): RGBColor {
  // Normalize thresholds to 0..1
  const B = Math.max(0, Math.min(1, params.blackInput / 255));
  const W = Math.max(0, Math.min(1, params.whiteInput / 255));

  // Softness half-width (0..0.5 range for useful values)
  const S = Math.max(0, Math.min(0.5, params.softness / 200));

  // Luminance (Rec.601 — matches Premiere Pro)
  const L = 0.299 * r + 0.587 * g + 0.114 * b;

  // Compute alpha mask
  let alpha: number;

  if (S > 0.0001) {
    const lowMask = smoothstep(B - S, B + S, L);
    const highMask = 1 - smoothstep(W - S, W + S, L);
    alpha = lowMask * highMask;
  } else {
    alpha = (L >= B && L <= W) ? 1 : 0;
  }

  if (params.invert) {
    alpha = 1 - alpha;
  }

  // Output = grayscale × alpha
  const out = L * alpha;
  return clampRGB(out, out, out);
}

/**
 * Normalize Extract params from effect params (handles missing values).
 */
export function normalizeExtractParams(
  params: Record<string, any>
): ExtractParams {
  return {
    blackInput:
      params.blackInput !== undefined
        ? Number(params.blackInput)
        : EXTRACT_DEFAULTS.blackInput,
    whiteInput:
      params.whiteInput !== undefined
        ? Number(params.whiteInput)
        : EXTRACT_DEFAULTS.whiteInput,
    softness:
      params.softness !== undefined
        ? Number(params.softness)
        : EXTRACT_DEFAULTS.softness,
    invert:
      params.invert !== undefined
        ? Boolean(params.invert)
        : EXTRACT_DEFAULTS.invert,
  };
}

/**
 * Compute the alpha mask for a given luminance value.
 * Returns 0..1 alpha, useful for visualization and debugging.
 */
export function computeExtractAlpha(L: number, params: ExtractParams): number {
  const B = Math.max(0, Math.min(1, params.blackInput / 255));
  const W = Math.max(0, Math.min(1, params.whiteInput / 255));
  const S = Math.max(0, Math.min(0.5, params.softness / 200));

  let alpha: number;

  if (S > 0.0001) {
    const lowMask = smoothstep(B - S, B + S, L);
    const highMask = 1 - smoothstep(W - S, W + S, L);
    alpha = lowMask * highMask;
  } else {
    alpha = (L >= B && L <= W) ? 1 : 0;
  }

  if (params.invert) {
    alpha = 1 - alpha;
  }

  return alpha;
}

// ---------------------------------------------------------------------------
// Canvas2D Fallback
// ---------------------------------------------------------------------------

/**
 * Apply Extract effect to an image using Canvas2D pixel manipulation.
 * Used as fallback when WebGL is unavailable.
 */
export function applyExtractCanvasFallback(
  input: HTMLVideoElement | HTMLImageElement | HTMLCanvasElement,
  params: Record<string, any>,
  size: { width: number; height: number }
): HTMLCanvasElement | null {
  const canvas = document.createElement("canvas");
  canvas.width = size.width;
  canvas.height = size.height;
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;

  ctx.drawImage(input, 0, 0, size.width, size.height);
  const imageData = ctx.getImageData(0, 0, size.width, size.height);
  const data = imageData.data;

  const normalized = normalizeExtractParams(params);

  // Pre-compute normalized thresholds
  const B = Math.max(0, Math.min(1, normalized.blackInput / 255));
  const W = Math.max(0, Math.min(1, normalized.whiteInput / 255));
  const S = Math.max(0, Math.min(0.5, normalized.softness / 200));
  const doInvert = normalized.invert;
  const useSoft = S > 0.0001;

  for (let i = 0; i < data.length; i += 4) {
    const r = data[i] / 255;
    const g = data[i + 1] / 255;
    const b = data[i + 2] / 255;

    // Rec.601 luminance
    const L = 0.299 * r + 0.587 * g + 0.114 * b;

    // Compute alpha mask
    let alpha: number;

    if (useSoft) {
      const lowMask = smoothstep(B - S, B + S, L);
      const highMask = 1 - smoothstep(W - S, W + S, L);
      alpha = lowMask * highMask;
    } else {
      alpha = (L >= B && L <= W) ? 1 : 0;
    }

    if (doInvert) {
      alpha = 1 - alpha;
    }

    // Apply mask — grayscale output
    const out = Math.round(Math.max(0, Math.min(1, L * alpha)) * 255);
    data[i] = out;
    data[i + 1] = out;
    data[i + 2] = out;
  }

  ctx.putImageData(imageData, 0, 0);
  return canvas;
}

// ---------------------------------------------------------------------------
// GLSL Snippet
// ---------------------------------------------------------------------------

/**
 * GLSL fragment shader code for the Extract effect.
 * Expects uniforms:
 *   uniform float u_extractEnabled;
 *   uniform float u_extractBlack;    // Black Input Level (0..1)
 *   uniform float u_extractWhite;    // White Input Level (0..1)
 *   uniform float u_extractSoftness; // Softness half-width (0..0.5)
 *   uniform float u_extractInvert;   // 0.0 or 1.0
 */
export const EXTRACT_GLSL = `
// ─── Extract Effect ───
// Luminance-threshold masking with smoothstep softness
// alpha = smoothstep(B-S, B+S, L) * (1 - smoothstep(W-S, W+S, L))
float extractSmoothstep(float edge0, float edge1, float x) {
  if (edge0 >= edge1) return step(edge0, x);
  float t = clamp((x - edge0) / (edge1 - edge0), 0.0, 1.0);
  return t * t * (3.0 - 2.0 * t);
}

vec3 applyExtract(vec3 color) {
  // Rec.601 luminance
  float L = dot(color, vec3(0.299, 0.587, 0.114));

  // Compute alpha mask
  float alpha;
  if (u_extractSoftness > 0.0001) {
    float lowMask = extractSmoothstep(u_extractBlack - u_extractSoftness, u_extractBlack + u_extractSoftness, L);
    float highMask = 1.0 - extractSmoothstep(u_extractWhite - u_extractSoftness, u_extractWhite + u_extractSoftness, L);
    alpha = lowMask * highMask;
  } else {
    alpha = step(u_extractBlack, L) * (1.0 - step(u_extractWhite, L));
  }

  // Invert if needed
  if (u_extractInvert > 0.5) {
    alpha = 1.0 - alpha;
  }

  return color * alpha;
}
`;

/**
 * GLSL uniform declarations for the Extract effect.
 */
export const EXTRACT_UNIFORMS = `
uniform float u_extractEnabled;
uniform float u_extractBlack;
uniform float u_extractWhite;
uniform float u_extractSoftness;
uniform float u_extractInvert;
`;

/**
 * GLSL application code to insert into the main shader.
 * Applies the extraction if enabled.
 */
export const EXTRACT_APPLY_GLSL = `
  if (u_extractEnabled > 0.5) {
    color = applyExtract(color);
  }
`;

// ---------------------------------------------------------------------------
// WebGL Uniform Creator
// ---------------------------------------------------------------------------

/**
 * Create WebGL uniform values from Extract params.
 * Returns an object mapping uniform names to values.
 */
export function createExtractUniforms(
  params: Record<string, any>
): Record<string, number | number[]> {
  const normalized = normalizeExtractParams(params);

  // Normalize to 0..1 range
  const B = Math.max(0, Math.min(1, normalized.blackInput / 255));
  const W = Math.max(0, Math.min(1, normalized.whiteInput / 255));
  const S = Math.max(0, Math.min(0.5, normalized.softness / 200));

  return {
    u_extractEnabled: 1.0,
    u_extractBlack: B,
    u_extractWhite: W,
    u_extractSoftness: S,
    u_extractInvert: normalized.invert ? 1.0 : 0.0,
  };
}
