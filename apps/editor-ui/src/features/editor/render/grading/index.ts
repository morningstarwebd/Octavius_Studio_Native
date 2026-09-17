/**
 * grading/index.ts
 * ─────────────────────────────────────────────────────────────
 * Central export for all shared grading modules.
 * 
 * This is the single entry point for grading math.
 * All implementations should import from here.
 */

// Migration utilities
export { normalizeLumetriState, warnOnce } from './migrations';

// Core transformations
export { 
  wheelPositionToBias, 
  biasToWheelPosition, 
  positionToGLSLUniform,
  rgbToOpponentSpace,
  opponentSpaceToRGB,
  getOpponentWheelGLSL,
  type WheelPosition,
  type RGBBias
} from './opponent-wheel';

// Tonal masks
export { 
  computeTonalWeights, 
  computeRawTonalWeights,
  computeCustomTonalWeights,
  applyTonalGrading,
  getTonalMasksGLSL,
  type TonalWeights
} from './tonal-masks';

// HSL Secondary
// NOTE: rgbToHSL/hslToRGB are exported once, from './color-utils' below.
export { 
  computeHSLMask,
  computeRec709Luma,
  getHSLMaskGLSL,
  type HSLSelectors,
  type HSLMaskResult
} from './hsl-secondary';

// Vignette
export {
  computeVignetteMask,
  computeAspectCorrectedDistance,
  applyVignette,
  createVignetteParams,
  getVignetteGLSL,
  type VignetteParams
} from './vignette';

// Color utilities
export {
  rgbToHSL,
  hslToRGB,
  computeLuma,
  computeLumaBT601,
  computeLumaBT2100,
  clampRGB,
  lerpColor,
  chromaPreservingMix,
  gammaDecode,
  gammaEncode,
  sRGBToLinear,
  linearToSRGB,
  colorsApproximatelyEqual
} from './color-utils';

// Shader snippets
export {
  getAllGradingSnippets,
  getPrecisionDirective,
  getColorConversionGLSL,
  getVertexShader,
  getGradingUniformDeclarations,
  getSnippet
} from './shader-snippets';

// ASC CDL
export {
  applyCDLTransform,
  normalizeCDLParams,
  getCDLGLSL,
  createCDLUniforms,
  CDL_DEFAULTS,
  type CDLParams,
  type CDLEffectParams
} from './asc-cdl';

// Tint
export {
  applyTintEffect,
  normalizeTintParams,
  hexToRGB,
  rgbToHex,
  applyTintCanvasFallback,
  createTintUniforms,
  TINT_GLSL,
  TINT_UNIFORMS,
  TINT_APPLY_GLSL,
  TINT_DEFAULTS,
  type TintParams,
  type RGBColor
} from './tint';

// Extract
export {
  applyExtractEffect,
  normalizeExtractParams,
  computeExtractAlpha,
  applyExtractCanvasFallback,
  createExtractUniforms,
  EXTRACT_GLSL,
  EXTRACT_UNIFORMS,
  EXTRACT_APPLY_GLSL,
  EXTRACT_DEFAULTS,
  type ExtractParams
} from './extract';