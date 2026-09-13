/**
 * curve-engine.ts
 * ─────────────────────────────────────────────────────────────
 * Centralized Curve Application Engine
 * 
 * Responsibilities:
 * - Normalize inputs to [0,1]
 * - Apply curve transforms
 * - Manage LUT caching
 * - Provide CPU/GPU fallback paths
 * 
 * NOTE: Does NOT contain interpolation logic
 * (delegated to monotone-cubic.ts)
 */

import type { Point } from './monotone-cubic';
import {
  applyCurve,
  validatePoints,
  createThreePointKernel,
  insertKernel,
  prepareCircularCurve
} from './monotone-cubic';
import {
  generateLUTFromUI,
  createIdentityLUT,
  validateLUT,
  lutToWebGLBuffer,
  createCurveTextureData,
  generateAllCurveLUTs,
  addPickerToCurve,
  DEFAULT_LUT_CONFIG,
  type LUTConfig
} from './curve-lut';

/**
 * Luminance coefficients (Rec.709)
 */
export const LUMA_COEFF = {
  r: 0.2126,
  g: 0.7152,
  b: 0.0722
};

/**
 * Curve application mode
 */
export type CurveMode = 'cpu' | 'gpu';

/**
 * Curve state for tracking changes
 */
export interface CurveState {
  points: { x: number; y: number }[];
  enabled: boolean;
  lut: Float32Array | null;
  dirty: boolean;
}

/**
 * All curve types
 */
export interface AllCurveStates {
  hueVsSat: CurveState;
  hueVsHue: CurveState;
  hueVsLuma: CurveState;
  lumaVsSat: CurveState;
  satVsSat: CurveState;
}

/**
 * Initialize curve state
 */
export function createCurveState(
  points: { x: number; y: number }[] = []
): CurveState {
  return {
    points: validatePoints(
      points.map(p => ({
        x: p.x / 255,
        y: p.y / 255
      }))
    ),
    enabled: true,
    lut: null,
    dirty: true
  };
}

/**
 * Get luma from RGB color
 */
export function getLuma(r: number, g: number, b: number): number {
  return r * LUMA_COEFF.r + g * LUMA_COEFF.g + b * LUMA_COEFF.b;
}

/**
 * Get luma from RGB vector
 */
export function getLumaFromRGB(rgb: { r: number; g: number; b: number }): number {
  return getLuma(rgb.r, rgb.g, rgb.b);
}

/**
 * Apply luma vs saturation curve (chroma-vector method)
 * 
 * This is the core GPU-friendly approach:
 * RGB_out = Y + f(Y) * (RGB - Y)
 * 
 * @param rgb - Input RGB [0,1]
 * @param lut - Generated LUT (512 samples)
 * @returns Transformed RGB [0,1]
 */
export function applyLumaVsSat(
  rgb: { r: number; g: number; b: number },
  lut: Float32Array
): { r: number; g: number; b: number } {
  // Calculate luma
  const Y = getLumaFromRGB(rgb);
  
  // Sample LUT at luma position
  const lutIndex = Math.floor(Y * (lut.length - 1));
  const gain = lut[Math.min(lutIndex, lut.length - 1)];
  
  // Apply chroma scaling
  const chroma = {
    r: rgb.r - Y,
    g: rgb.g - Y,
    b: rgb.b - Y
  };
  
  return {
    r: Math.max(0, Math.min(1, Y + gain * chroma.r)),
    g: Math.max(0, Math.min(1, Y + gain * chroma.g)),
    b: Math.max(0, Math.min(1, Y + gain * chroma.b))
  };
}

/**
 * Apply saturation vs saturation curve (same method)
 */
export function applySatVsSat(
  rgb: { r: number; g: number; b: number },
  lut: Float32Array
): { r: number; g: number; b: number } {
  // Calculate current saturation (chroma magnitude)
  const Y = getLumaFromRGB(rgb);
  const chromaMag = Math.sqrt(
    Math.pow(rgb.r - Y, 2) +
    Math.pow(rgb.g - Y, 2) +
    Math.pow(rgb.b - Y, 2)
  );
  
  // Sample LUT
  const satNormalized = Math.min(1, chromaMag);
  const lutIndex = Math.floor(satNormalized * (lut.length - 1));
  const gain = lut[Math.min(lutIndex, lut.length - 1)];
  
  return {
    r: Math.max(0, Math.min(1, Y + gain * (rgb.r - Y))),
    g: Math.max(0, Math.min(1, Y + gain * (rgb.g - Y))),
    b: Math.max(0, Math.min(1, Y + gain * (rgb.b - Y)))
  };
}

/**
 * Apply hue vs saturation curve
 * Requires HSL conversion (more expensive)
 */
export function applyHueVsSat(
  rgb: { r: number; g: number; b: number },
  lut: Float32Array
): { r: number; g: number; b: number } {
  // Convert to HSL
  const hsl = rgbToHsl(rgb);
  
  if (hsl.s === 0) {
    return rgb; // No hue, no change
  }
  
  // Sample LUT at hue position
  const lutIndex = Math.floor(hsl.h * (lut.length - 1));
  const gain = lut[Math.min(lutIndex, lut.length - 1)];
  
  // Apply saturation multiplier
  hsl.s = Math.max(0, Math.min(1, hsl.s * gain));
  
  // Convert back to RGB
  return hslToRgb(hsl);
}

/**
 * Apply hue vs hue curve (hue shift)
 */
