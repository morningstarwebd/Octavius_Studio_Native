// Part 2 of the split module (mechanical; logic unchanged).
import type { LumetriColorParams } from "./model";
import { clampLumetriValue } from "./model";


/**
 * Clamp all numeric values in the params to their valid ranges.
 */
export function clampLumetriParams(params: LumetriColorParams): LumetriColorParams {
  const result = JSON.parse(JSON.stringify(params));
  
  // Mask
  result.mask.feather = clampLumetriValue(result.mask.feather, 0, 100);
  result.mask.opacity = clampLumetriValue(result.mask.opacity, 0, 100);
  result.mask.expansion = clampLumetriValue(result.mask.expansion, -50, 50);
  
  // Basic Correction
  result.basicCorrection.whiteBalance.temperature = clampLumetriValue(result.basicCorrection.whiteBalance.temperature, -100, 100);
  result.basicCorrection.whiteBalance.tint = clampLumetriValue(result.basicCorrection.whiteBalance.tint, -100, 100);
  result.basicCorrection.whiteBalance.saturation = clampLumetriValue(result.basicCorrection.whiteBalance.saturation, 0, 200);
  result.basicCorrection.light.exposure = clampLumetriValue(result.basicCorrection.light.exposure, -5, 5);
  result.basicCorrection.light.contrast = clampLumetriValue(result.basicCorrection.light.contrast, -100, 100);
  result.basicCorrection.light.highlights = clampLumetriValue(result.basicCorrection.light.highlights, -100, 100);
  result.basicCorrection.light.shadows = clampLumetriValue(result.basicCorrection.light.shadows, -100, 100);
  result.basicCorrection.light.whites = clampLumetriValue(result.basicCorrection.light.whites, -100, 100);
  result.basicCorrection.light.blacks = clampLumetriValue(result.basicCorrection.light.blacks, -100, 100);
  
  // Creative
  result.creative.intensity = clampLumetriValue(result.creative.intensity, 0, 100);
  result.creative.adjustments.fadedFilm = clampLumetriValue(result.creative.adjustments.fadedFilm, 0, 100);
  result.creative.adjustments.sharpen = clampLumetriValue(result.creative.adjustments.sharpen, 0, 100);
  result.creative.adjustments.vibrance = clampLumetriValue(result.creative.adjustments.vibrance, -100, 100);
  result.creative.adjustments.saturation = clampLumetriValue(result.creative.adjustments.saturation, -100, 100);
  result.creative.shadowTint = {
    r: clampLumetriValue(result.creative.shadowTint.r, -100, 100),
    g: clampLumetriValue(result.creative.shadowTint.g, -100, 100),
    b: clampLumetriValue(result.creative.shadowTint.b, -100, 100),
  };
  result.creative.highlightTint = {
    r: clampLumetriValue(result.creative.highlightTint.r, -100, 100),
    g: clampLumetriValue(result.creative.highlightTint.g, -100, 100),
    b: clampLumetriValue(result.creative.highlightTint.b, -100, 100),
  };
  result.creative.tintBalance = clampLumetriValue(result.creative.tintBalance, -100, 100);
  
  // Color Wheels
  result.colorWheelsAndMatch.midtonesAmount = clampLumetriValue(result.colorWheelsAndMatch.midtonesAmount, -100, 100);
  result.colorWheelsAndMatch.shadowsAmount = clampLumetriValue(result.colorWheelsAndMatch.shadowsAmount, -100, 100);
  result.colorWheelsAndMatch.highlightsAmount = clampLumetriValue(result.colorWheelsAndMatch.highlightsAmount, -100, 100);
  result.colorWheelsAndMatch.midtones = {
    r: clampLumetriValue(result.colorWheelsAndMatch.midtones.r, -100, 100),
    g: clampLumetriValue(result.colorWheelsAndMatch.midtones.g, -100, 100),
    b: clampLumetriValue(result.colorWheelsAndMatch.midtones.b, -100, 100),
  };
  result.colorWheelsAndMatch.shadows = {
    r: clampLumetriValue(result.colorWheelsAndMatch.shadows.r, -100, 100),
    g: clampLumetriValue(result.colorWheelsAndMatch.shadows.g, -100, 100),
    b: clampLumetriValue(result.colorWheelsAndMatch.shadows.b, -100, 100),
  };
  result.colorWheelsAndMatch.highlights = {
    r: clampLumetriValue(result.colorWheelsAndMatch.highlights.r, -100, 100),
    g: clampLumetriValue(result.colorWheelsAndMatch.highlights.g, -100, 100),
    b: clampLumetriValue(result.colorWheelsAndMatch.highlights.b, -100, 100),
  };
  
  // HSL Secondary
  result.hslSecondary.selector.hueRange.min = clampLumetriValue(result.hslSecondary.selector.hueRange.min, 0, 360);
  result.hslSecondary.selector.hueRange.max = clampLumetriValue(result.hslSecondary.selector.hueRange.max, 0, 360);
  result.hslSecondary.selector.saturationRange.min = clampLumetriValue(result.hslSecondary.selector.saturationRange.min, 0, 100);
  result.hslSecondary.selector.saturationRange.max = clampLumetriValue(result.hslSecondary.selector.saturationRange.max, 0, 100);
  result.hslSecondary.selector.lumaRange.min = clampLumetriValue(result.hslSecondary.selector.lumaRange.min, 0, 100);
  result.hslSecondary.selector.lumaRange.max = clampLumetriValue(result.hslSecondary.selector.lumaRange.max, 0, 100);
  result.hslSecondary.refine.denoise = clampLumetriValue(result.hslSecondary.refine.denoise, 0, 100);
  result.hslSecondary.refine.blur = clampLumetriValue(result.hslSecondary.refine.blur, 0, 100);
  result.hslSecondary.refine.feather = clampLumetriValue(result.hslSecondary.refine.feather, 0, 100);
  result.hslSecondary.correction.temperature = clampLumetriValue(result.hslSecondary.correction.temperature, -100, 100);
  result.hslSecondary.correction.tint = clampLumetriValue(result.hslSecondary.correction.tint, -100, 100);
  result.hslSecondary.correction.contrast = clampLumetriValue(result.hslSecondary.correction.contrast, -100, 100);
  result.hslSecondary.correction.sharpen = clampLumetriValue(result.hslSecondary.correction.sharpen, 0, 100);
  result.hslSecondary.correction.saturation = clampLumetriValue(result.hslSecondary.correction.saturation, -100, 100);
  result.hslSecondary.correction.color = {
    r: clampLumetriValue(result.hslSecondary.correction.color.r, -100, 100),
    g: clampLumetriValue(result.hslSecondary.correction.color.g, -100, 100),
    b: clampLumetriValue(result.hslSecondary.correction.color.b, -100, 100),
  };
  
  // Vignette
  result.vignette.amount = clampLumetriValue(result.vignette.amount, -100, 100);
  result.vignette.midpoint = clampLumetriValue(result.vignette.midpoint, 0, 100);
  result.vignette.roundness = clampLumetriValue(result.vignette.roundness, -100, 100);
  result.vignette.feather = clampLumetriValue(result.vignette.feather, 0, 100);
  
  return result;
}

/**
 * Type guard to check if params is a valid LumetriColorParams object
 */
export function isLumetriColorParams(params: unknown): params is LumetriColorParams {
  return (
    typeof params === "object" &&
    params !== null &&
    "mask" in params &&
    "basicCorrection" in params &&
    "creative" in params &&
    "curves" in params &&
    "colorWheelsAndMatch" in params &&
    "hslSecondary" in params &&
    "vignette" in params
  );
}
