import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const BLACK_WHITE: VideoEffectDef = {
  id: "ic-black-white",
  kind: "black-white",
  name: "Black & White",
  category: "image-control",
  description: "Converts the image to grayscale using broadcast luma.",
  controls: [],
  buildFilter: () => ({ filter: "grayscale(1)" }),
};

export const COLOR_PASS: VideoEffectDef = {
  id: "ic-color-pass",
  kind: "color-pass",
  name: "Color Pass",
  category: "image-control",
  description: "Keeps one color and converts everything else to grayscale.",
  controls: [
    { key: "color", label: "Color", type: "color", default: "#ff0000" },
    { key: "similarity", label: "Similarity", type: "range", default: 10, min: 0, max: 100, step: 1, animatable: true },
    { key: "reverse", label: "Reverse", type: "toggle", default: false },
  ],
  buildFilter: () => ({}),
};

export const GAMMA_CORRECTION: VideoEffectDef = {
  id: "ic-gamma",
  kind: "gamma-correction",
  name: "Gamma Correction",
  category: "image-control",
  description: "Adjusts midtone brightness with a gamma curve (10 = identity).",
  controls: [
    { key: "gamma", label: "Gamma", type: "range", default: 10, min: 1, max: 28, step: 1, animatable: true },
  ],
  buildFilter: (params) => {
    const g = p(params, "gamma", 10) / 10;
    return { filter: `brightness(${g.toFixed(2)})` };
  },
};

export const CHANNEL_MIX: VideoEffectDef = {
  id: "ic-channel-mix",
  kind: "channel-mix",
  name: "Channel Mix",
  category: "image-control",
  description: "Mixes each output channel from the input channels plus a constant.",
  controls: [
    { key: "rr", label: "Red-Red", type: "range", default: 100, min: -200, max: 200, step: 1, animatable: true },
    { key: "rg", label: "Red-Green", type: "range", default: 0, min: -200, max: 200, step: 1, animatable: true },
    { key: "rb", label: "Red-Blue", type: "range", default: 0, min: -200, max: 200, step: 1, animatable: true },
    { key: "rc", label: "Red-Const", type: "range", default: 0, min: -200, max: 200, step: 1, animatable: true },
    { key: "gr", label: "Green-Red", type: "range", default: 0, min: -200, max: 200, step: 1, animatable: true },
    { key: "gg", label: "Green-Green", type: "range", default: 100, min: -200, max: 200, step: 1, animatable: true },
    { key: "gb", label: "Green-Blue", type: "range", default: 0, min: -200, max: 200, step: 1, animatable: true },
    { key: "gc", label: "Green-Const", type: "range", default: 0, min: -200, max: 200, step: 1, animatable: true },
    { key: "br", label: "Blue-Red", type: "range", default: 0, min: -200, max: 200, step: 1, animatable: true },
    { key: "bg", label: "Blue-Green", type: "range", default: 0, min: -200, max: 200, step: 1, animatable: true },
    { key: "bb", label: "Blue-Blue", type: "range", default: 100, min: -200, max: 200, step: 1, animatable: true },
    { key: "bc", label: "Blue-Const", type: "range", default: 0, min: -200, max: 200, step: 1, animatable: true },
    { key: "monochrome", label: "Monochrome", type: "toggle", default: false },
  ],
  buildFilter: () => ({}),
};

export const COLOR_REPLACE: VideoEffectDef = {
  id: "ic-color-replace",
  kind: "color-replace",
  name: "Color Replace",
  category: "image-control",
  description: "Replaces a target color with another color, solid or hue-preserving.",
  controls: [
    { key: "similarity", label: "Similarity", type: "range", default: 10, min: 0, max: 100, step: 1, animatable: true },
    { key: "solid", label: "Solid Colors", type: "toggle", default: false },
    { key: "target", label: "Target Color", type: "color", default: "#ff0000" },
    { key: "replace", label: "Replace Color", type: "color", default: "#0000ff" },
  ],
  buildFilter: () => ({}),
};

