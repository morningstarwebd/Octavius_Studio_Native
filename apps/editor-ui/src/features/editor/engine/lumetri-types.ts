/**
 * Lumetri Color Types & Data Model
 * 
 * Complete color grading system with:
 * - Mask (Lumetri-specific mask for color grading)
 * - Basic Correction
 * - Creative
 * - Curves (RGB & Hue/Sat)
 * - Color Wheels & Match
 * - HSL Secondary
 * - Vignette
 */

export type LumetriColorParams = {
  // Lumetri Mask - affects all sections
  mask: LumetriMaskParams;
  // Basic Correction
  basicCorrection: BasicCorrectionParams;
  // Creative
  creative: CreativeParams;
  // Curves
  curves: CurvesParams;
  // Color Wheels & Match
  colorWheelsAndMatch: ColorWheelsParams;
  // HSL Secondary
  hslSecondary: HSLSecondaryParams;
  // Vignette
  vignette: VignetteParams;
}

export interface LumetriMaskParams {
  enabled: boolean;
  feather: number;      // 0-100
  opacity: number;    // 0-100
  expansion: number;  // -50 to 50
  inverted: boolean;
}

export interface BasicCorrectionParams {
  enabled: boolean;
  inputLut: string;
  whiteBalance: WhiteBalanceParams;
  light: LightParams;
}

export interface WhiteBalanceParams {
  temperature: number;  // -100 to 100
  tint: number;         // -100 to 100
  saturation: number;   // 0 to 200
}

export interface LightParams {
  exposure: number;    // -5 to 5
  contrast: number;   // -100 to 100
  highlights: number; // -100 to 100
  shadows: number;    // -100 to 100
  whites: number;     // -100 to 100
  blacks: number;      // -100 to 100
}

export interface CreativeParams {
  enabled: boolean;
  look: string;
  colorSpace: string; // Rec.709, Rec.2020, P3, etc.
  intensity: number;   // 0 to 100
  adjustments: AdjustmentsParams;
  shadowTint: { r: number; g: number; b: number };
  highlightTint: { r: number; g: number; b: number };
  tintBalance: number; // -100 to 100
}

export interface AdjustmentsParams {
  fadedFilm: number;  // 0 to 100
  sharpen: number;    // 0 to 100
  vibrance: number;   // -100 to 100
  saturation: number;  // -100 to 100
}

export interface CurvesParams {
  enabled: boolean;
  activeChannel?: "master" | "red" | "green" | "blue";
  rgbCurves: RGBCurvesParams;
  hueSatCurves: HueSatCurvesParams;
}

export interface RGBCurveData {
  enabled: boolean;
  points: CurvePoint[];
}

export interface RGBCurvesParams {
  enabled: boolean;
  master: RGBCurveData;
  red: RGBCurveData;
  green: RGBCurveData;
  blue: RGBCurveData;
}

export interface CurvePoint {
  x: number;  // 0-255
  y: number;  // 0-255
}

export interface HueSatCurveData {
  enabled: boolean;
  points: CurvePoint[];
}

export interface HueSatCurvesParams {
  enabled: boolean;
  hueVsSat: HueSatCurveData;
  hueVsHue: HueSatCurveData;
  hueVsLuma: HueSatCurveData;
  lumaVsSat: HueSatCurveData;
  satVsSat: HueSatCurveData;
}

export interface ColorWheelsParams {
  enabled: boolean;
  // Match controls
  comparisonView: boolean;
  faceDetection: boolean;
  // Color wheels
  midtones: { r: number; g: number; b: number };
  shadows: { r: number; g: number; b: number };
  highlights: { r: number; g: number; b: number };
  // Amount/Luminance sliders
  midtonesAmount: number;
  shadowsAmount: number;
  highlightsAmount: number;
}

export interface HSLSecondaryParams {
  enabled: boolean;
  key: HSLKeyParams;
  selector: HSLSelectorsParams;
  refine: RefineParams;
  correction: HSLCorrectionParams;
}

export interface HSLKeyParams {
  setColor: string | null;
  addColors: string[];
  removeColors: string[];
}

