/**
 * grading/tint.ts
 * ─────────────────────────────────────────────────────────────
 * Canonical math for the Tint effect.
 *
 * The Tint effect is a luminance-driven two-color interpolation:
 *   1. Compute luminance L from input pixel (Rec.601)
 *   2. Interpolate between Map Black To and Map White To using L
 *   3. Blend result with original image using Amount To Tint
 *
 * Unified formula:
 *   F = (1 - A) * P + A * [(1 - L) * Bm + L * Wm]
 *
 * where:
 *   P  = original pixel (R, G, B)
 *   L  = luminance (0..1)
 *   Bm = Map Black To color
 *   Wm = Map White To color
 *   A  = Amount To Tint / 100
 */

import { computeLumaBT601, clampRGB } from "./color-utils";

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

export interface TintParams {
  /** Map Black To — hex color string, e.g. "#000000" */
  mapBlack: string;
  /** Map White To — hex color string, e.g. "#ffffff" */
  mapWhite: string;
  /** Amount To Tint — 0..100 */
  tintAmount: number;
}

export interface RGBColor {
  r: number;
  g: number;
  b: number;
}

// ---------------------------------------------------------------------------
// Defaults
// ---------------------------------------------------------------------------

export const TINT_DEFAULTS: TintParams = {
  mapBlack: "#000000",
  mapWhite: "#ffffff",
  tintAmount: 100,
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/**
 * Parse a hex color string to normalized RGB (0..1)
 */
export function hexToRGB(hex: string): RGBColor {
  const h = hex.replace("#", "");
  return {
    r: parseInt(h.slice(0, 2), 16) / 255,
    g: parseInt(h.slice(2, 4), 16) / 255,
    b: parseInt(h.slice(4, 6), 16) / 255,
  };
}

/**
 * Convert normalized RGB (0..1) to hex string
 */
export function rgbToHex(r: number, g: number, b: number): string {
  const toHex = (v: number) =>
    Math.round(Math.max(0, Math.min(1, v)) * 255)
      .toString(16)
      .padStart(2, "0");
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
}

// ---------------------------------------------------------------------------
// CPU Implementation
// ---------------------------------------------------------------------------

/**
 * Apply the Tint effect to a single pixel.
 *
 * @param r  Red channel (0..1)
 * @param g  Green channel (0..1)
 * @param b  Blue channel (0..1)
 * @param params  Tint parameters
 * @returns  Transformed RGB (0..1), clamped
 */
export function applyTintEffect(
  r: number,
  g: number,
  b: number,
  params: TintParams
): RGBColor {
  const black = hexToRGB(params.mapBlack);
  const white = hexToRGB(params.mapWhite);
  const A = Math.max(0, Math.min(1, params.tintAmount / 100));

  // Step 1: Luminance (Rec.601 — matches Premiere Pro)
  const L = computeLumaBT601(r, g, b);

  // Step 2: Two-color interpolation
  // T = (1 - L) * Bm + L * Wm
  const T = {
    r: (1 - L) * black.r + L * white.r,
    g: (1 - L) * black.g + L * white.g,
    b: (1 - L) * black.b + L * white.b,
  };

  // Step 3: Blend with original
  // F = (1 - A) * P + A * T
  return clampRGB(
    (1 - A) * r + A * T.r,
    (1 - A) * g + A * T.g,
    (1 - A) * b + A * T.b
  );
}

/**
 * Normalize Tint params from effect params (handles missing values)
 */
export function normalizeTintParams(
  params: Record<string, any>
): TintParams {
  return {
    mapBlack: params.mapBlack ?? TINT_DEFAULTS.mapBlack,
    mapWhite: params.mapWhite ?? TINT_DEFAULTS.mapWhite,
    tintAmount:
      params.tintAmount !== undefined
        ? Number(params.tintAmount)
        : TINT_DEFAULTS.tintAmount,
  };
}

// ---------------------------------------------------------------------------
// Canvas2D Fallback
// ---------------------------------------------------------------------------

/**
 * Apply Tint effect to an image using Canvas2D pixel manipulation.
 * Used as fallback when WebGL is unavailable.
 */
export function applyTintCanvasFallback(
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

  const normalized = normalizeTintParams(params);
  const black = hexToRGB(normalized.mapBlack);
  const white = hexToRGB(normalized.mapWhite);
  const A = Math.max(0, Math.min(1, normalized.tintAmount / 100));

  // Pre-compute the blend factor per channel for the tinted result
  // T = (1-L)*Bm + L*Wm  →  F = (1-A)*P + A*T

  for (let i = 0; i < data.length; i += 4) {
    const r = data[i] / 255;
    const g = data[i + 1] / 255;
    const b = data[i + 2] / 255;

    // Rec.601 luminance
    const L = 0.299 * r + 0.587 * g + 0.114 * b;

    // Two-color interpolation
    const tR = (1 - L) * black.r + L * white.r;
    const tG = (1 - L) * black.g + L * white.g;
    const tB = (1 - L) * black.b + L * white.b;

    // Blend with original
    data[i] = Math.round(Math.max(0, Math.min(1, (1 - A) * r + A * tR)) * 255);
    data[i + 1] = Math.round(Math.max(0, Math.min(1, (1 - A) * g + A * tG)) * 255);
    data[i + 2] = Math.round(Math.max(0, Math.min(1, (1 - A) * b + A * tB)) * 255);
  }

  ctx.putImageData(imageData, 0, 0);
  return canvas;
}

// ---------------------------------------------------------------------------
// GLSL Snippet
// ---------------------------------------------------------------------------

/**
 * GLSL fragment shader code for the Tint effect.
 * Expects uniforms:
 *   uniform float u_tintEnabled;
 *   uniform vec3  u_tintBlack;     // Map Black To (0..1 per channel)
 *   uniform vec3  u_tintWhite;     // Map White To (0..1 per channel)
 *   uniform float u_tintAmount;    // Amount (0..1)
 */
export const TINT_GLSL = `
// ─── Tint Effect ───
// Luminance-driven two-color interpolation
// F = (1 - A) * P + A * [(1 - L) * Bm + L * Wm]
vec3 applyTint(vec3 color) {
  // Rec.601 luminance
  float L = dot(color, vec3(0.299, 0.587, 0.114));

  // Two-color interpolation
  vec3 tinted = mix(u_tintBlack, u_tintWhite, L);

  // Blend with original using amount
  return mix(color, tinted, u_tintAmount);
}
`;

/**
 * GLSL uniform declarations for the Tint effect.
 */
export const TINT_UNIFORMS = `
uniform float u_tintEnabled;
uniform vec3  u_tintBlack;
uniform vec3  u_tintWhite;
uniform float u_tintAmount;
`;

/**
 * GLSL application code to insert into the main shader.
 * Applies the tint if enabled.
 */
export const TINT_APPLY_GLSL = `
  if (u_tintEnabled > 0.5) {
    color = applyTint(color);
  }
`;

// ---------------------------------------------------------------------------
// WebGL Uniform Creator
// ---------------------------------------------------------------------------

/**
 * Create WebGL uniform values from Tint params.
 * Returns an object mapping uniform names to values.
 */
export function createTintUniforms(
  params: Record<string, any>
): Record<string, number | number[]> {
  const normalized = normalizeTintParams(params);
  const black = hexToRGB(normalized.mapBlack);
  const white = hexToRGB(normalized.mapWhite);
  const A = Math.max(0, Math.min(1, normalized.tintAmount / 100));

  return {
    u_tintEnabled: 1.0,
    u_tintBlack: [black.r, black.g, black.b],
    u_tintWhite: [white.r, white.g, white.b],
    u_tintAmount: A,
  };
}