export const ASC_CDL: VideoEffectDef = {
  id: "cc-asc-cdl",
  kind: "asc-cdl",
  name: "ASC CDL",
  category: "color-correction",
  description: "Industry-standard color decision list: Slope (gain), Offset (lift), Power (gamma), Saturation.",
  controls: [
    { key: "slopeR", label: "Slope R", type: "range", default: 1.0, min: 0, max: 4, step: 0.01, animatable: true },
    { key: "slopeG", label: "Slope G", type: "range", default: 1.0, min: 0, max: 4, step: 0.01, animatable: true },
    { key: "slopeB", label: "Slope B", type: "range", default: 1.0, min: 0, max: 4, step: 0.01, animatable: true },
    { key: "offsetR", label: "Offset R", type: "range", default: 0, min: -0.25, max: 0.25, step: 0.01, animatable: true },
    { key: "offsetG", label: "Offset G", type: "range", default: 0, min: -0.25, max: 0.25, step: 0.01, animatable: true },
    { key: "offsetB", label: "Offset B", type: "range", default: 0, min: -0.25, max: 0.25, step: 0.01, animatable: true },
    { key: "powerR", label: "Power R", type: "range", default: 1.0, min: 0.1, max: 4, step: 0.01, animatable: true },
    { key: "powerG", label: "Power G", type: "range", default: 1.0, min: 0.1, max: 4, step: 0.01, animatable: true },
    { key: "powerB", label: "Power B", type: "range", default: 1.0, min: 0.1, max: 4, step: 0.01, animatable: true },
    { key: "power", label: "Power (Legacy)", type: "range", default: 1.0, min: 0.1, max: 4, step: 0.01, animatable: true, description: "Legacy: use powerR/G/B for new projects" },
    { key: "saturation", label: "Saturation", type: "range", default: 1.0, min: 0, max: 4, step: 0.01, animatable: true },
  ],
  buildFilter: (params) => {
    return { filter: "" };
  },
  executionProfile: EXECUTION_PROFILES.webgl,
};