export interface HSLSelectorsParams {
  hueRange: { min: number; max: number };
  saturationRange: { min: number; max: number };
  lumaRange: { min: number; max: number };
}

export interface RefineParams {
  denoise: number;  // 0 to 100
  blur: number;      // 0 to 100
  /**
   * Mask edge feather, 0 to 100.
   *
   * Expressed as a PERCENTAGE OF THE KEY RANGE WIDTH: 2 means "feather the
   * hue/saturation/luma selection edges by 2 % of the selected range". It is
   * the canonical form of what the renderers used to hard-code (a 2 % of range
   * width feather, floored at 0.005 of the full range), so the default below
   * reproduces the previous rendering EXACTLY — same pixels, but the value is
   * now a real, editable field instead of a constant buried in a shader.
   */
  feather: number;
}

export interface HSLCorrectionParams {
  enabled: boolean;
  color: { r: number; g: number; b: number };
  temperature: number;
  tint: number;
  contrast: number;
  sharpen: number;
  saturation: number;
  // Mask preview controls
  showMask: boolean;
  colorOrGray: "color" | "gray" | "colored";
  invertMask: boolean;
}

export interface VignetteParams {
  enabled: boolean;
  amount: number;     // -100 to 100 (negative = lighten)
  midpoint: number;   // 0 to 100
  roundness: number;  // -100 to 100
  feather: number;    // 0 to 100
  invert: boolean;    // Invert the vignette position
}

// Default values
export const LUMETRI_DEFAULTS: LumetriColorParams = {
  mask: {
    enabled: false,
    feather: 0,
    opacity: 100,
    expansion: 0,
    inverted: false,
  },
  basicCorrection: {
    enabled: true,
    inputLut: "none",
    whiteBalance: {
      temperature: 0,
      tint: 0,
      saturation: 100,
    },
    light: {
      exposure: 0,
      contrast: 0,
      highlights: 0,
      shadows: 0,
      whites: 0,
      blacks: 0,
    },
  },
  creative: {
    enabled: true,
    look: "none",
    colorSpace: "Rec.709",
    intensity: 100,
    adjustments: {
      fadedFilm: 0,
      sharpen: 0,
      vibrance: 0,
      saturation: 100,
    },
    shadowTint: { r: 0, g: 0, b: 0 },
    highlightTint: { r: 0, g: 0, b: 0 },
    tintBalance: 0,
  },
  curves: {
    enabled: true,
    activeChannel: "master",
    rgbCurves: {
      enabled: true,
      master: { enabled: true, points: [] },
      red: { enabled: true, points: [] },
      green: { enabled: true, points: [] },
      blue: { enabled: true, points: [] },
    },
    hueSatCurves: {
      enabled: true,
      hueVsSat: { enabled: true, points: [] },
      hueVsHue: { enabled: true, points: [] },
      hueVsLuma: { enabled: true, points: [] },
      lumaVsSat: { enabled: true, points: [] },
      satVsSat: { enabled: true, points: [] },
    },
  },
  colorWheelsAndMatch: {
    enabled: true,
    comparisonView: false,
    faceDetection: false,
    midtones: { r: 0, g: 0, b: 0 },
    shadows: { r: 0, g: 0, b: 0 },
    highlights: { r: 0, g: 0, b: 0 },
    midtonesAmount: 0,
    shadowsAmount: 0,
    highlightsAmount: 0,
  },
  hslSecondary: {
    enabled: true,
    key: {
      setColor: null,
      addColors: [],
      removeColors: [],
    },
    selector: {
      hueRange: { min: 0, max: 360 },
      saturationRange: { min: 0, max: 100 },
      lumaRange: { min: 0, max: 100 },
    },
    refine: {
      denoise: 0,
      blur: 0,
      // 2 % of the key range width — the value the renderers hard-coded.
      feather: 2,
    },
    correction: {
      enabled: true,
      color: { r: 0, g: 0, b: 0 },
      temperature: 0,
      tint: 0,
      contrast: 0,
      sharpen: 0,
      saturation: 0,
      showMask: true,
      colorOrGray: "gray",
      invertMask: false,
    },
  },
  vignette: {
    enabled: true,
    amount: 0,
    midpoint: 50,
    roundness: 0,
    feather: 50,
    invert: false,
  },
};