export function applyHueVsHue(
  rgb: { r: number; g: number; b: number },
  lut: Float32Array
): { r: number; g: number; b: number } {
  const hsl = rgbToHsl(rgb);
  
  // Sample LUT at hue
  const lutIndex = Math.floor(hsl.h * (lut.length - 1));
  const hueOffset = lut[Math.min(lutIndex, lut.length - 1)] - 0.5;
  
  // Apply hue shift
  hsl.h = ((hsl.h + hueOffset * 0.5) % 1 + 1) % 1;
  
  return hslToRgb(hsl);
}

/**
 * Apply hue vs luma curve (lift/gamma adjustment)
 */
export function applyHueVsLuma(
  rgb: { r: number; g: number; b: number },
  lut: Float32Array
): { r: number; g: number; b: number } {
  const hsl = rgbToHsl(rgb);
  
  // Sample LUT at hue
  const lutIndex = Math.floor(hsl.h * (lut.length - 1));
  const lumaOffset = (lut[Math.min(lutIndex, lut.length - 1)] - 0.5) * 0.2;
  
  // Apply luma shift
  hsl.l = Math.max(0, Math.min(1, hsl.l + lumaOffset));
  
  return hslToRgb(hsl);
}

/**
 * Apply all curves to a color
 */
export function applyAllCurves(
  rgb: { r: number; g: number; b: number },
  states: AllCurveStates
): { r: number; g: number; b: number } {
  let result = rgb;
  
  // Apply in order: hue-based first, then luma-based
  if (states.hueVsSat.enabled && states.hueVsSat.lut) {
    result = applyHueVsSat(result, states.hueVsSat.lut);
  }
  
  if (states.hueVsHue.enabled && states.hueVsHue.lut) {
    result = applyHueVsHue(result, states.hueVsHue.lut);
  }
  
  if (states.hueVsLuma.enabled && states.hueVsLuma.lut) {
    result = applyHueVsLuma(result, states.hueVsLuma.lut);
  }
  
  if (states.lumaVsSat.enabled && states.lumaVsSat.lut) {
    result = applyLumaVsSat(result, states.lumaVsSat.lut);
  }
  
  if (states.satVsSat.enabled && states.satVsSat.lut) {
    result = applySatVsSat(result, states.satVsSat.lut);
  }
  
  return result;
}

// ============================================================================
// HSL Conversion Utilities
// ============================================================================

interface HSL {
  h: number; // 0-1
  s: number; // 0-1
  l: number; // 0-1
}

function rgbToHsl(rgb: { r: number; g: number; b: number }): HSL {
  const r = rgb.r;
  const g = rgb.g;
  const b = rgb.b;
  
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  
  if (max === min) {
    return { h: 0, s: 0, l };
  }
  
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  
  let h = 0;
  if (max === r) {
    h = (g - b) / d + (g < b ? 6 : 0);
  } else if (max === g) {
    h = (b - r) / d + 2;
  } else {
    h = (r - g) / d + 4;
  }
  h /= 6;
  
  return { h, s, l };
}

function hueToRgb(p: number, q: number, t: number): number {
  if (t < 0) t += 1;
  if (t > 1) t -= 1;
  if (t < 1/6) return p + (q - p) * 6 * t;
  if (t < 1/2) return q;
  if (t < 2/3) return p + (q - p) * (2/3 - t) * 6;
  return p;
}

function hslToRgb(hsl: HSL): { r: number; g: number; b: number } {
  if (hsl.s === 0) {
    return { r: hsl.l, g: hsl.l, b: hsl.l };
  }
  
  const q = hsl.l < 0.5
    ? hsl.l * (1 + hsl.s)
    : hsl.l + hsl.s - hsl.l * hsl.s;
  const p = 2 * hsl.l - q;
  
  return {
    r: hueToRgb(p, q, hsl.h + 1/3),
    g: hueToRgb(p, q, hsl.h),
    b: hueToRgb(p, q, hsl.h - 1/3)
  };
}

// ============================================================================
// GPU Texture Helpers
// ============================================================================

/**
 * Create WebGL texture data from curve state
 */
export function createCurveTexture(
  state: CurveState,
  config: Partial<LUTConfig> = {}
): Float32Array {
  if (!state.enabled || state.points.length === 0) {
    return createIdentityLUT(config.size ?? DEFAULT_LUT_CONFIG.size);
  }
  
  // Generate LUT
  const lut = generateLUTFromUI(
    state.points.map(p => ({ x: p.x * 255, y: p.y * 255 })),
    config
  );
  
  return validateLUT(lut);
}

/**
 * Mark curve as dirty (needs LUT rebuild)
 */
export function markDirty(state: CurveState): CurveState {
  return { ...state, dirty: true };
}

/**
 * Update LUT from points
 */
export function updateLUT(
  state: CurveState,
  config: Partial<LUTConfig> = {}
): CurveState {
  if (!state.dirty) {
    return state;
  }
  
  const lut = createCurveTexture(state, config);
  
  return {
    ...state,
    lut,
    dirty: false
  };
}

// ============================================================================
// Picker Integration
// ============================================================================

/**
 * Apply three-point picker to curve
 */
export function applyPicker(
  existing: { x: number; y: number }[],
  centerY: number,
  centerValue: number = 128
): { x: number; y: number }[] {
  return addPickerToCurve(existing, centerY, 0.125, centerValue / 255);
}

/**
 * Validate curve points
 */
export function validateCurvePoints(
  points: { x: number; y: number }[]
): { x: number; y: number }[] {
  return points
    .map(p => ({
      x: Math.max(0, Math.min(255, p.x)),
      y: Math.max(0, Math.min(255, p.y))
    }))
    .filter((p, i, arr) => 
      i === 0 || Math.abs(p.x - arr[i-1].x) > 2
    )
    .sort((a, b) => a.x - b.x);
}