export const BRIGHTNESS_EFFECT: VideoEffectDef = {
  id: "adjust-brightness",
  kind: "brightness",
  name: "Brightness",
  category: "color-correction",
  description: "Adjusts the overall brightness.",
  controls: [
    { key: "brightness", label: "Brightness", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const br = p(params, "brightness", 100) / 100;
    return { filter: `brightness(${br.toFixed(3)})` };
  },
  executionProfile: EXECUTION_PROFILES.webgl,
};

export const CONTRAST_EFFECT: VideoEffectDef = {
  id: "adjust-contrast",
  kind: "contrast",
  name: "Contrast",
  category: "color-correction",
  description: "Adjusts the overall contrast.",
  controls: [
    { key: "contrast", label: "Contrast", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const co = p(params, "contrast", 100) / 100;
    return { filter: `contrast(${co.toFixed(3)})` };
  },
  executionProfile: EXECUTION_PROFILES.webgl,
};

export const SATURATION_EFFECT: VideoEffectDef = {
  id: "adjust-saturation",
  kind: "saturation",
  name: "Saturation",
  category: "color-correction",
  description: "Adjusts the color saturation.",
  controls: [
    { key: "saturation", label: "Saturation", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const sat = p(params, "saturation", 100) / 100;
    return { filter: `saturate(${sat.toFixed(3)})` };
  },
  executionProfile: EXECUTION_PROFILES.webgl,
};

export const BRIGHTNESS_CONTRAST: VideoEffectDef = {
  id: "cc-brightness-contrast",
  kind: "brightness-contrast",
  name: "Brightness & Contrast",
  category: "color-correction",
  description: "Simple brightness and contrast tonal adjustments.",
  controls: [
    { key: "brightness", label: "Brightness", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "contrast", label: "Contrast", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
  ],
  buildFilter: (params) => {
    const br = 1 + p(params, "brightness", 0) / 100;
    const co = 1 + p(params, "contrast", 0) / 100;
    return { filter: `brightness(${br.toFixed(3)}) contrast(${co.toFixed(3)})` };
  },
  executionProfile: EXECUTION_PROFILES.webgl,
};

export const COLOR_BALANCE: VideoEffectDef = {
  id: "cc-color-balance",
  kind: "color-balance",
  name: "Color Balance",
  category: "color-correction",
  description: "Three-way color balance with shadows, midtones, and highlights. Adjust RGB channel offsets per tonal region.",
  controls: [
    // Preview mode
    { key: "viewMode", label: "View Mode", type: "select", default: "color", options: [{ label: "Color", value: "color" }, { label: "Monochrome", value: "monochrome" }, { label: "High Contrast", value: "highContrast" }] },
    // High Contrast settings (only used when highContrast mode selected)
    { key: "highContrastThreshold", label: "High Contrast Threshold", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
    { key: "highContrastSoftness", label: "High Contrast Softness", type: "range", default: 20, min: 0, max: 100, step: 1, animatable: true },
    // Shadows
    { key: "shadowRed", label: "Shadow Red Balance", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "shadowGreen", label: "Shadow Green Balance", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "shadowBlue", label: "Shadow Blue Balance", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    // Midtones
    { key: "midtoneRed", label: "Midtone Red Balance", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "midtoneGreen", label: "Midtone Green Balance", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "midtoneBlue", label: "Midtone Blue Balance", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    // Highlights
    { key: "highlightRed", label: "Highlight Red Balance", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "highlightGreen", label: "Highlight Green Balance", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "highlightBlue", label: "Highlight Blue Balance", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    // Option
    { key: "preserveLuminosity", label: "Preserve Luminosity", type: "toggle", default: true },
  ],
  buildFilter: (params) => {
    // No adjustment needed if all are 0
    const hasAnyAdjustment = 
      p(params, "shadowRed", 0) !== 0 || p(params, "shadowGreen", 0) !== 0 || p(params, "shadowBlue", 0) !== 0 ||
      p(params, "midtoneRed", 0) !== 0 || p(params, "midtoneGreen", 0) !== 0 || p(params, "midtoneBlue", 0) !== 0 ||
      p(params, "highlightRed", 0) !== 0 || p(params, "highlightGreen", 0) !== 0 || p(params, "highlightBlue", 0) !== 0;
    
    if (!hasAnyAdjustment) {
      return { filter: "" };
    }
    
    // CSS filters cannot properly implement three-way color balance
    // This is a rough approximation using contrast + brightness + hue-rotate
    const shadowAvg = (Math.abs(p(params, "shadowRed", 0)) + Math.abs(p(params, "shadowGreen", 0)) + Math.abs(p(params, "shadowBlue", 0))) / 3;
    const midtoneAvg = (Math.abs(p(params, "midtoneRed", 0)) + Math.abs(p(params, "midtoneGreen", 0)) + Math.abs(p(params, "midtoneBlue", 0))) / 3;
    const highlightAvg = (Math.abs(p(params, "highlightRed", 0)) + Math.abs(p(params, "highlightGreen", 0)) + Math.abs(p(params, "highlightBlue", 0))) / 3;
    
    const maxOffset = Math.max(shadowAvg, midtoneAvg, highlightAvg);
    if (maxOffset === 0) return { filter: "" };
    
    const contrast = 1 + maxOffset * 0.003;
    const brightness = 1 + (midtoneAvg - maxOffset) * 0.001;
    
    const parts = [];
    if (Math.abs(contrast - 1) > 0.001) parts.push(`contrast(${contrast.toFixed(3)})`);
    if (Math.abs(brightness - 1) > 0.001) parts.push(`brightness(${brightness.toFixed(3)})`);
    
    return { filter: parts.join(" ") || "" };
  },
  executionProfile: EXECUTION_PROFILES.webgl,
};

export const LUMETRI_COLOR: VideoEffectDef = {
  id: "cc-lumetri",
  kind: "lumetri-color",
  name: "Lumetri Color",
  category: "color-correction",
  description: "Professional color grading suite with Basic Correction, Creative looks, Curves, Color Wheels, HSL Secondary, and Vignette.",
  controls: [
    // === MASK BLOCK ===
    { key: "mask.enabled", label: "Mask", type: "toggle", default: false },
    { key: "mask.feather", label: "Mask Feather", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    { key: "mask.opacity", label: "Mask Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, animatable: true },
    { key: "mask.expansion", label: "Mask Expansion", type: "range", default: 0, min: -50, max: 50, step: 1, animatable: true },
    { key: "mask.inverted", label: "Inverted", type: "toggle", default: false },

    // === BASIC CORRECTION ===
    { key: "basicCorrection.enabled", label: "Basic Correction", type: "toggle", default: true },
    { key: "basicCorrection.inputLut", label: "Input LUT", type: "select", default: "none", options: [
      { label: "None", value: "none" },
      { label: "ARRI LogC", value: "arri-logc" },
      { label: "Sony S-Log", value: "sony-slog" },
      { label: "Canon C-Log", value: "canon-clog" },
      { label: "RED Log", value: "red-log" },
    ]},
    { key: "basicCorrection.whiteBalance.temperature", label: "Temperature", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "basicCorrection.whiteBalance.tint", label: "Tint", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "basicCorrection.whiteBalance.saturation", label: "Saturation", type: "range", default: 100, min: 0, max: 200, step: 1, animatable: true },
    { key: "basicCorrection.light.exposure", label: "Exposure", type: "range", default: 0, min: -5, max: 5, step: 0.01, animatable: true },
    { key: "basicCorrection.light.contrast", label: "Contrast", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "basicCorrection.light.highlights", label: "Highlights", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "basicCorrection.light.shadows", label: "Shadows", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "basicCorrection.light.whites", label: "Whites", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "basicCorrection.light.blacks", label: "Blacks", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },

    // === CREATIVE ===
    { key: "creative.enabled", label: "Creative", type: "toggle", default: true },
    { key: "creative.look", label: "Look", type: "select", default: "none", options: [
      { label: "None", value: "none" },
      { label: "Cinematic", value: "cinematic" },
      { label: "Vintage", value: "vintage" },
      { label: "B&W", value: "bw" },
      { label: "Vibrant", value: "vibrant" },
      { label: "Muted", value: "muted" },
      { label: "Film", value: "film" },
      { label: "Warm", value: "warm" },
      { label: "Cool", value: "cool" },
    ]},
    { key: "creative.colorSpace", label: "Color Space", type: "select", default: "rec709", options: [
      { label: "Rec.709", value: "rec709" },
      { label: "Rec.2020", value: "rec2020" },
      { label: "P3 DCI", value: "p3-dci" },
      { label: "P3 D65", value: "p3-d65" },
      { label: "sRGB", value: "srgb" },
    ]},
    { key: "creative.intensity", label: "Intensity", type: "range", default: 100, min: 0, max: 100, step: 1, animatable: true },
    { key: "creative.adjustments.fadedFilm", label: "Faded Film", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    { key: "creative.adjustments.sharpen", label: "Sharpen", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    { key: "creative.adjustments.vibrance", label: "Vibrance", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "creative.adjustments.saturation", label: "Saturation", type: "range", default: 100, min: -100, max: 200, step: 1, animatable: true },
    { key: "creative.shadowTint.r", label: "Shadow Tint R", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "creative.shadowTint.g", label: "Shadow Tint G", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "creative.shadowTint.b", label: "Shadow Tint B", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "creative.highlightTint.r", label: "Highlight Tint R", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "creative.highlightTint.g", label: "Highlight Tint G", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "creative.highlightTint.b", label: "Highlight Tint B", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "creative.tintBalance", label: "Tint Balance", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },

    // === CURVES ===
    { key: "curves.enabled", label: "Curves", type: "toggle", default: true },
    { key: "curves.rgbCurves.enabled", label: "RGB Curves", type: "toggle", default: true },
    { key: "curves.hueSatCurves.enabled", label: "HSL Curves", type: "toggle", default: true },

    // === COLOR WHEELS & MATCH ===
    { key: "colorWheelsAndMatch.enabled", label: "Color Wheels", type: "toggle", default: true },
    { key: "colorWheelsAndMatch.comparisonView", label: "Comparison View", type: "toggle", default: false },
    { key: "colorWheelsAndMatch.faceDetection", label: "Face Detection", type: "toggle", default: false },
    { key: "colorWheelsAndMatch.shadowsAmount", label: "Shadows", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "colorWheelsAndMatch.shadows.r", label: "Shadows R", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "colorWheelsAndMatch.shadows.g", label: "Shadows G", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "colorWheelsAndMatch.shadows.b", label: "Shadows B", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "colorWheelsAndMatch.midtonesAmount", label: "Midtones", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "colorWheelsAndMatch.midtones.r", label: "Midtones R", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "colorWheelsAndMatch.midtones.g", label: "Midtones G", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "colorWheelsAndMatch.midtones.b", label: "Midtones B", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "colorWheelsAndMatch.highlightsAmount", label: "Highlights", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "colorWheelsAndMatch.highlights.r", label: "Highlights R", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "colorWheelsAndMatch.highlights.g", label: "Highlights G", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "colorWheelsAndMatch.highlights.b", label: "Highlights B", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },

    // === HSL SECONDARY ===
    { key: "hslSecondary.enabled", label: "HSL Secondary", type: "toggle", default: true },
    { key: "hslSecondary.selector.hueRange.min", label: "Hue Min", type: "range", default: 0, min: 0, max: 360, step: 1, animatable: true },
    { key: "hslSecondary.selector.hueRange.max", label: "Hue Max", type: "range", default: 360, min: 0, max: 360, step: 1, animatable: true },
    { key: "hslSecondary.selector.saturationRange.min", label: "Sat Min", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.selector.saturationRange.max", label: "Sat Max", type: "range", default: 100, min: 0, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.selector.lumaRange.min", label: "Luma Min", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.selector.lumaRange.max", label: "Luma Max", type: "range", default: 100, min: 0, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.refine.denoise", label: "Denoise", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.refine.blur", label: "Blur", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    // Feather is a PERCENTAGE OF THE KEY RANGE WIDTH. The default (2) is the
    // value the renderers used to hard-code, so the shipped look is unchanged.
    { key: "hslSecondary.refine.feather", label: "Feather", type: "range", default: 2, min: 0, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.correction.showMask", label: "Show Mask", type: "toggle", default: false },
    { key: "hslSecondary.correction.colorOrGray", label: "Color/Gray", type: "select", default: "color", options: [{ label: "Color", value: "color" }, { label: "Gray", value: "gray" }, { label: "Colored", value: "colored" }]},
    { key: "hslSecondary.correction.invertMask", label: "Invert Mask", type: "toggle", default: false },
    { key: "hslSecondary.correction.color.r", label: "Correction R", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.correction.color.g", label: "Correction G", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.correction.color.b", label: "Correction B", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.correction.temperature", label: "HSL Temperature", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.correction.tint", label: "HSL Tint", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.correction.contrast", label: "HSL Contrast", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.correction.sharpen", label: "HSL Sharpen", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    { key: "hslSecondary.correction.saturation", label: "HSL Saturation", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },

    // === VIGNETTE ===
    { key: "vignette.enabled", label: "Vignette", type: "toggle", default: true },
    { key: "vignette.amount", label: "Amount", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "vignette.midpoint", label: "Midpoint", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
    { key: "vignette.roundness", label: "Roundness", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "vignette.feather", label: "Feather", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
  ],
buildFilter: (params) => {
    // CRITICAL: Lumotri is GPU-only via the render pipeline.
    // The CSS below is a LEGACY FALLBACK only when WebGL is unavailable.
    // All real color grading happens in: render/color-grading-pipeline.ts
    
    const filters: string[] = [];
    const style: Record<string, string | number> = {};
    
    // =========================================================================
    // ENABLED FLAGS
    // =========================================================================
    // Try nested first, then flat
    let basicEnabled = p(params, "basicCorrection.enabled", true);
    if (basicEnabled === true && params["basicCorrection.enabled"] === undefined) {
      // Check if flat key exists
      basicEnabled = params["basicCorrection.enabled"] !== undefined ? params["basicCorrection.enabled"] : true;
    }
    const creativeEnabled = p(params, "creative.enabled", true);
    const curvesEnabled = p(params, "curves.enabled", true);
    const colorWheelsEnabled = p(params, "colorWheelsAndMatch.enabled", true);
    const hslSecondaryEnabled = p(params, "hslSecondary.enabled", true);
    const vignetteEnabled = p(params, "vignette.enabled", true);
    const maskEnabled = p(params, "mask.enabled", false);
    
    // An effect with no parameters is the CANONICAL NEUTRAL look: no filter
    // at all. The retired branch returned a hard-coded `sepia(0.3)
    // saturate(1.1)` warm tint, so an unconfigured Lumetri effect rendered a
    // sepia picture in the CSS fallback while the native renderer showed the
    // unmodified frame — two different truths for the same project.
    if (Object.keys(params).length === 0) {
      return { filter: filters.join(" "), style };
    }

// =========================================================================
    // BASIC CORRECTION
    // =========================================================================
    if (basicEnabled) {
      // Try nested path first
      const nestedTemp = params.basicCorrection?.whiteBalance?.temperature;
      const wbTemp = nestedTemp !== undefined ? nestedTemp : p(params, "basicCorrection.whiteBalance.temperature", 0);
      const wbTint = p(params, "basicCorrection.whiteBalance.tint", 0);
      const wbSat = p(params, "basicCorrection.whiteBalance.saturation", 100);
      
      const exposure = p(params, "basicCorrection.light.exposure", 0);
      const contrast = p(params, "basicCorrection.light.contrast", 0);
      const highlights = p(params, "basicCorrection.light.highlights", 0);
      const shadows = p(params, "basicCorrection.light.shadows", 0);
      const whites = p(params, "basicCorrection.light.whites", 0);
      const blacks = p(params, "basicCorrection.light.blacks", 0);
      
      // Temperature
      if (wbTemp !== 0) {
        if (wbTemp > 0) {
          // WARM - yellow/orange
          filters.push(`sepia(${Math.min(0.95, wbTemp / 90)})`);
          filters.push(`saturate(${1 + wbTemp / 80})`);
        } else {
          // COOL - blue
          filters.push(`hue-rotate(${-Math.abs(wbTemp) * 0.35}deg)`);
          filters.push(`saturate(${1 - Math.abs(wbTemp) / 250})`);
        }
      }
      
      // Tint
      if (wbTint !== 0) {
        if (wbTint > 0) {
          // MAGENTA
          filters.push(`sepia(${Math.min(0.8, wbTint / 110)})`);
          filters.push(`hue-rotate(${wbTint * 0.1}deg)`);
          filters.push(`saturate(${1 + wbTint / 90})`);
        } else {
          // GREEN
          filters.push(`hue-rotate(${-Math.abs(wbTint) * 0.3}deg)`);
          filters.push(`saturate(${1 - Math.abs(wbTint) / 180})`);
        }
      }
      
      // Saturation
      if (wbSat !== 100) {
        filters.push(`saturate(${wbSat / 100})`);
      }
      
      // Exposure
      if (exposure !== 0) {
        filters.push(`brightness(${1 + exposure * 0.15})`);
      }
      
      // Contrast
      if (contrast !== 0) {
        filters.push(`contrast(${1 + contrast / 80})`);
      }
      
      // Highlights
      if (highlights !== 0) {
        if (highlights > 0) {
          filters.push(`brightness(${1 + highlights / 120})`);
          filters.push(`contrast(${1 - highlights / 200})`);
        } else {
          filters.push(`brightness(${1 + Math.abs(highlights) / 80})`);
        }
      }
      
      // Shadows
      if (shadows !== 0) {
        if (shadows > 0) {
          filters.push(`brightness(${1 + shadows / 80})`);
          filters.push(`contrast(${1 - shadows / 150})`);
        } else {
          filters.push(`brightness(${1 + shadows / 100})`);
          filters.push(`contrast(${1 + Math.abs(shadows) / 100})`);
        }
      }
      
      // Whites
      if (whites !== 0) {
        if (whites > 0) {
          filters.push(`brightness(${1 + whites / 60})`);
        } else {
          filters.push(`brightness(${1 + whites / 100})`);
        }
      }
      
      // Blacks
      if (blacks !== 0) {
        if (blacks > 0) {
          filters.push(`contrast(${1 + blacks / 50})`);
        } else {
          filters.push(`contrast(${1 + blacks / 120})`);
          filters.push(`brightness(${1 + Math.abs(blacks) / 80})`);
        }
      }
    }
    
    // =========================================================================
    // CREATIVE
    // =========================================================================
    if (creativeEnabled) {
      const look = p<string>(params, "creative.look", "none");
      const intensity = p(params, "creative.intensity", 100);
      const faded = p(params, "creative.adjustments.fadedFilm", 0);
      const sharpen = p(params, "creative.adjustments.sharpen", 0);
      const vibrance = p(params, "creative.adjustments.vibrance", 0);
      const sat = p(params, "creative.adjustments.saturation", 0);
      
      const intMult = intensity / 100;
      
      // Look presets
      let lookEffect = "";
      switch (look) {
        case "cinematic":
          lookEffect = `contrast(1.15) saturate(0.85) sepia(0.12)`;
          break;
        case "vintage":
          lookEffect = `sepia(0.5) contrast(0.9) saturate(0.8) brightness(1.05)`;
          break;
        case "bw":
          lookEffect = `grayscale(1) contrast(1.1)`;
          break;
        case "vibrant":
          lookEffect = `saturate(1.5) contrast(1.15)`;
          break;
        case "muted":
          lookEffect = `saturate(0.6) contrast(1.1)`;
          break;
        case "film":
          lookEffect = `sepia(0.15) contrast(1.08) saturate(0.85)`;
          break;
        case "warm":
          lookEffect = `sepia(0.4) saturate(1.2) hue-rotate(-10deg)`;
          break;
        case "cool":
          lookEffect = `hue-rotate(-20deg) saturate(0.9) brightness(1.05)`;
          break;
        case "high-contrast":
          lookEffect = `contrast(1.4) brightness(1.1)`;
          break;
        case "faded":
          lookEffect = `brightness(1.15) contrast(0.75) saturate(0.8)`;
          break;
      }
      
      if (lookEffect) {
        filters.push(lookEffect);
      }
      
      // Faded film
      if (faded > 0) {
        filters.push(`brightness(${1 + faded * 0.003})`);
        filters.push(`contrast(${1 - faded * 0.004})`);
        filters.push(`saturate(${1 - faded * 0.002})`);
      }
      
      // Sharpen
      if (sharpen > 0) {
        filters.push(`contrast(${1 + sharpen / 60})`);
        filters.push(`saturate(${1 + sharpen / 80})`);
      } else if (sharpen < 0) {
        filters.push(`blur(${Math.abs(sharpen) * 0.03}px)`);
      }
      
      // Vibrance
      if (vibrance !== 0) {
        if (vibrance > 0) {
          filters.push(`saturate(${1 + vibrance / 40})`);
        } else {
          filters.push(`saturate(${1 + vibrance / 60})`);
        }
      }
      
      // Saturation
      if (sat !== 0) {
        filters.push(`saturate(${1 + sat / 40})`);
      }
      
      // Shadow tint
      const shadowTint = p(params, "creative.shadowTint", { r: 0, g: 0, b: 0 });
      if (shadowTint && (shadowTint.r > 0 || shadowTint.b > 0)) {
        if (shadowTint.r > 0) filters.push(`sepia(${shadowTint.r / 80})`);
        if (shadowTint.b > 0) filters.push(`hue-rotate(${-shadowTint.b * 0.3}deg)`);
        if (shadowTint.g > 0) filters.push(`saturate(${1 + shadowTint.g / 80})`);
      }
      
      // Highlight tint
      const highlightTint = p(params, "creative.highlightTint", { r: 0, g: 0, b: 0 });
      if (highlightTint && (highlightTint.r > 0 || highlightTint.b > 0)) {
        if (highlightTint.r > 0) filters.push(`sepia(${highlightTint.r / 100})`);
        if (highlightTint.b > 0) filters.push(`hue-rotate(${-highlightTint.b * 0.25}deg)`);
        if (highlightTint.g > 0) filters.push(`saturate(${1 + highlightTint.g / 100})`);
      }
    }
    
    // =========================================================================
    // CURVES (placeholder - needs canvas for real curves)
    // =========================================================================
    if (curvesEnabled) {
      const rgbEnabled = p(params, "curves.rgbCurves.enabled", true);
      const hslEnabled = p(params, "curves.hueSatCurves.enabled", true);
      if (rgbEnabled || hslEnabled) {
        filters.push(`contrast(1.03)`);
        filters.push(`saturate(1.02)`);
      }
    }
    
    // =========================================================================
    // COLOR WHEELS
    // =========================================================================
    if (colorWheelsEnabled) {
      const midAmount = p(params, "colorWheelsAndMatch.midtonesAmount", 0);
      const shaAmount = p(params, "colorWheelsAndMatch.shadowsAmount", 0);
      const highAmount = p(params, "colorWheelsAndMatch.highlightsAmount", 0);
      
      const midR = p(params, "colorWheelsAndMatch.midtones.r", 0);
      const midG = p(params, "colorWheelsAndMatch.midtones.g", 0);
      const midB = p(params, "colorWheelsAndMatch.midtones.b", 0);
      
      const shaR = p(params, "colorWheelsAndMatch.shadows.r", 0);
      const shaG = p(params, "colorWheelsAndMatch.shadows.g", 0);
      const shaB = p(params, "colorWheelsAndMatch.shadows.b", 0);
      
      const highR = p(params, "colorWheelsAndMatch.highlights.r", 0);
      const highG = p(params, "colorWheelsAndMatch.highlights.g", 0);
      const highB = p(params, "colorWheelsAndMatch.highlights.b", 0);
      
      // Amount sliders
      if (midAmount !== 0) filters.push(`brightness(${1 + midAmount / 80})`);
      if (shaAmount !== 0) filters.push(`brightness(${1 + shaAmount / 60})`);
      if (highAmount !== 0) {
        filters.push(`brightness(${1 + highAmount / 50})`);
        filters.push(`saturate(${1 + highAmount / 80})`);
      }
      
      // Colors
      if (shaR > 0) filters.push(`sepia(${shaR / 70})`);
      if (shaB > 0) filters.push(`hue-rotate(${-shaB * 0.2}deg)`);
      if (midR > 0) filters.push(`sepia(${midR / 90})`);
      if (midB > 0) filters.push(`hue-rotate(${-midB * 0.15}deg)`);
      if (highR > 0) filters.push(`sepia(${highR / 80})`);
      if (highB > 0) filters.push(`hue-rotate(${-highB * 0.1}deg)`);
    }
    
    // =========================================================================
    // HSL SECONDARY
    // =========================================================================
    if (hslSecondaryEnabled) {
      const hslTemp = p(params, "hslSecondary.correction.temperature", 0);
      const hslTint = p(params, "hslSecondary.correction.tint", 0);
      const hslCont = p(params, "hslSecondary.correction.contrast", 0);
      const hslSharpen = p(params, "hslSecondary.correction.sharpen", 0);
      const hslSat = p(params, "hslSecondary.correction.saturation", 0);
      
      if (hslTemp > 0) {
        filters.push(`sepia(${hslTemp / 60})`);
        filters.push(`saturate(${1 + hslTemp / 50})`);
      } else if (hslTemp < 0) {
        filters.push(`hue-rotate(${hslTemp * 0.35}deg)`);
      }
      if (hslTint > 0) {
        filters.push(`sepia(${hslTint / 70})`);
        filters.push(`hue-rotate(${hslTint * 0.3}deg)`);
      } else if (hslTint < 0) {
        filters.push(`hue-rotate(${hslTint * 0.4}deg)`);
      }
      if (hslCont !== 0) filters.push(`contrast(${1 + hslCont / 40})`);
      if (hslSharpen > 0) filters.push(`contrast(${1 + hslSharpen / 80})`);
      if (hslSat !== 0) filters.push(`saturate(${1 + hslSat / 40})`);
    }
    
    // =========================================================================
    // VIGNETTE
    // =========================================================================
    if (vignetteEnabled) {
      const amount = p(params, "vignette.amount", 0);
      const midpoint = p(params, "vignette.midpoint", 50);
      const feather = p(params, "vignette.feather", 50);
      const roundness = p(params, "vignette.roundness", 0);
      
      if (amount !== 0) {
        const intensity = Math.abs(amount) / 100;
        const start = (100 - midpoint) * 2.5;
        const featherAmt = (feather / 100) * 40 + 10;
        
        if (amount < 0) {
          style.boxShadow = `inset ${start}px ${start}px ${start + featherAmt}px rgba(255,255,255,${intensity})`;
        } else {
          style.boxShadow = `inset ${start}px ${start}px ${start + featherAmt}px rgba(0,0,0,${intensity})`;
        }
        
        if (Math.abs(roundness) > 10) {
          style.borderRadius = `${Math.abs(roundness) * 0.3}px`;
        }
      }
    }
    
    return {
      filter: filters.join(" "),
      style,
    };
  },
  // CRITICAL: Lumetri is a GPU-first effect. The CSS fallback below is ONLY for 
  // legacy compatibility when WebGL is not available. The real grading happens in
  // the GPU pipeline (render/color-grading-pipeline.ts -> WebGL shaders).
  executionProfile: {
    preferred: "webgl",
    fallback: ["canvas2d"],
    supportsKeyframes: true,
    complexity: "high",
    estimatedMemory: 64 * 1024 * 1024, // 64MB for float textures
  },
};

export const TINT: VideoEffectDef = {
  id: "cc-tint",
  kind: "tint",
  name: "Tint",
  category: "color-correction",
  description: "Maps clip colors between two tones for a stylized duotone grade.",
  controls: [
    { key: "mapBlack", label: "Map Black To", type: "color", default: "#000000" },
    { key: "mapWhite", label: "Map White To", type: "color", default: "#ffffff" },
    { key: "tintAmount", label: "Amount", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const amount = p(params, "tintAmount", 100) / 100;
    return { filter: `grayscale(${amount.toFixed(2)}) sepia(${amount.toFixed(2)})` };
  },
};

export const LEAVE_COLOR: VideoEffectDef = {
  id: "image-leave-color",
  kind: "leave-color",
  name: "Leave Color",
  category: "image-control",
  description: "Keeps one color and decays everything else to luma.",
  controls: [
    { key: "amount", label: "Amount to Decolor", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "color", label: "Color To Leave", type: "color", default: "#ff0000" },
    { key: "tolerance", label: "Tolerance", type: "range", default: 15, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "softness", label: "Edge Softness", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

export const CHANGE_TO_COLOR: VideoEffectDef = {
  id: "image-change-to-color",
  kind: "change-to-color",
  name: "Change to Color",
  category: "image-control",
  description: "Rotates hues near one color toward another.",
  controls: [
    { key: "from", label: "From", type: "color", default: "#ff0000" },
    { key: "to", label: "To", type: "color", default: "#0000ff" },
    { key: "hueTolerance", label: "Hue Tolerance", type: "range", default: 5, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "softness", label: "Softness", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