// Helper to reset a specific module
export function getLumetriDefault(module: keyof LumetriColorParams): any {
  return LUMETRI_DEFAULTS[module];
}

// Input LUT options
export const INPUT_LUT_OPTIONS = [
  { label: "None", value: "none" },
  { label: "ARRI LogC", value: "arri-logc" },
  { label: "ARRI LogC2 Rec.709", value: "arri-logc2-rec709" },
  { label: "Sony S-Log", value: "sony-slog" },
  { label: "Sony S-Log2", value: "sony-slog2" },
  { label: "Canon C-Log", value: "canon-clog" },
  { label: "Canon C-Log3", value: "canon-clog3" },
  { label: "RED Log", value: "red-log" },
  { label: "RED Log3G", value: "red-log3g" },
  { label: "Panasonic V-Log", value: "panasonic-vlog" },
  { label: "Fuji F-Log", value: "fuji-flog" },
  { label: "DJI D-Log", value: "dji-dlog" },
];

// Creative Look presets
export const CREATIVE_LOOK_OPTIONS = [
  { label: "None", value: "none" },
  { label: "Cinematic", value: "cinematic" },
  { label: "Vintage", value: "vintage" },
  { label: "B&W", value: "bw" },
  { label: "Vibrant", value: "vibrant" },
  { label: "Muted", value: "muted" },
  { label: "Film", value: "film" },
  { label: "Warm", value: "warm" },
  { label: "Cool", value: "cool" },
  { label: "High Contrast", value: "high-contrast" },
  { label: "Faded", value: "faded" },
];

// Color Space options
export const COLOR_SPACE_OPTIONS = [
  { label: "Rec.709", value: "rec709" },
  { label: "Rec.2020", value: "rec2020" },
  { label: "P3 DCI", value: "p3-dci" },
  { label: "P3 D65", value: "p3-d65" },
  { label: "sRGB", value: "srgb" },
];

// ============================================================================
// LUMETRI COLOR PARAMS FACTORY
// ============================================================================

/**
 * Creates a deep copy of default Lumetri params.
 * This ensures resets are deterministic and safe for mutation.
 */
export function createLumetriColorParams(): LumetriColorParams {
  return JSON.parse(JSON.stringify(LUMETRI_DEFAULTS));
}

/**
 * Creates a partial params object with only specified module.
 * Useful for resets at module level.
 */
export function createLumetriModule<K extends keyof LumetriColorParams>(
  module: K
): LumetriColorParams[K] {
  return JSON.parse(JSON.stringify(LUMETRI_DEFAULTS[module]));
}

/**
 * Reset a specific module to its default values.
 */
export function resetLumetriModule(
  params: LumetriColorParams,
  module: keyof LumetriColorParams
): LumetriColorParams {
  const result = JSON.parse(JSON.stringify(params));
  result[module] = JSON.parse(JSON.stringify(LUMETRI_DEFAULTS[module]));
  return result;
}

/**
 * Reset a specific nested path within a module.
 * Path format: "module.subModule.property" e.g., "basicCorrection.whiteBalance.temperature"
 */
export function resetLumetriPath(
  params: LumetriColorParams,
  path: string
): LumetriColorParams {
  const result = JSON.parse(JSON.stringify(params));
  const keys = path.split(".");
  
  // Navigate to the parent of the target property
  let current: any = result;
  for (let i = 0; i < keys.length - 1; i++) {
    if (current[keys[i]] !== undefined) {
      current[keys[i]] = JSON.parse(JSON.stringify(current[keys[i]]));
      current = current[keys[i]];
    }
  }
  
  // Get the target key and reset from defaults
  const targetKey = keys[keys.length - 1];
  if (current[targetKey] !== undefined) {
    let defaultValue: any = LUMETRI_DEFAULTS;
    for (const k of keys) {
      if (defaultValue && typeof defaultValue === "object" && k in defaultValue) {
        defaultValue = defaultValue[k];
      }
    }
    current[targetKey] = JSON.parse(JSON.stringify(defaultValue));
  }
  
  return result;
}

/**
 * Clamp a value within a given range.
 */
export function clampLumetriValue(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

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
