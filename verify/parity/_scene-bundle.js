var __getOwnPropNames = Object.getOwnPropertyNames;
var __esm = (fn, res, err) => function __init() {
  if (err) throw err[0];
  try {
    return fn && (res = (0, fn[__getOwnPropNames(fn)[0]])(fn = 0)), res;
  } catch (e) {
    throw err = [e], e;
  }
};

// src/features/editor/data/video-effects.ts
function p(params, key, fallback) {
  if (key.includes(".")) {
    const keys = key.split(".");
    let value = params;
    for (const k of keys) {
      if (value && typeof value === "object" && k in value) {
        value = value[k];
      } else {
        return fallback;
      }
    }
    return value !== void 0 ? value : fallback;
  }
  return params[key] !== void 0 ? params[key] : fallback;
}
function getEffectDef(kind) {
  return VIDEO_EFFECTS.find((e) => e.kind === kind);
}
var EXECUTION_PROFILES, EXTRACT, LEVELS, LIGHTING_EFFECTS, PROCAMP, CAMERA_BLUR, DIRECTIONAL_BLUR, GAUSSIAN_BLUR, SHARPEN, UNSHARP_MASK, INVERT, ASC_CDL, BRIGHTNESS_CONTRAST, COLOR_BALANCE, LUMETRI_COLOR, TINT, LENS_DISTORTION, MAGNIFY, MIRROR, OFFSET, SPHERIZE, TURBULENT_DISPLACE, TWIRL, WAVE_WARP, FI_ALPHA_FX, FI_BLUR_FX, FI_VIGNETTE_FX, FI_MOSAIC_FX, FI_ROUNDED_CROP_FX, FI_STROKE_FX, FI_LONG_SHADOW_FX, FI_RGB_SPLIT_FX, FI_EDGE_GLOW_FX, FI_ECHO_GLOW_FX, FI_BOKEH_BLUR_FX, FI_FOCUS_BLUR_FX, FI_GLINT_FX, FI_LIGHT_LEAKS_FX, FI_VOLUMETRIC_RAYS_FX, FI_WONDER_GLOW_FX, FI_CAMERA_SHAKE_FX, POSTERIZE, SEPIA, GLOW, BRIGHTNESS_EFFECT, CONTRAST_EFFECT, SATURATION_EFFECT, DISABLED_EFFECT_CATEGORIES, VIDEO_EFFECTS, DISABLED_EFFECT_KINDS;
var init_video_effects = __esm({
  "src/features/editor/data/video-effects.ts"() {
    "use strict";
    EXECUTION_PROFILES = {
      css: {
        preferred: "css",
        fallback: ["webgl", "canvas2d"],
        supportsKeyframes: true,
        complexity: "low",
        estimatedMemory: 0
      },
      webgl: {
        preferred: "webgl",
        fallback: ["css", "canvas2d"],
        supportsKeyframes: true,
        complexity: "medium",
        estimatedMemory: 16 * 1024 * 1024
      },
      webglAdvanced: {
        preferred: "webgl",
        fallback: ["css", "canvas2d"],
        supportsKeyframes: true,
        complexity: "high",
        estimatedMemory: 32 * 1024 * 1024
      },
      gpu: {
        preferred: "webgpu",
        fallback: ["webgl", "css"],
        supportsKeyframes: true,
        complexity: "high",
        estimatedMemory: 64 * 1024 * 1024
      }
    };
    EXTRACT = {
      id: "adjust-extract",
      kind: "extract",
      name: "Extract",
      category: "adjust",
      description: "Isolates a luminance brightness range. Pixels inside the Black/White input window remain visible; pixels outside are suppressed. Useful for luma key mattes and stylised brightness isolation.",
      controls: [
        { key: "blackInput", label: "Black Input Level", type: "range", default: 0, min: 0, max: 255, step: 1, animatable: true },
        { key: "whiteInput", label: "White Input Level", type: "range", default: 255, min: 0, max: 255, step: 1, animatable: true },
        { key: "softness", label: "Softness", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
        { key: "invert", label: "Invert", type: "toggle", default: false }
      ],
      // GPU-only: Extract uses WebGL shaders for exact luminance-window masking.
      // No CSS fallback — the standard effect executor applies the shader.
      buildFilter: () => ({ filter: "" }),
      executionProfile: EXECUTION_PROFILES.webgl
    };
    LEVELS = {
      id: "adjust-levels",
      kind: "levels",
      name: "Levels",
      category: "adjust",
      description: "Adjusts shadows, midtones and highlights independently.",
      controls: [
        { key: "inputBlack", label: "Input Black", type: "range", default: 0, min: 0, max: 255, step: 1, animatable: true },
        { key: "inputWhite", label: "Input White", type: "range", default: 255, min: 0, max: 255, step: 1, animatable: true },
        { key: "gamma", label: "Gamma (Midtones)", type: "range", default: 1, min: 0.1, max: 4, step: 0.01, animatable: true },
        { key: "outputBlack", label: "Output Black", type: "range", default: 0, min: 0, max: 255, step: 1, animatable: true },
        { key: "outputWhite", label: "Output White", type: "range", default: 255, min: 0, max: 255, step: 1, animatable: true }
      ],
      buildFilter: (params) => {
        const gamma = p(params, "gamma", 1);
        const iB = p(params, "inputBlack", 0) / 255;
        const iW = p(params, "inputWhite", 255) / 255;
        const oB = p(params, "outputBlack", 0) / 255;
        const oW = p(params, "outputWhite", 255) / 255;
        const slope = (oW - oB) / Math.max(0.01, iW - iB);
        const intercept = oB - iB * slope;
        const C = 0.5 * slope / Math.max(1e-6, intercept + 0.5 * slope);
        const B = slope / C;
        return { filter: `contrast(${C.toFixed(4)}) brightness(${B.toFixed(4)}) contrast(${gamma.toFixed(3)})` };
      },
      executionProfile: EXECUTION_PROFILES.css
    };
    LIGHTING_EFFECTS = {
      id: "adjust-lighting",
      kind: "lighting-effects",
      name: "Lighting Effects",
      category: "adjust",
      description: "Simulates spot or directional lighting on the clip.",
      controls: [
        { key: "intensity", label: "Intensity", type: "range", default: 100, min: 0, max: 300, step: 1, unit: "%", animatable: true },
        { key: "ambientLight", label: "Ambient Light", type: "range", default: 30, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "lightType", label: "Type", type: "select", default: "spot", options: [{ label: "Spot", value: "spot" }, { label: "Directional", value: "directional" }, { label: "Omni", value: "omni" }] },
        { key: "lightColor", label: "Light Color", type: "color", default: "#ffffff", animatable: false }
      ],
      buildFilter: (params) => {
        const intensity = p(params, "intensity", 100) / 100;
        const ambient = p(params, "ambientLight", 30) / 100;
        const brightness = Math.max(0.05, ambient + intensity * 0.7);
        const rawHex = String(p(params, "lightColor", "#ffffff") ?? "#ffffff");
        const m = /^#?([0-9a-f]{6})$/i.exec(rawHex.trim());
        if (!m) return { filter: `brightness(${brightness.toFixed(3)})` };
        const num = parseInt(m[1], 16);
        const r = (num >> 16 & 255) / 255;
        const g = (num >> 8 & 255) / 255;
        const b = (num & 255) / 255;
        const maxc = Math.max(r, g, b);
        const minc = Math.min(r, g, b);
        const sat = maxc > 0 ? (maxc - minc) / maxc : 0;
        if (sat < 0.08) {
          return { filter: `brightness(${brightness.toFixed(3)})` };
        }
        let hue;
        if (maxc === r) hue = 60 * ((g - b) / (maxc - minc) % 6);
        else if (maxc === g) hue = 60 * ((b - r) / (maxc - minc) + 2);
        else hue = 60 * ((r - g) / (maxc - minc) + 4);
        if (hue < 0) hue += 360;
        const drive = Math.min(1, Math.abs(intensity - ambient) + 0.35);
        const strength = Math.min(1, sat) * drive;
        const sepiaAmt = (0.65 * strength).toFixed(3);
        const saturate = (1 + 2.5 * strength * sat).toFixed(3);
        return {
          filter: `brightness(${brightness.toFixed(3)}) sepia(${sepiaAmt}) hue-rotate(${hue.toFixed(0)}deg) saturate(${saturate})`
        };
      }
    };
    PROCAMP = {
      id: "adjust-procamp",
      kind: "procamp",
      name: "ProcAmp",
      category: "adjust",
      description: "Quick professional amplifier: brightness, contrast, saturation, hue rotation.",
      controls: [
        { key: "brightness", label: "Brightness", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
        { key: "contrast", label: "Contrast", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
        { key: "saturation", label: "Saturation", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
        { key: "hue", label: "Hue Rotate", type: "range", default: 0, min: -180, max: 180, step: 1, unit: "\xB0", animatable: true }
      ],
      buildFilter: (params) => {
        const br = 1 + p(params, "brightness", 0) / 100;
        const co = 1 + p(params, "contrast", 0) / 100;
        const sa = 1 + p(params, "saturation", 0) / 100;
        const hu = p(params, "hue", 0);
        return { filter: `brightness(${br.toFixed(3)}) contrast(${co.toFixed(3)}) saturate(${sa.toFixed(3)}) hue-rotate(${hu}deg)` };
      }
    };
    CAMERA_BLUR = {
      id: "blur-camera",
      kind: "camera-blur",
      name: "Camera Blur",
      category: "blur-sharpen",
      description: "Realistic lens blur simulation for depth-of-field effects.",
      controls: [
        { key: "blurPercent", label: "Blur Percent", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const v = p(params, "blurPercent", 0) * 0.3;
        return { filter: `blur(${v.toFixed(1)}px)` };
      }
    };
    DIRECTIONAL_BLUR = {
      id: "blur-directional",
      kind: "directional-blur",
      name: "Directional Blur",
      category: "blur-sharpen",
      description: "Blurs in a single direction to simulate motion.",
      controls: [
        { key: "angle", label: "Angle", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "\xB0", animatable: true },
        { key: "blurLength", label: "Blur Length", type: "range", default: 10, min: 0, max: 200, step: 1, unit: "px", animatable: true }
      ],
      executionProfile: EXECUTION_PROFILES.webgl,
      buildFilter: (params) => {
        const len = p(params, "blurLength", 10);
        const angle = p(params, "angle", 0);
        return {
          filter: `blur(${(len * 0.3).toFixed(1)}px)`,
          style: { transform: `rotate(${angle}deg) scaleX(${1 + len * 0.02}) rotate(-${angle}deg)` }
        };
      }
    };
    GAUSSIAN_BLUR = {
      id: "blur-gaussian",
      kind: "gaussian-blur",
      name: "Gaussian Blur",
      category: "blur-sharpen",
      description: "Classic smooth Gaussian blur. Use for backgrounds, censoring or soft focus.",
      controls: [
        { key: "bluriness", label: "Bluriness", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "px", animatable: true },
        { key: "dimensions", label: "Dimensions", type: "select", default: "both", options: [{ label: "Both", value: "both" }, { label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] },
        { key: "repeatEdgePixels", label: "Repeat Edge Pixels", type: "toggle", default: true }
      ],
      buildFilter: (params) => {
        const v = p(params, "bluriness", 0);
        return { filter: `blur(${v}px)` };
      },
      executionProfile: EXECUTION_PROFILES.webgl
    };
    SHARPEN = {
      id: "blur-sharpen",
      kind: "sharpen",
      name: "Sharpen",
      category: "blur-sharpen",
      description: "Enhances edge definition using the same Laplacian kernel as Lumetri sharpening.",
      controls: [
        { key: "sharpenAmount", label: "Amount", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true }
      ],
      // GPU-only: uses the same Laplacian kernel as the Lumetri sharpen pass
      buildFilter: () => ({ filter: "" }),
      executionProfile: EXECUTION_PROFILES.webgl
    };
    UNSHARP_MASK = {
      id: "blur-unsharp-mask",
      kind: "unsharp-mask",
      name: "Unsharp Mask",
      category: "blur-sharpen",
      description: "Professional sharpening with amount, radius and threshold controls.",
      controls: [
        { key: "amount", label: "Amount", type: "range", default: 0, min: 0, max: 500, step: 1, unit: "%", animatable: true },
        { key: "radius", label: "Radius", type: "range", default: 1, min: 0.1, max: 64, step: 0.1, unit: "px", animatable: true },
        { key: "threshold", label: "Threshold", type: "range", default: 0, min: 0, max: 255, step: 1, animatable: true }
      ],
      buildFilter: (params) => {
        const amount = p(params, "amount", 0) / 100;
        const contrast = 1 + amount * 0.3;
        return { filter: `contrast(${contrast.toFixed(3)})` };
      }
    };
    INVERT = {
      id: "channel-invert",
      kind: "invert",
      name: "Invert",
      category: "channel",
      description: "Inverts all colors for a negative film look or stylized output.",
      controls: [
        { key: "invertAmount", label: "Invert", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const v = p(params, "invertAmount", 100) / 100;
        return { filter: `invert(${v.toFixed(2)})` };
      }
    };
    ASC_CDL = {
      id: "cc-asc-cdl",
      kind: "asc-cdl",
      name: "ASC CDL",
      category: "color-correction",
      description: "Industry-standard color decision list: Slope (gain), Offset (lift), Power (gamma), Saturation.",
      controls: [
        { key: "slopeR", label: "Slope R", type: "range", default: 1, min: 0, max: 4, step: 0.01, animatable: true },
        { key: "slopeG", label: "Slope G", type: "range", default: 1, min: 0, max: 4, step: 0.01, animatable: true },
        { key: "slopeB", label: "Slope B", type: "range", default: 1, min: 0, max: 4, step: 0.01, animatable: true },
        { key: "offsetR", label: "Offset R", type: "range", default: 0, min: -0.25, max: 0.25, step: 0.01, animatable: true },
        { key: "offsetG", label: "Offset G", type: "range", default: 0, min: -0.25, max: 0.25, step: 0.01, animatable: true },
        { key: "offsetB", label: "Offset B", type: "range", default: 0, min: -0.25, max: 0.25, step: 0.01, animatable: true },
        { key: "powerR", label: "Power R", type: "range", default: 1, min: 0.1, max: 4, step: 0.01, animatable: true },
        { key: "powerG", label: "Power G", type: "range", default: 1, min: 0.1, max: 4, step: 0.01, animatable: true },
        { key: "powerB", label: "Power B", type: "range", default: 1, min: 0.1, max: 4, step: 0.01, animatable: true },
        { key: "power", label: "Power (Legacy)", type: "range", default: 1, min: 0.1, max: 4, step: 0.01, animatable: true, description: "Legacy: use powerR/G/B for new projects" },
        { key: "saturation", label: "Saturation", type: "range", default: 1, min: 0, max: 4, step: 0.01, animatable: true }
      ],
      buildFilter: (params) => {
        return { filter: "" };
      },
      executionProfile: EXECUTION_PROFILES.webgl
    };
    BRIGHTNESS_CONTRAST = {
      id: "cc-brightness-contrast",
      kind: "brightness-contrast",
      name: "Brightness & Contrast",
      category: "color-correction",
      description: "Simple brightness and contrast tonal adjustments.",
      controls: [
        { key: "brightness", label: "Brightness", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
        { key: "contrast", label: "Contrast", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true }
      ],
      buildFilter: (params) => {
        const br = 1 + p(params, "brightness", 0) / 100;
        const co = 1 + p(params, "contrast", 0) / 100;
        return { filter: `brightness(${br.toFixed(3)}) contrast(${co.toFixed(3)})` };
      },
      executionProfile: EXECUTION_PROFILES.webgl
    };
    COLOR_BALANCE = {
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
        { key: "preserveLuminosity", label: "Preserve Luminosity", type: "toggle", default: true }
      ],
      buildFilter: (params) => {
        const hasAnyAdjustment = p(params, "shadowRed", 0) !== 0 || p(params, "shadowGreen", 0) !== 0 || p(params, "shadowBlue", 0) !== 0 || p(params, "midtoneRed", 0) !== 0 || p(params, "midtoneGreen", 0) !== 0 || p(params, "midtoneBlue", 0) !== 0 || p(params, "highlightRed", 0) !== 0 || p(params, "highlightGreen", 0) !== 0 || p(params, "highlightBlue", 0) !== 0;
        if (!hasAnyAdjustment) {
          return { filter: "" };
        }
        const shadowAvg = (Math.abs(p(params, "shadowRed", 0)) + Math.abs(p(params, "shadowGreen", 0)) + Math.abs(p(params, "shadowBlue", 0))) / 3;
        const midtoneAvg = (Math.abs(p(params, "midtoneRed", 0)) + Math.abs(p(params, "midtoneGreen", 0)) + Math.abs(p(params, "midtoneBlue", 0))) / 3;
        const highlightAvg = (Math.abs(p(params, "highlightRed", 0)) + Math.abs(p(params, "highlightGreen", 0)) + Math.abs(p(params, "highlightBlue", 0))) / 3;
        const maxOffset = Math.max(shadowAvg, midtoneAvg, highlightAvg);
        if (maxOffset === 0) return { filter: "" };
        const contrast = 1 + maxOffset * 3e-3;
        const brightness = 1 + (midtoneAvg - maxOffset) * 1e-3;
        const parts = [];
        if (Math.abs(contrast - 1) > 1e-3) parts.push(`contrast(${contrast.toFixed(3)})`);
        if (Math.abs(brightness - 1) > 1e-3) parts.push(`brightness(${brightness.toFixed(3)})`);
        return { filter: parts.join(" ") || "" };
      },
      executionProfile: EXECUTION_PROFILES.webgl
    };
    LUMETRI_COLOR = {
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
          { label: "RED Log", value: "red-log" }
        ] },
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
          { label: "Cool", value: "cool" }
        ] },
        { key: "creative.colorSpace", label: "Color Space", type: "select", default: "rec709", options: [
          { label: "Rec.709", value: "rec709" },
          { label: "Rec.2020", value: "rec2020" },
          { label: "P3 DCI", value: "p3-dci" },
          { label: "P3 D65", value: "p3-d65" },
          { label: "sRGB", value: "srgb" }
        ] },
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
        { key: "hslSecondary.correction.showMask", label: "Show Mask", type: "toggle", default: false },
        { key: "hslSecondary.correction.colorOrGray", label: "Color/Gray", type: "select", default: "color", options: [{ label: "Color", value: "color" }, { label: "Gray", value: "gray" }, { label: "Colored", value: "colored" }] },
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
        { key: "vignette.feather", label: "Feather", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true }
      ],
      buildFilter: (params) => {
        const filters = [];
        const style = {};
        let basicEnabled = p(params, "basicCorrection.enabled", true);
        if (basicEnabled === true && params["basicCorrection.enabled"] === void 0) {
          basicEnabled = params["basicCorrection.enabled"] !== void 0 ? params["basicCorrection.enabled"] : true;
        }
        const creativeEnabled = p(params, "creative.enabled", true);
        const curvesEnabled = p(params, "curves.enabled", true);
        const colorWheelsEnabled = p(params, "colorWheelsAndMatch.enabled", true);
        const hslSecondaryEnabled = p(params, "hslSecondary.enabled", true);
        const vignetteEnabled = p(params, "vignette.enabled", true);
        const maskEnabled = p(params, "mask.enabled", false);
        if (Object.keys(params).length === 0) {
          filters.push("sepia(0.3)");
          filters.push("saturate(1.1)");
          return { filter: filters.join(" "), style };
        }
        if (basicEnabled) {
          const nestedTemp = params.basicCorrection?.whiteBalance?.temperature;
          const wbTemp = nestedTemp !== void 0 ? nestedTemp : p(params, "basicCorrection.whiteBalance.temperature", 0);
          const wbTint = p(params, "basicCorrection.whiteBalance.tint", 0);
          const wbSat = p(params, "basicCorrection.whiteBalance.saturation", 100);
          const exposure = p(params, "basicCorrection.light.exposure", 0);
          const contrast = p(params, "basicCorrection.light.contrast", 0);
          const highlights = p(params, "basicCorrection.light.highlights", 0);
          const shadows = p(params, "basicCorrection.light.shadows", 0);
          const whites = p(params, "basicCorrection.light.whites", 0);
          const blacks = p(params, "basicCorrection.light.blacks", 0);
          if (wbTemp !== 0) {
            if (wbTemp > 0) {
              filters.push(`sepia(${Math.min(0.95, wbTemp / 90)})`);
              filters.push(`saturate(${1 + wbTemp / 80})`);
            } else {
              filters.push(`hue-rotate(${-Math.abs(wbTemp) * 0.35}deg)`);
              filters.push(`saturate(${1 - Math.abs(wbTemp) / 250})`);
            }
          }
          if (wbTint !== 0) {
            if (wbTint > 0) {
              filters.push(`sepia(${Math.min(0.8, wbTint / 110)})`);
              filters.push(`hue-rotate(${wbTint * 0.1}deg)`);
              filters.push(`saturate(${1 + wbTint / 90})`);
            } else {
              filters.push(`hue-rotate(${-Math.abs(wbTint) * 0.3}deg)`);
              filters.push(`saturate(${1 - Math.abs(wbTint) / 180})`);
            }
          }
          if (wbSat !== 100) {
            filters.push(`saturate(${wbSat / 100})`);
          }
          if (exposure !== 0) {
            filters.push(`brightness(${1 + exposure * 0.15})`);
          }
          if (contrast !== 0) {
            filters.push(`contrast(${1 + contrast / 80})`);
          }
          if (highlights !== 0) {
            if (highlights > 0) {
              filters.push(`brightness(${1 + highlights / 120})`);
              filters.push(`contrast(${1 - highlights / 200})`);
            } else {
              filters.push(`brightness(${1 + Math.abs(highlights) / 80})`);
            }
          }
          if (shadows !== 0) {
            if (shadows > 0) {
              filters.push(`brightness(${1 + shadows / 80})`);
              filters.push(`contrast(${1 - shadows / 150})`);
            } else {
              filters.push(`brightness(${1 + shadows / 100})`);
              filters.push(`contrast(${1 + Math.abs(shadows) / 100})`);
            }
          }
          if (whites !== 0) {
            if (whites > 0) {
              filters.push(`brightness(${1 + whites / 60})`);
            } else {
              filters.push(`brightness(${1 + whites / 100})`);
            }
          }
          if (blacks !== 0) {
            if (blacks > 0) {
              filters.push(`contrast(${1 + blacks / 50})`);
            } else {
              filters.push(`contrast(${1 + blacks / 120})`);
              filters.push(`brightness(${1 + Math.abs(blacks) / 80})`);
            }
          }
        }
        if (creativeEnabled) {
          const look = p(params, "creative.look", "none");
          const intensity = p(params, "creative.intensity", 100);
          const faded = p(params, "creative.adjustments.fadedFilm", 0);
          const sharpen = p(params, "creative.adjustments.sharpen", 0);
          const vibrance = p(params, "creative.adjustments.vibrance", 0);
          const sat = p(params, "creative.adjustments.saturation", 0);
          const intMult = intensity / 100;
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
          if (faded > 0) {
            filters.push(`brightness(${1 + faded * 3e-3})`);
            filters.push(`contrast(${1 - faded * 4e-3})`);
            filters.push(`saturate(${1 - faded * 2e-3})`);
          }
          if (sharpen > 0) {
            filters.push(`contrast(${1 + sharpen / 60})`);
            filters.push(`saturate(${1 + sharpen / 80})`);
          } else if (sharpen < 0) {
            filters.push(`blur(${Math.abs(sharpen) * 0.03}px)`);
          }
          if (vibrance !== 0) {
            if (vibrance > 0) {
              filters.push(`saturate(${1 + vibrance / 40})`);
            } else {
              filters.push(`saturate(${1 + vibrance / 60})`);
            }
          }
          if (sat !== 0) {
            filters.push(`saturate(${1 + sat / 40})`);
          }
          const shadowTint = p(params, "creative.shadowTint", { r: 0, g: 0, b: 0 });
          if (shadowTint && (shadowTint.r > 0 || shadowTint.b > 0)) {
            if (shadowTint.r > 0) filters.push(`sepia(${shadowTint.r / 80})`);
            if (shadowTint.b > 0) filters.push(`hue-rotate(${-shadowTint.b * 0.3}deg)`);
            if (shadowTint.g > 0) filters.push(`saturate(${1 + shadowTint.g / 80})`);
          }
          const highlightTint = p(params, "creative.highlightTint", { r: 0, g: 0, b: 0 });
          if (highlightTint && (highlightTint.r > 0 || highlightTint.b > 0)) {
            if (highlightTint.r > 0) filters.push(`sepia(${highlightTint.r / 100})`);
            if (highlightTint.b > 0) filters.push(`hue-rotate(${-highlightTint.b * 0.25}deg)`);
            if (highlightTint.g > 0) filters.push(`saturate(${1 + highlightTint.g / 100})`);
          }
        }
        if (curvesEnabled) {
          const rgbEnabled = p(params, "curves.rgbCurves.enabled", true);
          const hslEnabled = p(params, "curves.hueSatCurves.enabled", true);
          if (rgbEnabled || hslEnabled) {
            filters.push(`contrast(1.03)`);
            filters.push(`saturate(1.02)`);
          }
        }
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
          if (midAmount !== 0) filters.push(`brightness(${1 + midAmount / 80})`);
          if (shaAmount !== 0) filters.push(`brightness(${1 + shaAmount / 60})`);
          if (highAmount !== 0) {
            filters.push(`brightness(${1 + highAmount / 50})`);
            filters.push(`saturate(${1 + highAmount / 80})`);
          }
          if (shaR > 0) filters.push(`sepia(${shaR / 70})`);
          if (shaB > 0) filters.push(`hue-rotate(${-shaB * 0.2}deg)`);
          if (midR > 0) filters.push(`sepia(${midR / 90})`);
          if (midB > 0) filters.push(`hue-rotate(${-midB * 0.15}deg)`);
          if (highR > 0) filters.push(`sepia(${highR / 80})`);
          if (highB > 0) filters.push(`hue-rotate(${-highB * 0.1}deg)`);
        }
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
        if (vignetteEnabled) {
          const amount = p(params, "vignette.amount", 0);
          const midpoint = p(params, "vignette.midpoint", 50);
          const feather = p(params, "vignette.feather", 50);
          const roundness = p(params, "vignette.roundness", 0);
          if (amount !== 0) {
            const intensity = Math.abs(amount) / 100;
            const start = (100 - midpoint) * 2.5;
            const featherAmt = feather / 100 * 40 + 10;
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
          style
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
        estimatedMemory: 64 * 1024 * 1024
        // 64MB for float textures
      }
    };
    TINT = {
      id: "cc-tint",
      kind: "tint",
      name: "Tint",
      category: "color-correction",
      description: "Maps clip colors between two tones for a stylized duotone grade.",
      controls: [
        { key: "mapBlack", label: "Map Black To", type: "color", default: "#000000" },
        { key: "mapWhite", label: "Map White To", type: "color", default: "#ffffff" },
        { key: "tintAmount", label: "Amount", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const amount = p(params, "tintAmount", 100) / 100;
        return { filter: `grayscale(${amount.toFixed(2)}) sepia(${amount.toFixed(2)})` };
      }
    };
    LENS_DISTORTION = {
      id: "distort-lens",
      kind: "lens-distortion",
      name: "Lens Distortion",
      category: "distort",
      description: "Barrel or pincushion lens distortion for correction or stylization.",
      controls: [
        { key: "curvature", label: "Curvature", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
        { key: "verticalDecentering", label: "Vertical Offset", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
        { key: "horizontalDecentering", label: "Horizontal Offset", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true }
      ],
      buildFilter: (params) => {
        const curv = p(params, "curvature", 0);
        const scale = 1 + curv * 5e-3;
        return { style: { transform: `scale(${scale.toFixed(3)})`, borderRadius: curv > 0 ? `${curv * 0.5}%` : "0%" } };
      }
    };
    MAGNIFY = {
      id: "distort-magnify",
      kind: "magnify",
      name: "Magnify",
      category: "distort",
      description: "Zooms into a circular region to draw focus.",
      controls: [
        { key: "magnification", label: "Magnification", type: "range", default: 100, min: 10, max: 600, step: 1, unit: "%", animatable: true },
        { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
        { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
        { key: "size", label: "Size", type: "range", default: 100, min: 1, max: 500, step: 1, unit: "px", animatable: true }
      ],
      buildFilter: (params) => {
        const mag = p(params, "magnification", 100) / 100;
        return { style: { transform: `scale(${mag.toFixed(3)})` } };
      }
    };
    MIRROR = {
      id: "distort-mirror",
      kind: "mirror",
      name: "Mirror",
      category: "distort",
      description: "Reflects the image for symmetry effects.",
      controls: [
        { key: "reflectionAngle", label: "Reflection Angle", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "\xB0", animatable: true }
      ],
      buildFilter: (params) => {
        const angle = p(params, "reflectionAngle", 0);
        const scaleX = angle >= 90 && angle <= 270 ? -1 : 1;
        return { style: { transform: `scaleX(${scaleX})` } };
      }
    };
    OFFSET = {
      id: "distort-offset",
      kind: "offset",
      name: "Offset",
      category: "distort",
      description: "Shifts the image with wrap-around, useful for seamless motion loops.",
      controls: [
        { key: "shiftX", label: "Shift Horizontal", type: "range", default: 0, min: -2e3, max: 2e3, step: 1, unit: "px", animatable: true },
        { key: "shiftY", label: "Shift Vertical", type: "range", default: 0, min: -2e3, max: 2e3, step: 1, unit: "px", animatable: true }
      ],
      buildFilter: (params) => {
        const x = p(params, "shiftX", 0);
        const y = p(params, "shiftY", 0);
        return { style: { transform: `translate(${x}px, ${y}px)` } };
      }
    };
    SPHERIZE = {
      id: "distort-spherize",
      kind: "spherize",
      name: "Spherize",
      category: "distort",
      description: "Bulge effect that wraps the image onto a sphere.",
      controls: [
        { key: "radius", label: "Radius", type: "range", default: 100, min: -100, max: 100, step: 1, unit: "%", animatable: true },
        { key: "mode", label: "Mode", type: "select", default: "normal", options: [{ label: "Normal", value: "normal" }, { label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] }
      ],
      buildFilter: (params) => {
        const r = p(params, "radius", 100);
        const scale = 1 + r * 3e-3;
        return { style: { borderRadius: `${Math.abs(r) * 0.5}%`, transform: `scale(${scale.toFixed(3)})` } };
      }
    };
    TURBULENT_DISPLACE = {
      id: "distort-turbulent",
      kind: "turbulent-displace",
      name: "Turbulent Displace",
      category: "distort",
      description: "Organic warping using turbulence noise. Great for heatwave and glitch looks.",
      controls: [
        { key: "displacement", label: "Amount", type: "range", default: 50, min: 0, max: 500, step: 1, animatable: true },
        { key: "size", label: "Size", type: "range", default: 50, min: 1, max: 200, step: 1, animatable: true },
        { key: "offset", label: "Offset", type: "range", default: 0, min: 0, max: 100, step: 0.1, animatable: true },
        { key: "complexity", label: "Complexity", type: "range", default: 1, min: 1, max: 10, step: 0.5, animatable: true },
        { key: "evolution", label: "Evolution", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "\xB0", animatable: true }
      ],
      buildFilter: (params) => {
        const amt = p(params, "displacement", 50);
        const blur = amt * 0.02;
        return { filter: `blur(${blur.toFixed(1)}px)` };
      }
    };
    TWIRL = {
      id: "distort-twirl",
      kind: "twirl",
      name: "Twirl",
      category: "distort",
      description: "Spiral distortion around the center of the clip.",
      controls: [
        { key: "angle", label: "Angle", type: "range", default: 0, min: -999, max: 999, step: 1, unit: "\xB0", animatable: true },
        { key: "radius", label: "Radius", type: "range", default: 100, min: 0, max: 500, step: 1, unit: "px", animatable: true },
        { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
        { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const angle = p(params, "angle", 0);
        return { style: { transform: `rotate(${(angle * 0.1).toFixed(2)}deg) scale(${1 + Math.abs(angle) * 2e-4})` } };
      }
    };
    WAVE_WARP = {
      id: "distort-wave-warp",
      kind: "wave-warp",
      name: "Wave Warp",
      category: "distort",
      description: "Wave distortion for water ripples, glitch effects or organic motion.",
      controls: [
        { key: "waveType", label: "Wave Type", type: "select", default: "sine", options: [{ label: "Sine", value: "sine" }, { label: "Square", value: "square" }, { label: "Triangle", value: "triangle" }, { label: "Noise", value: "noise" }] },
        { key: "waveHeight", label: "Wave Height", type: "range", default: 50, min: 0, max: 500, step: 1, unit: "px", animatable: true },
        { key: "waveWidth", label: "Wave Width", type: "range", default: 120, min: 1, max: 1e3, step: 1, unit: "px", animatable: true },
        { key: "direction", label: "Direction", type: "range", default: 90, min: -180, max: 180, step: 1, unit: "\xB0", animatable: true },
        { key: "waveSpeed", label: "Wave Speed", type: "range", default: 1, min: -10, max: 10, step: 0.1, animatable: true },
        { key: "phase", label: "Phase", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "\xB0", animatable: true }
      ],
      buildFilter: (params) => {
        const h = p(params, "waveHeight", 50) * 0.01;
        return { filter: `blur(${h.toFixed(2)}px)` };
      }
    };
    FI_ALPHA_FX = {
      id: "fi-alpha-fx",
      kind: "fi-alpha-fx",
      name: "FI: Alpha FX",
      category: "film-impact-essential",
      description: "Film Impact alpha transparency effect with custom falloff curves.",
      controls: [
        { key: "alpha", label: "Alpha", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "softness", label: "Softness", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true }
      ],
      buildFilter: (params) => {
        const alpha = p(params, "alpha", 100) / 100;
        return { style: { opacity: String(alpha) } };
      }
    };
    FI_BLUR_FX = {
      id: "fi-blur-fx",
      kind: "fi-blur-fx",
      name: "FI: Blur FX",
      category: "film-impact-essential",
      description: "Film Impact smooth blur with GPU-accelerated quality.",
      controls: [
        { key: "amount", label: "Blur Amount", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
        { key: "quality", label: "Quality", type: "select", default: "high", options: [{ label: "Draft", value: "draft" }, { label: "Normal", value: "normal" }, { label: "High", value: "high" }] }
      ],
      buildFilter: (params) => {
        const v = p(params, "amount", 0) * 0.3;
        return { filter: `blur(${v.toFixed(1)}px)` };
      }
    };
    FI_VIGNETTE_FX = {
      id: "fi-vignette-fx",
      kind: "fi-vignette-fx",
      name: "FI: Vignette FX",
      category: "film-impact-essential",
      description: "Adds a cinematic vignette (dark or light) around the clip edges.",
      controls: [
        { key: "amount", label: "Amount", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "midpoint", label: "Midpoint", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "roundness", label: "Roundness", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
        { key: "feather", label: "Feather", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
        { key: "highlight", label: "Highlights", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true }
      ],
      buildFilter: (params) => {
        const amount = p(params, "amount", 50) / 100;
        const mid = p(params, "midpoint", 50) / 100;
        return {
          style: {
            boxShadow: `inset 0 0 ${(mid * 200).toFixed(0)}px ${(amount * 100).toFixed(0)}px rgba(0,0,0,${amount.toFixed(2)})`
          }
        };
      }
    };
    FI_MOSAIC_FX = {
      id: "fi-mosaic-fx",
      kind: "fi-mosaic-fx",
      name: "FI: Mosaic FX",
      category: "film-impact-essential",
      description: "Pixelation / mosaic censoring or stylistic effect.",
      controls: [
        { key: "blockWidth", label: "Block Width", type: "range", default: 20, min: 1, max: 200, step: 1, unit: "px", animatable: true },
        { key: "blockHeight", label: "Block Height", type: "range", default: 20, min: 1, max: 200, step: 1, unit: "px", animatable: true },
        { key: "sharpColors", label: "Sharp Colors", type: "toggle", default: false }
      ],
      buildFilter: (params) => {
        const w = p(params, "blockWidth", 20);
        const scale = 1 / w;
        return {
          style: {
            imageRendering: "pixelated",
            transform: `scale(${scale.toFixed(4)}) scale(${w})`
          }
        };
      }
    };
    FI_ROUNDED_CROP_FX = {
      id: "fi-rounded-crop-fx",
      kind: "fi-rounded-crop-fx",
      name: "FI: Rounded Crop FX",
      category: "film-impact-essential",
      description: "Crops the clip with rounded corners, useful for social media framing.",
      controls: [
        { key: "radius", label: "Corner Radius", type: "range", default: 0, min: 0, max: 50, step: 0.5, unit: "%", animatable: true },
        { key: "feather", label: "Edge Feather", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true }
      ],
      buildFilter: (params) => {
        const r = p(params, "radius", 0);
        return { style: { borderRadius: `${r}%`, overflow: "hidden" } };
      }
    };
    FI_STROKE_FX = {
      id: "fi-stroke-fx",
      kind: "fi-stroke-fx",
      name: "FI: Stroke FX",
      category: "film-impact-essential",
      description: "Adds a coloured stroke/outline around the clip boundary.",
      controls: [
        { key: "size", label: "Stroke Size", type: "range", default: 4, min: 0, max: 50, step: 1, unit: "px", animatable: true },
        { key: "color", label: "Stroke Color", type: "color", default: "#ffffff" },
        { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const size = p(params, "size", 4);
        const color = p(params, "color", "#ffffff");
        const alpha = p(params, "opacity", 100) / 100;
        return { style: { outline: `${size}px solid ${color}`, outlineOffset: `-${size}px`, opacity: String(alpha) } };
      }
    };
    FI_LONG_SHADOW_FX = {
      id: "fi-long-shadow-fx",
      kind: "fi-long-shadow-fx",
      name: "FI: Long Shadow FX",
      category: "film-impact-essential",
      description: "Generates a stylised long flat shadow.",
      controls: [
        { key: "angle", label: "Angle", type: "range", default: 315, min: 0, max: 360, step: 1, unit: "\xB0", animatable: true },
        { key: "length", label: "Length", type: "range", default: 100, min: 0, max: 1e3, step: 1, unit: "px", animatable: true },
        { key: "color", label: "Shadow Color", type: "color", default: "#000000" },
        { key: "opacity", label: "Opacity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const angle = p(params, "angle", 315) * (Math.PI / 180);
        const len = p(params, "length", 100);
        const color = p(params, "color", "#000000");
        const alpha = p(params, "opacity", 50) / 100;
        const x = Math.cos(angle) * len;
        const y = Math.sin(angle) * len;
        const shadows = [x * 0.33, x * 0.66, x].map((sx, i) => {
          const sy = [y * 0.33, y * 0.66, y][i];
          return `${sx.toFixed(0)}px ${sy.toFixed(0)}px 0 ${color}${Math.round(alpha * (1 - i * 0.25) * 255).toString(16).padStart(2, "0")}`;
        });
        return { filter: `drop-shadow(${shadows.join(") drop-shadow(")})` };
      }
    };
    FI_RGB_SPLIT_FX = {
      id: "fi-rgb-split-fx",
      kind: "fi-rgb-split-fx",
      name: "FI: RGB Split FX",
      category: "film-impact-lights",
      description: "Chromatic aberration / RGB channel split effect.",
      controls: [
        { key: "amount", label: "Amount", type: "range", default: 0, min: 0, max: 50, step: 0.5, unit: "px", animatable: true },
        { key: "angle", label: "Angle", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "\xB0", animatable: true }
      ],
      buildFilter: (params) => {
        const amt = p(params, "amount", 0);
        return { filter: `blur(${amt * 0.05}px) saturate(${1 + amt * 0.02})` };
      }
    };
    FI_EDGE_GLOW_FX = {
      id: "fi-edge-glow-fx",
      kind: "fi-edge-glow-fx",
      name: "FI: Edge Glow FX",
      category: "film-impact-lights",
      description: "Neon glow added to high-contrast edges.",
      controls: [
        { key: "glowRadius", label: "Glow Radius", type: "range", default: 10, min: 0, max: 100, step: 1, unit: "px", animatable: true },
        { key: "glowColor", label: "Glow Color", type: "color", default: "#00ffff" },
        { key: "glowIntensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const r = p(params, "glowRadius", 10);
        const color = p(params, "glowColor", "#00ffff");
        const intensity = p(params, "glowIntensity", 50) / 100;
        return { style: { filter: `drop-shadow(0 0 ${r}px ${color})`, opacity: String(0.5 + intensity * 0.5) } };
      }
    };
    FI_ECHO_GLOW_FX = {
      id: "fi-echo-glow-fx",
      kind: "fi-echo-glow-fx",
      name: "FI: Echo Glow FX",
      category: "film-impact-lights",
      description: "Multi-layered glow with echoing falloff.",
      controls: [
        { key: "layers", label: "Layers", type: "range", default: 3, min: 1, max: 8, step: 1, animatable: false },
        { key: "glowSize", label: "Glow Size", type: "range", default: 20, min: 0, max: 200, step: 1, unit: "px", animatable: true },
        { key: "glowColor", label: "Color", type: "color", default: "#ff6600" },
        { key: "falloff", label: "Falloff", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const size = p(params, "glowSize", 20);
        const color = p(params, "glowColor", "#ff6600");
        const layers = Math.round(p(params, "layers", 3));
        const shadows = Array.from(
          { length: layers },
          (_, i) => `0 0 ${size * (i + 1)}px ${color}`
        ).join(", ");
        return { style: { filter: `drop-shadow(0 0 ${size}px ${color})`, boxShadow: shadows } };
      }
    };
    FI_BOKEH_BLUR_FX = {
      id: "fi-bokeh-blur-fx",
      kind: "fi-bokeh-blur-fx",
      name: "FI: Bokeh Blur FX",
      category: "film-impact-lights",
      description: "Photographic bokeh blur simulating shallow depth of field.",
      controls: [
        { key: "amount", label: "Amount", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "bokehShape", label: "Shape", type: "select", default: "circle", options: [{ label: "Circle", value: "circle" }, { label: "Hexagon", value: "hexagon" }, { label: "Star", value: "star" }] },
        { key: "highlightBoost", label: "Highlight Boost", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true }
      ],
      buildFilter: (params) => {
        const v = p(params, "amount", 0) * 0.2;
        const boost = p(params, "highlightBoost", 0) / 100;
        return { filter: `blur(${v.toFixed(1)}px) brightness(${1 + boost * 0.3})` };
      }
    };
    FI_FOCUS_BLUR_FX = {
      id: "fi-focus-blur-fx",
      kind: "fi-focus-blur-fx",
      name: "FI: Focus Blur FX",
      category: "film-impact-lights",
      description: "Radial blur that keeps center sharp and blurs edges.",
      controls: [
        { key: "amount", label: "Amount", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "centerX", label: "Focus X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
        { key: "centerY", label: "Focus Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
        { key: "focusSize", label: "Focus Size", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const v = p(params, "amount", 0) * 0.1;
        return { filter: `blur(${v.toFixed(1)}px)` };
      }
    };
    FI_GLINT_FX = {
      id: "fi-glint-fx",
      kind: "fi-glint-fx",
      name: "FI: Glint FX",
      category: "film-impact-lights",
      description: "Star-shaped light glint on bright areas.",
      controls: [
        { key: "threshold", label: "Threshold", type: "range", default: 200, min: 0, max: 255, step: 1, animatable: true },
        { key: "length", label: "Glint Length", type: "range", default: 50, min: 0, max: 300, step: 1, unit: "px", animatable: true },
        { key: "rotation", label: "Rotation", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "\xB0", animatable: true },
        { key: "color", label: "Color", type: "color", default: "#ffffff" }
      ],
      buildFilter: (params) => {
        const len = p(params, "length", 50);
        const color = p(params, "color", "#ffffff");
        return { filter: `drop-shadow(0 0 ${(len * 0.1).toFixed(1)}px ${color}) brightness(1.1)` };
      }
    };
    FI_LIGHT_LEAKS_FX = {
      id: "fi-light-leaks-fx",
      kind: "fi-light-leaks-fx",
      name: "FI: Light Leaks FX",
      category: "film-impact-lights",
      description: "Organic light leak overlays in warm or cool tones.",
      controls: [
        { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "warmth", label: "Warmth", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
        { key: "leakStyle", label: "Style", type: "select", default: "warm", options: [{ label: "Warm", value: "warm" }, { label: "Cool", value: "cool" }, { label: "Flare", value: "flare" }] }
      ],
      buildFilter: (params) => {
        const intensity = p(params, "intensity", 50) / 100;
        const warmth = p(params, "warmth", 0);
        const hue = warmth > 0 ? -20 : 180;
        return { filter: `brightness(${1 + intensity * 0.3}) hue-rotate(${hue * (Math.abs(warmth) / 100)}deg) saturate(${1 + intensity * 0.5})` };
      }
    };
    FI_VOLUMETRIC_RAYS_FX = {
      id: "fi-volumetric-rays-fx",
      kind: "fi-volumetric-rays-fx",
      name: "FI: Volumetric Rays FX",
      category: "film-impact-lights",
      description: "God rays / volumetric light shafts emanating from a point.",
      controls: [
        { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "rayLength", label: "Ray Length", type: "range", default: 200, min: 0, max: 1e3, step: 10, unit: "px", animatable: true },
        { key: "sourceX", label: "Source X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
        { key: "sourceY", label: "Source Y", type: "range", default: 10, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
        { key: "color", label: "Ray Color", type: "color", default: "#fff9e6" }
      ],
      buildFilter: (params) => {
        const intensity = p(params, "intensity", 50) / 100;
        return { filter: `brightness(${1 + intensity * 0.4}) blur(${intensity}px)` };
      }
    };
    FI_WONDER_GLOW_FX = {
      id: "fi-wonder-glow-fx",
      kind: "fi-wonder-glow-fx",
      name: "FI: Wonder Glow FX",
      category: "film-impact-lights",
      description: "Dreamy soft glow perfect for music and beauty work.",
      controls: [
        { key: "glowAmount", label: "Glow Amount", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "glowRadius", label: "Glow Radius", type: "range", default: 15, min: 0, max: 100, step: 1, unit: "px", animatable: true },
        { key: "tint", label: "Tint", type: "color", default: "#ffffff" },
        { key: "blendMode", label: "Blend Mode", type: "select", default: "screen", options: [{ label: "Screen", value: "screen" }, { label: "Add", value: "add" }, { label: "Soft Light", value: "soft-light" }] }
      ],
      buildFilter: (params) => {
        const amt = p(params, "glowAmount", 50) / 100;
        const r = p(params, "glowRadius", 15);
        const color = p(params, "tint", "#ffffff");
        return { filter: `blur(${(r * 0.2).toFixed(1)}px) brightness(${1 + amt * 0.3}) drop-shadow(0 0 ${r}px ${color})` };
      }
    };
    FI_CAMERA_SHAKE_FX = {
      id: "fi-camera-shake-fx",
      kind: "fi-camera-shake-fx",
      name: "FI: Camera Shake FX",
      category: "film-impact-motion",
      description: "Simulates handheld or impact camera shake.",
      controls: [
        { key: "intensity", label: "Intensity", type: "range", default: 10, min: 0, max: 100, step: 1, animatable: true },
        { key: "speed", label: "Speed", type: "range", default: 5, min: 0.5, max: 30, step: 0.5, animatable: true },
        { key: "xAmount", label: "X Amount", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "yAmount", label: "Y Amount", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "rotationAmount", label: "Rotation", type: "range", default: 0, min: 0, max: 30, step: 0.5, unit: "\xB0", animatable: true }
      ],
      buildFilter: (params) => {
        const intensity = p(params, "intensity", 10);
        return { style: { transform: `translate(${intensity * 0.05}px, ${intensity * 0.03}px)` } };
      }
    };
    POSTERIZE = {
      id: "stylize-posterize",
      kind: "posterize",
      name: "Posterize",
      category: "stylize",
      description: "Reduces the number of tonal levels in each color channel.",
      controls: [
        { key: "levels", label: "Levels", type: "range", default: 6, min: 2, max: 64, step: 1, animatable: true }
      ],
      buildFilter: (params) => {
        const levels = p(params, "levels", 6);
        const contrast = levels < 32 ? 1 + (32 - levels) * 0.05 : 1;
        return { filter: `contrast(${contrast.toFixed(2)}) saturate(${1 + (32 - levels) * 0.02})` };
      }
    };
    SEPIA = {
      id: "stylize-sepia",
      kind: "sepia",
      name: "Sepia",
      category: "stylize",
      description: "Applies a warm, vintage brown tone to the clip.",
      controls: [
        { key: "amount", label: "Amount", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const v = p(params, "amount", 100) / 100;
        return { filter: `sepia(${v.toFixed(2)})` };
      }
    };
    GLOW = {
      id: "stylize-glow",
      kind: "glow",
      name: "Glow",
      category: "stylize",
      description: "Soft diffuse glow that brightens highlights.",
      controls: [
        { key: "amount", label: "Amount", type: "range", default: 20, min: 0, max: 100, step: 1, unit: "%", animatable: true },
        { key: "radius", label: "Radius", type: "range", default: 10, min: 0, max: 50, step: 1, unit: "px", animatable: true }
      ],
      buildFilter: (params) => {
        const amt = p(params, "amount", 20) / 100;
        const r = p(params, "radius", 10);
        return { filter: `blur(${r * 0.3}px) brightness(${1 + amt * 0.4})` };
      }
    };
    BRIGHTNESS_EFFECT = {
      id: "adjust-brightness",
      kind: "brightness",
      name: "Brightness",
      category: "color-correction",
      description: "Adjusts the overall brightness.",
      controls: [
        { key: "brightness", label: "Brightness", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const br = p(params, "brightness", 100) / 100;
        return { filter: `brightness(${br.toFixed(3)})` };
      },
      executionProfile: EXECUTION_PROFILES.webgl
    };
    CONTRAST_EFFECT = {
      id: "adjust-contrast",
      kind: "contrast",
      name: "Contrast",
      category: "color-correction",
      description: "Adjusts the overall contrast.",
      controls: [
        { key: "contrast", label: "Contrast", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const co = p(params, "contrast", 100) / 100;
        return { filter: `contrast(${co.toFixed(3)})` };
      },
      executionProfile: EXECUTION_PROFILES.webgl
    };
    SATURATION_EFFECT = {
      id: "adjust-saturation",
      kind: "saturation",
      name: "Saturation",
      category: "color-correction",
      description: "Adjusts the color saturation.",
      controls: [
        { key: "saturation", label: "Saturation", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true }
      ],
      buildFilter: (params) => {
        const sat = p(params, "saturation", 100) / 100;
        return { filter: `saturate(${sat.toFixed(3)})` };
      },
      executionProfile: EXECUTION_PROFILES.webgl
    };
    DISABLED_EFFECT_CATEGORIES = /* @__PURE__ */ new Set([
      "film-impact-essential",
      "film-impact-lights",
      "film-impact-motion",
      "film-impact-tools",
      "distort",
      "stylize"
    ]);
    VIDEO_EFFECTS = [
      EXTRACT,
      LEVELS,
      LIGHTING_EFFECTS,
      PROCAMP,
      CAMERA_BLUR,
      DIRECTIONAL_BLUR,
      GAUSSIAN_BLUR,
      SHARPEN,
      UNSHARP_MASK,
      INVERT,
      ASC_CDL,
      BRIGHTNESS_EFFECT,
      CONTRAST_EFFECT,
      SATURATION_EFFECT,
      BRIGHTNESS_CONTRAST,
      COLOR_BALANCE,
      LUMETRI_COLOR,
      TINT,
      LENS_DISTORTION,
      MAGNIFY,
      MIRROR,
      OFFSET,
      SPHERIZE,
      TURBULENT_DISPLACE,
      TWIRL,
      WAVE_WARP,
      FI_ALPHA_FX,
      FI_BLUR_FX,
      FI_VIGNETTE_FX,
      FI_MOSAIC_FX,
      FI_ROUNDED_CROP_FX,
      FI_STROKE_FX,
      FI_LONG_SHADOW_FX,
      FI_RGB_SPLIT_FX,
      FI_EDGE_GLOW_FX,
      FI_ECHO_GLOW_FX,
      FI_BOKEH_BLUR_FX,
      FI_FOCUS_BLUR_FX,
      FI_GLINT_FX,
      FI_LIGHT_LEAKS_FX,
      FI_VOLUMETRIC_RAYS_FX,
      FI_WONDER_GLOW_FX,
      FI_CAMERA_SHAKE_FX,
      POSTERIZE,
      SEPIA,
      GLOW
    ];
    DISABLED_EFFECT_KINDS = new Set(
      VIDEO_EFFECTS.filter((e) => DISABLED_EFFECT_CATEGORIES.has(e.category)).map((e) => e.kind)
    );
  }
});

// src/features/editor/utils/debug-logger.ts
var ENABLED = true;
var _frameCount = 0;
var _lastFrameTime = 0;
var _callCounts = {};
var _onceSeen = /* @__PURE__ */ new Set();
function dbgOnce(category, message, data) {
  if (!ENABLED) return;
  const key = `${category}:${message}`;
  if (_onceSeen.has(key)) return;
  _onceSeen.add(key);
  console.log(`[VideoDebug:${category}] (once) ${message}`, data ?? "");
}
function dbg(category, message, data) {
  if (!ENABLED) return;
  const ts = performance.now().toFixed(1);
  const frame = _frameCount;
  const isCritical = message.includes("PATH SWITCH") || message.includes("NO ACTIVE CLIPS") || message.includes("FRAME SKIP") || message.includes("BOUNDARY") || message.includes("FAILED") || message.includes("ERROR") || message.includes("BLACK SCREEN");
  if (isCritical) {
    console.warn(
      `[VideoDebug:${category}] [F${frame} @${ts}ms] ${message}`,
      data ?? ""
    );
  } else {
    console.log(
      `[VideoDebug:${category}] [F${frame} @${ts}ms] ${message}`,
      data ?? ""
    );
  }
}
function dumpPipelineState() {
  if (!ENABLED) return;
  console.group("[VideoDebug] Pipeline State Summary");
  console.log("Frame count:", _frameCount);
  console.log("Last frame time:", _lastFrameTime.toFixed(1) + "ms");
  console.groupEnd();
}
if (typeof window !== "undefined") {
  window.__videoDebug = {
    dump: dumpPipelineState,
    frameCount: () => _frameCount,
    clear: () => {
      Object.keys(_callCounts).forEach((k) => delete _callCounts[k]);
      _onceSeen.clear();
      console.log("[VideoDebug] Cleared all throttled/once logs");
    }
  };
  console.warn("[VideoDebug] \u2705 Debug logging ACTIVE \u2014 filter console by [VideoDebug]");
  console.warn("[VideoDebug] Frame skip detection: gap >33ms = skip, >50ms = large skip");
}

// src/features/editor/player/playback-resource-counters.ts
var _raf = /* @__PURE__ */ new Set();
var _storeListeners = 0;
var _rafPatched = false;
function patchRaf() {
  if (_rafPatched || typeof window === "undefined") return;
  const w = window;
  const origRaf = w.requestAnimationFrame?.bind(w);
  const origCancel = w.cancelAnimationFrame?.bind(w);
  if (typeof origRaf !== "function") return;
  w.requestAnimationFrame = function(cb) {
    const h = origRaf(function(t) {
      _raf.delete(h);
      return cb.call(this, t);
    });
    if (typeof h === "number") _raf.add(h);
    return h;
  };
  if (typeof origCancel === "function") {
    w.cancelAnimationFrame = function(h) {
      if (typeof h === "number") _raf.delete(h);
      origCancel(h);
    };
  }
  _rafPatched = true;
}
function setStoreListeners(n) {
  _storeListeners = n;
}
if (typeof window !== "undefined") patchRaf();

// src/features/editor/engine/transition-overlap.ts
function computeAvailableOutgoingHandle(clip) {
  const playbackRate = Math.max(
    0.0625,
    clip.details?.playbackRate || 1
  );
  const sourceVisibleEnd = clip.trim.from + (clip.display.to - clip.display.from) * playbackRate;
  const sourceAvailable = clip.trim.to - sourceVisibleEnd;
  return Math.max(0, sourceAvailable / playbackRate);
}
function computeAvailableIncomingHandle(clip) {
  const playbackRate = Math.max(
    0.0625,
    clip.details?.playbackRate || 1
  );
  const sourceAvailable = clip.trim.from;
  return Math.max(0, sourceAvailable / playbackRate);
}
function clampTransitionDuration(requestedMs, placement, alignment, leftHandleMs, rightHandleMs, clipDisplayDurationMs) {
  if (placement === "IN" || placement === "OUT") {
    if (clipDisplayDurationMs <= 0) return 0;
    return Math.max(0, Math.min(requestedMs, clipDisplayDurationMs));
  }
  const { effectiveLeft, effectiveRight } = getEffectiveTransitionSources(
    placement,
    alignment,
    leftHandleMs,
    rightHandleMs,
    clipDisplayDurationMs
  );
  switch (alignment) {
    case "center": {
      const maxForCenter = 2 * Math.min(effectiveLeft, effectiveRight);
      return Math.max(0, Math.min(requestedMs, maxForCenter));
    }
    case "start":
      return Math.max(0, Math.min(requestedMs, effectiveRight));
    case "end":
      return Math.max(0, Math.min(requestedMs, effectiveLeft));
    default:
      return Math.max(0, Math.min(requestedMs, Math.min(effectiveLeft, effectiveRight)));
  }
}
function getEffectiveTransitionSources(placement, alignment, leftHandleMs, rightHandleMs, clipDisplayDurationMs) {
  if (placement === "IN" || placement === "OUT") {
    return {
      effectiveLeft: clipDisplayDurationMs,
      effectiveRight: clipDisplayDurationMs,
      isRenderable: clipDisplayDurationMs > 0
    };
  }
  switch (alignment) {
    case "center": {
      const effectiveLeft = leftHandleMs > 0 ? leftHandleMs : clipDisplayDurationMs;
      const effectiveRight = rightHandleMs > 0 ? rightHandleMs : clipDisplayDurationMs;
      return {
        effectiveLeft,
        effectiveRight,
        isRenderable: effectiveLeft > 0 && effectiveRight > 0
      };
    }
    case "start":
      return {
        effectiveLeft: Number.POSITIVE_INFINITY,
        effectiveRight: rightHandleMs,
        isRenderable: rightHandleMs > 0
      };
    case "end":
      return {
        effectiveLeft: leftHandleMs,
        effectiveRight: Number.POSITIVE_INFINITY,
        isRenderable: leftHandleMs > 0
      };
    default:
      return {
        effectiveLeft: leftHandleMs,
        effectiveRight: rightHandleMs,
        isRenderable: leftHandleMs > 0 && rightHandleMs > 0
      };
  }
}

// src/features/editor/engine/trim-logic.ts
var MIN_CLIP_MS = 100;
function isSyntheticClip(clip) {
  return clip.type === "text" || clip.type === "caption";
}
function hardBoundsMs(clip) {
  if (isSyntheticClip(clip))
    return [Number.NEGATIVE_INFINITY, Number.POSITIVE_INFINITY];
  const end = Math.max(
    (clip.sourceDuration ?? (clip.trim.to - clip.trim.from) / 1e3) * 1e3,
    clip.trim.to,
    clip.trim.from + MIN_CLIP_MS
  );
  return [0, end];
}
function softBoundsMs(clip) {
  if (isSyntheticClip(clip) && clip.insertionOut == null) {
    return [
      clip.insertionIn ?? Number.NEGATIVE_INFINITY,
      Number.POSITIVE_INFINITY
    ];
  }
  const hi = clip.insertionOut ?? hardBoundsMs(clip)[1];
  const lo = clip.insertionIn ?? 0;
  return [lo, hi];
}
function clampTrim(trim, lo, hi) {
  const to = Math.min(Math.max(trim.to, trim.from + MIN_CLIP_MS), hi);
  const from = Math.min(Math.max(trim.from, lo), to - MIN_CLIP_MS);
  return { from, to: Math.max(to, from + MIN_CLIP_MS) };
}
function computeTrimEdge(clips, transitions, payload) {
  const clip = clips[payload.clipId];
  if (!clip) return { clips: {}, transitions: {}, removedTransitionIds: [] };
  const bounds = payload.recovery === "full" ? hardBoundsMs(clip) : softBoundsMs(clip);
  const anchorLeft = payload.edge === "right";
  let from;
  let to;
  if (payload.edge === "left") {
    from = clampTrim({ from: payload.newTrim.from, to: clip.trim.to }, bounds[0], bounds[1]).from;
    to = clip.trim.to;
  } else {
    to = clampTrim({ from: clip.trim.from, to: payload.newTrim.to }, bounds[0], bounds[1]).to;
    from = clip.trim.from;
  }
  let newDuration = Math.max(MIN_CLIP_MS, to - from);
  let newDisplay;
  if (anchorLeft) {
    newDisplay = { from: clip.display.from, to: clip.display.from + newDuration };
  } else {
    const maxWindow = clip.display.to;
    if (newDuration > maxWindow) {
      newDuration = Math.max(MIN_CLIP_MS, maxWindow);
      const re = clampTrim({ from: to - newDuration, to }, bounds[0], bounds[1]);
      from = re.from;
      to = re.to;
      newDuration = to - from;
    }
    newDisplay = { from: clip.display.to - newDuration, to: clip.display.to };
  }
  const updatedClips = {
    [clip.id]: { ...clip, trim: { from, to }, display: newDisplay }
  };
  const delta = newDisplay.to - clip.display.to;
  const linkGroup = clip.linkGroupId;
  if (linkGroup) {
    for (const other of Object.values(clips)) {
      if (other.id === clip.id || other.linkGroupId !== linkGroup) continue;
      const b = payload.recovery === "full" ? hardBoundsMs(other) : softBoundsMs(other);
      let ofrom;
      let oto;
      let owin;
      let odisp;
      if (payload.edge === "left") {
        ofrom = clampTrim({ from: other.trim.from + delta, to: other.trim.to }, b[0], b[1]).from;
        oto = other.trim.to;
      } else {
        oto = clampTrim({ from: other.trim.from, to: other.trim.to + delta }, b[0], b[1]).to;
        ofrom = other.trim.from;
      }
      owin = Math.max(MIN_CLIP_MS, oto - ofrom);
      if (anchorLeft) {
        odisp = { from: other.display.from, to: other.display.from + owin };
      } else {
        const maxW = other.display.to;
        if (owin > maxW) {
          owin = Math.max(MIN_CLIP_MS, maxW);
          const re = clampTrim({ from: oto - owin, to: oto }, b[0], b[1]);
          ofrom = re.from;
          oto = re.to;
          owin = oto - ofrom;
        }
        odisp = { from: other.display.to - owin, to: other.display.to };
      }
      updatedClips[other.id] = { ...other, trim: { from: ofrom, to: oto }, display: odisp };
    }
  }
  if (payload.ripple && delta !== 0) {
    const anchor = clip.display.to;
    for (const other of Object.values(clips)) {
      if (updatedClips[other.id]) continue;
      if (other.display.from < anchor) continue;
      const oDur = other.display.to - other.display.from;
      const oFrom = Math.max(0, other.display.from + delta);
      updatedClips[other.id] = {
        ...other,
        display: { from: oFrom, to: oFrom + oDur }
      };
    }
  }
  const touchedIds = new Set(Object.keys(updatedClips));
  const updatedTransitions = {};
  const removedTransitionIds = [];
  for (const tr of Object.values(transitions)) {
    if (!tr) continue;
    const involves = touchedIds.has(tr.outgoingClipId) || tr.incomingClipId != null && touchedIds.has(tr.incomingClipId);
    if (!involves) continue;
    const outgoing = updatedClips[tr.outgoingClipId] ?? clips[tr.outgoingClipId];
    const incoming = tr.incomingClipId != null ? updatedClips[tr.incomingClipId] ?? clips[tr.incomingClipId] : null;
    if (!outgoing) continue;
    const leftHandle = computeAvailableOutgoingHandle(outgoing);
    const rightHandle = incoming ? computeAvailableIncomingHandle(incoming) : 0;
    const clipDur = outgoing.display.to - outgoing.display.from;
    const clampedDur = clampTransitionDuration(
      tr.durationMs,
      tr.placement,
      tr.alignment,
      leftHandle,
      rightHandle,
      clipDur
    );
    if (clampedDur < MIN_CLIP_MS) {
      removedTransitionIds.push(tr.id);
    } else if (clampedDur < tr.durationMs) {
      updatedTransitions[tr.id] = { ...tr, durationMs: clampedDur };
    }
  }
  return { clips: updatedClips, transitions: updatedTransitions, removedTransitionIds };
}

// src/features/editor/engine/ripple-delete/intervals.ts
function normalizeIntervals(regions, fps) {
  if (!regions || regions.length === 0) return [];
  let valid = [];
  for (const r of regions) {
    if (typeof r.from !== "number" || typeof r.to !== "number") continue;
    if (!Number.isFinite(r.from) || !Number.isFinite(r.to)) continue;
    let from = r.from;
    let to = r.to;
    if (from > to) {
      const t = from;
      from = to;
      to = t;
    }
    if (from >= to) continue;
    valid.push({ from, to });
  }
  if (valid.length === 0) return [];
  if (fps && fps > 0) {
    const frame = 1e3 / fps;
    valid = valid.map((r) => {
      const snappedFrom = Math.round(r.from / frame) * frame;
      const snappedTo = Math.round(r.to / frame) * frame;
      if (snappedFrom >= snappedTo) return null;
      return { from: snappedFrom, to: snappedTo };
    }).filter(Boolean);
    if (valid.length === 0) return [];
  }
  valid.sort((a, b) => a.from - b.from);
  const merged = [valid[0]];
  for (let i = 1; i < valid.length; i++) {
    const curr = valid[i];
    const last = merged[merged.length - 1];
    if (curr.from <= last.to) {
      last.to = Math.max(last.to, curr.to);
    } else {
      merged.push({ ...curr });
    }
  }
  return merged;
}
function totalRemovedDuration(intervals) {
  let sum = 0;
  for (const r of intervals) sum += r.to - r.from;
  return sum;
}
function displacementAt(pos, intervals) {
  let disp = 0;
  for (const r of intervals) {
    if (r.to <= pos) disp += r.to - r.from;
    else break;
  }
  return disp;
}
function findContainingInterval(pos, intervals) {
  for (const r of intervals) {
    if (pos >= r.from && pos < r.to) return r;
    if (r.from > pos) break;
  }
  return null;
}
function getRetainedSegments(clipFrom, clipTo, intervals) {
  if (intervals.length === 0) return [{ from: clipFrom, to: clipTo }];
  const result = [];
  let cursor = clipFrom;
  for (const r of intervals) {
    if (r.to <= cursor) continue;
    if (r.from >= clipTo) break;
    if (cursor < r.from) {
      result.push({ from: cursor, to: Math.min(r.from, clipTo) });
    }
    cursor = Math.max(cursor, r.to);
    if (cursor >= clipTo) break;
  }
  if (cursor < clipTo) {
    result.push({ from: cursor, to: clipTo });
  }
  return result;
}

// src/features/editor/engine/ripple-delete/scope.ts
function getLinkedClipIds(state, clipId) {
  const clip = state.clips[clipId];
  if (!clip || !clip.linkGroupId) return [clipId];
  const groupId = clip.linkGroupId;
  return Object.values(state.clips).filter((c) => c.linkGroupId === groupId).map((c) => c.id);
}
function resolveScope(state, scope, preserveLinkedSync) {
  const allTracks = Object.values(state.tracks ?? {});
  const warnings = [];
  let explicitTrackIds = [];
  const blockedTrackIds = [];
  if (scope.mode === "all-unlocked") {
    for (const t of allTracks) {
      if (!t) continue;
      if (t.locked) {
        blockedTrackIds.push(t.id);
      } else {
        explicitTrackIds.push(t.id);
      }
    }
  } else {
    const requested = new Set(scope.trackIds ?? []);
    for (const tid of requested) {
      const t = state.tracks[tid];
      if (!t) {
        warnings.push(`Track ${tid} not found \u2014 ignored.`);
        continue;
      }
      if (t.locked) {
        blockedTrackIds.push(t.id);
        warnings.push(`Track ${t.name} is locked and will not be modified.`);
      } else {
        explicitTrackIds.push(t.id);
      }
    }
  }
  const explicitSet = new Set(explicitTrackIds);
  const implicitLinkedTrackIds = [];
  if (preserveLinkedSync) {
    const implicitSet = /* @__PURE__ */ new Set();
    for (const tid of explicitTrackIds) {
      const track = state.tracks[tid];
      if (!track) continue;
      for (const cid of track.clipIds ?? []) {
        const clip = state.clips[cid];
        if (!clip?.linkGroupId) continue;
        const linkedIds = getLinkedClipIds(state, cid);
        for (const lid of linkedIds) {
          if (lid === cid) continue;
          const linkedClip = state.clips[lid];
          if (!linkedClip) continue;
          const linkedTrackId = linkedClip.trackId;
          if (explicitSet.has(linkedTrackId)) continue;
          if (implicitSet.has(linkedTrackId)) continue;
          const linkedTrack = state.tracks[linkedTrackId];
          if (!linkedTrack) continue;
          if (linkedTrack.locked) {
            if (!blockedTrackIds.includes(linkedTrackId)) {
              blockedTrackIds.push(linkedTrackId);
              warnings.push(
                `Linked track ${linkedTrack.name} is locked and cannot follow ripple \u2014 linked sync will be broken for clips on ${linkedTrack.name}.`
              );
            }
            continue;
          }
          implicitSet.add(linkedTrackId);
        }
      }
    }
    implicitLinkedTrackIds.push(...implicitSet);
    if (implicitLinkedTrackIds.length > 0) {
      const names = implicitLinkedTrackIds.map((id) => state.tracks[id]?.name ?? id).join(", ");
      warnings.push(`Linked tracks ${names} will also be modified to preserve A/V sync.`);
    }
  }
  const effectiveTrackIds = [...explicitTrackIds, ...implicitLinkedTrackIds];
  return {
    explicitTrackIds,
    implicitLinkedTrackIds,
    blockedTrackIds,
    effectiveTrackIds,
    warnings
  };
}

// src/features/editor/engine/ripple-delete/ui-state.ts
function computePlayheadTo(playheadTime, intervals) {
  if (intervals.length === 0) return playheadTime;
  const inside = findContainingInterval(playheadTime, intervals);
  if (inside) {
    const dispBefore = displacementAt(inside.from, intervals);
    return Math.max(0, inside.from - dispBefore);
  }
  const disp = displacementAt(playheadTime, intervals);
  return Math.max(0, playheadTime - disp);
}
function computeMarkerDeltas(markers, intervals) {
  const deltas = [];
  for (const m of markers) {
    const inside = findContainingInterval(m.timeMs, intervals);
    let newTime;
    if (inside) {
      const dispBefore = displacementAt(inside.from, intervals);
      newTime = Math.max(0, inside.from - dispBefore);
    } else {
      newTime = Math.max(0, m.timeMs - displacementAt(m.timeMs, intervals));
    }
    let newEnd;
    if (m.endTimeMs != null) {
      const insideEnd = findContainingInterval(m.endTimeMs, intervals);
      if (insideEnd) {
        const d = displacementAt(insideEnd.from, intervals);
        newEnd = Math.max(newTime, insideEnd.from - d);
      } else {
        newEnd = Math.max(newTime, m.endTimeMs - displacementAt(m.endTimeMs, intervals));
      }
      if (newEnd <= newTime) newEnd = void 0;
    }
    if (newTime !== m.timeMs || newEnd !== m.endTimeMs) {
      deltas.push({ markerId: m.id, newTimeMs: newTime, newEndTimeMs: newEnd });
    }
  }
  return deltas;
}

// src/features/editor/engine/ripple-delete/transitions.ts
function transitionIntervalMs(placement, alignment, durationMs, outgoing, incoming) {
  if (placement === "IN") {
    return { start: outgoing.display.from, end: outgoing.display.from + durationMs };
  }
  if (placement === "OUT") {
    return { start: outgoing.display.to - durationMs, end: outgoing.display.to };
  }
  const cut = outgoing.display.to;
  if (alignment === "start") return { start: cut, end: cut + durationMs };
  if (alignment === "end") return { start: cut - durationMs, end: cut };
  const half = durationMs / 2;
  return { start: cut - half, end: cut + half };
}
function planTransitions(transitions, clips, updatedClips, deletedClipIds, newClipsMap, intervals) {
  const removedIds = [];
  const updated = {};
  const getPostClip = (id) => {
    if (deletedClipIds.has(id)) return null;
    if (updatedClips.has(id)) return updatedClips.get(id);
    const c = clips[id];
    if (!c) return null;
    return c;
  };
  for (const tr of Object.values(transitions)) {
    if (!tr) continue;
    if (deletedClipIds.has(tr.outgoingClipId) || tr.incomingClipId && deletedClipIds.has(tr.incomingClipId)) {
      removedIds.push(tr.id);
      continue;
    }
    const outgoingOrig = clips[tr.outgoingClipId];
    if (!outgoingOrig) {
      removedIds.push(tr.id);
      continue;
    }
    const incomingOrig = tr.incomingClipId ? clips[tr.incomingClipId] : null;
    const origInterval = transitionIntervalMs(
      tr.placement,
      tr.alignment,
      tr.durationMs,
      outgoingOrig,
      incomingOrig ?? void 0
    );
    const whollyInside = intervals.some(
      (r) => origInterval.start >= r.from && origInterval.end <= r.to
    );
    if (whollyInside) {
      removedIds.push(tr.id);
      continue;
    }
    const outgoingPost = getPostClip(tr.outgoingClipId);
    const incomingPost = tr.incomingClipId ? getPostClip(tr.incomingClipId) : null;
    const outgoingIsSplitOriginal = deletedClipIds.has(tr.outgoingClipId) && !updatedClips.has(tr.outgoingClipId);
    const incomingIsSplitOriginal = tr.incomingClipId ? deletedClipIds.has(tr.incomingClipId) && !updatedClips.has(tr.incomingClipId) : false;
    if (outgoingIsSplitOriginal || incomingIsSplitOriginal) {
      removedIds.push(tr.id);
      continue;
    }
    const involvesModified = updatedClips.has(tr.outgoingClipId) || tr.incomingClipId != null && updatedClips.has(tr.incomingClipId);
    if (!involvesModified) continue;
    if (!outgoingPost) {
      removedIds.push(tr.id);
      continue;
    }
    const leftHandle = computeAvailableOutgoingHandle(outgoingPost);
    const rightHandle = incomingPost ? computeAvailableIncomingHandle(incomingPost) : 0;
    const clipDur = outgoingPost.display.to - outgoingPost.display.from;
    const clamped = clampTransitionDuration(
      tr.durationMs,
      tr.placement,
      tr.alignment,
      leftHandle,
      rightHandle,
      clipDur
    );
    if (clamped < MIN_CLIP_MS) {
      removedIds.push(tr.id);
    } else if (clamped < tr.durationMs) {
      updated[tr.id] = { ...tr, durationMs: clamped };
    }
  }
  return { removedIds, updated };
}

// src/features/editor/engine/ripple-delete/plan.ts
function nanoid() {
  if (typeof crypto !== "undefined" && crypto.randomUUID) {
    return crypto.randomUUID().replace(/-/g, "").slice(0, 21);
  }
  return `id_${Date.now()}_${Math.random().toString(36).slice(2, 9)}`;
}
function planRippleDelete(state, operation) {
  const fps = state.sequences[state.rootSequenceId]?.fps ?? 30;
  const regions = normalizeIntervals(operation.regions, fps);
  const preserveLinkedSync = operation.preserveLinkedSync ?? true;
  const scope = resolveScope(state, operation.scope, preserveLinkedSync);
  const blocked = [];
  const warnings = scope.warnings.map((m) => ({ type: "scope", message: m }));
  if (regions.length === 0) {
    return emptyPlan(regions, scope, blocked, warnings, state, operation);
  }
  const effectiveSet = new Set(scope.effectiveTrackIds);
  const blockedSet = new Set(scope.blockedTrackIds);
  for (const tid of scope.blockedTrackIds) {
    const track = state.tracks[tid];
    if (!track) continue;
    const clipsOnTrack = Object.values(state.clips).filter((c) => c.trackId === tid);
    for (const clip of clipsOnTrack) {
      const overlaps = regions.some((r) => clip.display.from < r.to && clip.display.to > r.from);
      if (overlaps) {
        blocked.push({
          type: "protected-track",
          trackId: tid,
          clipId: clip.id,
          message: `Clip ${clip.name} on locked track ${track.name} intersects deletion and will not be modified.`
        });
      }
    }
  }
  const deletes = [];
  const updates = /* @__PURE__ */ new Map();
  const creates = [];
  const splitNewIdsByOriginal = /* @__PURE__ */ new Map();
  const moves = /* @__PURE__ */ new Map();
  const affectedTrackIds = /* @__PURE__ */ new Set();
  let emptyRange = true;
  for (const tid of scope.effectiveTrackIds) {
    const track = state.tracks[tid];
    if (!track) continue;
    const clipsOnTrack = Object.values(state.clips).filter((c) => c.trackId === tid);
    for (const clip of clipsOnTrack) {
      const cid = clip.id;
      const cFrom = clip.display.from;
      const cTo = clip.display.to;
      const retained = getRetainedSegments(cFrom, cTo, regions);
      if (retained.length === 0) {
        deletes.push(cid);
        affectedTrackIds.add(tid);
        emptyRange = false;
        continue;
      }
      if (retained.length === 1) {
        const seg = retained[0];
        const isUnchanged = seg.from === cFrom && seg.to === cTo;
        if (isUnchanged) {
          const disp = displacementAt(cFrom, regions);
          if (disp > 0) {
            const newFrom = Math.max(0, cFrom - disp);
            moves.set(cid, newFrom);
            affectedTrackIds.add(tid);
          }
        } else {
          const disp = displacementAt(seg.from, regions);
          const newDisplay = { from: Math.max(0, seg.from - disp), to: Math.max(0, seg.to - disp) };
          if (newDisplay.to <= newDisplay.from) {
            deletes.push(cid);
            affectedTrackIds.add(tid);
            emptyRange = false;
            continue;
          }
          const rate = getPlaybackRate(clip);
          const tFrom = clip.trim.from;
          const newTrim = {
            from: tFrom + (seg.from - cFrom) * rate,
            to: tFrom + (seg.to - cFrom) * rate
          };
          updates.set(cid, { newDisplay, newTrim });
          affectedTrackIds.add(tid);
          emptyRange = false;
        }
      } else {
        const rate = getPlaybackRate(clip);
        const tFrom = clip.trim.from;
        const newIds = [];
        for (const seg of retained) {
          const disp = displacementAt(seg.from, regions);
          const newDisplay = { from: Math.max(0, seg.from - disp), to: Math.max(0, seg.to - disp) };
          if (newDisplay.to <= newDisplay.from) continue;
          const newTrim = {
            from: tFrom + (seg.from - cFrom) * rate,
            to: tFrom + (seg.to - cFrom) * rate
          };
          const newId = nanoid();
          newIds.push(newId);
          const newClip = {
            ...clip,
            id: newId,
            display: newDisplay,
            trim: newTrim,
            // Name: keep original name for first segment, add suffix for others? Match SPLIT_CLIP behavior.
            name: newIds.length === 1 ? clip.name : `${clip.name} (${newIds.length})`
            // linkGroupId will be re-assigned later via relationships helper if needed
          };
          creates.push(newClip);
        }
        if (newIds.length === 0) {
          deletes.push(cid);
        } else if (newIds.length === 1) {
          const seg = retained[0];
          const disp = displacementAt(seg.from, regions);
          const newDisplay = { from: Math.max(0, seg.from - disp), to: Math.max(0, seg.to - disp) };
          const newTrim = {
            from: tFrom + (seg.from - cFrom) * rate,
            to: tFrom + (seg.to - cFrom) * rate
          };
          updates.set(cid, { newDisplay, newTrim });
          creates.splice(creates.length - 1, 1);
        } else {
          deletes.push(cid);
          splitNewIdsByOriginal.set(cid, newIds);
        }
        affectedTrackIds.add(tid);
        emptyRange = false;
      }
    }
  }
  const hasContentChange = deletes.length > 0 || updates.size > 0 || creates.length > 0;
  if (hasContentChange) emptyRange = false;
  else if (moves.size > 0) emptyRange = true;
  else emptyRange = true;
  const updatedClipsForTransitions = /* @__PURE__ */ new Map();
  for (const [cid, upd] of updates.entries()) {
    const orig = state.clips[cid];
    if (!orig) continue;
    updatedClipsForTransitions.set(cid, { ...orig, display: upd.newDisplay, trim: upd.newTrim });
  }
  for (const [cid, newFrom] of moves.entries()) {
    const orig = state.clips[cid];
    if (!orig) continue;
    const dur = orig.display.to - orig.display.from;
    updatedClipsForTransitions.set(cid, {
      ...orig,
      display: { from: newFrom, to: newFrom + dur }
    });
  }
  const deletedSet = new Set(deletes);
  const newClipsMap = new Map(creates.map((c) => [c.id, c]));
  const transitionPlan = planTransitions(
    state.transitions,
    state.clips,
    updatedClipsForTransitions,
    deletedSet,
    newClipsMap,
    regions
  );
  const playheadTo = computePlayheadTo(state.ui.playheadTime ?? 0, regions);
  const selection = state.ui.selection ?? [];
  const selectionTo = computeSelectionToFromPlan(selection, deletedSet, splitNewIdsByOriginal, state);
  const markers = state.timelineMarkers ?? [];
  const markerDeltas = computeMarkerDeltas(markers, regions);
  const removedMs = totalRemovedDuration(regions);
  const summary = {
    removedMs,
    affectedTracks: affectedTrackIds.size,
    clipsRemoved: deletes.length,
    clipsSplit: splitNewIdsByOriginal.size,
    clipsTrimmed: updates.size,
    clipsMoved: moves.size,
    emptyRange
  };
  const clipVersions = {};
  for (const cid of [...deletes, ...Array.from(updates.keys()), ...Array.from(moves.keys())]) {
    const c = state.clips[cid];
    if (c) clipVersions[cid] = { from: c.display.from, to: c.display.to, trackId: c.trackId };
  }
  for (const cid of splitNewIdsByOriginal.keys()) {
    const c = state.clips[cid];
    if (c) clipVersions[cid] = { from: c.display.from, to: c.display.to, trackId: c.trackId };
  }
  const regionKey = regions.map((r) => `${r.from}-${r.to}`).join(",");
  const validationErrors = [];
  let valid = true;
  for (const r of regions) {
    if (r.from < 0 || r.to <= r.from) {
      validationErrors.push(`Invalid interval ${r.from}-${r.to}`);
      valid = false;
    }
  }
  for (const [cid, upd] of updates.entries()) {
    if (upd.newDisplay.from < 0 || upd.newDisplay.to <= upd.newDisplay.from) {
      validationErrors.push(`Clip ${cid} would have invalid display`);
      valid = false;
    }
    if (upd.newTrim.from < 0 || upd.newTrim.to <= upd.newTrim.from) {
    }
  }
  for (const c of creates) {
    if (c.display.from < 0 || c.display.to <= c.display.from) {
      validationErrors.push(`New clip ${c.id} invalid display`);
      valid = false;
    }
  }
  for (const [cid, newFrom] of moves.entries()) {
    if (newFrom < 0) {
      validationErrors.push(`Clip ${cid} would move to negative position`);
      valid = false;
    }
  }
  for (const b of blocked) {
    if (b.clipId) {
      if (deletedSet.has(b.clipId) || updates.has(b.clipId) || moves.has(b.clipId)) {
        validationErrors.push(`Blocked clip ${b.clipId} would be modified`);
        valid = false;
      }
      if (splitNewIdsByOriginal.has(b.clipId)) {
        validationErrors.push(`Blocked clip ${b.clipId} would be split`);
        valid = false;
      }
    }
  }
  return {
    regions,
    scope,
    deletes,
    updates,
    creates,
    splitNewIdsByOriginal,
    moves,
    transitionRemovedIds: transitionPlan.removedIds,
    transitionUpdated: transitionPlan.updated,
    playheadTo,
    selectionTo,
    markerDeltas,
    blocked,
    warnings,
    summary,
    baseline: { clipVersions, regionKey },
    valid: valid && validationErrors.length === 0,
    validationErrors
  };
}
function emptyPlan(regions, scope, blocked, warnings, state, _op) {
  return {
    regions,
    scope,
    deletes: [],
    updates: /* @__PURE__ */ new Map(),
    creates: [],
    splitNewIdsByOriginal: /* @__PURE__ */ new Map(),
    moves: /* @__PURE__ */ new Map(),
    transitionRemovedIds: [],
    transitionUpdated: {},
    playheadTo: state.ui.playheadTime ?? 0,
    selectionTo: state.ui.selection ?? [],
    markerDeltas: [],
    blocked,
    warnings,
    summary: {
      removedMs: totalRemovedDuration(regions),
      affectedTracks: 0,
      clipsRemoved: 0,
      clipsSplit: 0,
      clipsTrimmed: 0,
      clipsMoved: 0,
      emptyRange: true
    },
    baseline: { clipVersions: {}, regionKey: regions.map((r) => `${r.from}-${r.to}`).join(",") },
    valid: true,
    validationErrors: []
  };
}
function getPlaybackRate(clip) {
  const r = clip.details?.playbackRate;
  if (typeof r === "number" && Number.isFinite(r) && r > 0) return Math.max(0.1, Math.min(4, r));
  return 1;
}
function computeSelectionToFromPlan(selection, deletes, splitNewIdsByOriginal, state) {
  if (!selection || selection.length === 0) return [];
  const result = [];
  for (const id of selection) {
    if (deletes.has(id)) {
      const newIds = splitNewIdsByOriginal.get(id);
      if (newIds && newIds.length > 0) {
        result.push(...newIds);
      }
    } else {
      if (!deletes.has(id) && state.clips[id]) {
        result.push(id);
      }
    }
  }
  return result;
}

// src/features/editor/engine/ripple-delete/relationships.ts
function nanoid2() {
  if (typeof crypto !== "undefined" && crypto.randomUUID) {
    return crypto.randomUUID().replace(/-/g, "").slice(0, 21);
  }
  return `id_${Date.now()}_${Math.random().toString(36).slice(2, 9)}`;
}
function reLinkSplitGroups(originalToNew, _newClipsById) {
  const result = /* @__PURE__ */ new Map();
  const groups = /* @__PURE__ */ new Map();
  const unlinked = [];
  for (const [origId, info] of originalToNew.entries()) {
    if (info.linkGroupId) {
      const arr = groups.get(info.linkGroupId) ?? [];
      arr.push(origId);
      groups.set(info.linkGroupId, arr);
    } else {
      unlinked.push(origId);
    }
  }
  for (const origId of unlinked) {
    const info = originalToNew.get(origId);
    for (const nid of info.newIds) result.set(nid, void 0);
  }
  for (const [_groupId, origIds] of groups.entries()) {
    const counts = origIds.map((id) => originalToNew.get(id).newIds.length);
    const firstCount = counts[0];
    const allSame = counts.every((c) => c === firstCount);
    if (!allSame || firstCount <= 1) {
      for (const origId of origIds) {
        const info = originalToNew.get(origId);
        for (const nid of info.newIds) result.set(nid, void 0);
      }
      continue;
    }
    for (let segIdx = 0; segIdx < firstCount; segIdx++) {
      const newGroupId = nanoid2();
      for (const origId of origIds) {
        const nid = originalToNew.get(origId).newIds[segIdx];
        result.set(nid, newGroupId);
      }
    }
  }
  return result;
}

// src/features/editor/engine/ripple-delete/apply.ts
function clampPlayheadToContent(project, timeMs) {
  const seq = project.sequences[project.rootSequenceId];
  const seqDuration = seq?.duration ?? 1e4;
  const clipValues = Object.values(project.clips ?? {});
  const naturalEnd = clipValues.length > 0 ? Math.max(...clipValues.map((c) => c?.display?.to ?? 0)) : 0;
  if (clipValues.length === 0 || naturalEnd === 0) return Math.max(0, timeMs);
  const upperBound = Math.min(seqDuration, naturalEnd);
  return Math.max(0, Math.min(upperBound, timeMs));
}
function applyRippleDeletePlan(state, plan) {
  if (!plan.valid) {
    console.warn("[RippleDelete] Refusing to apply invalid plan", plan.validationErrors);
    return state;
  }
  for (const [cid, baseline] of Object.entries(plan.baseline.clipVersions)) {
    const cur = state.clips[cid];
    if (!cur) {
      console.warn(`[RippleDelete] Stale plan: clip ${cid} no longer exists`);
      return state;
    }
    if (cur.display.from !== baseline.from || cur.display.to !== baseline.to || cur.trackId !== baseline.trackId) {
      console.warn(`[RippleDelete] Stale plan: clip ${cid} moved since plan was created`);
      return state;
    }
  }
  const hasWork = plan.deletes.length > 0 || plan.updates.size > 0 || plan.creates.length > 0 || plan.moves.size > 0 || plan.transitionRemovedIds.length > 0 || Object.keys(plan.transitionUpdated).length > 0 || plan.markerDeltas.length > 0 || plan.playheadTo !== state.ui.playheadTime || JSON.stringify(plan.selectionTo) !== JSON.stringify(state.ui.selection);
  if (!hasWork && plan.regions.length === 0) return state;
  const newClips = { ...state.clips };
  const newTracks = { ...state.tracks };
  const deletedSet = new Set(plan.deletes);
  for (const cid of plan.deletes) {
    delete newClips[cid];
  }
  for (const [cid, upd] of plan.updates.entries()) {
    const orig = newClips[cid];
    if (!orig) continue;
    newClips[cid] = {
      ...orig,
      display: upd.newDisplay,
      trim: upd.newTrim
    };
  }
  for (const [cid, newFrom] of plan.moves.entries()) {
    const orig = newClips[cid];
    if (!orig) continue;
    const dur = orig.display.to - orig.display.from;
    newClips[cid] = {
      ...orig,
      display: { from: newFrom, to: newFrom + dur }
    };
  }
  const splitLinkMap = /* @__PURE__ */ new Map();
  for (const [origId, newIds] of plan.splitNewIdsByOriginal.entries()) {
    const orig = state.clips[origId];
    if (!orig) continue;
    splitLinkMap.set(origId, { linkGroupId: orig.linkGroupId, newIds });
  }
  const newClipsByIdForLink = /* @__PURE__ */ new Map();
  for (const nc of plan.creates) newClipsByIdForLink.set(nc.id, nc);
  const relinkMap = reLinkSplitGroups(splitLinkMap, newClipsByIdForLink);
  for (const nc of plan.creates) {
    const newLink = relinkMap.get(nc.id);
    const finalClip = {
      ...nc,
      linkGroupId: newLink !== void 0 ? newLink : nc.linkGroupId
    };
    if (relinkMap.has(nc.id) && newLink === void 0) {
      finalClip.linkGroupId = void 0;
    }
    newClips[finalClip.id] = finalClip;
  }
  const trackIdsToRebuild = /* @__PURE__ */ new Set([
    ...plan.scope.effectiveTrackIds,
    ...plan.deletes.map((id) => state.clips[id]?.trackId).filter(Boolean),
    ...Array.from(plan.updates.keys()).map((id) => state.clips[id]?.trackId).filter(Boolean),
    ...Array.from(plan.moves.keys()).map((id) => state.clips[id]?.trackId).filter(Boolean),
    ...Array.from(plan.splitNewIdsByOriginal.keys()).map((id) => state.clips[id]?.trackId).filter(Boolean),
    ...plan.creates.map((c) => c.trackId)
  ]);
  for (const tid of trackIdsToRebuild) {
    const track = newTracks[tid];
    if (!track) continue;
    const oldIds = track.clipIds ?? [];
    let newIds;
    if (oldIds.length === 0) {
      newIds = Object.values(newClips).filter((c) => c.trackId === tid).map((c) => c.id);
    } else {
      newIds = oldIds.filter((id) => !deletedSet.has(id));
      const createsForTrack = plan.creates.filter((c) => c.trackId === tid).map((c) => c.id);
      newIds = [...newIds, ...createsForTrack];
      for (const cid of [...plan.updates.keys(), ...plan.moves.keys()]) {
        if (state.clips[cid]?.trackId === tid && !newIds.includes(cid) && !deletedSet.has(cid)) {
          newIds.push(cid);
        }
      }
    }
    newIds.sort((a, b) => {
      const ca = newClips[a];
      const cb = newClips[b];
      if (!ca || !cb) return 0;
      return ca.display.from - cb.display.from;
    });
    newIds = [...new Set(newIds)];
    newTracks[tid] = { ...track, clipIds: newIds };
  }
  let newKeyframesByClip = state.keyframesByClip;
  const kfUpdates = {};
  let kfChanged = false;
  for (const cid of plan.deletes) {
    if (newKeyframesByClip[cid]) {
      if (!kfChanged) {
        newKeyframesByClip = { ...newKeyframesByClip };
        kfChanged = true;
      }
      const { [cid]: _, ...rest } = newKeyframesByClip;
      newKeyframesByClip = rest;
    }
  }
  for (const [cid, upd] of plan.updates.entries()) {
    const origClip = state.clips[cid];
    const sourceTracks = state.keyframesByClip[cid];
    if (!origClip || !sourceTracks || Object.keys(sourceTracks).length === 0) continue;
    const rate = getRate(origClip);
    const offset = (upd.newTrim.from - origClip.trim.from) / rate;
    const newDur = upd.newDisplay.to - upd.newDisplay.from;
    const newTracksMap = {};
    for (const [prop, kt] of Object.entries(sourceTracks)) {
      if (!kt) continue;
      const kept = kt.keyframes.filter(
        (k) => k.time >= offset && k.time < offset + newDur + 1e-3
      );
      if (kept.length === 0) continue;
      const shifted = kept.map((k) => ({ ...k, time: k.time - offset }));
      newTracksMap[prop] = { ...kt, keyframes: shifted };
    }
    if (Object.keys(newTracksMap).length > 0 || Object.keys(sourceTracks).length > 0) {
      if (!kfChanged) {
        newKeyframesByClip = { ...newKeyframesByClip };
        kfChanged = true;
      }
      if (Object.keys(newTracksMap).length > 0) {
        newKeyframesByClip = { ...newKeyframesByClip, [cid]: newTracksMap };
      } else {
        const { [cid]: _, ...rest } = newKeyframesByClip;
        newKeyframesByClip = rest;
      }
    }
  }
  for (const nc of plan.creates) {
    let origId = null;
    let segIndex = -1;
    for (const [oid, nids] of plan.splitNewIdsByOriginal.entries()) {
      const idx = nids.indexOf(nc.id);
      if (idx !== -1) {
        origId = oid;
        segIndex = idx;
        break;
      }
    }
    if (!origId) continue;
    const origClip = state.clips[origId];
    const sourceTracks = state.keyframesByClip[origId];
    if (!origClip || !sourceTracks || Object.keys(sourceTracks).length === 0) continue;
    const rate = getRate(origClip);
    const offset = (nc.trim.from - origClip.trim.from) / rate;
    const dur = nc.display.to - nc.display.from;
    const newTracksMap = {};
    for (const [prop, kt] of Object.entries(sourceTracks)) {
      if (!kt) continue;
      const kept = kt.keyframes.filter(
        (k) => k.time >= offset && k.time < offset + dur + 1e-3
      );
      if (kept.length === 0) continue;
      const shifted = kept.map((k) => ({ ...k, time: k.time - offset }));
      newTracksMap[prop] = { ...kt, keyframes: shifted };
    }
    if (Object.keys(newTracksMap).length > 0) {
      if (!kfChanged) {
        newKeyframesByClip = { ...newKeyframesByClip };
        kfChanged = true;
      }
      newKeyframesByClip = {
        ...newKeyframesByClip,
        [nc.id]: newTracksMap
      };
    }
  }
  let newTransitions = state.transitions;
  if (plan.transitionRemovedIds.length > 0 || Object.keys(plan.transitionUpdated).length > 0) {
    newTransitions = { ...newTransitions };
    for (const id of plan.transitionRemovedIds) delete newTransitions[id];
    for (const [id, tr] of Object.entries(plan.transitionUpdated)) newTransitions[id] = tr;
  }
  let newTimelineMarkers = state.timelineMarkers;
  if (plan.markerDeltas.length > 0) {
    newTimelineMarkers = (state.timelineMarkers ?? []).map((m) => {
      const delta = plan.markerDeltas.find((d) => d.markerId === m.id);
      if (!delta) return m;
      return { ...m, timeMs: delta.newTimeMs, endTimeMs: delta.newEndTimeMs };
    });
  }
  const newPlayhead = plan.playheadTo != null ? clampPlayheadToContent({ ...state, clips: newClips }, plan.playheadTo) : state.ui.playheadTime;
  const newSelection = plan.selectionTo;
  return {
    ...state,
    clips: newClips,
    tracks: newTracks,
    transitions: newTransitions,
    keyframesByClip: newKeyframesByClip,
    timelineMarkers: newTimelineMarkers,
    ui: {
      ...state.ui,
      playheadTime: newPlayhead,
      selection: newSelection
    }
  };
}
function getRate(clip) {
  const r = clip.details?.playbackRate;
  if (typeof r === "number" && Number.isFinite(r) && r > 0) return Math.max(0.1, Math.min(4, r));
  return 1;
}

// src/features/editor/engine/engine-core.ts
function transitionIntervalMs2(placement, alignment, durationMs, outgoing, incoming) {
  if (placement === "IN") {
    return { start: outgoing.display.from, end: outgoing.display.from + durationMs };
  }
  if (placement === "OUT") {
    return { start: outgoing.display.to - durationMs, end: outgoing.display.to };
  }
  const cut = outgoing.display.to;
  if (alignment === "start") {
    return { start: cut, end: cut + durationMs };
  }
  if (alignment === "end") {
    return { start: cut - durationMs, end: cut };
  }
  const half = durationMs / 2;
  return { start: cut - half, end: cut + half };
}
var idCounter = 0;
function nanoid3() {
  if (typeof crypto !== "undefined" && crypto.randomUUID) {
    return crypto.randomUUID().replace(/-/g, "").slice(0, 21);
  }
  return `id_${Date.now()}_${++idCounter}_${Math.random().toString(36).slice(2, 9)}`;
}
function createEmptyProject(overrides) {
  const seqId = nanoid3();
  const videoTrack = createTrack("video", { name: "V1", order: 0 });
  const audioTrack = createTrack("audio", { name: "A1", order: 1 });
  videoTrack.pairedTrackId = audioTrack.id;
  audioTrack.pairedTrackId = videoTrack.id;
  const seq = {
    id: seqId,
    name: "Main",
    duration: 1e4,
    fps: 30,
    canvas: { width: 1080, height: 1920 },
    trackIds: [videoTrack.id, audioTrack.id],
    // Video above, Audio at bottom
    background: { type: "color", value: "#000000" }
  };
  return {
    id: nanoid3(),
    name: "Untitled Project",
    version: 1,
    rootSequenceId: seqId,
    sequences: { [seqId]: seq },
    tracks: { [videoTrack.id]: videoTrack, [audioTrack.id]: audioTrack },
    clips: {},
    assets: {},
    effects: {},
    transitions: {},
    captions: {},
    keyframes: {},
    markers: {},
    ui: {
      selection: [],
      playheadTime: 0,
      isPlaying: false,
      playbackRate: 1,
      markIn: null,
      markOut: null,
      zoom: 0.1,
      scrollX: 0,
      scrollY: 0,
      timelineVisible: true,
      activeMenuItem: null,
      showMenuItem: false,
      showControlItem: false,
      showToolboxItem: false,
      activeToolboxItem: null,
      floatingControl: null,
      drawerOpen: false,
      controItemDrawerOpen: false,
      typeControlItem: "",
      labelControlItem: "",
      cropTarget: null,
      cropArea: [0, 0, 0, 0],
      cropSrc: "",
      cropElement: null,
      cropFileLoading: false,
      cropStep: 0,
      cropScale: 1,
      cropSize: { width: 0, height: 0 },
      projectId: "",
      exporting: false,
      exportType: "mp4",
      exportProgress: 0,
      exportOutput: null,
      displayProgressModal: false,
      exportStage: "",
      exportDetail: "",
      exportElapsedMs: 0,
      exportEstimatedMs: 0,
      exportTotalFrames: 0,
      exportCurrentFrame: 0,
      valueFolder: "",
      folderVideos: [],
      showVideoScopes: false,
      activeTool: "select",
      workspace: "edit",
      rotoscopePanelOpen: false,
      sendTextBehindRotoscopeSubject: false,
      audioGraphPanelOpen: false,
      guides: {
        visible: true,
        composition: {
          enabled: false,
          type: "none",
          opacity: 0.55,
          lineWidth: 1,
          color: "rgba(255,255,255,0.85)"
        },
        aspectRatio: {
          enabled: false,
          preset: null,
          ratio: null,
          customRatio: null,
          maskOpacity: 0.45,
          borderEnabled: true
        },
        safeZone: {
          enabled: false,
          presetId: null,
          visibleKinds: { action: true, title: true, subtitle: false, platform: false },
          opacity: 0.55
        },
        customOverlay: {
          enabled: false,
          assetId: null,
          opacity: 1,
          scale: 1,
          position: { x: 0.5, y: 0.5 }
        }
      }
    },
    uploads: [],
    folders: [],
    mediaAssets: [],
    showUploadModal: false,
    fonts: [],
    keyframesByClip: {},
    playerRef: null,
    sceneMoveableRef: null,
    background: { type: "color", value: "transparent" },
    viewTimeline: true,
    timelineMarkers: [],
    globalGrading: {
      enabled: false,
      params: {}
    },
    ...overrides
  };
}
function createTrack(type, overrides) {
  const group = type === "caption" ? "subtitle" : type === "text" ? "text" : type === "video" || type === "overlay" ? "video" : type === "motion-graphic" ? "video" : "audio";
  const prefix = group === "subtitle" ? "S" : group === "text" ? "T" : group === "video" ? "V" : "A";
  const trackNumber = overrides?.name ? parseInt(overrides.name.replace(prefix, "")) || 1 : 1;
  return {
    id: nanoid3(),
    type,
    group,
    name: `${prefix}${trackNumber}`,
    order: overrides?.order ?? 0,
    locked: false,
    muted: false,
    hidden: false,
    clipIds: [],
    ...overrides
  };
}
function clampPlayheadToContent2(project, timeMs) {
  const seq = project.sequences[project.rootSequenceId];
  const seqDuration = seq?.duration ?? 1e4;
  const clipValues = Object.values(project.clips ?? {});
  const naturalEnd = clipValues.length > 0 ? Math.max(...clipValues.map((c) => c?.display?.to ?? 0)) : 0;
  if (clipValues.length === 0 || naturalEnd === 0) {
    return Math.max(0, timeMs);
  }
  const upperBound = Math.min(seqDuration, naturalEnd);
  return Math.max(0, Math.min(upperBound, timeMs));
}
var CLIP_TYPE_TO_TRACK_GROUP = {
  video: "video",
  image: "video",
  audio: "audio",
  text: "text",
  caption: "subtitle",
  overlay: "video",
  shape: "video",
  transition: "video",
  colormatte: "video",
  adjustment: "video",
  "motion-graphic": "video"
};
function validateClipMoveToTrack(clipType, targetTrackGroup) {
  const requiredGroup = CLIP_TYPE_TO_TRACK_GROUP[clipType];
  return requiredGroup === targetTrackGroup;
}
function getTrackGroup(track) {
  return track.group || (track.type === "audio" ? "audio" : track.type === "caption" ? "subtitle" : track.type === "text" ? "text" : "video");
}
function getLinkedClipIds2(state, clipId) {
  const clip = state.clips[clipId];
  if (!clip || !clip.linkGroupId) return [clipId];
  const groupId = clip.linkGroupId;
  return Object.values(state.clips).filter((c) => c.linkGroupId === groupId).map((c) => c.id);
}
var MAX_HISTORY = 10;
var _storePerf = {
  listeners: 0,
  playheadCount: 0,
  playheadMs: 0,
  playheadMax: 0,
  otherCount: 0,
  otherMax: 0,
  playheadWake: 0,
  windowStart: performance.now()
};
function _tickStorePerf() {
  const now = performance.now();
  if (now - _storePerf.windowStart < 1e3) return;
  _storePerf.windowStart = now;
  try {
    setStoreListeners(_storePerf.listeners);
  } catch {
  }
  if (_storePerf.playheadCount > 0) {
    dbg("store", "STORE WINDOW SUMMARY", {
      playheadDispatches: _storePerf.playheadCount,
      playheadAvgMs: (_storePerf.playheadMs / _storePerf.playheadCount).toFixed(2),
      playheadMaxMs: +_storePerf.playheadMax.toFixed(2),
      otherDispatches: _storePerf.otherCount,
      otherMaxMs: +_storePerf.otherMax.toFixed(2),
      activeListeners: _storePerf.listeners,
      playheadWake: _storePerf.playheadWake
    });
  }
  _storePerf.playheadCount = 0;
  _storePerf.playheadMs = 0;
  _storePerf.playheadMax = 0;
  _storePerf.otherCount = 0;
  _storePerf.otherMax = 0;
  _storePerf.playheadWake = 0;
}
function _bumpStorePerf(type, ms) {
  if (type === "SET_PLAYHEAD") {
    _storePerf.playheadCount++;
    _storePerf.playheadMs += ms;
    if (ms > _storePerf.playheadMax) _storePerf.playheadMax = ms;
  } else {
    _storePerf.otherCount++;
    if (ms > _storePerf.otherMax) _storePerf.otherMax = ms;
  }
  if (typeof window !== "undefined") {
    window.__storePerf = {
      playheadAvg: _storePerf.playheadCount > 0 ? _storePerf.playheadMs / _storePerf.playheadCount : 0,
      playheadMax: _storePerf.playheadMax,
      playheadCount: _storePerf.playheadCount,
      listeners: _storePerf.listeners,
      playheadWake: _storePerf.playheadWake
    };
  }
  if (type === "SET_PLAYHEAD" && ms > 10) {
    dbgOnce("store", `SET_PLAYHEAD dispatch took ${ms.toFixed(1)}ms`, { ms });
  }
  _tickStorePerf();
}
if (typeof window !== "undefined") {
  dbgOnce("store", "STORE TELEMETRY ACTIVE");
}
var EngineStore = class {
  constructor(initialState) {
    this.past = [];
    this.future = [];
    this.listeners = /* @__PURE__ */ new Set();
    this.playheadSkip = /* @__PURE__ */ new Set();
    this.batchDepth = 0;
    this.batchBefore = null;
    this.state = initialState ?? createEmptyProject();
  }
  getState() {
    return this.state;
  }
  subscribe(listener, opts) {
    this.listeners.add(listener);
    if (opts?.skipPlayhead) this.playheadSkip.add(listener);
    _storePerf.listeners = this.listeners.size;
    return () => {
      this.listeners.delete(listener);
      this.playheadSkip.delete(listener);
      _storePerf.listeners = this.listeners.size;
    };
  }
  dispatch(command, opts) {
    const t0 = performance.now();
    const before = this.state;
    const next = reducer(this.state, command);
    if (next === this.state) return;
    const isNonTimelineUI = command.type === "SET_EXPORT_STATE" || command.type === "SET_SELECTION" || command.type === "SET_PLAYHEAD";
    if (!opts?.skipHistory && this.batchDepth === 0 && !isNonTimelineUI) {
      this.past.push({ before, command });
      if (this.past.length > MAX_HISTORY) this.past.shift();
      this.future = [];
    }
    this.state = next;
    const playheadOnly = command.type === "SET_PLAYHEAD";
    let playheadWake = 0;
    for (const l of this.listeners) {
      if (playheadOnly && this.playheadSkip.has(l)) continue;
      try {
        l(this.state, command);
      } catch (e) {
        console.error("[EngineStore]", e);
      }
      playheadWake++;
    }
    _storePerf.playheadWake = playheadOnly ? playheadWake : _storePerf.playheadWake;
    _bumpStorePerf(command.type, performance.now() - t0);
  }
  beginBatch() {
    if (this.batchDepth === 0) this.batchBefore = this.state;
    this.batchDepth++;
  }
  endBatch(description) {
    if (this.batchDepth <= 0) return;
    this.batchDepth--;
    if (this.batchDepth === 0 && this.batchBefore && this.batchBefore !== this.state) {
      this.past.push({ before: this.batchBefore, command: { type: "LOAD_PROJECT", payload: { project: this.state } }, description });
      if (this.past.length > MAX_HISTORY) this.past.shift();
      this.future = [];
      this.batchBefore = null;
    }
    if (this.batchDepth === 0) this.batchBefore = null;
  }
  /**
   * Abort the current batch without pushing a history entry.
   * If `restore` is provided, state is rolled back to `restore` (normally
   * the snapshot from `beginBatch`). Used by curve editor Revert while a
   * batch is open for live preview.
   */
  cancelBatch(restore) {
    if (this.batchDepth <= 0) return;
    if (restore) this.state = restore;
    this.batchDepth = 0;
    this.batchBefore = null;
    if (restore) {
      for (const l of this.listeners) {
        try {
          l(this.state, null);
        } catch {
        }
      }
    }
  }
  /** Snapshot of current state for batch abort (opaque to caller). */
  captureForBatch() {
    return this.state;
  }
  get canUndo() {
    return this.past.length > 0;
  }
  get canRedo() {
    return this.future.length > 0;
  }
  undo() {
    if (!this.past.length) return;
    const entry = this.past[this.past.length - 1];
    this.future.unshift(entry.command);
    this.past.pop();
    this.state = entry.before;
    for (const l of this.listeners) {
      try {
        l(this.state, null);
      } catch {
      }
    }
  }
  redo() {
    if (!this.future.length) return;
    const command = this.future[0];
    this.future.shift();
    const before = this.state;
    const next = reducer(this.state, command);
    this.past.push({ before, command });
    if (this.past.length > MAX_HISTORY) this.past.shift();
    this.state = next;
    for (const l of this.listeners) {
      try {
        l(this.state, command);
      } catch {
      }
    }
  }
};
function cloneClipKeyframes(keyframesByClip, sourceClipId, cloneClipId) {
  const source = keyframesByClip[sourceClipId];
  if (!source || Object.keys(source).length === 0) return keyframesByClip;
  const copied = {};
  for (const [prop, kt] of Object.entries(source)) {
    if (!kt) continue;
    copied[prop] = {
      ...kt,
      keyframes: kt.keyframes.map((k) => ({ ...k, id: nanoid3() }))
    };
  }
  return { ...keyframesByClip, [cloneClipId]: copied };
}
var AUDIO_SATURATION_PARAM_KEYS = ["mode", "drive", "toneHz", "mixPct", "outputGainDb", "bias"];
function isLegacyAudioSaturation(e) {
  return e.kind === "saturation" && !!e.params && AUDIO_SATURATION_PARAM_KEYS.some((k) => k in e.params);
}
function migrateAudioSaturationKinds(project) {
  let changed = false;
  const clips = {};
  for (const [id, clip] of Object.entries(project.clips)) {
    const effects = clip.appliedEffects;
    if (effects?.some(isLegacyAudioSaturation)) {
      changed = true;
      clips[id] = {
        ...clip,
        appliedEffects: effects.map(
          (e) => isLegacyAudioSaturation(e) ? { ...e, kind: "audio-saturation" } : e
        )
      };
    } else {
      clips[id] = clip;
    }
  }
  return changed ? { ...project, clips } : project;
}
function reducer(state, command) {
  switch (command.type) {
    // ── Bulk load ──────────────────────────────────────────────────────────
    case "LOAD_PROJECT": {
      const project = migrateAudioSaturationKinds(command.payload.project);
      const rawPlayhead = project.ui?.playheadTime ?? 0;
      const clamped = clampPlayheadToContent2(project, rawPlayhead);
      if (clamped === rawPlayhead) return project;
      return {
        ...project,
        ui: { ...project.ui, playheadTime: clamped }
      };
    }
    // ── Track commands ───────────────────────────────────────────────────────
    case "ADD_TRACK": {
      const { track } = command.payload;
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      return {
        ...state,
        tracks: { ...state.tracks, [track.id]: track },
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: { ...seq, trackIds: [...seq.trackIds, track.id] }
        }
      };
    }
    case "REMOVE_TRACK": {
      const { trackId } = command.payload;
      const track = state.tracks[trackId];
      if (!track) return state;
      const newTracks = { ...state.tracks };
      delete newTracks[trackId];
      const newClips = { ...state.clips };
      for (const cid of track.clipIds) delete newClips[cid];
      const seq = state.sequences[state.rootSequenceId];
      return {
        ...state,
        tracks: newTracks,
        clips: newClips,
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: { ...seq, trackIds: seq.trackIds.filter((id) => id !== trackId) }
        }
      };
    }
    case "UPDATE_TRACK": {
      const { trackId, ...patch } = command.payload;
      const track = state.tracks[trackId];
      if (!track) return state;
      return { ...state, tracks: { ...state.tracks, [trackId]: { ...track, ...patch } } };
    }
    case "INSERT_TRACK_ABOVE": {
      const { sourceTrackId } = command.payload;
      const sourceTrack = state.tracks[sourceTrackId];
      if (!sourceTrack) return state;
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      const sourceIndex = seq.trackIds.indexOf(sourceTrack.id);
      const newOrder = sourceTrack.order - 1;
      const newTrack = {
        id: nanoid3(),
        type: sourceTrack.type,
        group: sourceTrack.group,
        name: sourceTrack.type === "video" || sourceTrack.type === "overlay" ? `V${newOrder}` : sourceTrack.type === "text" ? `T${newOrder}` : sourceTrack.type === "caption" ? `S${newOrder}` : `A${newOrder}`,
        order: newOrder,
        locked: false,
        muted: false,
        hidden: false,
        clipIds: []
      };
      return {
        ...state,
        tracks: {
          ...state.tracks,
          [newTrack.id]: newTrack
        },
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            trackIds: [
              ...seq.trackIds.slice(0, sourceIndex),
              newTrack.id,
              ...seq.trackIds.slice(sourceIndex)
            ]
          }
        }
      };
    }
    case "INSERT_TRACK_BELOW": {
      const { sourceTrackId } = command.payload;
      const sourceTrack = state.tracks[sourceTrackId];
      if (!sourceTrack) return state;
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      const sourceIndex = seq.trackIds.indexOf(sourceTrack.id);
      const insertIndex = sourceIndex + 1;
      const newOrder = sourceTrack.order + 1;
      const newTrack = {
        id: nanoid3(),
        type: sourceTrack.type,
        group: sourceTrack.group,
        name: sourceTrack.type === "video" || sourceTrack.type === "overlay" ? `V${newOrder}` : sourceTrack.type === "text" ? `T${newOrder}` : sourceTrack.type === "caption" ? `S${newOrder}` : `A${newOrder}`,
        order: newOrder,
        locked: false,
        muted: false,
        hidden: false,
        clipIds: []
      };
      return {
        ...state,
        tracks: {
          ...state.tracks,
          [newTrack.id]: newTrack
        },
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            trackIds: [
              ...seq.trackIds.slice(0, insertIndex),
              newTrack.id,
              ...seq.trackIds.slice(insertIndex)
            ]
          }
        }
      };
    }
    case "CLONE_CLIP_TO_NEW_LANE": {
      const { clipId, position } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const sourceTrack = state.tracks[clip.trackId];
      if (!sourceTrack) return state;
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      const prefix = sourceTrack.type === "video" || sourceTrack.type === "overlay" ? "V" : sourceTrack.type === "text" ? "T" : sourceTrack.type === "caption" ? "S" : "A";
      let maxNum = 0;
      for (const t of Object.values(state.tracks)) {
        if (t && t.name && t.name.startsWith(prefix)) {
          const n = parseInt(t.name.slice(prefix.length), 10);
          if (!isNaN(n) && n > maxNum) maxNum = n;
        }
      }
      const sourceIndex = seq.trackIds.indexOf(sourceTrack.id);
      const insertIndex = position === "above" ? sourceIndex : sourceIndex + 1;
      const newTrack = {
        id: nanoid3(),
        type: sourceTrack.type,
        group: sourceTrack.group,
        name: `${prefix}${maxNum + 1}`,
        order: position === "above" ? sourceTrack.order - 1 : sourceTrack.order + 1,
        locked: false,
        muted: false,
        hidden: false,
        clipIds: []
      };
      const clonedClip = {
        ...clip,
        id: nanoid3(),
        name: `${clip.name} (copy)`,
        trackId: newTrack.id,
        display: {
          from: clip.display.from,
          to: clip.display.to
        }
      };
      newTrack.clipIds.push(clonedClip.id);
      return {
        ...state,
        clips: {
          ...state.clips,
          [clonedClip.id]: clonedClip
        },
        tracks: {
          ...state.tracks,
          [newTrack.id]: newTrack
        },
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            trackIds: [
              ...seq.trackIds.slice(0, insertIndex),
              newTrack.id,
              ...seq.trackIds.slice(insertIndex)
            ]
          }
        },
        keyframesByClip: cloneClipKeyframes(state.keyframesByClip, clip.id, clonedClip.id),
        ui: { ...state.ui, selection: [clonedClip.id] }
      };
    }
    // ── Clip CRUD ────────────────────────────────────────────────────────────
    case "ADD_CLIP": {
      const { clip, trackId } = command.payload;
      const tid = trackId ?? clip.trackId;
      const track = state.tracks[tid];
      if (!tid || !track) return state;
      const newClip = {
        ...clip,
        appliedEffects: clip.appliedEffects ?? [],
        trackId: tid
      };
      return {
        ...state,
        clips: { ...state.clips, [newClip.id]: newClip },
        tracks: { ...state.tracks, [tid]: { ...track, clipIds: [...track.clipIds, newClip.id] } }
      };
    }
    case "DELETE_CLIP": {
      const requested = new Set(command.payload.clipIds);
      const idSet = /* @__PURE__ */ new Set();
      for (const id of requested) {
        for (const linkedId of getLinkedClipIds2(state, id)) idSet.add(linkedId);
      }
      const newClips = { ...state.clips };
      const affectedTracks = /* @__PURE__ */ new Set();
      for (const id of idSet) {
        const c = state.clips[id];
        if (c) affectedTracks.add(c.trackId);
        delete newClips[id];
      }
      const newTracks = { ...state.tracks };
      for (const tid of affectedTracks) {
        const t = state.tracks[tid];
        if (t) newTracks[tid] = { ...t, clipIds: t.clipIds.filter((id) => !idSet.has(id)) };
      }
      const newTransitions = { ...state.transitions };
      for (const [tId, t] of Object.entries(newTransitions)) {
        if (idSet.has(t.outgoingClipId) || t.incomingClipId && idSet.has(t.incomingClipId)) {
          delete newTransitions[tId];
        }
      }
      let newKeyframesByClip = state.keyframesByClip;
      for (const id of idSet) {
        if (newKeyframesByClip[id]) {
          const { [id]: _, ...rest } = newKeyframesByClip;
          newKeyframesByClip = rest;
        }
      }
      return {
        ...state,
        clips: newClips,
        tracks: newTracks,
        transitions: newTransitions,
        keyframesByClip: newKeyframesByClip,
        ui: { ...state.ui, selection: state.ui.selection.filter((id) => !idSet.has(id)) }
      };
    }
    case "CLEAR_ALL": {
      return {
        ...state,
        clips: {},
        tracks: {},
        sequences: {},
        transitions: {},
        markers: {},
        ui: {
          ...state.ui,
          selection: [],
          playheadTime: 0,
          isPlaying: false
        }
      };
    }
    // ── Split clip — creates two clips from one ──────────────────────────────
    case "SPLIT_CLIP": {
      const { clipId, splitTimeMs } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const splitPoint = splitTimeMs;
      if (splitPoint <= clip.display.from || splitPoint >= clip.display.to) {
        return state;
      }
      const groupIds = getLinkedClipIds2(state, clipId);
      const groupClips = groupIds.map((id) => state.clips[id]).filter((c) => !!c && splitPoint > c.display.from && splitPoint < c.display.to);
      if (groupClips.length === 0) return state;
      const isMultiGroup = groupClips.length > 1;
      const leftGroupId = isMultiGroup ? nanoid3() : void 0;
      const rightGroupId = isMultiGroup ? nanoid3() : void 0;
      const newClips = { ...state.clips };
      const newTracks = { ...state.tracks };
      const selection = [];
      let newKeyframesByClip = state.keyframesByClip;
      for (const c of groupClips) {
        delete newClips[c.id];
        const firstClip = {
          ...c,
          id: nanoid3(),
          display: { from: c.display.from, to: splitPoint },
          trim: {
            from: c.trim.from,
            to: c.trim.from + (splitPoint - c.display.from)
          },
          name: `${c.name} (1)`,
          linkGroupId: isMultiGroup ? leftGroupId : c.linkGroupId
        };
        const secondClip = {
          ...c,
          id: nanoid3(),
          display: { from: splitPoint, to: c.display.to },
          trim: {
            from: c.trim.from + (splitPoint - c.display.from),
            to: c.trim.to
          },
          name: `${c.name} (2)`,
          linkGroupId: isMultiGroup ? rightGroupId : c.linkGroupId
        };
        newClips[firstClip.id] = firstClip;
        newClips[secondClip.id] = secondClip;
        const sourceTracks = state.keyframesByClip[c.id];
        if (sourceTracks && Object.keys(sourceTracks).length > 0) {
          const leftTracks = {};
          const rightTracks = {};
          const localSplit = splitPoint - c.display.from;
          for (const [prop, kt] of Object.entries(sourceTracks)) {
            if (!kt) continue;
            const leftKfs = kt.keyframes.filter((k) => k.time <= localSplit);
            const rightKfs = kt.keyframes.filter((k) => k.time > localSplit).map((k) => ({ ...k, time: k.time - localSplit }));
            if (leftKfs.length > 0) leftTracks[prop] = { ...kt, keyframes: leftKfs };
            if (rightKfs.length > 0) rightTracks[prop] = { ...kt, keyframes: rightKfs };
          }
          newKeyframesByClip = { ...newKeyframesByClip };
          delete newKeyframesByClip[c.id];
          if (Object.keys(leftTracks).length > 0) newKeyframesByClip[firstClip.id] = leftTracks;
          if (Object.keys(rightTracks).length > 0) newKeyframesByClip[secondClip.id] = rightTracks;
        }
        const track = newTracks[c.trackId];
        if (track) {
          newTracks[c.trackId] = {
            ...track,
            clipIds: [...track.clipIds.filter((id) => id !== c.id), firstClip.id, secondClip.id]
          };
        }
        selection.push(firstClip.id, secondClip.id);
      }
      return {
        ...state,
        clips: newClips,
        tracks: newTracks,
        keyframesByClip: newKeyframesByClip,
        ui: { ...state.ui, selection }
      };
    }
    // ── Clone clip — creates a copy in a NEW track below original ──────────────
    case "CLONE_CLIP": {
      const { clipId } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const sourceTrack = state.tracks[clip.trackId];
      if (!sourceTrack) return state;
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      const prefix = sourceTrack.type === "video" || sourceTrack.type === "overlay" ? "V" : sourceTrack.type === "text" ? "T" : sourceTrack.type === "caption" ? "S" : "A";
      let maxNum = 0;
      for (const t of Object.values(state.tracks)) {
        if (t && t.name && t.name.startsWith(prefix)) {
          const n = parseInt(t.name.slice(prefix.length), 10);
          if (!isNaN(n) && n > maxNum) maxNum = n;
        }
      }
      const sourceIndex = seq.trackIds.indexOf(sourceTrack.id);
      const insertIndex = sourceIndex + 1;
      const newTrack = {
        id: nanoid3(),
        type: sourceTrack.type,
        group: sourceTrack.group,
        name: `${prefix}${maxNum + 1}`,
        order: sourceTrack.order + 1,
        locked: false,
        muted: false,
        hidden: false,
        clipIds: []
      };
      const clonedClip = {
        ...clip,
        id: nanoid3(),
        name: `${clip.name} (copy)`,
        trackId: newTrack.id,
        display: {
          from: clip.display.from,
          to: clip.display.to
        }
      };
      newTrack.clipIds.push(clonedClip.id);
      return {
        ...state,
        clips: {
          ...state.clips,
          [clonedClip.id]: clonedClip
        },
        tracks: {
          ...state.tracks,
          [newTrack.id]: newTrack
        },
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            trackIds: [
              ...seq.trackIds.slice(0, insertIndex),
              newTrack.id,
              ...seq.trackIds.slice(insertIndex)
            ]
          }
        },
        keyframesByClip: cloneClipKeyframes(state.keyframesByClip, clip.id, clonedClip.id),
        ui: { ...state.ui, selection: [clonedClip.id] }
      };
    }
    // ── Link clips into a group — all clips share a linkGroupId ───────────────
    case "LINK_CLIPS": {
      const { clipIds } = command.payload;
      if (clipIds.length < 2) return state;
      const groupId = nanoid3();
      const newClips = { ...state.clips };
      for (const cid of clipIds) {
        const c = newClips[cid];
        if (c) {
          newClips[cid] = { ...c, linkGroupId: groupId };
        }
      }
      return { ...state, clips: newClips };
    }
    // ── Unlink clips — remove linkGroupId from selected clips ────────────────
    case "UNLINK_CLIPS": {
      const { clipIds } = command.payload;
      const newClips = { ...state.clips };
      for (const cid of clipIds) {
        const c = newClips[cid];
        if (c && c.linkGroupId) {
          newClips[cid] = { ...c, linkGroupId: void 0 };
        }
      }
      return { ...state, clips: newClips };
    }
    // ─── Merge clips into a compound clip ──────────────────────────────────────
    case "MERGE_CLIPS": {
      const { clipIds } = command.payload;
      if (clipIds.length !== 2) return state;
      const clipA = state.clips[clipIds[0]];
      const clipB = state.clips[clipIds[1]];
      if (!clipA || !clipB) return state;
      if (clipA.trackId !== clipB.trackId || clipA.type !== clipB.type) return state;
      const [first, second] = clipA.display.from <= clipB.display.from ? [clipA, clipB] : [clipB, clipA];
      if (first.display.to !== first.display.from + (first.display.to - first.display.from)) return state;
      if (first.display.to !== second.display.from) return state;
      if ((clipA.type === "video" || clipA.type === "audio") && (clipA.appliedEffects.length > 0 || clipB.appliedEffects.length > 0)) {
        return state;
      }
      const track = state.tracks[first.trackId];
      if (!track) return state;
      const originalsA = first.isMerged && first.mergedClipData ? first.mergedClipData : [first];
      const originalsB = second.isMerged && second.mergedClipData ? second.mergedClipData : [second];
      const allOriginals = [...originalsA, ...originalsB].sort((a, b) => a.display.from - b.display.from);
      const deepCopy = (c) => JSON.parse(JSON.stringify(c));
      const mergedClip = {
        id: nanoid3(),
        type: first.type,
        trackId: first.trackId,
        name: `${first.name} + ${second.name}`,
        display: { from: first.display.from, to: second.display.to },
        trim: { from: first.trim.from, to: second.trim.to },
        transform: { ...first.transform },
        details: { ...first.details },
        appliedEffects: [],
        effectIds: [],
        keyframeIds: [],
        isMerged: true,
        mergedClipData: allOriginals.map(deepCopy),
        label: "merged"
      };
      const newClips = { ...state.clips };
      delete newClips[first.id];
      delete newClips[second.id];
      const newClipIds = track.clipIds.filter((id) => id !== first.id && id !== second.id);
      let insertIdx = newClipIds.length;
      for (let i = 0; i < newClipIds.length; i++) {
        const c = state.clips[newClipIds[i]];
        if (c && c.display.from > mergedClip.display.from) {
          insertIdx = i;
          break;
        }
      }
      newClipIds.splice(insertIdx, 0, mergedClip.id);
      return {
        ...state,
        clips: { ...newClips, [mergedClip.id]: mergedClip },
        tracks: { ...state.tracks, [first.trackId]: { ...track, clipIds: newClipIds } },
        ui: { ...state.ui, selection: [mergedClip.id] }
      };
    }
    // ─── Unmerge a compound clip back to its children ──────────────────────────
    case "UNMERGE_CLIP": {
      const { clipId } = command.payload;
      const clip = state.clips[clipId];
      if (!clip || !clip.isMerged || !clip.mergedClipData) return state;
      if (clip.appliedEffects.length > 0) return state;
      const track = state.tracks[clip.trackId];
      if (!track) return state;
      const newClips = { ...state.clips };
      delete newClips[clipId];
      const childIds = [];
      for (const child of clip.mergedClipData) {
        newClips[child.id] = { ...child };
        childIds.push(child.id);
      }
      const newClipIds = track.clipIds.filter((id) => id !== clipId);
      const firstChild = clip.mergedClipData[0];
      let insertIdx = newClipIds.length;
      for (let i = 0; i < newClipIds.length; i++) {
        const c = state.clips[newClipIds[i]];
        if (c && c.display.from > firstChild.display.from) {
          insertIdx = i;
          break;
        }
      }
      newClipIds.splice(insertIdx, 0, ...childIds);
      return {
        ...state,
        clips: newClips,
        tracks: { ...state.tracks, [clip.trackId]: { ...track, clipIds: newClipIds } },
        ui: { ...state.ui, selection: childIds }
      };
    }
    case "MOVE_CLIP": {
      const { clipId, newStart, newTrackId } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      if (newTrackId && newTrackId !== clip.trackId) {
        const targetTrack = state.tracks[newTrackId];
        if (targetTrack) {
          const targetGroup = getTrackGroup(targetTrack);
          if (!validateClipMoveToTrack(clip.type, targetGroup)) {
            console.warn(`Cannot move ${clip.type} clip to ${targetGroup} track`);
            return state;
          }
        }
      }
      const dur = clip.display.to - clip.display.from;
      const updated = {
        ...clip,
        display: { from: newStart, to: newStart + dur },
        trackId: newTrackId ?? clip.trackId
      };
      let tracks = state.tracks;
      if (newTrackId && newTrackId !== clip.trackId) {
        const oldT = state.tracks[clip.trackId];
        const newT = state.tracks[newTrackId];
        if (oldT && newT) {
          tracks = {
            ...tracks,
            [clip.trackId]: { ...oldT, clipIds: oldT.clipIds.filter((id) => id !== clipId) },
            [newTrackId]: { ...newT, clipIds: [...newT.clipIds, clipId] }
          };
        }
      }
      return { ...state, clips: { ...state.clips, [clipId]: updated }, tracks };
    }
    // ── Clip property update — plain deep merge, no markers ──────────────────
    case "UPDATE_CLIP": {
      const { clipId, details, transform, display, trim, name, appliedEffects } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const newDetails = details ? { ...clip.details, ...details } : clip.details;
      if (newDetails && "appliedEffects" in newDetails) {
        delete newDetails.appliedEffects;
      }
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: {
            ...clip,
            ...name !== void 0 ? { name } : {},
            appliedEffects: appliedEffects !== void 0 ? appliedEffects : clip.appliedEffects,
            display: display ? { ...clip.display, ...display } : clip.display,
            trim: trim ? { ...clip.trim, ...trim } : clip.trim,
            transform: transform ? { ...clip.transform, ...transform } : clip.transform,
            details: newDetails
          }
        }
      };
    }
    // ── Explicit trim (timeline drag) ────────────────────────────────────────
    case "TRIM_CLIP": {
      const { clipId, display, trim } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: { ...clip, display, trim: trim ?? clip.trim }
        }
      };
    }
    // ── Edge-trim: non-destructive recovery + ripple ──
    case "TRIM_CLIP_EDGE": {
      const { clips: nextClips, transitions: nextTransitions, removedTransitionIds } = computeTrimEdge(state.clips, state.transitions, command.payload);
      if (Object.keys(nextClips).length === 0 && removedTransitionIds.length === 0) {
        return state;
      }
      const clips = { ...state.clips };
      for (const [id, c] of Object.entries(nextClips)) clips[id] = c;
      const transitions = { ...state.transitions };
      for (const [id, t] of Object.entries(nextTransitions)) transitions[id] = t;
      for (const id of removedTransitionIds) delete transitions[id];
      return { ...state, clips, transitions };
    }
    // ── Effect commands ──────────────────────────────────────────────────────
    case "APPLY_EFFECT": {
      const { clipId, effect } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const already = clip.appliedEffects.some((e) => e.id === effect.id);
      if (already) return state;
      const newAppliedEffects = [...clip.appliedEffects, effect];
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: {
            ...clip,
            appliedEffects: newAppliedEffects
          }
        }
      };
    }
    case "REMOVE_EFFECT": {
      const { clipId, effectId } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const newAppliedEffects = clip.appliedEffects.filter((e) => e.id !== effectId);
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: {
            ...clip,
            appliedEffects: newAppliedEffects
          }
        }
      };
    }
    case "UPDATE_EFFECT": {
      const { clipId, effectId, params } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const deepMerge = (target, source) => {
        if (Array.isArray(source)) {
          return source;
        }
        const result = { ...target };
        for (const key in source) {
          if (source[key] && typeof source[key] === "object" && !Array.isArray(source[key])) {
            result[key] = deepMerge(target[key] || {}, source[key]);
          } else {
            result[key] = source[key];
          }
        }
        return result;
      };
      const updatedAppliedEffects = clip.appliedEffects.map(
        (e) => e.id === effectId ? { ...e, params: deepMerge(e.params || {}, params) } : e
      );
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: {
            ...clip,
            appliedEffects: updatedAppliedEffects
          }
        }
      };
    }
    case "TOGGLE_EFFECT": {
      const { clipId, effectId, enabled } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const updatedAppliedEffects = clip.appliedEffects.map(
        (e) => e.id === effectId ? { ...e, enabled } : e
      );
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: {
            ...clip,
            appliedEffects: updatedAppliedEffects
          }
        }
      };
    }
    // ── Transitions ───────────────────────────────────────────────────────────
    case "APPLY_TRANSITION": {
      const { outgoingClipId, incomingClipId, kind, durationMs, alignment, easing, params, reverse, placement } = command.payload;
      const outgoing = state.clips[outgoingClipId];
      if (!outgoing) return state;
      const incoming = incomingClipId ? state.clips[incomingClipId] : null;
      if (incomingClipId && incoming) {
        if (outgoing.trackId !== incoming.trackId) return state;
      }
      const effectivePlacement = placement ?? (incomingClipId ? "BETWEEN" : "OUT");
      const existingTransition = Object.values(state.transitions).find(
        (t) => t.outgoingClipId === outgoingClipId && t.incomingClipId === incomingClipId && t.placement === effectivePlacement
      );
      if (existingTransition) return state;
      const newInterval = transitionIntervalMs2(
        effectivePlacement,
        alignment ?? "center",
        durationMs,
        outgoing,
        incoming
      );
      const hasOverlappingTransition = Object.values(state.transitions).some(
        (t) => {
          const sharesClip = t.outgoingClipId === outgoingClipId || t.incomingClipId === outgoingClipId || incomingClipId != null && (t.outgoingClipId === incomingClipId || t.incomingClipId === incomingClipId);
          if (!sharesClip) return false;
          const otherOutgoing = state.clips[t.outgoingClipId];
          if (!otherOutgoing) return false;
          const otherIncoming = t.incomingClipId ? state.clips[t.incomingClipId] : null;
          const otherInterval = transitionIntervalMs2(
            t.placement,
            t.alignment,
            t.durationMs,
            otherOutgoing,
            otherIncoming
          );
          return newInterval.start < otherInterval.end && otherInterval.start < newInterval.end;
        }
      );
      if (hasOverlappingTransition) return state;
      const leftHandleMs = computeAvailableOutgoingHandle(outgoing);
      const rightHandleMs = incoming ? computeAvailableIncomingHandle(incoming) : 0;
      const clipDisplayDurationMs = outgoing.display.to - outgoing.display.from;
      const align = alignment ?? "center";
      const effectiveDuration = clampTransitionDuration(
        durationMs,
        effectivePlacement,
        align,
        leftHandleMs,
        rightHandleMs,
        clipDisplayDurationMs
      );
      if (effectiveDuration <= 0) return state;
      const transitionId = nanoid3();
      const handleWarning = durationMs > effectiveDuration;
      const transition = {
        id: transitionId,
        kind,
        outgoingClipId,
        incomingClipId,
        placement: effectivePlacement,
        durationMs: effectiveDuration,
        alignment: align,
        easing: easing ?? "ease-in-out",
        params: params ?? {},
        reverse: reverse ?? false,
        handles: {
          leftAvailableMs: leftHandleMs,
          rightAvailableMs: rightHandleMs,
          warning: handleWarning
        }
      };
      return {
        ...state,
        transitions: { ...state.transitions, [transitionId]: transition }
      };
    }
    case "REMOVE_TRANSITION": {
      const { transitionId } = command.payload;
      const transition = state.transitions[transitionId];
      if (!transition) return state;
      const outgoing = state.clips[transition.outgoingClipId];
      const newClips = { ...state.clips };
      if (outgoing && outgoing.details?.transition) {
        newClips[transition.outgoingClipId] = {
          ...newClips[transition.outgoingClipId],
          details: { ...newClips[transition.outgoingClipId].details, transition: void 0 }
        };
      }
      const newTransitions = { ...state.transitions };
      delete newTransitions[transitionId];
      return {
        ...state,
        clips: newClips,
        transitions: newTransitions
      };
    }
    case "UPDATE_TRANSITION": {
      const { transitionId, changes } = command.payload;
      const existing = state.transitions[transitionId];
      if (!existing) return state;
      const updated = { ...existing, ...changes };
      return {
        ...state,
        transitions: { ...state.transitions, [transitionId]: updated }
      };
    }
    // ── UI state ─────────────────────────────────────────────────────────────
    case "SET_SELECTION":
      return { ...state, ui: { ...state.ui, selection: command.payload.clipIds } };
    case "SET_PLAYHEAD": {
      const clamped = clampPlayheadToContent2(state, command.payload.timeMs);
      return { ...state, ui: { ...state.ui, playheadTime: clamped } };
    }
    case "SET_PLAYING": {
      return { ...state, ui: { ...state.ui, isPlaying: command.payload.playing } };
    }
    case "SET_MARK_IN": {
      const t = command.payload.timeMs;
      const v = t == null ? null : Math.max(0, t);
      return { ...state, ui: { ...state.ui, markIn: v } };
    }
    case "SET_MARK_OUT": {
      const t = command.payload.timeMs;
      const v = t == null ? null : Math.max(0, t);
      return { ...state, ui: { ...state.ui, markOut: v } };
    }
    case "CLEAR_MARKS": {
      return { ...state, ui: { ...state.ui, markIn: null, markOut: null } };
    }
    case "SET_PLAYBACK_RATE": {
      const rate = Math.max(0.1, Math.min(4, command.payload.rate));
      return { ...state, ui: { ...state.ui, playbackRate: rate } };
    }
    case "SET_ZOOM":
      return { ...state, ui: { ...state.ui, zoom: Math.max(5e-5, command.payload.zoom) } };
    case "SET_SCROLL":
      return {
        ...state,
        ui: {
          ...state.ui,
          scrollX: command.payload.scrollX ?? state.ui.scrollX,
          scrollY: command.payload.scrollY ?? state.ui.scrollY
        }
      };
    case "SET_TOOL":
      return { ...state, ui: { ...state.ui, activeTool: command.payload.tool } };
    // ── Canvas ─────────────────────────────────────────────────────────────────
    case "SET_CANVAS": {
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      return {
        ...state,
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            canvas: { width: command.payload.width, height: command.payload.height }
          }
        }
      };
    }
    case "SET_FPS": {
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      return {
        ...state,
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            fps: command.payload.fps
          }
        }
      };
    }
    // ── History (handled by store, not reducer) ─────────────────────────────────
    case "UNDO":
    case "REDO":
      return state;
    // ── Clip Label ──────────────────────────────────────────────────────────────
    case "SET_CLIP_LABEL": {
      const { clipId, label } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: { ...clip, label: label || void 0 }
        }
      };
    }
    // ── Layout State ───────────────────────────────────────────────────────────
    case "SET_LAYOUT": {
      const { payload } = command;
      return {
        ...state,
        ui: {
          ...state.ui,
          activeMenuItem: payload.activeMenuItem ?? state.ui.activeMenuItem,
          showMenuItem: payload.showMenuItem ?? state.ui.showMenuItem,
          showControlItem: payload.showControlItem ?? state.ui.showControlItem,
          showToolboxItem: payload.showToolboxItem ?? state.ui.showToolboxItem,
          activeToolboxItem: payload.activeToolboxItem ?? state.ui.activeToolboxItem,
          floatingControl: payload.floatingControl ?? state.ui.floatingControl,
          drawerOpen: payload.drawerOpen ?? state.ui.drawerOpen,
          controItemDrawerOpen: payload.controItemDrawerOpen ?? state.ui.controItemDrawerOpen,
          typeControlItem: payload.typeControlItem ?? state.ui.typeControlItem,
          labelControlItem: payload.labelControlItem ?? state.ui.labelControlItem,
          showVideoScopes: payload.showVideoScopes ?? state.ui.showVideoScopes,
          workspace: payload.workspace ?? state.ui.workspace
        }
      };
    }
    // ── Preview Guide Overlays ───────────────────────────────────────────
    case "SET_GUIDES": {
      const p2 = command.payload;
      return {
        ...state,
        ui: {
          ...state.ui,
          guides: {
            visible: p2.visible ?? state.ui.guides.visible,
            composition: { ...state.ui.guides.composition, ...p2.composition ?? {} },
            aspectRatio: { ...state.ui.guides.aspectRatio, ...p2.aspectRatio ?? {} },
            safeZone: {
              ...state.ui.guides.safeZone,
              ...p2.safeZone ? { ...p2.safeZone, visibleKinds: { ...state.ui.guides.safeZone.visibleKinds, ...p2.safeZone.visibleKinds ?? {} } } : {}
            },
            customOverlay: { ...state.ui.guides.customOverlay, ...p2.customOverlay ?? {} }
          }
        }
      };
    }
    // --- Rotoscope reducer cases ---
    case "SET_ROTOSCOPE_PANEL_OPEN": {
      return { ...state, ui: { ...state.ui, rotoscopePanelOpen: command.payload.open } };
    }
    case "SET_AUDIO_GRAPH_PANEL_OPEN": {
      return { ...state, ui: { ...state.ui, audioGraphPanelOpen: command.payload.open } };
    }
    case "SET_AUDIO_GRAPH_PANEL_POSITION": {
      return { ...state, ui: { ...state.ui, audioGraphPanelPosition: { x: command.payload.x, y: command.payload.y } } };
    }
    case "SET_ROTOSCOPE_PANEL_POSITION": {
      return { ...state, ui: { ...state.ui, rotoscopePanelPosition: { x: command.payload.x, y: command.payload.y } } };
    }
    case "SET_TEXT_BEHIND_ROTOSCOPE": {
      return { ...state, ui: { ...state.ui, sendTextBehindRotoscopeSubject: command.payload.enabled } };
    }
    case "SET_CLIP_ROTOSCOPE_FLAGS": {
      const patch = command.payload;
      const clip = state.clips[patch.clipId];
      if (!clip) return state;
      const next = { ...clip };
      if ("isRotoscopeSubject" in patch) next.isRotoscopeSubject = patch.isRotoscopeSubject;
      if ("rotoscopeSourceTrackId" in patch) next.rotoscopeSourceTrackId = patch.rotoscopeSourceTrackId ?? void 0;
      if ("rotoscopeMatteSetId" in patch) next.rotoscopeMatteSetId = patch.rotoscopeMatteSetId ?? void 0;
      if ("rotoscopeMatteVersion" in patch) next.rotoscopeMatteVersion = patch.rotoscopeMatteVersion ?? void 0;
      if ("rotoscopeMatteQuality" in patch) next.rotoscopeMatteQuality = patch.rotoscopeMatteQuality ?? void 0;
      return { ...state, clips: { ...state.clips, [clip.id]: next } };
    }
    // ── Global Grading ───────────────────────────────────────────────────────
    case "SET_GLOBAL_GRADING": {
      const { enabled, params } = command.payload;
      const current = state.globalGrading ?? { enabled: true, params: {} };
      const deepMerge = (target, source) => {
        if (Array.isArray(source)) return source;
        const result = { ...target };
        for (const key in source) {
          if (source[key] && typeof source[key] === "object" && !Array.isArray(source[key])) {
            result[key] = deepMerge(target[key] || {}, source[key]);
          } else {
            result[key] = source[key];
          }
        }
        return result;
      };
      return {
        ...state,
        globalGrading: {
          enabled: enabled !== void 0 ? enabled : current.enabled,
          params: params ? deepMerge(current.params ?? {}, params) : current.params
        }
      };
    }
    // ── Crop State ─────────────────────────────────────────────────────────────
    case "SET_CROP_TARGET":
      return { ...state, ui: { ...state.ui, cropTarget: command.payload.target } };
    case "SET_CROP_AREA":
      return { ...state, ui: { ...state.ui, cropArea: command.payload.area } };
    case "SET_CROP_SRC":
      return { ...state, ui: { ...state.ui, cropSrc: command.payload.src } };
    case "SET_CROP_ELEMENT":
      return { ...state, ui: { ...state.ui, cropElement: command.payload.element } };
    case "SET_CROP_STATE": {
      const { payload } = command;
      return {
        ...state,
        ui: {
          ...state.ui,
          cropFileLoading: payload.fileLoading ?? state.ui.cropFileLoading,
          cropStep: payload.step ?? state.ui.cropStep,
          cropScale: payload.scale ?? state.ui.cropScale,
          cropSize: payload.size ?? state.ui.cropSize
        }
      };
    }
    case "CLEAR_CROP":
      return {
        ...state,
        ui: {
          ...state.ui,
          cropTarget: null,
          cropArea: [0, 0, 0, 0],
          cropSrc: "",
          cropElement: null,
          cropFileLoading: false,
          cropStep: 0,
          cropScale: 1,
          cropSize: { width: 0, height: 0 }
        }
      };
    // ── Download State ───────────────────────────────────────────────────────
    case "SET_EXPORT_STATE": {
      const { payload } = command;
      return {
        ...state,
        ui: {
          ...state.ui,
          projectId: payload.projectId ?? state.ui.projectId,
          exporting: payload.exporting ?? state.ui.exporting,
          exportType: payload.exportType ?? state.ui.exportType,
          exportProgress: payload.exportProgress ?? state.ui.exportProgress,
          exportOutput: payload.exportOutput !== void 0 ? payload.exportOutput : state.ui.exportOutput,
          displayProgressModal: payload.displayProgressModal ?? state.ui.displayProgressModal,
          exportStage: payload.exportStage ?? state.ui.exportStage,
          exportDetail: payload.exportDetail ?? state.ui.exportDetail,
          exportElapsedMs: payload.exportElapsedMs ?? state.ui.exportElapsedMs,
          exportEstimatedMs: payload.exportEstimatedMs ?? state.ui.exportEstimatedMs,
          exportTotalFrames: payload.exportTotalFrames ?? state.ui.exportTotalFrames,
          exportCurrentFrame: payload.exportCurrentFrame ?? state.ui.exportCurrentFrame
        }
      };
    }
    // ── Folder State ───────────────────────────────────────────────────────────
    case "SET_FOLDER_STATE": {
      const { payload } = command;
      return {
        ...state,
        ui: {
          ...state.ui,
          valueFolder: payload.valueFolder ?? state.ui.valueFolder,
          folderVideos: payload.folderVideos ?? state.ui.folderVideos
        }
      };
    }
    // ── Upload/Files State ────────────────────────────────────────────────────
    case "ADD_UPLOAD":
      return { ...state, uploads: [command.payload.upload, ...state.uploads ?? []] };
    case "UPDATE_UPLOAD": {
      const { id, patch } = command.payload;
      return {
        ...state,
        uploads: (state.uploads ?? []).map((u) => u.id === id ? { ...u, ...patch } : u)
      };
    }
    case "REMOVE_UPLOAD":
      return { ...state, uploads: (state.uploads ?? []).filter((u) => u.id !== command.payload.id) };
    case "CLEAR_UPLOADS":
      return { ...state, uploads: [], folders: [], mediaAssets: [] };
    case "ADD_FOLDER":
      return { ...state, folders: [...state.folders ?? [], command.payload.folder] };
    case "REMOVE_FOLDER": {
      const { id } = command.payload;
      return {
        ...state,
        folders: (state.folders ?? []).filter((f) => f.id !== id),
        uploads: (state.uploads ?? []).map((u) => u.folderId === id ? { ...u, folderId: void 0 } : u)
      };
    }
    case "RENAME_FOLDER": {
      const { id, name } = command.payload;
      return {
        ...state,
        folders: (state.folders ?? []).map((f) => f.id === id ? { ...f, name } : f)
      };
    }
    case "MOVE_FILE_TO_FOLDER": {
      const { fileId, folderId } = command.payload;
      return {
        ...state,
        uploads: (state.uploads ?? []).map((u) => u.id === fileId ? { ...u, folderId } : u)
      };
    }
    case "ADD_MEDIA_ASSET":
      return { ...state, mediaAssets: [command.payload.asset, ...state.mediaAssets ?? []] };
    case "SET_UPLOAD_MODAL":
      return { ...state, showUploadModal: command.payload.show };
    // ── Data State (Fonts) ────────────────────────────────────────────────────
    case "SET_FONTS":
      return { ...state, fonts: command.payload.fonts };
    // ── Keyframe State ─────────────────────────────────────────────────────────
    case "SET_KEYFRAME_TRACK": {
      const { clipId, property, track } = command.payload;
      return {
        ...state,
        keyframesByClip: {
          ...state.keyframesByClip,
          [clipId]: {
            ...state.keyframesByClip[clipId] || {},
            [property]: track
          }
        }
      };
    }
    case "REMOVE_KEYFRAME_TRACK": {
      const { clipId, property } = command.payload;
      const clipKeyframes = state.keyframesByClip[clipId];
      if (!clipKeyframes) return state;
      const { [property]: _, ...rest } = clipKeyframes;
      return {
        ...state,
        keyframesByClip: {
          ...state.keyframesByClip,
          [clipId]: rest
        }
      };
    }
    case "CLEAR_KEYFRAMES_FOR_CLIP": {
      const { clipId } = command.payload;
      const { [clipId]: _, ...rest } = state.keyframesByClip;
      return { ...state, keyframesByClip: rest };
    }
    // ── Runtime Refs ──────────────────────────────────────────────────────────
    case "SET_PLAYER_REF":
      return { ...state, playerRef: command.payload.ref };
    case "SET_SCENE_MOVEABLE_REF":
      return { ...state, sceneMoveableRef: command.payload.ref };
    case "SET_BACKGROUND":
      return { ...state, background: command.payload.background };
    case "SET_VIEW_TIMELINE":
      return { ...state, viewTimeline: command.payload.visible };
    // ── Markers ────────────────────────────────────────────────────────────────
    case "ADD_MARKER":
      return { ...state, timelineMarkers: [...state.timelineMarkers ?? [], command.payload.marker] };
    case "REMOVE_MARKER":
      return { ...state, timelineMarkers: (state.timelineMarkers ?? []).filter((m) => m.id !== command.payload.id) };
    case "UPDATE_MARKER": {
      const { id, updates } = command.payload;
      return {
        ...state,
        timelineMarkers: (state.timelineMarkers ?? []).map(
          (m) => m.id === id ? { ...m, ...updates } : m
        )
      };
    }
    case "MOVE_MARKER": {
      const { id, timeMs } = command.payload;
      return {
        ...state,
        timelineMarkers: (state.timelineMarkers ?? []).map(
          (m) => m.id === id ? { ...m, timeMs } : m
        )
      };
    }
    case "CLEAR_MARKERS":
      return { ...state, timelineMarkers: [] };
    // ── Preview Cache ────────────────────────────────────────────────────────
    case "APPLY_SEGMENT_CACHE": {
      const { clipIds, cacheId, compositionHash } = command.payload;
      const newClips = { ...state.clips };
      for (const cid of clipIds) {
        const clip = newClips[cid];
        if (!clip) continue;
        newClips[cid] = {
          ...clip,
          details: {
            ...clip.details,
            previewCacheId: cacheId,
            segmentHash: compositionHash
          }
        };
      }
      return { ...state, clips: newClips };
    }
    case "INVALIDATE_SEGMENT_CACHE": {
      const { clipIds } = command.payload;
      const newClips = { ...state.clips };
      for (const cid of clipIds) {
        const clip = newClips[cid];
        if (!clip) continue;
        newClips[cid] = {
          ...clip,
          details: {
            ...clip.details,
            previewCacheId: null,
            segmentHash: null
          }
        };
      }
      return { ...state, clips: newClips };
    }
    case "RIPPLE_DELETE": {
      const plan = planRippleDelete(state, command.payload);
      if (!plan.valid) {
        console.warn("[RIPPLE_DELETE] Invalid plan", plan.validationErrors);
        return state;
      }
      const hasChange = plan.deletes.length > 0 || plan.updates.size > 0 || plan.creates.length > 0 || plan.moves.size > 0 || plan.transitionRemovedIds.length > 0 || Object.keys(plan.transitionUpdated).length > 0 || plan.markerDeltas.length > 0 || plan.playheadTo !== state.ui.playheadTime || JSON.stringify(plan.selectionTo) !== JSON.stringify(state.ui.selection);
      if (!hasChange && plan.blocked.length === 0) return state;
      if (!hasChange && plan.blocked.length > 0) {
        return state;
      }
      return applyRippleDeletePlan(state, plan);
    }
    default: {
      const _exhaustive = command;
      return state;
    }
  }
}
var engineStore = new EngineStore();
if (typeof window !== "undefined") {
  window.__engineStore = engineStore;
}

// src/features/editor/render/export/types.ts
var SNAPSHOT_VERSION = 2;
var EVALUATOR_VERSION = 1;
var KEYFRAME_PROPERTY_ALIASES = {
  positionX: "x",
  positionY: "y",
  rotation: "rotate",
  scale: "scale"
  // writer expands to scaleX + scaleY
};
var EFFECT_PARAM_KEY_PREFIX = "effect.";

// src/features/editor/render/shared/debug-config.ts
var DEFAULT_CONFIG = {
  enabled: false,
  clipFilter: [],
  featureFilter: [],
  stopOnDivergence: false,
  logLevel: "detailed"
};
function getDebugConfig() {
  if (typeof window === "undefined" || !window.__EXPORT_DEBUG__) {
    return { ...DEFAULT_CONFIG, enabled: false };
  }
  return {
    ...DEFAULT_CONFIG,
    ...window.__EXPORT_DEBUG_CONFIG__,
    enabled: true
  };
}
function isDebugEnabled() {
  return typeof window !== "undefined" && window.__EXPORT_DEBUG__ === true;
}

// src/features/editor/render/shared/export-tracer.ts
var TRACING_ENABLED = typeof process !== "undefined" && true || typeof window !== "undefined" && window.__EXPORT_DEBUG__ === true;
var currentTrace = null;
var config = null;
function getConfig() {
  if (!config) config = getDebugConfig();
  return config;
}
function shouldTrace(clipId) {
  const cfg = getConfig();
  if (!cfg.enabled) return false;
  if (clipId && cfg.clipFilter.length > 0 && !cfg.clipFilter.includes(clipId)) return false;
  return true;
}
function recordSnapshot(snapshot) {
  if (!shouldTrace()) return;
  currentTrace = {
    snapshot,
    clips: [],
    divergences: [],
    unconsumedFeatures: []
  };
  console.log(
    `[Tracer] Snapshot recorded: ${snapshot.clips.length} clips, ${snapshot.tracks.length} tracks, ${snapshot.width}x${snapshot.height}@${snapshot.fps}fps`
  );
}

// src/features/editor/engine/adjustment-effects.ts
var ADJUSTMENT_DEFS = {
  blur: { kind: "blur", paramKey: "radius", defaultValue: 0 },
  brightness: { kind: "brightness", paramKey: "brightness", defaultValue: 100 },
  contrast: { kind: "contrast", paramKey: "contrast", defaultValue: 100 },
  saturation: { kind: "saturate", paramKey: "saturation", defaultValue: 100 }
};
var ADJUSTMENT_KEYS = Object.keys(ADJUSTMENT_DEFS);

// src/features/editor/render/export/snapshot-canonicalize.ts
var PERCENT_SCALE = {
  opacity: 0.01,
  scaleX: 0.01,
  scaleY: 0.01,
  anchorX: 0.01,
  anchorY: 0.01,
  cropTop: 0.01,
  cropRight: 0.01,
  cropBottom: 0.01,
  cropLeft: 0.01
};
var PASSTHROUGH_PROPERTIES = /* @__PURE__ */ new Set(["x", "y", "rotate"]);
var DEFERRED_PASSTHROUGH_PROPERTIES = /* @__PURE__ */ new Set(["volume", "playbackRate", "timeRemap"]);
function canonicalizeClipKeyframes(clipId, propMap, snapshotClip) {
  const out = {};
  const expandedFromScale = /* @__PURE__ */ new Set();
  const emit = (name, track, scale) => {
    const toNumber = (v) => typeof v === "number" ? v : Number(v) || 0;
    out[name] = {
      property: name,
      keyframes: track.keyframes.map((k) => ({
        id: k.id,
        time: k.time,
        value: scale === 1 ? k.value : toNumber(k.value) * scale,
        interpolation: k.interpolation,
        // Bezier handles, per-segment interpolation, and preset refs are
        // preserved end-to-end (never silently discard handles/presets).
        ...k.handles ? { handles: k.handles } : {},
        ...k.outgoingInterpolation ? { outgoingInterpolation: k.outgoingInterpolation } : {},
        ...k.incomingInterpolation ? { incomingInterpolation: k.incomingInterpolation } : {},
        ...k.outHandle ? { outHandle: k.outHandle } : {},
        ...k.inHandle ? { inHandle: k.inHandle } : {},
        ...k.presetRef ? { presetId: k.presetRef.id, ...k.presetRef.params ? { presetParams: k.presetRef.params } : {} } : {}
      })),
      defaultValue: scale === 1 ? toNumber(track.defaultValue) : toNumber(track.defaultValue) * scale,
      ...track.valueTypeName ? { valueTypeName: track.valueTypeName } : {}
    };
  };
  const scaleTrack = propMap["scale"];
  if (scaleTrack) {
    emit("scaleX", scaleTrack, PERCENT_SCALE.scaleX);
    emit("scaleY", scaleTrack, PERCENT_SCALE.scaleY);
    expandedFromScale.add("scaleX");
    expandedFromScale.add("scaleY");
  }
  for (const [prop, track] of Object.entries(propMap)) {
    if (prop === "scale") continue;
    if (!track) continue;
    const alias = KEYFRAME_PROPERTY_ALIASES[prop];
    if (alias && alias !== "scale") {
      emit(alias, track, 1);
      continue;
    }
    if (prop in PERCENT_SCALE) {
      if (expandedFromScale.has(prop)) expandedFromScale.delete(prop);
      emit(prop, track, PERCENT_SCALE[prop]);
      continue;
    }
    if (PASSTHROUGH_PROPERTIES.has(prop)) {
      emit(prop, track, 1);
      continue;
    }
    if (prop in ADJUSTMENT_DEFS) {
      if (!snapshotClip) {
        console.warn(
          `[Snapshot] adjustment keyframe "${prop}" for clip "${clipId}" has no snapshot clip \u2014 preserving original track`
        );
        emit(prop, track, 1);
        continue;
      }
      const def = ADJUSTMENT_DEFS[prop];
      const effect = snapshotClip.appliedEffects.find((e) => e.kind === def.kind);
      if (effect) {
        emit(`${EFFECT_PARAM_KEY_PREFIX}${effect.id}.${def.paramKey}`, track, 1);
      } else {
        console.warn(
          `[Snapshot] adjustment keyframe "${prop}" for clip "${clipId}" has no applied effect of kind "${def.kind}" \u2014 preserving original track; the keyframes will not animate in native export`
        );
        emit(prop, track, 1);
      }
      continue;
    }
    if (DEFERRED_PASSTHROUGH_PROPERTIES.has(prop)) {
      emit(prop, track, 1);
      continue;
    }
    if (prop.startsWith(EFFECT_PARAM_KEY_PREFIX)) {
      emit(prop, track, 1);
      continue;
    }
    console.warn(
      `[Snapshot] unknown keyframe property "${prop}" for clip "${clipId}" \u2014 preserving original track; native export will ignore it`
    );
    emit(prop, track, 1);
  }
  return out;
}
var CANONICAL_CROP_DETAIL_KEYS = [
  "cropTop",
  "cropRight",
  "cropBottom",
  "cropLeft"
];
function canonicalizeCropDetails(details, snapshotWidth, snapshotHeight) {
  const hasNewFormat = CANONICAL_CROP_DETAIL_KEYS.some(
    (k) => typeof details[k] === "number"
  );
  if (hasNewFormat) {
    for (const key of CANONICAL_CROP_DETAIL_KEYS) {
      const value = details[key];
      if (typeof value === "number") {
        details[key] = value / 100;
      }
    }
  } else {
    const oldCrop = details.crop;
    if (oldCrop && typeof oldCrop === "object") {
      const c = oldCrop;
      const srcW = typeof details.width === "number" ? details.width : snapshotWidth;
      const srcH = typeof details.height === "number" ? details.height : snapshotHeight;
      const x = typeof c.x === "number" ? c.x : 0;
      const y = typeof c.y === "number" ? c.y : 0;
      const w = typeof c.width === "number" ? c.width : srcW;
      const h = typeof c.height === "number" ? c.height : srcH;
      details.cropTop = y / srcH;
      details.cropRight = (srcW - (x + w)) / srcW;
      details.cropBottom = (srcH - (y + h)) / srcH;
      details.cropLeft = x / srcW;
    }
  }
  if ("crop" in details) {
    delete details.crop;
  }
  return details;
}

// src/features/editor/render/mask-geometry.ts
var SEGMENTS_PER_CURVE = 32;
function flattenCubic(p0, p1, p2, p3, segments) {
  const out = [];
  for (let i = 1; i <= segments; i++) {
    const t = i / segments;
    const u = 1 - t;
    const a = u * u * u;
    const b = 3 * u * u * t;
    const c = 3 * u * t * t;
    const d = t * t * t;
    out.push({
      x: a * p0.x + b * p1.x + c * p2.x + d * p3.x,
      y: a * p0.y + b * p1.y + c * p2.y + d * p3.y
    });
  }
  return out;
}
function flattenMaskPoints(pts, closed = true) {
  const out = [];
  for (let i = 0; i < pts.length; i++) {
    const curr = pts[i];
    const next = pts[(i + 1) % pts.length];
    const hasCurve = !!(curr.handleOut || next.handleIn);
    if (hasCurve && closed) {
      const seg = flattenCubic(
        curr,
        curr.handleOut || curr,
        next.handleIn || next,
        next,
        SEGMENTS_PER_CURVE
      );
      for (const s of seg) out.push(s);
    } else {
      out.push({ x: curr.x, y: curr.y });
    }
  }
  return out;
}

// src/features/editor/render/export/mask-canonicalize.ts
function canonicalizeMask(mask, elemW, elemH) {
  if (mask.enabled === void 0) {
    const t = mask.type;
    if (t === "oval" || t === "rectangle" || t === "custom") {
      return { ...mask };
    }
    return null;
  }
  if (!mask.enabled) return null;
  const opacity = Math.max(0, Math.min(1, (mask.opacity ?? 100) / 100));
  const feather = elemW > 0 ? Math.max(0, mask.feather) / elemW : 0;
  if (mask.type === "oval") {
    const expansion = mask.expansion || 0;
    const rx = Math.max(0, mask.radiusX + expansion);
    const ry = Math.max(0, mask.radiusY + expansion);
    return {
      enabled: true,
      type: "oval",
      x: elemW > 0 ? mask.centerX / elemW : 0.5,
      y: elemH > 0 ? mask.centerY / elemH : 0.5,
      width: elemW > 0 ? 2 * rx / elemW : 0,
      height: elemH > 0 ? 2 * ry / elemH : 0,
      rotation: 0,
      cornerRadius: 0,
      feather,
      opacity,
      inverted: !!mask.inverted,
      points: []
    };
  }
  if (mask.type === "rectangle") {
    const expansion = mask.expansion || 0;
    let x = mask.x || 0;
    let y = mask.y || 0;
    let w = mask.width || 0;
    let h = mask.height || 0;
    const cx = x + w / 2;
    const cy = y + h / 2;
    x = cx - (w / 2 + expansion);
    y = cy - (h / 2 + expansion);
    w = w + expansion * 2;
    h = h + expansion * 2;
    const cornerRadius = w > 0 ? Math.max(0, Math.min(1, 2 * (mask.cornerRadius || 0) / w)) : 0;
    return {
      enabled: true,
      type: "rectangle",
      x: elemW > 0 ? (x + w / 2) / elemW : 0.5,
      y: elemH > 0 ? (y + h / 2) / elemH : 0.5,
      width: elemW > 0 ? w / elemW : 0,
      height: elemH > 0 ? h / elemH : 0,
      rotation: 0,
      cornerRadius,
      feather,
      opacity,
      inverted: !!mask.inverted,
      points: []
    };
  }
  if (mask.type === "custom") {
    const pts = mask.points || [];
    if (pts.length < 3) return null;
    const norm = (p2) => ({
      x: elemW > 0 ? p2.x / elemW : 0,
      y: elemH > 0 ? p2.y / elemH : 0
    });
    const closed = mask.closed !== false;
    const normPts = pts.map((p2) => ({
      x: norm(p2).x,
      y: norm(p2).y,
      handleIn: p2.handleIn ? norm(p2.handleIn) : void 0,
      handleOut: p2.handleOut ? norm(p2.handleOut) : void 0
    }));
    const out = flattenMaskPoints(normPts, closed);
    return {
      enabled: true,
      type: "custom",
      x: 0.5,
      y: 0.5,
      width: 0,
      height: 0,
      rotation: 0,
      cornerRadius: 0,
      feather,
      // Pen/polygon expansion as a fraction of the element width — the
      // runtime SDF shifts by `d - expansion_norm * elem_w` px, matching the
      // preview's stroke dilation / miter erosion. Oval/rect pre-apply
      // expansion into their geometry (unchanged legacy behavior), so this
      // field is consumed for custom shapes only.
      expansion: elemW > 0 ? (mask.expansion || 0) / elemW : 0,
      opacity,
      inverted: !!mask.inverted,
      points: out.map((p2) => ({ x: p2.x, y: p2.y }))
    };
  }
  return null;
}
function canonicalizeClipMasks(details, elemW, elemH) {
  const masks = details.masks;
  if (!masks || !Array.isArray(masks.masks)) return details;
  const out = masks.masks.map((m) => canonicalizeMask(m, elemW, elemH)).filter((m) => m !== null);
  details.masks = { masks: out };
  return details;
}
function canonicalizeEffectMasks(params, elemW, elemH) {
  const em = params.effectMasks;
  if (em && Array.isArray(em.masks)) {
    const out = em.masks.map((m) => canonicalizeMask(m, elemW, elemH)).filter((m) => m !== null);
    params.effectMasks = { masks: out };
  }
  const cdl = params.cdlMasks;
  if (cdl && Array.isArray(cdl.masks) && !params.effectMasks) {
    const out = cdl.masks.map((m) => canonicalizeMask(m, elemW, elemH)).filter((m) => m !== null);
    params.effectMasks = { masks: out };
  }
  if ("cdlMasks" in params) delete params.cdlMasks;
  return params;
}

// src/features/editor/data/font-definitions.ts
var BASE_THUMBNAIL = "https://ik.imagekit.io/lh/fonts/v2/";
var FONT_DEFINITIONS = [
  // ===== INSTAGRAM NATIVE (Meta proprietary - not loadable) =====
  { id: "ig-classic", name: "Classic", category: "instagram", familyType: "instagram", weights: ["light", "regular", "medium"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}classic.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-classic-light", name: "Classic Light", category: "instagram", familyType: "instagram", weights: ["light"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}classic-light.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-classic-medium", name: "Classic Medium", category: "instagram", familyType: "instagram", weights: ["medium"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}classic-medium.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-modern", name: "Modern", category: "instagram", familyType: "instagram", weights: ["regular", "bold"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}modern.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-modern-bold", name: "Modern Bold", category: "instagram", familyType: "instagram", weights: ["bold"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}modern-bold.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-signature", name: "Signature", category: "instagram", familyType: "instagram", weights: ["regular"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}signature.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-editor", name: "Editor", category: "instagram", familyType: "instagram", weights: ["regular"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}editor.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-poster", name: "Poster", category: "instagram", familyType: "instagram", weights: ["regular", "bold"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}poster.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-bubble", name: "Bubble", category: "instagram", familyType: "instagram", weights: ["regular"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}bubble.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-deco", name: "Deco", category: "instagram", familyType: "instagram", weights: ["regular"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}deco.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-speeds", name: "Speeds", category: "instagram", familyType: "instagram", weights: ["regular"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}speeds.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-typewriter", name: "Typewriter", category: "instagram", familyType: "instagram", weights: ["regular"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}typewriter.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-strong", name: "Strong", category: "instagram", familyType: "instagram", weights: ["regular", "bold"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}strong.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-meme", name: "Meme", category: "instagram", familyType: "instagram", weights: ["regular", "bold"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}meme.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-elegant", name: "Elegant", category: "instagram", familyType: "instagram", weights: ["regular"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}elegant.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-directional", name: "Directional", category: "instagram", familyType: "instagram", weights: ["regular"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}directional.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-literature", name: "Literature", category: "instagram", familyType: "instagram", weights: ["regular"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}literature.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-halloween", name: "Halloween", category: "instagram", familyType: "instagram", weights: ["regular"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}halloween.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ig-petite-formal", name: "Petite Formal", category: "instagram", familyType: "instagram", weights: ["regular"], italic: false, languageSupport: ["en"], tags: ["instagram"], thumbnail: `${BASE_THUMBNAIL}petite-formal.png`, previewText: "The quick brown fox", source: "unavailable" },
  // ===== PROFESSIONAL SANS SERIF =====
  { id: "inter", name: "Inter Variable", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: false, languageSupport: ["en", "bn", "hi"], tags: ["sans", "professional", "clean"], thumbnail: `${BASE_THUMBNAIL}inter.png`, previewText: "The quick brown fox", source: "local" },
  { id: "helvetica", name: "Helvetica", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: true, languageSupport: ["en"], tags: ["sans", "professional", "classic"], thumbnail: `${BASE_THUMBNAIL}helvetica.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "arial", name: "Arial", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: true, languageSupport: ["en"], tags: ["sans", "professional", "classic"], thumbnail: `${BASE_THUMBNAIL}arial.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "roboto", name: "Roboto", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: true, languageSupport: ["en", "bn", "hi"], tags: ["sans", "professional", "google"], thumbnail: `${BASE_THUMBNAIL}roboto.png`, previewText: "The quick brown fox", source: "local" },
  { id: "montserrat", name: "Montserrat Variable", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: false, languageSupport: ["en", "bn"], tags: ["sans", "professional", "modern"], thumbnail: `${BASE_THUMBNAIL}montserrat.png`, previewText: "The quick brown fox", source: "local" },
  { id: "poppins", name: "Poppins", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: true, languageSupport: ["en", "bn", "hi"], tags: ["sans", "professional", "modern"], thumbnail: `${BASE_THUMBNAIL}poppins.png`, previewText: "The quick brown fox", source: "local" },
  { id: "manrope", name: "Manrope Variable", category: "sans", familyType: "sans", weights: ["200", "300", "400", "500", "600", "700", "800"], italic: false, languageSupport: ["en"], tags: ["sans", "professional", "modern"], thumbnail: `${BASE_THUMBNAIL}manrope.png`, previewText: "The quick brown fox", source: "local" },
  { id: "sora", name: "Sora", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800"], italic: false, languageSupport: ["en"], tags: ["sans", "professional", "modern"], thumbnail: `${BASE_THUMBNAIL}sora.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/sora/v12/xMQOuFFYT72X5wkB_18qmnndmSdSnh-KIQRDBT9-aXU.woff2", postScriptName: "Sora-Regular" },
  { id: "dm-sans", name: "DM Sans Variable", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: false, languageSupport: ["en"], tags: ["sans", "professional", "modern"], thumbnail: `${BASE_THUMBNAIL}dm-sans.png`, previewText: "The quick brown fox", source: "local" },
  { id: "open-sans", name: "Open Sans", category: "sans", familyType: "sans", weights: ["300", "400", "500", "600", "700", "800"], italic: true, languageSupport: ["en", "bn", "hi"], tags: ["sans", "professional", "google"], thumbnail: `${BASE_THUMBNAIL}open-sans.png`, previewText: "The quick brown fox", source: "local" },
  { id: "lato", name: "Lato", category: "sans", familyType: "sans", weights: ["100", "300", "400", "700", "900"], italic: true, languageSupport: ["en"], tags: ["sans", "professional", "classic"], thumbnail: `${BASE_THUMBNAIL}lato.png`, previewText: "The quick brown fox", source: "local" },
  { id: "avennir", name: "Avenir", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: true, languageSupport: ["en"], tags: ["sans", "professional", "classic"], thumbnail: `${BASE_THUMBNAIL}avennir.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "gotham", name: "Gotham", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: true, languageSupport: ["en"], tags: ["sans", "professional", "modern"], thumbnail: `${BASE_THUMBNAIL}gotham.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "proxima-nova", name: "Proxima Nova", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: true, languageSupport: ["en"], tags: ["sans", "professional", "modern"], thumbnail: `${BASE_THUMBNAIL}proxima-nova.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "frutiger", name: "Frutiger", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: true, languageSupport: ["en"], tags: ["sans", "professional", "classic"], thumbnail: `${BASE_THUMBNAIL}frutiger.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "univers", name: "Univers", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: true, languageSupport: ["en"], tags: ["sans", "professional", "classic"], thumbnail: `${BASE_THUMBNAIL}univers.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "din", name: "DIN", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: false, languageSupport: ["en"], tags: ["sans", "professional", "industrial"], thumbnail: `${BASE_THUMBNAIL}din.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "league-spartan", name: "League Spartan", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: false, languageSupport: ["en"], tags: ["sans", "professional", "bold"], thumbnail: `${BASE_THUMBNAIL}league-spartan.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/leaguespartan/v15/kJEnBuEW6A0lliaV_m88ja5Twtx8BWhtkDVmjZvMV4PZA81d.woff2", postScriptName: "LeagueSpartan-Regular" },
  { id: "oswald", name: "Oswald Variable", category: "sans", familyType: "sans", weights: ["200", "300", "400", "500", "600", "700"], italic: false, languageSupport: ["en", "bn"], tags: ["sans", "professional", "condensed"], thumbnail: `${BASE_THUMBNAIL}oswald.png`, previewText: "The quick brown fox", source: "local" },
  { id: "jost", name: "Jost Variable", category: "sans", familyType: "sans", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: false, languageSupport: ["en"], tags: ["sans", "geometric", "modern"], thumbnail: `${BASE_THUMBNAIL}jost.png`, previewText: "The quick brown fox", source: "local" },
  // ===== SERIF =====
  { id: "playfair-display", name: "Playfair Display Variable", category: "serif", familyType: "serif", weights: ["400", "500", "600", "700", "800", "900"], italic: false, languageSupport: ["en"], tags: ["serif", "elegant", "luxury"], thumbnail: `${BASE_THUMBNAIL}playfair-display.png`, previewText: "The quick brown fox", source: "local" },
  { id: "cormorant-garamond", name: "Cormorant Garamond", category: "serif", familyType: "serif", weights: ["300", "400", "500", "600", "700"], italic: true, languageSupport: ["en"], tags: ["serif", "elegant", "luxury"], thumbnail: `${BASE_THUMBNAIL}cormorant-garamond.png`, previewText: "The quick brown fox", source: "local" },
  { id: "garamond", name: "Garamond", category: "serif", familyType: "serif", weights: ["400", "500", "600", "700"], italic: true, languageSupport: ["en"], tags: ["serif", "classic", "elegant"], thumbnail: `${BASE_THUMBNAIL}garamond.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "baskerville", name: "Baskerville", category: "serif", familyType: "serif", weights: ["400", "500", "600", "700"], italic: true, languageSupport: ["en"], tags: ["serif", "classic", "elegant"], thumbnail: `${BASE_THUMBNAIL}baskerville.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "georgia", name: "Georgia", category: "serif", familyType: "serif", weights: ["400", "500", "600", "700"], italic: true, languageSupport: ["en"], tags: ["serif", "classic", "web"], thumbnail: `${BASE_THUMBNAIL}georgia.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "libre-baskerville", name: "Libre Baskerville", category: "serif", familyType: "serif", weights: ["400", "700"], italic: true, languageSupport: ["en"], tags: ["serif", "classic", "elegant"], thumbnail: `${BASE_THUMBNAIL}libre-baskerville.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/librebaskerville/v14/kmKnZrc3Hgbbcjq75U4uslyuy4kqoSICdKY.woff2", postScriptName: "LibreBaskerville-Regular" },
  { id: "merriweather", name: "Merriweather", category: "serif", familyType: "serif", weights: ["300", "400", "700", "900"], italic: true, languageSupport: ["en", "bn"], tags: ["serif", "readable", "web"], thumbnail: `${BASE_THUMBNAIL}merriweather.png`, previewText: "The quick brown fox", source: "local" },
  { id: "eb-garamond", name: "EB Garamond", category: "serif", familyType: "serif", weights: ["400", "500", "600", "700", "800"], italic: true, languageSupport: ["en"], tags: ["serif", "elegant", "classic"], thumbnail: `${BASE_THUMBNAIL}eb-garamond.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/ebgaramond/v27/SlGDmQSNjdsmc35JDF1K5E55YMjF_7DPuGi-6_RUA4V-e6yHgQ.woff2", postScriptName: "EBGaramond-Regular" },
  { id: "amiri", name: "Amiri", category: "serif", familyType: "serif", weights: ["400", "700"], italic: true, languageSupport: ["en", "ar"], tags: ["serif", "arabic", "elegant"], thumbnail: `${BASE_THUMBNAIL}amiri.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/amiri/v27/J7aRnpd8CGxBHqUptA.woff2", postScriptName: "Amiri-Regular" },
  { id: "aboreto", name: "Aboreto", category: "serif", familyType: "serif", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["serif", "display", "elegant"], thumbnail: `${BASE_THUMBNAIL}aboreto.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/aboreto/v2/5DCXAKLhwDDQ4N8bpKPUAg.woff2", postScriptName: "Aboreto-Regular" },
  { id: "balthazar", name: "Balthazar", category: "serif", familyType: "serif", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["serif", "classic"], thumbnail: `${BASE_THUMBNAIL}balthazar.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/balthazar/v18/d6lKkaajS8Gm4CVQjFEfzh7p.woff2", postScriptName: "Balthazar-Regular" },
  { id: "rhodium-libre", name: "Rhodium Libre", category: "serif", familyType: "serif", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["serif", "elegant"], thumbnail: `${BASE_THUMBNAIL}rhodium-libre.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/rhodiumlibre/v21/1q2AY5adA0tn_ukeHcQHqpx6lEPBew.woff2", postScriptName: "RhodiumLibre-Regular" },
  { id: "oregano", name: "Oregano", category: "serif", familyType: "serif", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["serif", "display"], thumbnail: `${BASE_THUMBNAIL}oregano.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/oregano/v17/If2IXTPxciS3H4S2oZDVPg.woff2", postScriptName: "Oregano-Regular" },
  { id: "instrument-sans", name: "Instrument Sans", category: "serif", familyType: "serif", weights: ["400", "500", "600", "700"], italic: false, languageSupport: ["en"], tags: ["serif", "editorial", "elegant"], thumbnail: `${BASE_THUMBNAIL}instrument-sans.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/instrumentsans/v1/pxicypY5o9IdyXRdG4jolv_5_CoA.woff2", postScriptName: "InstrumentSans-Regular" },
  // ===== SCRIPT =====
  { id: "pacifico", name: "Pacifico", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "fun", "casual"], thumbnail: `${BASE_THUMBNAIL}pacifico.png`, previewText: "The quick brown fox", source: "local" },
  { id: "lobster", name: "Lobster", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "bold", "fun"], thumbnail: `${BASE_THUMBNAIL}lobster.png`, previewText: "The quick brown fox", source: "local" },
  { id: "lobster-two", name: "Lobster Two", category: "script", familyType: "script", weights: ["400", "700"], italic: true, languageSupport: ["en"], tags: ["script", "bold", "fun"], thumbnail: `${BASE_THUMBNAIL}lobster-two.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/lobstertwo/v22/BngRUXZGTXPUvIoyV6yN5-92w7CGwR0.woff2", postScriptName: "LobsterTwo-Regular" },
  { id: "great-vibes", name: "Great Vibes", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "elegant", "calligraphy"], thumbnail: `${BASE_THUMBNAIL}great-vibes.png`, previewText: "The quick brown fox", source: "local" },
  { id: "allura", name: "Allura", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "elegant", "calligraphy"], thumbnail: `${BASE_THUMBNAIL}allura.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/allura/v23/9oRPNYsQpS4zjuA_iwgW.woff2", postScriptName: "Allura-Regular" },
  { id: "dancing-script", name: "Dancing Script", category: "script", familyType: "script", weights: ["400", "500", "600", "700"], italic: false, languageSupport: ["en"], tags: ["script", "fun", "casual"], thumbnail: `${BASE_THUMBNAIL}dancing-script.png`, previewText: "The quick brown fox", source: "local" },
  { id: "sophia", name: "Sophia", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "elegant"], thumbnail: `${BASE_THUMBNAIL}sophia.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "serena", name: "Serena", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "elegant"], thumbnail: `${BASE_THUMBNAIL}serena.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "have-heart", name: "Have Heart", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "romantic"], thumbnail: `${BASE_THUMBNAIL}have-heart.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "beloved-tattoo", name: "Beloved Tattoo", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "tattoo", "edgy"], thumbnail: `${BASE_THUMBNAIL}beloved-tattoo.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "aqua-fina-script", name: "Aqua Fina Script", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "elegant", "thin"], thumbnail: `${BASE_THUMBNAIL}aqua-fina.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "nigellina", name: "Nigellina", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "elegant"], thumbnail: `${BASE_THUMBNAIL}nigellina.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "hello-sister", name: "Hello Sister Script", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "fun", "casual"], thumbnail: `${BASE_THUMBNAIL}hello-sister.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "prosecco-mout", name: "Prosecco and Mout", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "elegant"], thumbnail: `${BASE_THUMBNAIL}prosecco.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "pleasureize", name: "Pleasureize", category: "script", familyType: "script", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["script", "elegant"], thumbnail: `${BASE_THUMBNAIL}pleasureize.png`, previewText: "The quick brown fox", source: "unavailable" },
  // ===== HANDWRITTEN =====
  { id: "kalam", name: "Kalam", category: "handwritten", familyType: "handwritten", weights: ["300", "400", "700"], italic: false, languageSupport: ["en", "bn", "hi"], tags: ["handwritten", "casual"], thumbnail: `${BASE_THUMBNAIL}kalam.png`, previewText: "The quick brown fox", source: "local" },
  { id: "caveat", name: "Caveat", category: "handwritten", familyType: "handwritten", weights: ["400", "500", "600", "700"], italic: false, languageSupport: ["en"], tags: ["handwritten", "casual"], thumbnail: `${BASE_THUMBNAIL}caveat.png`, previewText: "The quick brown fox", source: "local" },
  { id: "pangolin", name: "Pangolin", category: "handwritten", familyType: "handwritten", weights: ["400", "700"], italic: false, languageSupport: ["en"], tags: ["handwritten", "casual"], thumbnail: `${BASE_THUMBNAIL}pangolin.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/pangolin/v12/cY9GfjGcW0FPpi-tWMfN79w.woff2", postScriptName: "Pangolin-Regular" },
  { id: "romanesco", name: "Romanesco", category: "handwritten", familyType: "handwritten", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["handwritten", "elegant"], thumbnail: `${BASE_THUMBNAIL}romanesco.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/romanesco/v22/w8gYH2ozQOY7_r_J7mSX23YK.woff2", postScriptName: "Romanesco-Regular" },
  { id: "barrio", name: "Barrio", category: "handwritten", familyType: "handwritten", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["handwritten", "bold"], thumbnail: `${BASE_THUMBNAIL}barrio.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/barrio/v20/wEO8EBXBk8hBIDi0cgwg.woff2", postScriptName: "Barrio-Regular" },
  { id: "naram-handwriting", name: "Naram Handwriting", category: "handwritten", familyType: "handwritten", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["handwritten", "casual"], thumbnail: `${BASE_THUMBNAIL}naram.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "colleen", name: "Colleen", category: "handwritten", familyType: "handwritten", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["handwritten", "elegant"], thumbnail: `${BASE_THUMBNAIL}colleen.png`, previewText: "The quick brown fox", source: "unavailable" },
  // ===== DISPLAY =====
  { id: "anton", name: "Anton", category: "display", familyType: "display", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["display", "bold", "impact"], thumbnail: `${BASE_THUMBNAIL}anton.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/anton/v25/1Ptgg87GROyAm3K8-C80S3t1.woff2", postScriptName: "Anton-Regular" },
  { id: "archivo-black", name: "Archivo Black", category: "display", familyType: "display", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["display", "bold", "impact"], thumbnail: `${BASE_THUMBNAIL}archivo-black.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/archivoblack/v21/HTxqL289NzCGg4MzN14OSj6ExnTzivB1.woff2", postScriptName: "ArchivoBlack-Regular" },
  { id: "luckiest-guy", name: "Luckiest Guy", category: "display", familyType: "display", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["display", "fun", "bold"], thumbnail: `${BASE_THUMBNAIL}luckiest-guy.png`, previewText: "The quick brown fox", source: "local" },
  { id: "bangers", name: "Bangers", category: "display", familyType: "display", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["display", "fun", "comic"], thumbnail: `${BASE_THUMBNAIL}bangers.png`, previewText: "The quick brown fox", source: "local" },
  { id: "climate-crisis", name: "Climate Crisis", category: "display", familyType: "display", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["display", "dramatic"], thumbnail: `${BASE_THUMBNAIL}climate-crisis.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/climatecrisis/v15/wEOpEB3AntNeKCPBVW9XOKlmp3AUgWFN1DvIvcM0gFpKiq8q.woff2", postScriptName: "ClimateCrisis-Regular" },
  { id: "limelight", name: "Limelight", category: "display", familyType: "display", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["display", "elegant", "art-deco"], thumbnail: `${BASE_THUMBNAIL}limelight.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/limelight/v21/XLYkIZL7aopJVbZJHDuoOulH.woff2", postScriptName: "Limelight-Regular" },
  { id: "mantica-black", name: "Mantica Black", category: "display", familyType: "display", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["display", "bold"], thumbnail: `${BASE_THUMBNAIL}mantica-black.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "power-grotesque-black", name: "Power Grotesque Black", category: "display", familyType: "display", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["display", "bold", "modern"], thumbnail: `${BASE_THUMBNAIL}power-grotesque.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "tt-cometus-black", name: "TT Cometus Black", category: "display", familyType: "display", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["display", "bold"], thumbnail: `${BASE_THUMBNAIL}tt-cometus.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "erika-one", name: "Erika One", category: "display", familyType: "display", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["display", "bold"], thumbnail: `${BASE_THUMBNAIL}erika-one.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "bebas-neue", name: "Bebas Neue", category: "display", familyType: "display", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["display", "bold", "condensed"], thumbnail: `${BASE_THUMBNAIL}bebas-neue.png`, previewText: "The quick brown fox", source: "local" },
  // ===== BENGALI / INDIC =====
  { id: "aneek-bangla", name: "Aneek Bangla Variable", category: "bengali", familyType: "bengali", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: false, languageSupport: ["bn"], tags: ["bengali", "indic"], thumbnail: `${BASE_THUMBNAIL}aneek-bangla.png`, previewText: "The quick brown fox", source: "local" },
  { id: "mukta", name: "Mukta", category: "bengali", familyType: "bengali", weights: ["200", "300", "400", "500", "600", "700", "800"], italic: false, languageSupport: ["bn", "hi"], tags: ["bengali", "indic", "devanagari"], thumbnail: `${BASE_THUMBNAIL}mukta.png`, previewText: "The quick brown fox", source: "local" },
  { id: "labonia", name: "Labonia", category: "bengali", familyType: "bengali", weights: ["400"], italic: false, languageSupport: ["bn"], tags: ["bengali", "indic"], thumbnail: `${BASE_THUMBNAIL}labonia.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "pragati", name: "Pragati", category: "bengali", familyType: "bengali", weights: ["400", "500", "600", "700"], italic: false, languageSupport: ["bn", "hi"], tags: ["bengali", "indic", "devanagari"], thumbnail: `${BASE_THUMBNAIL}pragati.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "rajnani", name: "Rajnani", category: "bengali", familyType: "bengali", weights: ["400"], italic: false, languageSupport: ["bn", "hi"], tags: ["bengali", "indic", "devanagari"], thumbnail: `${BASE_THUMBNAIL}rajnani.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "hind-celebrity", name: "Hind Celebrity", category: "bengali", familyType: "bengali", weights: ["400", "500", "600", "700"], italic: false, languageSupport: ["bn", "hi"], tags: ["bengali", "indic", "devanagari"], thumbnail: `${BASE_THUMBNAIL}hind-celebrity.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "amita", name: "Amita", category: "bengali", familyType: "bengali", weights: ["400", "500", "600", "700"], italic: false, languageSupport: ["bn", "hi"], tags: ["bengali", "indic", "devanagari"], thumbnail: `${BASE_THUMBNAIL}amita.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/amita/v20/HhyaU5si9Om7PTloC_U.woff2", postScriptName: "Amita-Regular" },
  // ===== GRAFFITI =====
  { id: "road-rage", name: "Road Rage", category: "graffiti", familyType: "graffiti", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["graffiti", "street", "urban"], thumbnail: `${BASE_THUMBNAIL}road-rage.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/roadrage/v9/6NUU8F2fKAOBKjjr4ekfs8wB.woff2", postScriptName: "RoadRage-Regular" },
  { id: "atomic-marker", name: "Atomic Marker", category: "graffiti", familyType: "graffiti", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["graffiti", "marker"], thumbnail: `${BASE_THUMBNAIL}atomic-marker.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "drip-drop", name: "Drip Drop", category: "graffiti", familyType: "graffiti", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["graffiti", "drip"], thumbnail: `${BASE_THUMBNAIL}drip-drop.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ink-toner", name: "Ink Toner", category: "graffiti", familyType: "graffiti", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["graffiti", "ink"], thumbnail: `${BASE_THUMBNAIL}ink-toner.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "hood", name: "Hood", category: "graffiti", familyType: "graffiti", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["graffiti", "street"], thumbnail: `${BASE_THUMBNAIL}hood.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "cactus-jack", name: "Cactus Jack", category: "graffiti", familyType: "graffiti", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["graffiti", "western"], thumbnail: `${BASE_THUMBNAIL}cactus-jack.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "city-boy-tm", name: "City Boy TM", category: "graffiti", familyType: "graffiti", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["graffiti", "urban"], thumbnail: `${BASE_THUMBNAIL}city-boy.png`, previewText: "The quick brown fox", source: "unavailable" },
  // ===== HORROR =====
  { id: "halloween", name: "Halloween", category: "horror", familyType: "horror", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["horror", "spooky", "halloween"], thumbnail: `${BASE_THUMBNAIL}halloween.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "psycho", name: "Psycho", category: "horror", familyType: "horror", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["horror", "scary"], thumbnail: `${BASE_THUMBNAIL}psycho.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "psychotic", name: "Psychotic", category: "horror", familyType: "horror", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["horror", "scary"], thumbnail: `${BASE_THUMBNAIL}psychotic.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "goblin-tia", name: "Goblin Tia", category: "horror", familyType: "horror", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["horror", "fantasy"], thumbnail: `${BASE_THUMBNAIL}goblin-tia.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "ruby-dirt", name: "Ruby Dirt", category: "horror", familyType: "horror", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["horror", "grunge"], thumbnail: `${BASE_THUMBNAIL}ruby-dirt.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "savage-sword", name: "Savage Sword", category: "horror", familyType: "horror", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["horror", "fantasy"], thumbnail: `${BASE_THUMBNAIL}savage-sword.png`, previewText: "The quick brown fox", source: "unavailable" },
  // ===== RACING =====
  { id: "racing-sans-one", name: "Racing Sans One", category: "racing", familyType: "racing", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["racing", "speed", "fast"], thumbnail: `${BASE_THUMBNAIL}racing-sans-one.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/racingsansone/v17/tssqApdaRQokwFjFJjvM6h2Wpg2IS18.woff2", postScriptName: "RacingSansOne-Regular" },
  { id: "speeds", name: "Speeds", category: "racing", familyType: "racing", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["racing", "speed"], thumbnail: `${BASE_THUMBNAIL}speeds.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "offside", name: "Offside", category: "racing", familyType: "racing", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["racing", "speed"], thumbnail: `${BASE_THUMBNAIL}offside.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/offside/v26/HI_KiYMWKa9QrAykc5boRw.woff2", postScriptName: "Offside-Regular" },
  { id: "oswald-black", name: "Oswald Black", category: "racing", familyType: "racing", weights: ["700"], italic: false, languageSupport: ["en"], tags: ["racing", "bold"], thumbnail: `${BASE_THUMBNAIL}oswald-black.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/oswald/v57/TK3_WkUHHAIjg75cFRf3bXL8LICs1xZosUZiZQ.woff2", postScriptName: "Oswald-Bold" },
  { id: "league-spartan-black", name: "League Spartan Black", category: "racing", familyType: "racing", weights: ["900"], italic: false, languageSupport: ["en"], tags: ["racing", "bold"], thumbnail: `${BASE_THUMBNAIL}league-spartan-black.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/leaguespartan/v15/kJEnBuEW6A0lliaV_m88ja5Twtx8BWhtkDVmjZvMV4PZA81d.woff2", postScriptName: "LeagueSpartan-Black" },
  // ===== MONOSPACE =====
  { id: "typewriter", name: "Typewriter", category: "mono", familyType: "mono", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["mono", "typewriter"], thumbnail: `${BASE_THUMBNAIL}typewriter.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "code-mono", name: "CodeMono", category: "mono", familyType: "mono", weights: ["400", "500", "600", "700"], italic: true, languageSupport: ["en"], tags: ["mono", "code", "programming"], thumbnail: `${BASE_THUMBNAIL}code-mono.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "jetbrains-mono", name: "JetBrains Mono Variable", category: "mono", familyType: "mono", weights: ["100", "200", "300", "400", "500", "600", "700", "800"], italic: false, languageSupport: ["en"], tags: ["mono", "code", "programming"], thumbnail: `${BASE_THUMBNAIL}jetbrains-mono.png`, previewText: "The quick brown fox", source: "local" },
  { id: "fira-code", name: "Fira Code", category: "mono", familyType: "mono", weights: ["300", "400", "500", "600", "700"], italic: false, languageSupport: ["en"], tags: ["mono", "code", "programming"], thumbnail: `${BASE_THUMBNAIL}fira-code.png`, previewText: "The quick brown fox", source: "local" },
  { id: "ibm-plex-mono", name: "IBM Plex Mono", category: "mono", familyType: "mono", weights: ["100", "200", "300", "400", "500", "600", "700"], italic: true, languageSupport: ["en"], tags: ["mono", "code", "professional"], thumbnail: `${BASE_THUMBNAIL}ibm-plex-mono.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/ibmplexmono/v19/-F63fjptAgt5VM-kVkqdyU8n5igy1MCzb9M.woff2", postScriptName: "IBMPlexMono-Regular" },
  { id: "press-start-2p", name: "Press Start 2P", category: "mono", familyType: "mono", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["mono", "pixel", "retro"], thumbnail: `${BASE_THUMBNAIL}press-start-2p.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/pressstart2p/v16/e3t4euO8T-267oIAQAu6jDQyK3nVivM.woff2", postScriptName: "PressStart2P-Regular" },
  { id: "vt323", name: "VT323", category: "mono", familyType: "mono", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["mono", "pixel", "retro", "terminal"], thumbnail: `${BASE_THUMBNAIL}vt323.png`, previewText: "The quick brown fox", source: "local" },
  { id: "atp", name: "ATP", category: "mono", familyType: "mono", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["mono", "racing"], thumbnail: `${BASE_THUMBNAIL}atp.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "atp-stages", name: "ATP Stages", category: "mono", familyType: "mono", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["mono", "racing"], thumbnail: `${BASE_THUMBNAIL}atp-stages.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "screen", name: "Screen", category: "mono", familyType: "mono", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["mono", "terminal"], thumbnail: `${BASE_THUMBNAIL}screen.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "doto", name: "Doto", category: "mono", familyType: "mono", weights: ["100", "200", "300", "400", "500", "600", "700", "800", "900"], italic: false, languageSupport: ["en"], tags: ["mono", "pixel"], thumbnail: `${BASE_THUMBNAIL}doto.png`, previewText: "The quick brown fox", source: "google", url: "https://fonts.gstatic.com/s/doto/v3/t5t6IRMbNJ6TQG7Il_EKPqP9zTnvqouBWho.woff2", postScriptName: "Doto-Regular" },
  // ===== LUXURY =====
  { id: "bordeni-moda", name: "Bordeni Moda", category: "luxury", familyType: "luxury", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["luxury", "elegant", "serif"], thumbnail: `${BASE_THUMBNAIL}bordeni-moda.png`, previewText: "The quick brown fox", source: "unavailable" },
  { id: "luster-tm", name: "Luster TM", category: "luxury", familyType: "luxury", weights: ["400"], italic: false, languageSupport: ["en"], tags: ["luxury", "elegant"], thumbnail: `${BASE_THUMBNAIL}luster-tm.png`, previewText: "The quick brown fox", source: "unavailable" }
];
var DEFAULT_FONT = {
  id: "inter",
  name: "Inter Variable",
  category: "sans",
  familyType: "sans",
  weights: ["400", "500", "600", "700"],
  italic: false,
  languageSupport: ["en"],
  tags: ["sans", "professional"],
  thumbnail: `${BASE_THUMBNAIL}inter.png`,
  previewText: "The quick brown fox",
  source: "local"
};

// src/features/editor/render/transition-shaders.ts
var SHARED_HEADER = `#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 fragColor;

uniform sampler2D u_textureA;
uniform sampler2D u_textureB;
uniform float u_progress;
uniform vec2 u_resolution;

// Rec.709 luma
float luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

// Gamma conversion helpers
vec3 srgbToLinear(vec3 c) { return pow(c, vec3(2.2)); }
vec3 linearToSrgb(vec3 c) { return pow(c, vec3(1.0 / 2.2)); }
vec3 mixLinear(vec3 a, vec3 b, float t) { return linearToSrgb(mix(srgbToLinear(a), srgbToLinear(b), t)); }

// Pseudo-random
float hash(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

// Noise
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = hash(i);
  float b = hash(i + vec2(1.0, 0.0));
  float c = hash(i + vec2(0.0, 1.0));
  float d = hash(i + vec2(1.0, 1.0));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// -- Cross-backend deterministic hashing (ihash / iinoise) --
// fract(sin())*K hashes diverge irreducibly between GL drivers and the native
// WGSL backend (ulp differences flip pseudo-random values), which breaks any
// transition whose wipe/threshold decisions consume them. ihash uses only
// integer bit math \u2014 bit-reproducible everywhere. iinoise is value noise over
// the ihash lattice with identical smoothstep weights. The native WGSL ports
// implement the exact same functions. Used ONLY by transitions that need
// deterministic cross-backend randomness.
float ihash(vec2 p) {
  int n = int(p.x) * 374761393 + int(p.y) * 668265263;
  n = (n ^ (n >> 13)) * 1274126177;
  n = n ^ (n >> 16);
  return float(n & 0x7fffffff) / 2147483647.0;
}
float iinoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = ihash(i);
  float b = ihash(i + vec2(1.0, 0.0));
  float c = ihash(i + vec2(0.0, 1.0));
  float d = ihash(i + vec2(1.0, 1.0));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
`;
function shader(body, defaultUniforms = {}, description = "") {
  return {
    fragment: SHARED_HEADER + "\n" + body,
    defaultUniforms,
    description
  };
}
var CROSS_DISSOLVE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Gamma-correct blending: sRGB \u2192 linear \u2192 blend \u2192 sRGB
  vec3 linearA = pow(a.rgb, vec3(2.2));
  vec3 linearB = pow(b.rgb, vec3(2.2));
  vec3 mixed = mix(linearA, linearB, u_progress);
  fragColor = vec4(pow(mixed, vec3(1.0 / 2.2)), 1.0);
}
`, {}, "Classic cross dissolve \u2014 gamma-correct linear blend between clips");
var ADDITIVE_DISSOLVE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Additive dissolve (Premiere Pro-accurate): ADD pixel values together
  // Both clips at full intensity, highlights build up and clip
  // Formula: result = A * (1-progress) + B * progress + A * B (additive accumulation)
  // Simplified: result = A + B * progress (clamped to [0,1])
  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);
  // Additive: sum both clips, with B fading in via progress
  vec3 result = linearA + linearB * u_progress;
  // Clamp in linear space \u2014 highlights bloom/clip as in Premiere
  fragColor = vec4(linearToSrgb(clamp(result, 0.0, 1.0)), 1.0);
}
`, {}, "Additive dissolve \u2014 pixel values ADD together, highlights bloom and clip. A + B*progress");
var NON_ADDITIVE_DISSOLVE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);

  // Non-additive dissolve: standard blend but with NORMALIZED weights
  // so total brightness is preserved (doesn't exceed the brighter of the two clips).
  //
  // Cross dissolve at midpoint: 0.5*A + 0.5*B \u2014 if both are bright, output is brighter
  // Non-additive: normalizes the weights so total contribution = 1.0, preventing buildup
  //
  // At progress=0.5: both clips contribute 50% but the pixel doesn't get brighter
  // This is different from cross dissolve where 0.5*A + 0.5*B can exceed max(A,B)

  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);

  float weightA = 1.0 - u_progress;
  float weightB = u_progress;

  // Normalize: if both weights are nonzero, scale so total = 1
  // This prevents the "bright flash" that cross dissolve has at midpoint
  float totalWeight = weightA + weightB;
  if (totalWeight > 0.0) {
    weightA /= totalWeight;
    weightB /= totalWeight;
  }

  // Per-pixel normalization: scale by the max luminance contribution
  // This ensures the output never exceeds the brighter of the two input pixels
  float lumA = luma(linearA);
  float lumB = luma(linearB);
  float blendedLum = luma(linearA * weightA + linearB * weightB);
  float maxLum = max(lumA, lumB);

  vec3 mixed = linearA * weightA + linearB * weightB;
  if (blendedLum > maxLum && blendedLum > 0.001) {
    mixed *= maxLum / blendedLum;
  }

  fragColor = vec4(linearToSrgb(mixed), 1.0);
}
`, {}, "Non-additive dissolve \u2014 normalized blend that preserves brightness, no additive buildup at midpoint");
var FILM_DISSOLVE = shader(`
uniform float u_exposure; // 0\u2013100, default 30 \u2014 controls how "film-like" the dissolve is
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);

  // Film dissolve mimics optical printer dissolves:
  // 1. Non-linear curve \u2014 dissolve accelerates through the middle (optical printer lamp response)
  // 2. Lifted blacks \u2014 film stock can't hold pure black during dissolves
  // 3. Compressed highlights \u2014 film stock response compresses bright areas
  // 4. Subtle warm shift \u2014 optical printer lamp color temperature
  // 5. Desaturation during the dissolve \u2014 saturation dip at midpoint

  // Optical printer curve: peaks early (faster brightening, slower fade-out)
  // Using a cubic ease-in that front-loads the dissolve
  float p = u_progress;
  float filmCurve = 1.0 - pow(1.0 - p, 3.0); // ease-out cubic (front-loaded)

  // Film stock response: lifted blacks, compressed highlights
  float lift = 0.03 * (1.0 - abs(2.0 * p - 1.0)); // peak at midpoint
  float compress = 0.95; // film stock can't reach pure white

  // Desaturation during dissolve midpoint
  float satDrop = 1.0 - 0.15 * sin(p * 3.14159); // 15% desaturation at midpoint

  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);

  // Blend with film curve
  vec3 mixed = mix(linearA, linearB, filmCurve);

  // Apply film stock characteristics
  mixed = mixed * compress + lift; // compress highlights, lift blacks

  // Desaturate at midpoint
  float lum = luma(mixed);
  mixed = mix(vec3(lum), mixed, satDrop);

  // Subtle warm shift (optical printer lamp \u2014 slight amber tint)
  float warmth = 0.02 * sin(p * 3.14159); // peaks at midpoint
  mixed.r += warmth;
  mixed.g += warmth * 0.5;

  // Blend strength \u2014 the film characteristics are strongest at the dissolve midpoint
  float strength = u_exposure / 100.0;
  vec3 straightMix = mix(linearA, linearB, p); // standard blend for comparison
  mixed = mix(straightMix, mixed, strength * sin(p * 3.14159));

  fragColor = vec4(linearToSrgb(clamp(mixed, 0.0, 1.0)), 1.0);
}
`, { u_exposure: 30 }, "Film dissolve \u2014 optical printer simulation with lifted blacks, compressed highlights, desaturation, warm shift");
var DIP_TO_BLACK = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float halfP = u_progress * 2.0;
  if (u_progress < 0.5) {
    fragColor = vec4(a.rgb * (1.0 - halfP), 1.0);
  } else {
    fragColor = vec4(b.rgb * (halfP - 1.0), 1.0);
  }
}
`, {}, "Dip to black \u2014 both clips fade through black");
var DIP_TO_WHITE = shader(`
uniform float u_dipColor_r;
uniform float u_dipColor_g;
uniform float u_dipColor_b;
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec3 dipColor = vec3(u_dipColor_r, u_dipColor_g, u_dipColor_b);
  // Gamma-correct blending through dip color
  vec3 linearA = srgbToLinear(a.rgb);
  vec3 linearB = srgbToLinear(b.rgb);
  vec3 linearDip = srgbToLinear(dipColor);
  float halfP = u_progress * 2.0;
  vec3 mixed;
  if (u_progress < 0.5) {
    mixed = mix(linearA, linearDip, halfP);
  } else {
    mixed = mix(linearDip, linearB, halfP - 1.0);
  }
  fragColor = vec4(linearToSrgb(mixed), 1.0);
}
`, { u_dipColor_r: 1, u_dipColor_g: 1, u_dipColor_b: 1 }, "Dip to white \u2014 gamma-correct blend through white/color");
var WIPE = shader(`
uniform float u_softness;  // 0\u2013100, default 0
uniform float u_direction; // 0=left-to-right, 1=right-to-left, 2=top-to-bottom, 3=bottom-to-top
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 uv = v_uv;
  float edge;
  float s = u_softness / 100.0 * 0.15;
  if (u_direction < 0.5) {
    edge = smoothstep(u_progress - s, u_progress + s, uv.x);
  } else if (u_direction < 1.5) {
    edge = smoothstep(1.0 - u_progress - s, 1.0 - u_progress + s, uv.x);
  } else if (u_direction < 2.5) {
    edge = smoothstep(u_progress - s, u_progress + s, uv.y);
  } else {
    edge = smoothstep(1.0 - u_progress - s, 1.0 - u_progress + s, uv.y);
  }
  fragColor = mix(b, a, edge);
}
`, { u_softness: 0, u_direction: 0 }, "Clean directional wipe with optional softness");
var CHECKERBOARD = shader(`
uniform float u_width;  // 5\u2013200 px, default 50
uniform float u_height; // 5\u2013200 px, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;

  // Checkerboard: staggered reveal per cell
  vec2 blockSize = vec2(u_width, u_height) / u_resolution;
  vec2 grid = floor(v_uv / blockSize);

  // Random stagger delay per cell
  float delay = hash(grid) * 0.5;
  float localP = clamp((t - delay) / (1.0 - delay), 0.0, 1.0);

  // Smooth reveal
  float edge = smoothstep(0.3, 0.7, localP);

  fragColor = mix(a, b, edge);
  fragColor.a = 1.0;
}
`, { u_width: 50, u_height: 50 }, "Checkerboard \u2014 staggered cell reveal");
var CLOCK_WIPE = shader(`
uniform float u_startAngle; // -180 to 180, default -90 (top)
uniform float u_softness;   // 0\u2013100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float angle = atan(center.y, center.x) + 3.14159265;
  float startRad = (u_startAngle + 180.0) * 3.14159265 / 180.0;
  float relAngle = mod(angle - startRad, 6.2831853);
  float sweepAngle = u_progress * 6.2831853;
  float s = u_softness / 100.0 * 0.3;
  float edge = s > 0.0
    ? smoothstep(sweepAngle - s, sweepAngle + s, relAngle)
    : step(relAngle, sweepAngle);
  fragColor = mix(a, b, edge);
}
`, { u_startAngle: -90, u_softness: 0 }, "Clock wipe \u2014 radial sweep with optional softness");
var INSET = shader(`
uniform float u_softness; // 0\u2013100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float scale = 1.0 - u_progress;
  vec2 halfSize = vec2(scale * 0.5);
  vec2 center = vec2(0.5);
  vec2 dist = abs(v_uv - center);
  float s = u_softness / 100.0 * 0.08;
  float edgeX = s > 0.0 ? smoothstep(halfSize.x - s, halfSize.x + s, dist.x) : step(dist.x, halfSize.x);
  float edgeY = s > 0.0 ? smoothstep(halfSize.y - s, halfSize.y + s, dist.y) : step(dist.y, halfSize.y);
  float edge = edgeX * edgeY;
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Inset \u2014 small box expanding from center with optional softness");
var PINWHEEL = shader(`
uniform float u_blades;  // 2\u201312, default 4
uniform float u_softness; // 0\u2013100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float angle = atan(center.y, center.x) + 3.14159265;
  float bladeAngle = 6.2831853 / u_blades;
  float relAngle = mod(angle, bladeAngle);
  float bladeP = relAngle / bladeAngle;
  float s = u_softness / 100.0 * 0.15;
  float edge = s > 0.0
    ? smoothstep(u_progress - s, u_progress + s, bladeP)
    : step(bladeP, u_progress);
  fragColor = mix(a, b, edge);
}
`, { u_blades: 4, u_softness: 0 }, "Pinwheel \u2014 spinning sectors reveal with optional softness");
var RADIAL_WIPE = shader(`
uniform float u_angle;    // 0\u2013360, default 0 (start angle)
uniform float u_softness; // 0\u2013100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float theta = atan(center.y, center.x);
  float startRad = u_angle * 3.14159265 / 180.0;
  float relAngle = mod(theta - startRad, 6.2831853);
  float sweep = u_progress * 6.2831853;
  float s = u_softness / 100.0 * 0.3;
  float edge = s > 0.0
    ? smoothstep(sweep - s, sweep + s, relAngle)
    : step(relAngle, sweep);
  fragColor = mix(a, b, edge);
}
`, { u_angle: 0, u_softness: 0 }, "Radial wipe \u2014 configurable start angle with optional softness");
var RANDOM_BLOCKS = shader(`
uniform float u_blockSize; // 5\u2013200 px, default 30
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 blockPx = vec2(u_blockSize) / u_resolution;
  vec2 grid = floor(v_uv / blockPx);
  float delay = hash(grid);
  float localP = clamp((u_progress - delay) / (1.0 - delay * 0.8), 0.0, 1.0);
  float edge = step(0.5, localP);
  fragColor = mix(a, b, edge);
}
`, { u_blockSize: 30 }, "Random blocks dissolve to reveal");
var RANDOM_WIPE = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Random per-column wipe
  float n = hash(vec2(floor(v_uv.x * u_resolution.x), 0.0));
  float localP = clamp((u_progress - n * 0.5) / (1.0 - n * 0.5), 0.0, 1.0);
  float edge = step(v_uv.y, localP);
  fragColor = mix(a, b, edge);
}
`, {}, "Random wipe \u2014 random per-column dissolve");
var SPIRAL_BOXES = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Spiral pattern using polar coordinates
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  float theta = atan(center.y, center.x);
  // Spiral arm
  float spiral = fract(theta / 6.2831853 + r * 3.0 - u_progress * 2.0);
  float edge = step(spiral, 0.5);
  fragColor = mix(a, b, edge);
}
`, {}, "Spiral boxes \u2014 spiral inward reveal");
var WEDGE_WIPE = shader(`
uniform float u_softness; // 0\u2013100, default 0 (feather wedge edge)
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Wedge: two opposing triangular sectors
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float angle = atan(center.y, center.x);
  float wedge = abs(sin(angle));
  // Professional addition: feather the wedge edge
  float s = u_softness / 100.0 * 0.2;
  float edge = s > 0.0
    ? smoothstep(u_progress - s, u_progress + s, wedge)
    : step(wedge, u_progress);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Wedge wipe \u2014 wedge-shaped radial wipe with optional feather");
var SLIDE = shader(`
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
void main() {
  vec2 uv = v_uv;
  float dx = 0.0, dy = 0.0;
  if (u_direction < 0.5)       dx = u_progress;
  else if (u_direction < 1.5)  dx = -u_progress;
  else if (u_direction < 2.5)  dy = u_progress;
  else                         dy = -u_progress;
  // Clip A slides out
  vec2 uvA = uv - vec2(dx, dy);
  vec2 uvB = uv - vec2(dx, dy) + vec2(
    u_direction < 0.5 ? -1.0 : u_direction < 1.5 ? 1.0 : 0.0,
    u_direction < 2.5 ? (u_direction < 1.5 ? 0.0 : -1.0) : 1.0
  );
  // Simpler: just offset both clips
  vec4 a = texture(u_textureA, uv + vec2(dx, dy));
  vec4 b = texture(u_textureB, uv + vec2(dx, dy) - vec2(
    u_direction < 0.5 ? 1.0 : u_direction < 1.5 ? -1.0 : 0.0,
    u_direction >= 2.0 ? (u_direction < 2.5 ? 1.0 : -1.0) : 0.0
  ));
  // Blend based on which is in bounds
  bool aInBounds = (uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0);
  vec4 colorA = (uv.x - dx >= 0.0 && uv.x - dx <= 1.0) ? texture(u_textureA, vec2(uv.x - dx, uv.y)) : vec4(0.0);
  vec4 colorB;
  if (u_direction < 0.5) {
    colorB = (uv.x - dx + 1.0 >= 0.0 && uv.x - dx + 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x - dx + 1.0, uv.y)) : vec4(0.0);
  } else if (u_direction < 1.5) {
    colorB = (uv.x - dx - 1.0 >= 0.0 && uv.x - dx - 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x - dx - 1.0, uv.y)) : vec4(0.0);
  } else if (u_direction < 2.5) {
    colorB = (uv.y - dy + 1.0 >= 0.0 && uv.y - dy + 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x, uv.y - dy + 1.0)) : vec4(0.0);
  } else {
    colorB = (uv.y - dy - 1.0 >= 0.0 && uv.y - dy - 1.0 <= 1.0) ? texture(u_textureB, vec2(uv.x, uv.y - dy - 1.0)) : vec4(0.0);
  }
  fragColor = u_direction < 0.5 || u_direction < 1.5
    ? (uv.x < dx ? colorB : colorA)
    : (uv.y < dy ? colorB : colorA);
}
`, { u_direction: 1 }, "Slide \u2014 new clip slides over old clip");
var PUSH = shader(`
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
void main() {
  vec4 a, b;
  if (u_direction < 0.5) {
    // Push from left: A moves right, B enters from left
    float off = u_progress;
    a = (v_uv.x - off >= 0.0 && v_uv.x - off <= 1.0) ? texture(u_textureA, vec2(v_uv.x - off, v_uv.y)) : vec4(0.0);
    b = (v_uv.x + 1.0 - off >= 0.0 && v_uv.x + 1.0 - off <= 1.0) ? texture(u_textureB, vec2(v_uv.x + 1.0 - off, v_uv.y)) : vec4(0.0);
  } else if (u_direction < 1.5) {
    float off = u_progress;
    a = (v_uv.x + off >= 0.0 && v_uv.x + off <= 1.0) ? texture(u_textureA, vec2(v_uv.x + off, v_uv.y)) : vec4(0.0);
    b = (v_uv.x - 1.0 + off >= 0.0 && v_uv.x - 1.0 + off <= 1.0) ? texture(u_textureB, vec2(v_uv.x - 1.0 + off, v_uv.y)) : vec4(0.0);
  } else if (u_direction < 2.5) {
    float off = u_progress;
    a = (v_uv.y - off >= 0.0 && v_uv.y - off <= 1.0) ? texture(u_textureA, vec2(v_uv.x, v_uv.y - off)) : vec4(0.0);
    b = (v_uv.y + 1.0 - off >= 0.0 && v_uv.y + 1.0 - off <= 1.0) ? texture(u_textureB, vec2(v_uv.x, v_uv.y + 1.0 - off)) : vec4(0.0);
  } else {
    float off = u_progress;
    a = (v_uv.y + off >= 0.0 && v_uv.y + off <= 1.0) ? texture(u_textureA, vec2(v_uv.x, v_uv.y + off)) : vec4(0.0);
    b = (v_uv.y - 1.0 + off >= 0.0 && v_uv.y - 1.0 + off <= 1.0) ? texture(u_textureB, vec2(v_uv.x, v_uv.y - 1.0 + off)) : vec4(0.0);
  }
  fragColor = a + b;
  fragColor.a = 1.0;
}
`, { u_direction: 1 }, "Push \u2014 new clip pushes old clip off edge");
var CENTER_SPLIT = shader(`
uniform float u_splitDir; // 0=horizontal, 1=vertical
uniform float u_softness; // 0\u2013100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float split = u_progress * 0.5;
  float s = u_softness / 100.0 * 0.05;
  float edge;
  if (u_splitDir < 0.5) {
    float leftEdge = 0.5 - split;
    float rightEdge = 0.5 + split;
    if (s > 0.0) {
      float left = smoothstep(leftEdge - s, leftEdge + s, v_uv.x);
      float right = 1.0 - smoothstep(rightEdge - s, rightEdge + s, v_uv.x);
      edge = 1.0 - left * right;
    } else {
      edge = step(leftEdge, v_uv.x) * step(v_uv.x, rightEdge);
    }
  } else {
    float topEdge = 0.5 - split;
    float bottomEdge = 0.5 + split;
    if (s > 0.0) {
      float top = smoothstep(topEdge - s, topEdge + s, v_uv.y);
      float bottom = 1.0 - smoothstep(bottomEdge - s, bottomEdge + s, v_uv.y);
      edge = 1.0 - top * bottom;
    } else {
      edge = step(topEdge, v_uv.y) * step(v_uv.y, bottomEdge);
    }
  }
  fragColor = mix(a, b, edge);
}
`, { u_splitDir: 0, u_softness: 0 }, "Center split \u2014 clip splits from center with optional softness");
var WHIP = shader(`
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
uniform float u_blur;      // 0\u2013100, default 30
void main() {
  // High-speed slide with directional motion blur
  float blurPx = u_blur / 100.0 * 20.0;
  vec4 color = vec4(0.0);
  float total = 0.0;
  for (float i = -4.0; i <= 4.0; i += 1.0) {
    float weight = 1.0 - abs(i) / 5.0;
    float t = u_progress + i * blurPx / u_resolution.x * 0.1;
    t = clamp(t, 0.0, 1.0);
    vec2 off = vec2(0.0);
    if (u_direction < 0.5)       off.x = t;
    else if (u_direction < 1.5)  off.x = -t;
    else if (u_direction < 2.5)  off.y = t;
    else                         off.y = -t;
    vec4 a = texture(u_textureA, v_uv + off);
    vec4 b = texture(u_textureB, v_uv + off - vec2(
      u_direction < 0.5 ? 1.0 : u_direction < 1.5 ? -1.0 : 0.0,
      u_direction >= 2.0 ? (u_direction < 2.5 ? 1.0 : -1.0) : 0.0
    ));
    float edge = step(v_uv.x + off.x, u_progress);
    color += mix(a, b, edge) * weight;
    total += weight;
  }
  fragColor = color / total;
  fragColor.a = 1.0;
}
`, { u_direction: 1, u_blur: 30 }, "Whip \u2014 high-speed slide with motion blur");
var BAND_SLIDE = shader(`
uniform float u_bands;     // 2\u201320, default 4
uniform float u_direction; // 0=from-left, 1=from-right, 2=from-top, 3=from-bottom
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float band;
  if (u_direction < 2.0) {
    band = floor(v_uv.y * u_bands);
    float localUV = fract(v_uv.y * u_bands);
    float dir = mod(band, 2.0) < 1.0 ? 1.0 : -1.0;
    float off = u_progress * dir;
    float shifted = v_uv.x + off;
    bool inA = shifted >= 0.0 && shifted <= 1.0;
    fragColor = inA ? texture(u_textureA, vec2(shifted, v_uv.y)) : texture(u_textureB, vec2(shifted - dir, v_uv.y));
  } else {
    band = floor(v_uv.x * u_bands);
    float localUV = fract(v_uv.x * u_bands);
    float dir = mod(band, 2.0) < 1.0 ? 1.0 : -1.0;
    float off = u_progress * dir;
    float shifted = v_uv.y + off;
    bool inA = shifted >= 0.0 && shifted <= 1.0;
    fragColor = inA ? texture(u_textureA, vec2(v_uv.x, shifted)) : texture(u_textureB, vec2(v_uv.x, shifted - dir));
  }
}
`, { u_bands: 4, u_direction: 0 }, "Band slide \u2014 multiple strips slide in opposite directions");
var IRIS_ROUND = shader(`
uniform float u_softness; // 0\u2013100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float maxR = length(vec2(0.5 * u_resolution.x / u_resolution.y, 0.5));
  float r = length(center);
  float radius = u_progress * maxR;
  float s = u_softness / 100.0 * maxR * 0.15;
  float edge = s > 0.0
    ? smoothstep(radius - s, radius + s, r)
    : step(r, radius);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris round \u2014 circular reveal from center with optional softness");
var IRIS_BOX = shader(`
uniform float u_softness; // 0\u2013100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = abs(v_uv - 0.5);
  float size = u_progress * 0.5;
  float s = u_softness / 100.0 * 0.1;
  float edgeX = s > 0.0 ? smoothstep(size - s, size + s, center.x) : step(center.x, size);
  float edgeY = s > 0.0 ? smoothstep(size - s, size + s, center.y) : step(center.y, size);
  float edge = edgeX * edgeY;
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris box \u2014 rectangular reveal from center with optional softness");
var IRIS_DIAMOND = shader(`
uniform float u_softness; // 0\u2013100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = abs(v_uv - 0.5);
  float dist = center.x + center.y;
  float radius = u_progress * 1.0;
  float s = u_softness / 100.0 * 0.15;
  float edge = s > 0.0
    ? smoothstep(radius - s, radius + s, dist)
    : step(dist, radius);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris diamond \u2014 diamond-shaped reveal with optional softness");
var IRIS_CROSS = shader(`
uniform float u_softness; // 0\u2013100, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec2 center = abs(v_uv - 0.5);
  float width = u_progress * 0.5;
  float s = u_softness / 100.0 * 0.1;
  float hBar = s > 0.0 ? smoothstep(width - s, width + s, center.y) : step(center.y, width);
  float vBar = s > 0.0 ? smoothstep(width - s, width + s, center.x) : step(center.x, width);
  float edge = max(hBar, vBar);
  fragColor = mix(a, b, edge);
}
`, { u_softness: 0 }, "Iris cross \u2014 cross-shaped reveal with optional softness");
var CROSS_ZOOM = shader(`
uniform float u_zoomAmount; // 100\u2013500, default 200 (%)
void main() {
  float zoom = u_zoomAmount / 100.0;
  float sinP = sin(u_progress * 3.14159265);

  // Step 1: Zoom \u2014 scale A in, B in from far
  float scaleA = 1.0 + u_progress * (zoom - 1.0);
  float scaleB = zoom - u_progress * (zoom - 1.0);
  vec2 center = vec2(0.5);
  vec2 uvA = (v_uv - center) / scaleA + center;
  vec2 uvB = (v_uv - center) / scaleB + center;

  // Step 2: Directional blur toward center (24 samples)
  vec2 dir = center - v_uv;
  float blurStrength = sinP * 0.03;
  vec3 colorA = vec3(0.0);
  vec3 colorB = vec3(0.0);
  float totalWeight = 0.0;
  for (int i = 0; i < 24; i++) {
    float t = float(i) / 24.0;
    float weight = 1.0 - abs(t - 0.5) * 0.5; // center-weighted
    vec2 off = dir * t * blurStrength;
    vec2 sampleA = uvA + off;
    vec2 sampleB = uvB + off;
    if (sampleA.x >= 0.0 && sampleA.x <= 1.0 && sampleA.y >= 0.0 && sampleA.y <= 1.0) {
      colorA += texture(u_textureA, sampleA).rgb * weight;
    }
    if (sampleB.x >= 0.0 && sampleB.x <= 1.0 && sampleB.y >= 0.0 && sampleB.y <= 1.0) {
      colorB += texture(u_textureB, sampleB).rgb * weight;
    }
    totalWeight += weight;
  }
  colorA /= totalWeight;
  colorB /= totalWeight;

  // Step 3: Chromatic aberration \u2014 offset R and B along blur direction
  vec2 chromShift = dir * 0.008 * sinP;
  vec2 sampleAR = uvA + chromShift;
  vec2 sampleAB = uvA - chromShift;
  vec2 sampleBR = uvB + chromShift;
  vec2 sampleBB = uvB - chromShift;
  if (sampleAR.x >= 0.0 && sampleAR.x <= 1.0 && sampleAR.y >= 0.0 && sampleAR.y <= 1.0) {
    colorA.r = texture(u_textureA, sampleAR).r;
  }
  if (sampleAB.x >= 0.0 && sampleAB.x <= 1.0 && sampleAB.y >= 0.0 && sampleAB.y <= 1.0) {
    colorA.b = texture(u_textureA, sampleAB).b;
  }
  if (sampleBR.x >= 0.0 && sampleBR.x <= 1.0 && sampleBR.y >= 0.0 && sampleBR.y <= 1.0) {
    colorB.r = texture(u_textureB, sampleBR).r;
  }
  if (sampleBB.x >= 0.0 && sampleBB.x <= 1.0 && sampleBB.y >= 0.0 && sampleBB.y <= 1.0) {
    colorB.b = texture(u_textureB, sampleBB).b;
  }

  // Step 4: Cross blend
  float dissolve = smoothstep(0.3, 0.7, u_progress);
  vec3 blended = mix(colorA, colorB, dissolve);

  // Step 5: Exposure pulse \u2014 slight brightness boost at peak
  float exposure = 1.0 + 0.15 * sinP;
  fragColor = vec4(blended * exposure, 1.0);
}
`, { u_zoomAmount: 200 }, "Cross zoom \u2014 directional blur + chromatic aberration + exposure pulse");
var PAGE_PEEL = shader(`
uniform float u_shadow; // 0 or 1, default 1
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Simulate page peel with fold line moving diagonally
  float foldPos = 1.0 - u_progress;
  float distToFold = v_uv.x - foldPos;
  if (distToFold > 0.0) {
    // Front side of page (still showing A)
    fragColor = a;
    // Shadow near fold line
    if (u_shadow > 0.5) {
      float shadow = smoothstep(0.0, 0.15, distToFold);
      fragColor.rgb *= 0.5 + 0.5 * shadow;
    }
  } else {
    // Behind page: show B
    fragColor = b;
  }
  fragColor.a = 1.0;
}
`, { u_shadow: 1 }, "Page peel \u2014 peels clip back like a page");
var PAGE_TURN = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Page turn with visible underside
  float foldPos = 1.0 - u_progress;
  float distToFold = v_uv.x - foldPos;
  if (distToFold > 0.0) {
    // Front of page
    fragColor = a;
    // Shadow gradient near fold
    float shadow = smoothstep(0.0, 0.2, distToFold);
    fragColor.rgb *= 0.4 + 0.6 * shadow;
  } else if (distToFold > -0.08) {
    // Folded backside \u2014 slightly darker version of A
    fragColor = vec4(a.rgb * 0.6, 1.0);
  } else {
    fragColor = b;
  }
  fragColor.a = 1.0;
}
`, {}, "Page turn \u2014 full page turn showing underside");
var FI_BLOCK_MOTION = shader(`
uniform float u_intensity;    // 0\u2013100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Grid resolution scales with intensity (more blocks at higher intensity)
  float gridRes = mix(4.0, 12.0, strength);
  vec2 gridUV = v_uv * gridRes;
  vec2 cellID = floor(gridUV);
  vec2 cellUV = fract(gridUV);

  // Random stagger delay per block \u2014 each block starts at a different time
  float randDelay = hash(cellID) * 0.6;

  // Per-block local progress with stagger
  float localT = clamp((t - randDelay * 0.4) / (1.0 - randDelay * 0.4), 0.0, 1.0);

  // Smooth easing for block entrance (ease-out for snappy feel)
  float easedT = 1.0 - pow(1.0 - localT, 2.5);

  // Block scales up from 0 with slight overshoot
  float overshoot = 1.0 + 0.08 * sin(easedT * 3.14159);
  float blockScale = easedT * overshoot;
  blockScale = clamp(blockScale, 0.0, 1.0);

  // Block slides in from random direction
  float angle = hash(cellID + 7.77) * 6.2832;
  vec2 slideDir = vec2(cos(angle), sin(angle));
  float slideOffset = (1.0 - easedT) * 0.5;

  // Check if pixel is inside the scaled/translates block
  vec2 blockCenter = vec2(0.5) + slideDir * slideOffset;
  vec2 halfSize = vec2(blockScale * 0.5);
  vec2 dist = abs(cellUV - blockCenter);
  float inBlock = step(dist.x, halfSize.x) * step(dist.y, halfSize.y);

  // Blend: inside block shows B, outside shows A
  // Smooth edge for anti-aliasing
  float edgeX = smoothstep(halfSize.x, halfSize.x - 0.02, dist.x);
  float edgeY = smoothstep(halfSize.y, halfSize.y - 0.02, dist.y);
  float mask = inBlock * edgeX * edgeY;

  fragColor = mix(a, b, mask);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Block Motion \u2014 staggered block scale-up reveal");
var FI_FLIP_MOTION = shader(`
uniform float u_intensity;    // 0\u2013100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // 3D card flip \u2014 flip around vertical center axis
  // Intensity controls number of flips (1.0 = single flip, higher = multi-flip)
  float numFlips = mix(1.0, 2.0, strength);
  float angle = t * 3.14159265 * numFlips;
  float cosA = cos(angle);

  // Perspective scale \u2014 narrower at edges simulates 3D depth
  float scaleX = abs(cosA);
  float perspective = 1.0 + (1.0 - scaleX) * 0.3 * strength;

  vec2 center = vec2(0.5);
  vec2 uv = (v_uv - center);
  uv.x /= max(scaleX * perspective, 0.001);
  uv += center;

  bool inFront = cosA >= 0.0;
  bool inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;

  vec4 color;
  if (inFront) {
    color = inBounds ? texture(u_textureA, uv) : vec4(0.0, 0.0, 0.0, 1.0);
  } else {
    // Back side: mirror X for correct orientation
    vec2 backUV = uv;
    backUV.x = 1.0 - backUV.x;
    color = (backUV.x >= 0.0 && backUV.x <= 1.0 && backUV.y >= 0.0 && backUV.y <= 1.0)
      ? texture(u_textureB, backUV) : vec4(0.0, 0.0, 0.0, 1.0);
  }

  // Edge shadow for 3D depth perception
  float edgeDist = abs(v_uv.x - 0.5);
  float edgeShadow = smoothstep(scaleX * 0.45, scaleX * 0.5, edgeDist);

  // Apply lighting \u2014 darken edges slightly for depth
  color.rgb *= mix(1.0, 0.65, edgeShadow * 0.5);
  color.a = 1.0;

  fragColor = color;
}
`, { u_intensity: 50 }, "FI: Flip Motion \u2014 3D card flip with perspective and spine highlight");
var FI_FOLD_MOTION = shader(`
uniform float u_intensity;    // 0\u2013100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Accordion fold \u2014 fold wave sweeps left-to-right
  // Both clips keep playing; the fold is a visual wipe with 3D depth
  float numFolds = max(3.0, mix(4.0, 10.0, strength));
  float x = v_uv.x;

  // Fold wave position \u2014 sweeps from 0 to 1 over the transition
  float foldPos = t;
  float panelID = floor(x * numFolds);
  float panelUV = fract(x * numFolds);

  // Each panel folds when the wave reaches it
  float panelFold = clamp((foldPos * numFolds - panelID), 0.0, 1.0);

  // Fold angle \u2014 panel rotates from 0 to PI
  float foldAngle = panelFold * 3.14159265;
  float cosF = cos(foldAngle);
  float sinF = sin(foldAngle);

  // 3D perspective: compress panel horizontally based on fold angle
  float foldScaleX = abs(cosF);
  float perspUV = (panelUV - 0.5) / max(foldScaleX, 0.001) + 0.5;

  // Fold crease shadow \u2014 darker at fold edges for 3D depth
  float creaseDist = min(abs(panelUV), abs(1.0 - panelUV));
  float creaseShadow = smoothstep(0.0, 0.12, creaseDist);

  // Ambient occlusion \u2014 deeper folds are darker
  float ao = 0.7 + 0.3 * abs(cosF);

  // Specular highlight on fold edge
  float specular = pow(max(0.0, abs(sinF)), 6.0) * 0.25 * panelFold;

  // Blend between clips based on fold progress
  // A is visible when unfolded, B is revealed as panels fold away
  float blend = smoothstep(0.3, 0.7, panelFold);

  // Sample both clips with perspective-distorted UVs
  vec2 sampleA = vec2(perspUV / numFolds + panelID / numFolds, v_uv.y);
  vec2 sampleB = vec2((1.0 - perspUV) / numFolds + panelID / numFolds, v_uv.y);

  bool aInBounds = sampleA.x >= 0.0 && sampleA.x <= 1.0;
  bool bInBounds = sampleB.x >= 0.0 && sampleB.x <= 1.0;

  vec4 colorA = aInBounds ? texture(u_textureA, sampleA) : a;
  vec4 colorB = bInBounds ? texture(u_textureB, sampleB) : b;

  // Blend between clips \u2014 both keep playing during the fold
  vec4 color = mix(colorA, colorB, blend);

  // Apply fold lighting
  color.rgb *= creaseShadow * ao;
  color.rgb += vec3(specular);
  color.a = 1.0;

  fragColor = color;
}
`, { u_intensity: 50 }, "FI: Fold Motion \u2014 accordion fold wipe with 3D depth");
var FI_POP_MOTION = shader(`
uniform float u_intensity;    // 0\u2013100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Pop: clip B pops in from center with elastic overshoot
  // Premiere Pro style: fast pop-in with bounce, then settle

  // Elastic ease-out curve for pop feel
  float elastic = 1.0 - pow(2.0, -10.0 * t) * cos(t * 3.14159265 * 4.0);

  // Overshoot: scales past 1.0 then settles back
  // Intensity controls how much overshoot
  float overshootAmp = mix(0.05, 0.25, strength);
  float overshoot = 1.0 + overshootAmp * sin(t * 3.14159265 * 3.0) * pow(1.0 - t, 2.0);
  float scale = elastic * overshoot;

  // Minimum scale to avoid division explosion
  scale = max(scale, 0.01);

  vec2 center = vec2(0.5);
  vec2 uvB = (v_uv - center) / scale + center;
  bool inBounds = uvB.x >= -0.01 && uvB.x <= 1.01 && uvB.y >= -0.01 && uvB.y <= 1.01;

  // Clip A fades out as B pops in
  float fadeA = 1.0 - smoothstep(0.0, 0.4, t);

  if (inBounds) {
    vec4 bSample = texture(u_textureB, uvB);
    fragColor = mix(a, bSample, smoothstep(0.0, 0.3, t));
  } else {
    fragColor = a * fadeA;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Pop Motion \u2014 elastic pop-in with edge glow");
var FI_PULL_MOTION = shader(`
uniform float u_intensity;    // 0\u2013100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Pull: clip A slides off to the left with motion blur and feathered edge
  // Premiere Pro style: smooth pull with slight scale-down and blur

  // Ease-out for natural deceleration (fast start, smooth stop)
  float pull = 1.0 - pow(1.0 - t, 2.5);

  // A moves left, compresses vertically slightly
  vec2 uvA = v_uv;
  uvA.x += pull * strength * 1.2;
  uvA.y = (uvA.y - 0.5) * (1.0 + pull * strength * 0.15) + 0.5;

  // Motion blur \u2014 horizontal blur that increases with pull speed
  float blurAmount = pull * strength * 4.0;
  vec4 aPulled = vec4(0.0);
  float total = 0.0;
  for (int i = -3; i <= 3; i++) {
    float w = 1.0 - abs(float(i)) / 4.0;
    vec2 off = vec2(float(i) * blurAmount / u_resolution.x, 0.0);
    vec2 s = uvA + off;
    if (s.x >= 0.0 && s.x <= 1.0 && s.y >= 0.0 && s.y <= 1.0) {
      aPulled += texture(u_textureA, s) * w;
    }
    total += w;
  }
  aPulled /= total;

  // Feathered edge \u2014 smooth fade near the right boundary of A
  // This prevents the harsh hard edge
  float edgeFade = smoothstep(0.0, 0.08, uvA.x);
  float pullFade = 1.0 - smoothstep(0.85, 1.0, t);

  bool aInBounds = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;

  if (aInBounds) {
    vec4 aColor = aPulled * edgeFade * pullFade;
    // Blend A over B with feathered edge
    fragColor = mix(b, aColor, aColor.a);
  } else {
    // A has fully pulled away \u2014 show B
    fragColor = b;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Pull Motion \u2014 smooth pull with feathered edge and motion blur");
var FI_SPIN_MOTION = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Spinning exit/enter: A spins out, B spins in
  float speed = u_intensity / 50.0;
  float angleA = -u_progress * 3.14159265 * speed;
  float angleB = (1.0 - u_progress) * 3.14159265 * speed;
  vec2 center = vec2(0.5);
  // Rotate A
  float cA = cos(angleA), sA = sin(angleA);
  vec2 uvA = v_uv - center;
  uvA = vec2(uvA.x * cA - uvA.y * sA, uvA.x * sA + uvA.y * cA) + center;
  // Rotate B
  float cB = cos(angleB), sB = sin(angleB);
  vec2 uvB = v_uv - center;
  uvB = vec2(uvB.x * cB - uvB.y * sB, uvB.x * sB + uvB.y * cB) + center;
  // Scale A out, B in
  float scaleA = 1.0 - u_progress * 0.5;
  float scaleB = 0.5 + u_progress * 0.5;
  uvA = (uvA - center) / scaleA + center;
  uvB = (uvB - center) / scaleB + center;
  float dissolve = smoothstep(0.3, 0.7, u_progress);
  bool aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  vec4 cA2 = aIn ? texture(u_textureA, uvA) : vec4(0.0);
  vec4 cB2 = bIn ? texture(u_textureB, uvB) : vec4(0.0);
  fragColor = mix(cA2, cB2, dissolve);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Spin Motion \u2014 spinning enter/exit");
var FI_SPRING_MOTION = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Spring overshoot: B enters with springy bounce
  float t = u_progress;
  float spring = 1.0 - cos(t * 3.14159265 * 2.5) * exp(-t * 4.0);
  float overshoot = u_intensity / 100.0 * 0.15;
  float scale = spring + overshoot * sin(t * 3.14159265 * 3.0) * exp(-t * 3.0);
  // B scales from small to full
  vec2 center = vec2(0.5);
  vec2 uvB = (v_uv - center) / max(scale, 0.001) + center;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  float reveal = smoothstep(0.2, 0.6, t);
  if (reveal > 0.01 && bIn) {
    fragColor = mix(a, texture(u_textureB, uvB), reveal);
  } else {
    fragColor = a;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Spring Motion \u2014 springy overshoot motion");
var FI_TYPEWRITER = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Typewriter: horizontal scanline reveal with slight glitch
  // ihash (SHARED_HEADER): deterministic cross-backend hash so scanline
  // delays/jitter match the native export exactly.
  float scanline = floor(v_uv.y * u_resolution.y);
  float delay = ihash(vec2(scanline, 0.0)) * 0.3;
  float localP = clamp((u_progress - delay) / (1.0 - delay), 0.0, 1.0);
  // Sharp reveal edge with slight jitter
  float jitter = ihash(vec2(scanline, floor(u_progress * 100.0))) * 0.02;
  float edge = step(v_uv.x + jitter, localP);
  // Cursor effect: bright line at reveal edge
  float cursorDist = abs(v_uv.x - localP);
  float cursor = smoothstep(0.02, 0.0, cursorDist) * (1.0 - u_progress) * 0.5;
  fragColor = mix(a, b, edge);
  fragColor.rgb += vec3(cursor);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Typewriter \u2014 text typewriter reveal transition");
var FI_EARTHQUAKE = shader(`
uniform float u_intensity;    // 0\u2013100, default 50

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Screen shake \u2014 high-frequency tremor with exponential decay
  // No dissolve \u2014 just shake on clip A, then hard cut to shake on clip B
  float envelope = sin(t * 3.14159) * exp(-t * 3.0);
  float shakeAmp = strength * 0.06 * envelope;

  // Multi-frequency shake for natural earthquake feel
  vec2 offset = vec2(
    sin(t * 47.0 + 1.3) * shakeAmp + sin(t * 113.0) * shakeAmp * 0.3,
    cos(t * 53.0 + 2.7) * shakeAmp + cos(t * 97.0) * shakeAmp * 0.3
  );

  // Rotation shake \u2014 slight angular displacement
  float rotShake = sin(t * 67.0 + 0.5) * shakeAmp * 0.02;
  float cs = cos(rotShake);
  float sn = sin(rotShake);
  vec2 centered = v_uv - 0.5;
  vec2 rotated = vec2(
    centered.x * cs - centered.y * sn,
    centered.x * sn + centered.y * cs
  ) + 0.5;

  // Hard cut at midpoint \u2014 no dissolve
  float cut = step(0.5, t);

  if (cut < 0.5) {
    // First half: clip A with shake
    vec2 uvA = rotated + offset;
    bool inBounds = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
    fragColor = inBounds ? texture(u_textureA, uvA) : vec4(0.0, 0.0, 0.0, 1.0);
  } else {
    // Second half: clip B with decaying shake
    vec2 uvB = rotated - offset * 0.5;
    bool inBounds = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
    fragColor = inBounds ? texture(u_textureB, uvB) : vec4(0.0, 0.0, 0.0, 1.0);
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Earthquake \u2014 screen shake with hard cut, no dissolve");
var FI_FLICKER = shader(`
uniform float u_intensity;     // 0\u2013100, default 50
uniform float u_flickerSpeed;  // 1\u201330, default 5

// Frame-level randomness uses the shared cross-backend deterministic ihash
// (SHARED_HEADER) so frame selection matches the native WGSL port exactly.

void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Flicker: rapid A/B alternation with random exposure variation
  // Premiere Pro style: film projector flicker effect

  // Frame-level switching between A and B
  float frameIdx = floor(t * u_flickerSpeed * 60.0);
  float switchP = step(0.5, ihash(vec2(frameIdx, 1.0)));
  vec4 current = mix(a, b, switchP);

  // Random exposure per "frame" \u2014 simulates uneven film gate illumination
  float flickerNoise = ihash(vec2(frameIdx, 0.0));
  float exposureBase = 0.6 + flickerNoise * 0.8;
  float exposure = mix(1.0, exposureBase, strength);

  // Occasional dark frames \u2014 very brief black flashes for film feel
  float darkChance = ihash(vec2(frameIdx, 3.0));
  float darkFrame = darkChance > 0.9 ? 0.2 : 1.0;

  // Color temperature flicker \u2014 slight warm/cool shift
  float tempFlicker = (ihash(vec2(frameIdx, 2.0)) - 0.5) * 0.1 * strength;

  fragColor = current * exposure * darkFrame;
  fragColor.r += tempFlicker;
  fragColor.b -= tempFlicker;

  // Final dissolve to B in the last 15% \u2014 smooth lock-in
  if (t > 0.85) {
    float finalBlend = smoothstep(0.85, 1.0, t);
    vec4 finalColor = b * mix(1.0, exposure, 1.0 - finalBlend);
    fragColor = mix(fragColor, finalColor, finalBlend);
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_flickerSpeed: 5 }, "FI: Flicker \u2014 film projector flicker with exposure and temperature variation");
var FI_GLITCH_2 = shader(`
uniform float u_intensity;  // 0\u2013100, default 50
uniform float u_blockSize;  // 1\u2013200 px, default 20
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Advanced digital glitch: block displacement + RGB split + scanlines
  float strength = u_intensity / 100.0;
  float t = u_progress;
  float glitchIntensity = sin(t * 3.14159265) * strength;
  // Block displacement
  vec2 blockSize = vec2(u_blockSize) / u_resolution;
  vec2 grid = floor(v_uv / blockSize);
  float blockRand = hash(grid + floor(t * 60.0));
  float displace = step(1.0 - glitchIntensity * 0.5, blockRand) * (blockRand - 0.5) * 0.1;
  vec2 uv = v_uv + vec2(displace, 0.0);
  // RGB channel split
  float rgbShift = glitchIntensity * 0.02;
  float r = texture(u_textureA, uv + vec2(rgbShift, 0.0)).r;
  float g = texture(u_textureA, uv).g;
  float bl = texture(u_textureA, uv - vec2(rgbShift, 0.0)).b;
  vec4 aGlitch = vec4(r, g, bl, 1.0);
  // Scanline effect
  float scanline = sin(v_uv.y * u_resolution.y * 0.5) * 0.5 + 0.5;
  aGlitch.rgb *= mix(1.0, scanline, glitchIntensity * 0.3);
  // B side with slight glitch
  vec2 uvB = v_uv - vec2(displace * 0.5, 0.0);
  vec4 bGlitch = texture(u_textureB, uvB);
  float dissolve = smoothstep(0.2, 0.8, t);
  fragColor = mix(aGlitch, bGlitch, dissolve);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_blockSize: 20 }, "FI: Glitch 2.0 \u2014 advanced digital glitch corruption");
var FI_LIQUID_DISTORTION = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  float strength = u_intensity / 100.0;

  // Liquid distortion: heavy fluid waves that warp both clips
  // Much stronger amplitudes for visible liquid motion
  float wave1 = sin(v_uv.y * 15.0 + t * 8.0) * 0.05 * strength;
  float wave2 = cos(v_uv.x * 12.0 - t * 6.0) * 0.04 * strength;
  float wave3 = sin((v_uv.x + v_uv.y) * 10.0 + t * 5.0) * 0.03 * strength;
  float wave4 = sin(v_uv.y * 30.0 - t * 12.0) * 0.02 * strength;

  vec2 offset = vec2(wave1 + wave3, wave2 + wave4);

  // Liquid flow: distortons peak at mid-transition
  float envelope = sin(t * 3.14159265);
  offset *= envelope;

  vec2 uvA = v_uv + offset;
  vec2 uvB = v_uv - offset * 0.7;

  // Hard cut at midpoint \u2014 liquid distortion on both halves
  float cut = step(0.5, t);
  if (cut < 0.5) {
    fragColor = texture(u_textureA, clamp(uvA, 0.0, 1.0));
  } else {
    fragColor = texture(u_textureB, clamp(uvB, 0.0, 1.0));
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Liquid Distortion \u2014 heavy fluid wave warp with hard cut");
var FI_VHS_DAMAGE = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // VHS tape damage: tracking errors, color bleed, noise
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Tracking error: horizontal offset per scanline
  float tracking = noise(vec2(v_uv.y * 3.0, t * 10.0)) * 2.0 - 1.0;
  float trackError = tracking * strength * 0.05 * sin(t * 3.14159265);
  // Occasional heavy tracking glitches
  float glitch = step(0.95, hash(vec2(floor(v_uv.y * 20.0), floor(t * 30.0))));
  trackError += glitch * strength * 0.1 * (hash(vec2(v_uv.y, t)) - 0.5);
  vec2 uv = v_uv + vec2(trackError, 0.0);
  // Color bleed: offset R and B channels
  float bleed = strength * 0.015;
  float r = texture(u_textureA, uv + vec2(bleed, 0.0)).r;
  float g = texture(u_textureA, uv).g;
  float bl = texture(u_textureA, uv - vec2(bleed, 0.0)).b;
  vec4 aVHS = vec4(r, g, bl, 1.0);
  // VHS noise overlay
  float vhsNoise = hash(v_uv * u_resolution + t * 100.0) * 0.15 * strength;
  aVHS.rgb += vec3(vhsNoise);
  // B side with less damage
  vec4 bVHS = texture(u_textureB, clamp(uv - vec2(trackError * 0.3, 0.0), 0.0, 1.0));
  float dissolve = smoothstep(0.2, 0.8, t);
  fragColor = mix(aVHS, bVHS, dissolve);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: VHS Damage \u2014 VHS tape damage and dropout effect");
var FI_BLUR_TO_COLOR = shader(`
uniform float u_dipColor_r; // 0\u20131, default 0
uniform float u_dipColor_g; // 0\u20131, default 0
uniform float u_dipColor_b; // 0\u20131, default 0
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  vec3 dipColor = vec3(u_dipColor_r, u_dipColor_g, u_dipColor_b);
  float t = u_progress;

  // Blur to color: A blurs out to dip color, then B sharpens from it
  // Phase 1 (0-0.5): A progressively blurs and fades to dip color
  // Phase 2 (0.5-1): B sharpens from dip color

  float blurStrengthA = smoothstep(0.0, 0.5, t) * 12.0;
  float blurStrengthB = smoothstep(0.5, 1.0, t) * 12.0;

  // Gaussian-like disc blur for A
  vec3 blurredA = vec3(0.0);
  float totalA = 0.0;
  for (int i = -6; i <= 6; i++) {
    for (int j = -6; j <= 6; j++) {
      float w = exp(-float(i*i + j*j) / 18.0);
      vec2 off = vec2(float(i), float(j)) * blurStrengthA / u_resolution;
      blurredA += texture(u_textureA, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
      totalA += w;
    }
  }
  blurredA /= totalA;

  // Blur for B (reverses \u2014 sharpens from blurred)
  vec3 blurredB = vec3(0.0);
  float totalB = 0.0;
  for (int i = -6; i <= 6; i++) {
    for (int j = -6; j <= 6; j++) {
      float w = exp(-float(i*i + j*j) / 18.0);
      vec2 off = vec2(float(i), float(j)) * blurStrengthB / u_resolution;
      blurredB += texture(u_textureB, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
      totalB += w;
    }
  }
  blurredB /= totalB;

  // Phase 1: blurred A fades to dip color
  // Phase 2: dip color sharpens to B
  vec3 colorA = mix(blurredA, dipColor, smoothstep(0.0, 0.5, t));
  vec3 colorB = mix(dipColor, mix(blurredB, b.rgb, smoothstep(0.5, 1.0, t)), smoothstep(0.5, 0.6, t));

  fragColor = vec4(t < 0.5 ? colorA : colorB, 1.0);
}
`, { u_dipColor_r: 0, u_dipColor_g: 0, u_dipColor_b: 0 }, "FI: Blur to Color \u2014 gaussian blur to solid color dip");
var FI_BURN_CHROMA = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Chromatic burn: color-shifted dissolve with heat distortion
  float t = u_progress;
  // Heat distortion
  float heat = sin(v_uv.y * 30.0 + t * 20.0) * 0.005 * sin(t * 3.14159265);
  vec2 uvA = v_uv + vec2(heat, heat * 0.5);
  vec2 uvB = v_uv - vec2(heat * 0.3, heat);
  vec4 aDistort = texture(u_textureA, clamp(uvA, 0.0, 1.0));
  vec4 bDistort = texture(u_textureB, clamp(uvB, 0.0, 1.0));
  // Chromatic aberration during burn
  float ca = sin(t * 3.14159265) * 0.015;
  float r = texture(u_textureA, clamp(uvA + vec2(ca, 0.0), 0.0, 1.0)).r;
  float g = aDistort.g;
  float bl = texture(u_textureA, clamp(uvA - vec2(ca, 0.0), 0.0, 1.0)).b;
  aDistort = vec4(r, g, bl, 1.0);
  // Luminance-based dissolve
  float burn = smoothstep(0.3, 0.7, t);
  fragColor = mix(aDistort, bDistort, burn);
  // Burn glow
  float glowEdge = abs(sin(t * 3.14159265)) * 0.3;
  fragColor.rgb += vec3(1.0, 0.5, 0.1) * glowEdge * (1.0 - abs(t - 0.5) * 2.0) * 0.2;
  fragColor.a = 1.0;
}
`, {}, "FI: Burn Chroma \u2014 chromatic burn through transition");
var FI_CHAOS = shader(`
uniform float u_easing; // placeholder
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Chaos: random pixel scatter with temporal noise
  // ihash (SHARED_HEADER): deterministic cross-backend hashing so scatter
  // offsets and block switching match the native export exactly.
  float t = u_progress;
  float scatter = sin(t * 3.14159265); // peaks at middle
  // Multi-scale random displacement
  float n1 = ihash(v_uv * u_resolution + t * 100.0);
  float n2 = ihash(v_uv * 200.0 + t * 50.0);
  float n3 = ihash(v_uv * 50.0 + t * 200.0);
  vec2 offset = vec2(n1 - 0.5, n2 - 0.5) * scatter * 0.1;
  // Random block switching
  vec2 grid = floor(v_uv * 20.0);
  float blockSwitch = ihash(grid + floor(t * 40.0));
  vec4 aScatter = texture(u_textureA, clamp(v_uv + offset, 0.0, 1.0));
  vec4 bScatter = texture(u_textureB, clamp(v_uv - offset * 0.5, 0.0, 1.0));
  // Mix based on block chaos
  float chaos = step(0.5 + (0.5 - t) * 0.3, blockSwitch);
  fragColor = mix(aScatter, bScatter, chaos * smoothstep(0.1, 0.9, t) + smoothstep(0.3, 0.7, t) * (1.0 - chaos));
  fragColor.a = 1.0;
}
`, {}, "FI: Chaos \u2014 random chaotic pixel scatter");
var FI_MOSAIC_IMPACT = shader(`
uniform float u_blockSize; // 1\u2013200 px, default 30
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Mosaic: pixelation builds up then dissolves
  float t = u_progress;
  float blockSize = u_blockSize;
  // Pixelation amount peaks at middle
  float pixelAmount = sin(t * 3.14159265) * blockSize;
  float pixels = max(1.0, u_resolution.x / max(pixelAmount, 1.0));
  // Pixelate UV
  vec2 pixelUV = floor(v_uv * pixels) / pixels + 0.5 / pixels;
  vec4 aPixel = texture(u_textureA, pixelUV);
  vec4 bPixel = texture(u_textureB, pixelUV);
  // Cross dissolve the pixelated frames
  float dissolve = smoothstep(0.3, 0.7, t);
  fragColor = mix(aPixel, bPixel, dissolve);
  fragColor.a = 1.0;
}
`, { u_blockSize: 30 }, "FI: Mosaic Impact \u2014 pixelation builds and dissolves");
var FI_STAR_WIPE = shader(`
uniform float u_points; // 3\u201312, default 5
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  // Star-shaped wipe
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  float theta = atan(center.y, center.x);
  // Star shape: alternating inner/outer radius
  float points = u_points;
  float anglePerPoint = 3.14159265 / points;
  float relAngle = mod(theta + 3.14159265, anglePerPoint * 2.0);
  float starR = relAngle < anglePerPoint
    ? mix(0.3, 0.5, relAngle / anglePerPoint)
    : mix(0.5, 0.3, (relAngle - anglePerPoint) / anglePerPoint);
  // Scale star by progress
  float maxR = 0.7;
  float threshold = starR * u_progress * maxR;
  float edge = step(r, threshold);
  // Softness on edge
  float softEdge = smoothstep(threshold - 0.02, threshold + 0.02, r);
  fragColor = mix(a, b, softEdge);
  fragColor.a = 1.0;
}
`, { u_points: 5 }, "FI: Star Wipe \u2014 star-shaped wipe");
var FI_STRETCH = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;

  // Stretch: clip A stretches horizontally and pulls away, B is revealed underneath
  // Like a rubber band snap \u2014 stretches then releases

  // Stretch curve: fast stretch, then snap back
  float stretchCurve = sin(t * 3.14159265);
  float stretchX = 1.0 + stretchCurve * 0.8;

  // A stretches and slides to the left
  vec2 uvA = v_uv;
  uvA.x = (uvA.x - 0.5) / stretchX + 0.5;
  uvA.x -= t * 1.5; // slides off-screen to the left

  // B is revealed behind \u2014 slight reverse stretch for continuity
  vec2 uvB = v_uv;
  float bStretch = 1.0 + (1.0 - t) * 0.2;
  uvB.x = (uvB.x - 0.5) / bStretch + 0.5;

  bool aIn = uvA.x >= -0.1 && uvA.x <= 1.1;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0;

  if (aIn && t < 0.95) {
    // Show stretched A
    vec4 cA = texture(u_textureA, clamp(uvA, 0.0, 1.0));
    // Feathered edge at the stretch boundary
    float edgeFade = smoothstep(-0.1, 0.0, uvA.x) * smoothstep(1.1, 1.0, uvA.x);
    cA.rgb *= edgeFade;
    // Blend over B where A is transparent
    vec4 cB = bIn ? texture(u_textureB, uvB) : b;
    fragColor = mix(cB, cA, edgeFade);
  } else {
    fragColor = bIn ? texture(u_textureB, uvB) : b;
  }
  fragColor.a = 1.0;
}
`, {}, "FI: Stretch \u2014 rubber-band stretch with snap");
var FI_MOTION_CAMERA = shader(`
uniform float u_cameraMove; // 0=dolly-in, 1=dolly-out, 2=pan-left, 3=pan-right, 4=tilt-up, 5=tilt-down
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;

  // Smooth ease-in-out with slight overshoot for cinematic camera feel
  float eased = t < 0.5
    ? 4.0 * t * t * t
    : 1.0 - pow(-2.0 * t + 2.0, 3.0) / 2.0;

  vec2 uvA = v_uv;
  vec2 uvB = v_uv;

  // Stronger movement for visible camera motion
  if (u_cameraMove < 0.5) {
    // Dolly in: A zooms in, B starts zoomed out
    float scaleA = 1.0 + eased * 0.8;
    float scaleB = 1.0 + (1.0 - eased) * 0.8;
    uvA = (v_uv - 0.5) / scaleA + 0.5;
    uvB = (v_uv - 0.5) / scaleB + 0.5;
  } else if (u_cameraMove < 1.5) {
    // Dolly out: A zooms out, B zooms in
    float scaleA = 1.0 + (1.0 - eased) * 0.8;
    float scaleB = 1.0 + eased * 0.8;
    uvA = (v_uv - 0.5) / scaleA + 0.5;
    uvB = (v_uv - 0.5) / scaleB + 0.5;
  } else if (u_cameraMove < 2.5) {
    // Pan left: A slides left, B enters from right
    uvA.x += eased * 0.5;
    uvB.x += (eased - 1.0) * 0.5;
  } else if (u_cameraMove < 3.5) {
    // Pan right: A slides right, B enters from left
    uvA.x -= eased * 0.5;
    uvB.x -= (eased - 1.0) * 0.5;
  } else if (u_cameraMove < 4.5) {
    // Tilt up: A moves up, B enters from bottom
    uvA.y += eased * 0.5;
    uvB.y += (eased - 1.0) * 0.5;
  } else {
    // Tilt down: A moves down, B enters from top
    uvA.y -= eased * 0.5;
    uvB.y -= (eased - 1.0) * 0.5;
  }

  bool aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  vec4 cA = aIn ? texture(u_textureA, uvA) : vec4(0.0);
  vec4 cB = bIn ? texture(u_textureB, uvB) : vec4(0.0);

  // Hard cut at midpoint \u2014 camera movement on both sides
  float cut = step(0.5, t);
  fragColor = cut < 0.5 ? cA : cB;
  fragColor.a = 1.0;
}
`, { u_cameraMove: 0 }, "FI: Motion Camera \u2014 cinematic camera movement with hard cut");
var FI_MOTION_TWEEN = shader(`
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  // Smooth tween: ease-in-out scale + position morph
  float eased = t * t * (3.0 - 2.0 * t);
  // A scales down and shifts left
  float scaleA = 1.0 - eased * 0.15;
  vec2 uvA = (v_uv - 0.5) / scaleA + 0.5;
  uvA.x += eased * 0.1;
  // B scales up from slightly smaller
  float scaleB = 0.85 + eased * 0.15;
  vec2 uvB = (v_uv - 0.5) / scaleB + 0.5;
  uvB.x -= (1.0 - eased) * 0.1;
  bool aIn = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  bool bIn = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
  vec4 cA = aIn ? texture(u_textureA, uvA) : vec4(0.0);
  vec4 cB = bIn ? texture(u_textureB, uvB) : vec4(0.0);
  float dissolve = smoothstep(0.2, 0.8, t);
  fragColor = mix(cA, cB, dissolve);
  fragColor.a = 1.0;
}
`, {}, "FI: Motion Tween \u2014 morphs between clip positions using tween curves");
var FI_SHAPE_FLOW = shader(`
uniform float u_shape; // 0=circle, 1=star, 2=diamond, 3=heart
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float t = u_progress;
  vec2 center = v_uv - 0.5;
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  float theta = atan(center.y, center.x);
  float shapeR = 0.5;
  if (u_shape < 0.5) {
    // Circle
    shapeR = 0.5;
  } else if (u_shape < 1.5) {
    // Star (5-point)
    float anglePerPoint = 3.14159265 / 5.0;
    float relAngle = mod(theta + 3.14159265, anglePerPoint * 2.0);
    shapeR = relAngle < anglePerPoint
      ? mix(0.25, 0.5, relAngle / anglePerPoint)
      : mix(0.5, 0.25, (relAngle - anglePerPoint) / anglePerPoint);
  } else if (u_shape < 2.5) {
    // Diamond
    shapeR = 0.5 / (abs(cos(theta)) + abs(sin(theta)));
  } else {
    // Heart
    float sp = sin(theta);
    float cp = cos(theta);
    float heartR = 0.3 * (2.0 - sp - abs(cp));
    shapeR = heartR;
  }
  // Scale shape by progress
  float threshold = shapeR * t * 1.5;
  float edge = smoothstep(threshold - 0.02, threshold + 0.02, r);
  fragColor = mix(b, a, edge);
  fragColor.a = 1.0;
}
`, { u_shape: 0 }, "FI: Shape Flow \u2014 custom shape matte wipe between clips");
var FI_3D_ROLL = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // 3D cylinder roll: clip wraps around a horizontal cylinder
  float angle = t * 3.14159265;
  float cosA = cos(angle);
  float sinA = sin(angle);
  // Perspective projection
  float perspective = 1.0 / (1.0 + sinA * 0.3 * strength);
  vec2 center = vec2(0.5);
  vec2 uv = (v_uv - center) * perspective + center;
  // Lighting: simulate cylinder shading
  float light = 0.5 + 0.5 * cosA;
  // Which face is visible
  bool front = cosA >= 0.0;
  bool inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
  if (front) {
    fragColor = inBounds ? texture(u_textureA, uv) : vec4(0.0);
    fragColor.rgb *= mix(0.6, 1.0, light);
  } else {
    // Back face: show B, mirrored
    uv.x = 1.0 - uv.x;
    inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
    fragColor = inBounds ? texture(u_textureB, uv) : vec4(0.0);
    fragColor.rgb *= mix(0.6, 1.0, 1.0 - light);
  }
  // Edge shadow at the roll line
  float edgeDist = abs(v_uv.x - 0.5) - abs(cosA) * 0.5;
  float shadow = smoothstep(0.0, 0.05, edgeDist);
  fragColor.rgb *= mix(0.4, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: 3D Roll \u2014 3D cylinder roll between clips");
var FI_3D_SPIN = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // 3D cube spin: rotate around Y axis like a cube face
  float angle = t * 3.14159265 * 0.5;
  float cosA = cos(angle);
  float sinA = sin(angle);
  // Perspective
  float persp = 1.0 / (1.0 + sinA * 0.4 * strength);
  vec2 center = vec2(0.5);
  vec2 uv = (v_uv - center) * vec2(persp, 1.0) + center;
  // Lighting based on angle
  float light = 0.5 + 0.5 * cosA;
  // Phase 1: A rotates away (0..0.5)
  // Phase 2: B rotates in (0.5..1.0)
  bool inBounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0;
  if (t < 0.5) {
    float phaseT = t * 2.0;
    float phaseAngle = phaseT * 3.14159265 * 0.5;
    float pCos = cos(phaseAngle);
    float pPersp = 1.0 / (1.0 + sin(phaseAngle) * 0.4 * strength);
    vec2 uvA = (v_uv - 0.5) * vec2(pPersp, 1.0) + 0.5;
    bool inA = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
    fragColor = inA ? texture(u_textureA, uvA) : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, 0.5 + 0.5 * pCos);
  } else {
    float phaseT = (t - 0.5) * 2.0;
    float phaseAngle = (1.0 - phaseT) * 3.14159265 * 0.5;
    float pCos = cos(phaseAngle);
    float pPersp = 1.0 / (1.0 + sin(phaseAngle) * 0.4 * strength);
    vec2 uvB = (v_uv - 0.5) * vec2(pPersp, 1.0) + 0.5;
    bool inB = uvB.x >= 0.0 && uvB.x <= 1.0 && uvB.y >= 0.0 && uvB.y <= 1.0;
    fragColor = inB ? texture(u_textureB, uvB) : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, 0.5 + 0.5 * pCos);
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: 3D Spin \u2014 3D cube spin transition");
var FI_FILM_ROLL = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Classic film roll wind-on: vertical scroll with sprocket holes
  float rollOffset = t * 2.0; // scroll speed
  // Film strip pattern: alternating frames with sprocket margins
  float margin = 0.05;
  float inMargin = step(v_uv.x, margin) + step(1.0 - margin, v_uv.x);
  // Sprocket holes
  float sprocketY = fract(v_uv.y * 8.0 + rollOffset * 2.0);
  float sprocket = step(0.35, sprocketY) * step(sprocketY, 0.65);
  float isSprocket = inMargin * sprocket;
  // Frame area
  float frameArea = 1.0 - inMargin;
  // Scroll the frame content
  float scrollY = fract(v_uv.y + rollOffset);
  vec2 uvFrame = vec2(v_uv.x, scrollY);
  // Alternate frames: even = A, odd = B
  float frameIdx = floor((v_uv.y + rollOffset) * 4.0);
  bool showA = mod(frameIdx, 2.0) < 1.0;
  // Fade through at the seam
  float seamDist = min(abs(fract(v_uv.y + rollOffset) - 0.0), abs(fract(v_uv.y + rollOffset) - 1.0));
  float seam = smoothstep(0.02, 0.0, seamDist);
  vec4 frameColor;
  if (showA) {
    vec2 uvA = vec2((v_uv.x - margin) / (1.0 - 2.0 * margin), scrollY);
    bool inA = uvA.x >= 0.0 && uvA.x <= 1.0;
    frameColor = inA ? texture(u_textureA, uvA) : vec4(0.0);
  } else {
    vec2 uvB = vec2((v_uv.x - margin) / (1.0 - 2.0 * margin), scrollY);
    bool inB = uvB.x >= 0.0 && uvB.x <= 1.0;
    frameColor = inB ? texture(u_textureB, uvB) : vec4(0.0);
  }
  // Sprocket area is dark
  vec4 sprocketColor = vec4(0.05, 0.05, 0.05, 1.0);
  fragColor = frameArea > 0.5 ? frameColor : sprocketColor;
  // Seam darkening
  fragColor.rgb *= 1.0 - seam * 0.5;
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Film Roll \u2014 classic film roll wind-on effect");
var FI_LOUVER = shader(`
uniform float u_intensity; // 0\u2013100, default 50
uniform float u_panels;    // 2\u201324, default 8
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Venetian blind flip panels with 3D perspective
  float panelSize = 1.0 / u_panels;
  float panelIdx = floor(v_uv.y / panelSize);
  float panelY = fract(v_uv.y / panelSize);
  // Each panel flips with a slight delay
  float delay = panelIdx * 0.03;
  float panelT = clamp((t - delay) / (1.0 - delay * u_panels * 0.03), 0.0, 1.0);
  // 3D flip: cosine-based perspective
  float angle = panelT * 3.14159265;
  float cosA = cos(angle);
  // Lighting: front face lit, back face darker
  float light = 0.5 + 0.5 * cosA;
  // Which face
  bool front = cosA >= 0.0;
  // Scale Y within panel for perspective
  float scaleY = abs(cosA);
  float scaledY = (panelY - 0.5) / max(scaleY, 0.001) + 0.5;
  bool inPanel = scaledY >= 0.0 && scaledY <= 1.0;
  if (front) {
    fragColor = inPanel ? a : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, light);
  } else {
    fragColor = inPanel ? b : vec4(0.0);
    fragColor.rgb *= mix(0.5, 1.0, 1.0 - light);
  }
  // Panel border shadow
  float borderDist = min(panelY, 1.0 - panelY);
  float shadow = smoothstep(0.0, 0.03, borderDist);
  fragColor.rgb *= mix(0.7, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_panels: 8 }, "FI: Louver \u2014 venetian blind flip panels");
var FI_MIRROR_IMPACT = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Mirror reflection: split frame, mirror one half, then dissolve
  float mirrorT = sin(t * 3.14159265) * strength;
  // Left half: normal, right half: mirrored
  vec2 uvA = v_uv;
  vec2 uvB = vec2(1.0 - v_uv.x, v_uv.y);
  // Progressive mirror effect
  float mirrorAmount = smoothstep(0.0, 0.5, t) * strength;
  vec2 uvMirror = mix(v_uv, vec2(1.0 - v_uv.x, v_uv.y), mirrorAmount);
  vec4 aMirror = texture(u_textureA, uvMirror);
  // Dissolve from mirrored A to B
  float dissolve = smoothstep(0.4, 0.8, t);
  fragColor = mix(aMirror, b, dissolve);
  // Add subtle reflection line at center
  float centerLine = smoothstep(0.01, 0.0, abs(v_uv.x - 0.5)) * (1.0 - t) * 0.5;
  fragColor.rgb += vec3(centerLine);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Mirror \u2014 mirror reflection transition");
var FI_PAGE_PEEL_IMPACT = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;

  // Apple Books-style page peel: diagonal curl with bounce and shadow
  // The page curls from bottom-right corner diagonally

  // Diagonal fold position \u2014 moves from bottom-right to top-left
  float foldX = 1.0 - t;
  float foldY = 1.0 - t;
  float diagonalDist = (v_uv.x - foldX) + (v_uv.y - foldY);
  float normalizedDist = diagonalDist / 2.0;

  // Page curl radius \u2014 wider with higher intensity
  float curlWidth = 0.08 * strength;

  // Bounce at the end \u2014 page springs slightly when it lands
  float bounce = 0.0;
  if (t > 0.85) {
    bounce = sin((t - 0.85) * 6.283 / 0.15) * 0.02 * (1.0 - t) / 0.15;
  }
  normalizedDist += bounce;

  if (normalizedDist > curlWidth) {
    // Front of page (A) \u2014 with shadow near the fold
    fragColor = a;
    float shadow = smoothstep(curlWidth, curlWidth + 0.15, normalizedDist);
    fragColor.rgb *= 0.4 + 0.6 * shadow;
  } else if (normalizedDist > 0.0) {
    // Fold curl \u2014 perspective squeeze, darker to lighter
    float curlT = normalizedDist / curlWidth;
    // The back of the curl shows through (slightly darker A)
    fragColor = vec4(a.rgb * (0.3 + 0.3 * curlT), 1.0);
    // Add subtle highlight on the curl edge catching light
    float highlight = smoothstep(0.0, 0.3, curlT) * smoothstep(1.0, 0.7, curlT);
    fragColor.rgb += vec3(highlight * 0.15);
  } else {
    // Behind page (B) \u2014 revealed area with soft shadow from page edge
    fragColor = b;
    float backShadow = smoothstep(-0.2, -curlWidth, normalizedDist);
    fragColor.rgb *= 0.7 + 0.3 * backShadow;
  }
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Page Peel Impact \u2014 diagonal Apple Books-style page curl with bounce");
var FI_PANEL_WIPE = shader(`
uniform float u_intensity; // 0\u2013100, default 50
uniform float u_panels;    // 2\u201312, default 4
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Multi-panel wipe: frame split into panels that wipe sequentially
  float panelSize = 1.0 / u_panels;
  float panelIdx = floor(v_uv.x / panelSize);
  float panelX = fract(v_uv.x / panelSize);
  // Sequential delay per panel
  float delay = panelIdx / u_panels;
  float panelT = clamp((t - delay * 0.5) / (1.0 - delay * 0.5), 0.0, 1.0);
  // Each panel wipes left to right
  float edge = smoothstep(panelT - 0.05, panelT + 0.05, panelX);
  // Panel border shadow
  float borderDist = min(panelX, 1.0 - panelX);
  float shadow = smoothstep(0.0, 0.02, borderDist);
  fragColor = mix(b, a, edge);
  fragColor.rgb *= mix(0.8, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_panels: 4 }, "FI: Panel Wipe \u2014 multi-panel wipe across the frame");
var FI_PLATEAU_WIPE = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Plateau wipe: flat-topped reveal shape with soft edges
  float centerDist = abs(v_uv.x - 0.5) + abs(v_uv.y - 0.5);
  // Plateau shape: flat in center, slopes at edges
  float plateauWidth = t * 1.5;
  float plateauEdge = smoothstep(plateauWidth - 0.1, plateauWidth + 0.1, centerDist);
  // Invert: reveal B in the plateau area
  float edge = 1.0 - plateauEdge;
  // Add glow at the plateau edge
  float edgeDist = abs(centerDist - plateauWidth);
  float glow = exp(-edgeDist * edgeDist * 100.0) * strength * 0.3;
  fragColor = mix(a, b, edge);
  fragColor.rgb += vec3(0.8, 0.9, 1.0) * glow;
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Plateau Wipe \u2014 plateau-shaped reveal wipe");
var FI_SLICE = shader(`
uniform float u_intensity; // 0\u2013100, default 50
uniform float u_slices;    // 2\u201332, default 8
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Slices: horizontal strips that slide apart
  float sliceSize = 1.0 / u_slices;
  float sliceIdx = floor(v_uv.y / sliceSize);
  float sliceY = fract(v_uv.y / sliceSize);
  // Alternate direction per slice
  float dir = mod(sliceIdx, 2.0) < 1.0 ? 1.0 : -1.0;
  // Slide offset with delay
  float delay = sliceIdx * 0.02;
  float sliceT = clamp((t - delay) / (1.0 - delay * u_slices * 0.02), 0.0, 1.0);
  float offset = sliceT * dir * strength * 0.5;
  // Check if slice has slid far enough to reveal B
  float revealThreshold = 0.3 * strength;
  bool revealed = abs(offset) > revealThreshold;
  // Slice border shadow
  float borderDist = min(sliceY, 1.0 - sliceY);
  float shadow = smoothstep(0.0, 0.03, borderDist);
  if (revealed) {
    fragColor = b;
  } else {
    vec2 uvA = v_uv + vec2(offset, 0.0);
    bool inA = uvA.x >= 0.0 && uvA.x <= 1.0;
    fragColor = inA ? texture(u_textureA, uvA) : b;
  }
  fragColor.rgb *= mix(0.8, 1.0, shadow);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_slices: 8 }, "FI: Slice \u2014 slices clip into strips that slide apart");
var FI_SPLIT_IMPACT = shader(`
uniform float u_intensity;     // 0\u2013100, default 50
uniform float u_orientation;   // 0=horizontal (splits horizontally, gap opens vertically), 1=vertical
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Split: frame splits into sections that separate
  // orientation=0 \u2192 horizontal split (top/bottom halves separate vertically)
  // orientation=1 \u2192 vertical split (left/right halves separate horizontally)
  float pos = u_orientation < 0.5 ? v_uv.y : v_uv.x;
  float splitCenter = 0.5;
  float dist = abs(pos - splitCenter);
  // Split gap grows with progress
  float gap = t * strength * 0.3;
  // Inside the gap: show B
  float inGap = step(dist, gap);
  // Edge glow at split boundaries
  float edgeDist = abs(dist - gap);
  float glow = exp(-edgeDist * edgeDist * 500.0) * strength * 0.3;
  // Outside gap: A with slight offset away from center
  float offsetDir = pos > splitCenter ? 1.0 : -1.0;
  float offset = gap * offsetDir * 0.5;
  vec2 uvA = u_orientation < 0.5
    ? vec2(v_uv.x, v_uv.y + offset)
    : vec2(v_uv.x + offset, v_uv.y);
  bool inA = uvA.x >= 0.0 && uvA.x <= 1.0 && uvA.y >= 0.0 && uvA.y <= 1.0;
  vec4 cA = inA ? texture(u_textureA, uvA) : vec4(0.0);
  fragColor = inGap > 0.5 ? b : cA;
  fragColor.rgb += vec3(1.0, 0.95, 0.9) * glow;
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_orientation: 0 }, "FI: Split \u2014 splits frame into sections that separate");
var FI_STRETCH_WIPE = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Elastic stretch wipe: A stretches and thins, B appears underneath
  float wipePos = t;
  // Stretch zone: band around wipe position
  float stretchWidth = 0.15 * strength;
  float distToWipe = v_uv.x - wipePos;
  float inStretch = smoothstep(-stretchWidth, -stretchWidth * 0.5, distToWipe)
                  * (1.0 - smoothstep(stretchWidth * 0.5, stretchWidth, distToWipe));
  // Stretch distortion: compress A horizontally near the wipe edge
  float stretchFactor = 1.0 + inStretch * strength * 2.0;
  vec2 uvA = v_uv;
  uvA.x = (v_uv.x - wipePos) / stretchFactor + wipePos;
  bool inA = uvA.x >= 0.0 && uvA.x <= 1.0;
  // Wipe edge
  float edge = smoothstep(wipePos - 0.01, wipePos + 0.01, v_uv.x);
  vec4 cA = inA ? texture(u_textureA, uvA) : vec4(0.0);
  fragColor = mix(b, cA, edge);
  // Add glow at stretch edge
  float glowEdge = exp(-distToWipe * distToWipe * 200.0) * strength * 0.2;
  fragColor.rgb += vec3(1.0) * glowEdge * (1.0 - t);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "FI: Stretch Wipe \u2014 elastic stretch wipe transition");
var FI_WAVE = shader(`
uniform float u_intensity; // 0\u2013100, default 50
uniform float u_amplitude; // 0\u2013200, default 50 (px)
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Wave distortion wipe: sine wave front moves across frame
  float ampPx = u_amplitude / u_resolution.y;
  float waveFreq = 6.0;
  float wavePhase = t * 3.14159265 * 2.0;
  // Sine wave displacement
  float wave = sin(v_uv.y * waveFreq * 3.14159265 + wavePhase) * ampPx * strength;
  // Wipe position with wave modulation
  float wipePos = t + wave * sin(t * 3.14159265);
  float edge = smoothstep(wipePos - 0.02, wipePos + 0.02, v_uv.x);
  // Subtle wave distortion on both clips
  float distort = sin(v_uv.y * waveFreq * 3.14159265 + wavePhase) * 0.005 * strength;
  vec2 uvA = clamp(v_uv + vec2(distort, 0.0), 0.0, 1.0);
  vec2 uvB = clamp(v_uv - vec2(distort, 0.0), 0.0, 1.0);
  fragColor = mix(texture(u_textureB, uvB), texture(u_textureA, uvA), edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50, u_amplitude: 50 }, "FI: Wave \u2014 wave distortion wipe");
var VR_CHROMA_LEAKS = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // 360\xB0 chromatic leak: spherical channel separation
  vec2 center = v_uv - 0.5;
  float r = length(center);
  float theta = atan(center.y, center.x);
  // Chromatic shift varies by distance from center and angle
  float shift = strength * 0.03 * sin(t * 3.14159265);
  vec2 chromR = vec2(cos(theta + 0.5), sin(theta + 0.5)) * shift;
  vec2 chromB = vec2(cos(theta - 0.5), sin(theta - 0.5)) * shift;
  // Apply to both clips
  float rA = texture(u_textureA, clamp(v_uv + chromR, 0.0, 1.0)).r;
  float gA = a.g;
  float bA = texture(u_textureA, clamp(v_uv - chromB, 0.0, 1.0)).b;
  float rB = texture(u_textureB, clamp(v_uv + chromR * 0.5, 0.0, 1.0)).r;
  float gB = b.g;
  float bB = texture(u_textureB, clamp(v_uv - chromB * 0.5, 0.0, 1.0)).b;
  // Spherical vignette
  float vignette = 1.0 - r * 0.5;
  float dissolve = smoothstep(0.3, 0.7, t);
  vec3 colorA = vec3(rA, gA, bA) * vignette;
  vec3 colorB = vec3(rB, gB, bB) * vignette;
  fragColor = vec4(mix(colorA, colorB, dissolve), 1.0);
}
`, { u_intensity: 50 }, "VR: Chroma Leaks \u2014 360\xB0 chromatic leak transition");
var VR_GRADIENT_WIPE = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Gradient wipe for 360\xB0: uses luminance gradient as wipe mask
  float la = luma(a.rgb);
  // Combine spatial gradient with luminance
  float spatialGrad = dot(v_uv - 0.5, vec2(0.5, 0.3)) + 0.5;
  float wipeMask = mix(spatialGrad, la, 0.5);
  // Threshold with soft edge
  float softness = 0.1 + strength * 0.1;
  float edge = smoothstep(t - softness, t + softness, wipeMask);
  fragColor = mix(b, a, edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "VR: Gradient Wipe \u2014 gradient wipe for 360\xB0 content");
var VR_IRIS_WIPE = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Iris wipe adapted for 360\xB0 equirectangular projection
  vec2 center = v_uv - 0.5;
  // Correct for equirectangular distortion
  center.x *= u_resolution.x / u_resolution.y;
  float r = length(center);
  // Circular iris with equirectangular compensation
  float maxR = length(vec2(0.5 * u_resolution.x / u_resolution.y, 0.5));
  float radius = t * maxR * 1.2;
  float softness = 0.05 * maxR * strength;
  float edge = softness > 0.0
    ? smoothstep(radius - softness, radius + softness, r)
    : step(r, radius);
  fragColor = mix(a, b, edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "VR: Iris Wipe \u2014 iris wipe for 360\xB0 projection");
var VR_RANDOM_BLOCKS = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Random block dissolve adapted for 360\xB0 equirect
  vec2 blockSize = vec2(30.0) / u_resolution;
  vec2 grid = floor(v_uv / blockSize);
  // Random delay per block (seeded by position)
  float delay = hash(grid);
  float localP = clamp((t - delay * 0.6) / (1.0 - delay * 0.6), 0.0, 1.0);
  float edge = step(0.5, localP);
  // Equirect-aware: slightly larger blocks near poles
  float poleFactor = 1.0 + abs(v_uv.y - 0.5) * 0.3;
  fragColor = mix(a, b, edge);
  fragColor.a = 1.0;
}
`, { u_intensity: 50 }, "VR: Random Blocks \u2014 random block dissolve for 360\xB0");
var VR_SPHERICAL_BLUR = shader(`
uniform float u_intensity; // 0\u2013100, default 50
void main() {
  vec4 a = texture(u_textureA, v_uv);
  vec4 b = texture(u_textureB, v_uv);
  float strength = u_intensity / 100.0;
  float t = u_progress;
  // Spherical blur: radial blur from center, adapted for 360\xB0
  vec2 center = v_uv - 0.5;
  float r = length(center);
  float blurAmount = sin(t * 3.14159265) * strength * 8.0;
  // Radial blur: sample along radial direction
  vec3 blurredA = vec3(0.0);
  vec3 blurredB = vec3(0.0);
  float total = 0.0;
  for (int i = -4; i <= 4; i++) {
    float w = 1.0 - abs(float(i)) / 5.0;
    vec2 off = center * float(i) * blurAmount / (u_resolution * max(r, 0.01));
    blurredA += texture(u_textureA, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
    blurredB += texture(u_textureB, clamp(v_uv + off, 0.0, 1.0)).rgb * w;
    total += w;
  }
  blurredA /= total;
  blurredB /= total;
  float dissolve = smoothstep(0.3, 0.7, t);
  fragColor = vec4(mix(blurredA, blurredB, dissolve), 1.0);
}
`, { u_intensity: 50 }, "VR: Spherical Blur \u2014 spherical blur transition for VR");
var TRANSITION_SHADERS = {
  // Dissolve
  "fade": CROSS_DISSOLVE,
  "cross-dissolve": CROSS_DISSOLVE,
  "additive-dissolve": ADDITIVE_DISSOLVE,
  "non-additive-dissolve": NON_ADDITIVE_DISSOLVE,
  "film-dissolve": FILM_DISSOLVE,
  "dip-to-black": DIP_TO_BLACK,
  "dip-to-white": DIP_TO_WHITE,
  // Wipe
  "wipe": WIPE,
  "checkerboard": CHECKERBOARD,
  "clockWipe": CLOCK_WIPE,
  "inset": INSET,
  "pinwheel": PINWHEEL,
  "radial-wipe": RADIAL_WIPE,
  "random-blocks": RANDOM_BLOCKS,
  "random-wipe": RANDOM_WIPE,
  "spiral-boxes": SPIRAL_BOXES,
  "wedge-wipe": WEDGE_WIPE,
  // Slide / Push
  "slide": SLIDE,
  "push": PUSH,
  "center-split": CENTER_SPLIT,
  "whip": WHIP,
  "band-slide": BAND_SLIDE,
  // Iris
  "circle": IRIS_ROUND,
  "iris-round": IRIS_ROUND,
  "iris-box": IRIS_BOX,
  "iris-diamond": IRIS_DIAMOND,
  "iris-cross": IRIS_CROSS,
  // Zoom
  "cross-zoom": CROSS_ZOOM,
  // Page peel
  "page-peel": PAGE_PEEL,
  "page-turn": PAGE_TURN,
  // Film Impact — Animation
  "fi-block-motion": FI_BLOCK_MOTION,
  "fi-flip-motion": FI_FLIP_MOTION,
  "fi-fold-motion": FI_FOLD_MOTION,
  "fi-pop-motion": FI_POP_MOTION,
  "fi-pull-motion": FI_PULL_MOTION,
  "fi-spin-motion": FI_SPIN_MOTION,
  "fi-spring-motion": FI_SPRING_MOTION,
  "fi-typewriter-impact": FI_TYPEWRITER,
  // Film Impact — Distortions
  "fi-earthquake": FI_EARTHQUAKE,
  "fi-flicker": FI_FLICKER,
  "fi-glitch-2": FI_GLITCH_2,
  "fi-liquid-distortion": FI_LIQUID_DISTORTION,
  "fi-vhs-damage": FI_VHS_DAMAGE,
  // Film Impact — Essentials
  "fi-blur-to-color": FI_BLUR_TO_COLOR,
  "fi-burn-chroma": FI_BURN_CHROMA,
  "fi-chaos": FI_CHAOS,
  "fi-mosaic-impact": FI_MOSAIC_IMPACT,
  "fi-star-wipe-impact": FI_STAR_WIPE,
  "fi-stretch-impact": FI_STRETCH,
  // Film Impact — Lights & Blurs
  // Film Impact — Smart Tools
  "fi-motion-camera": FI_MOTION_CAMERA,
  "fi-motion-tween": FI_MOTION_TWEEN,
  "fi-shape-flow": FI_SHAPE_FLOW,
  // Film Impact — Transformers
  "fi-3d-roll": FI_3D_ROLL,
  "fi-3d-spin": FI_3D_SPIN,
  "fi-film-roll": FI_FILM_ROLL,
  "fi-louver": FI_LOUVER,
  "fi-mirror-impact": FI_MIRROR_IMPACT,
  "fi-page-peel-impact": FI_PAGE_PEEL_IMPACT,
  "fi-panel-wipe": FI_PANEL_WIPE,
  "fi-plateau-wipe": FI_PLATEAU_WIPE,
  "fi-slice": FI_SLICE,
  "fi-split-impact": FI_SPLIT_IMPACT,
  "fi-stretch-wipe": FI_STRETCH_WIPE,
  "fi-wave-impact": FI_WAVE,
  // Immersive Video (360°)
  "vr-chroma-leaks": VR_CHROMA_LEAKS,
  "vr-gradient-wipe": VR_GRADIENT_WIPE,
  "vr-iris-wipe": VR_IRIS_WIPE,
  "vr-random-blocks": VR_RANDOM_BLOCKS,
  "vr-spherical-blur": VR_SPHERICAL_BLUR
};
function getTransitionShader(kind) {
  return TRANSITION_SHADERS[kind];
}
function hasTransitionShader(kind) {
  return kind in TRANSITION_SHADERS;
}
var REGISTERED_TRANSITION_KINDS = Object.keys(TRANSITION_SHADERS);

// src/features/editor/data/video-transitions.ts
var durationControl = {
  key: "duration",
  label: "Duration",
  type: "range",
  default: 0.5,
  min: 0.1,
  max: 5,
  step: 0.05,
  unit: "s"
};
var easingControl = {
  key: "easing",
  label: "Easing",
  type: "select",
  default: "ease-in-out",
  options: [
    { label: "Linear", value: "linear" },
    { label: "Ease In", value: "ease-in" },
    { label: "Ease Out", value: "ease-out" },
    { label: "Ease In Out", value: "ease-in-out" },
    { label: "Spring", value: "spring" }
  ]
};
var makeFilmImpactAnimation = (id, kind, name, description) => ({
  id,
  kind,
  name,
  category: "film-impact-animation",
  description,
  defaultDuration: 0.5,
  controls: [
    durationControl,
    easingControl,
    { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" }
  ]
});
var FI_BLOCK_MOTION2 = makeFilmImpactAnimation("t-fi-block-motion", "fi-block-motion", "FI: Block Motion Impacts", "Blocks animate across the cut point.");
var FI_FLIP_MOTION2 = makeFilmImpactAnimation("t-fi-flip-motion", "fi-flip-motion", "FI: Flip Motion Impacts", "Clip flips over like a card.");
var FI_FOLD_MOTION2 = makeFilmImpactAnimation("t-fi-fold-motion", "fi-fold-motion", "FI: Fold Motion Impacts", "Accordion fold between clips.");
var FI_POP_MOTION2 = makeFilmImpactAnimation("t-fi-pop-motion", "fi-pop-motion", "FI: Pop Motion Impacts", "Scale pop impact transition.");
var FI_PULL_MOTION2 = makeFilmImpactAnimation("t-fi-pull-motion", "fi-pull-motion", "FI: Pull Motion Impacts", "Pulls the clip away from canvas.");
var FI_SPIN_MOTION2 = makeFilmImpactAnimation("t-fi-spin-motion", "fi-spin-motion", "FI: Spin Motion Impacts", "Spinning enter/exit.");
var FI_SPRING_MOTION2 = makeFilmImpactAnimation("t-fi-spring-motion", "fi-spring-motion", "FI: Spring Motion Impacts", "Springy overshoot motion.");
var FI_TYPEWRITER2 = makeFilmImpactAnimation("t-fi-typewriter", "fi-typewriter-impact", "FI: Typewriter Impacts", "Text typewriter reveal transition.");
var makeFilmImpactDistortion = (id, kind, name, description, extraControls = []) => ({
  id,
  kind,
  name,
  category: "film-impact-distortions",
  description,
  defaultDuration: 0.5,
  controls: [
    durationControl,
    { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" },
    ...extraControls
  ]
});
var FI_EARTHQUAKE2 = makeFilmImpactDistortion("t-fi-earthquake", "fi-earthquake", "FI: Earthquake Impacts", "Screen shake earthquake at cut.");
var FI_FLICKER2 = makeFilmImpactDistortion("t-fi-flicker", "fi-flicker", "FI: Flicker Impacts", "Random exposure flicker through the cut.", [{ key: "flickerSpeed", label: "Speed", type: "range", default: 5, min: 1, max: 30, step: 1 }]);
var FI_GLITCH_22 = makeFilmImpactDistortion("t-fi-glitch-2", "fi-glitch-2", "FI: Glitch 2.0 Impacts", "Advanced digital glitch corruption.", [{ key: "blockSize", label: "Block Size", type: "range", default: 20, min: 1, max: 200, step: 1, unit: "px" }]);
var FI_LIQUID_DISTORTION2 = makeFilmImpactDistortion("t-fi-liquid", "fi-liquid-distortion", "FI: Liquid Distortion Impacts", "Fluid liquid wave between clips.");
var FI_VHS_DAMAGE2 = makeFilmImpactDistortion("t-fi-vhs-damage", "fi-vhs-damage", "FI: VHS Damage Impacts", "VHS tape damage and dropout effect.");
var makeFilmImpactEssential = (id, kind, name, description, extras = []) => ({
  id,
  kind,
  name,
  category: "film-impact-essentials",
  description,
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, ...extras]
});
var FI_BLUR_TO_COLOR2 = makeFilmImpactEssential("t-fi-blur-color", "fi-blur-to-color", "FI: Blur to Color Impacts", "Blur out to a solid color, then in.", [{ key: "color", label: "Dip Color", type: "color", default: "#000000" }]);
var FI_BURN_CHROMA2 = makeFilmImpactEssential("t-fi-burn-chroma", "fi-burn-chroma", "FI: Burn Chroma Impacts", "Chromatic burn through transition.");
var FI_CHAOS2 = makeFilmImpactEssential("t-fi-chaos", "fi-chaos", "FI: Chaos Impacts", "Random chaotic pixel scatter.");
var FI_MOSAIC_IMPACT2 = makeFilmImpactEssential("t-fi-mosaic", "fi-mosaic-impact", "FI: Mosaic Impacts", "Pixelation builds and dissolves.", [{ key: "blockSize", label: "Block Size", type: "range", default: 30, min: 1, max: 200, step: 1, unit: "px" }]);
var FI_STAR_WIPE2 = makeFilmImpactEssential("t-fi-star-wipe", "fi-star-wipe-impact", "FI: Star Wipe Impacts", "Star-shaped wipe.", [{ key: "points", label: "Points", type: "range", default: 5, min: 3, max: 12, step: 1 }]);
var FI_STRETCH2 = makeFilmImpactEssential("t-fi-stretch", "fi-stretch-impact", "FI: Stretch Impacts", "Elastic stretch transition.");
var FI_MOTION_CAMERA2 = {
  id: "t-fi-motion-camera",
  kind: "fi-motion-camera",
  name: "FI: Motion Camera",
  category: "film-impact-smart-tools",
  description: "Simulates a real camera movement to join two clips.",
  defaultDuration: 0.75,
  controls: [
    durationControl,
    { key: "cameraMove", label: "Camera Move", type: "select", default: "dolly-in", options: [{ label: "Dolly In", value: "dolly-in" }, { label: "Dolly Out", value: "dolly-out" }, { label: "Pan Left", value: "pan-left" }, { label: "Pan Right", value: "pan-right" }, { label: "Tilt Up", value: "tilt-up" }, { label: "Tilt Down", value: "tilt-down" }] },
    easingControl
  ]
};
var FI_MOTION_TWEEN2 = {
  id: "t-fi-motion-tween",
  kind: "fi-motion-tween",
  name: "FI: Motion Tween",
  category: "film-impact-smart-tools",
  description: "Morphs between two clip positions/scales using tween curves.",
  defaultDuration: 0.5,
  controls: [durationControl, easingControl]
};
var FI_SHAPE_FLOW2 = {
  id: "t-fi-shape-flow",
  kind: "fi-shape-flow",
  name: "FI: Shape Flow",
  category: "film-impact-smart-tools",
  description: "Custom shape matte wipe between clips.",
  defaultDuration: 0.5,
  controls: [
    durationControl,
    { key: "shape", label: "Shape", type: "select", default: "circle", options: [{ label: "Circle", value: "circle" }, { label: "Star", value: "star" }, { label: "Diamond", value: "diamond" }, { label: "Heart", value: "heart" }] },
    easingControl
  ]
};
var makeFilmImpactTransformer = (id, kind, name, description, extras = []) => ({
  id,
  kind,
  name,
  category: "film-impact-transformers",
  description,
  defaultDuration: 0.5,
  controls: [durationControl, easingControl, { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" }, ...extras]
});
var FI_3D_ROLL2 = makeFilmImpactTransformer("t-fi-3d-roll", "fi-3d-roll", "FI: 3D Roll Impacts", "3D cylinder roll between clips.");
var FI_3D_SPIN2 = makeFilmImpactTransformer("t-fi-3d-spin", "fi-3d-spin", "FI: 3D Spin Impacts", "3D cube spin transition.");
var FI_FILM_ROLL2 = makeFilmImpactTransformer("t-fi-film-roll", "fi-film-roll", "FI: Film Roll Impacts", "Classic film roll wind-on effect.");
var FI_LOUVER2 = makeFilmImpactTransformer("t-fi-louver", "fi-louver", "FI: Louver Impacts", "Venetian blind flip panels.", [{ key: "panels", label: "Panels", type: "range", default: 8, min: 2, max: 24, step: 1 }]);
var FI_MIRROR_IMPACT2 = makeFilmImpactTransformer("t-fi-mirror", "fi-mirror-impact", "FI: Mirror Impacts", "Mirror reflection transition.");
var FI_PAGE_PEEL_IMPACT2 = makeFilmImpactTransformer("t-fi-page-peel", "fi-page-peel-impact", "FI: Page Peel Impacts", "Animated page peel with shadow.");
var FI_PANEL_WIPE2 = makeFilmImpactTransformer("t-fi-panel-wipe", "fi-panel-wipe", "FI: Panel Wipe Impacts", "Multi-panel wipe across the frame.", [{ key: "panels", label: "Panels", type: "range", default: 4, min: 2, max: 12, step: 1 }]);
var FI_PLATEAU_WIPE2 = makeFilmImpactTransformer("t-fi-plateau-wipe", "fi-plateau-wipe", "FI: Plateau Wipe Impacts", "Plateau-shaped reveal wipe.");
var FI_SLICE2 = makeFilmImpactTransformer("t-fi-slice", "fi-slice", "FI: Slice Impacts", "Slices clip into strips that slide apart.", [{ key: "slices", label: "Slices", type: "range", default: 8, min: 2, max: 32, step: 1 }]);
var FI_SPLIT_IMPACT2 = makeFilmImpactTransformer("t-fi-split", "fi-split-impact", "FI: Split Impacts", "Splits the frame into sections.", [{ key: "orientation", label: "Orientation", type: "select", default: "horizontal", options: [{ label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] }]);
var FI_STRETCH_WIPE2 = makeFilmImpactTransformer("t-fi-stretch-wipe", "fi-stretch-wipe", "FI: Stretch Wipe Impacts", "Elastic stretch wipe transition.");
var FI_WAVE2 = makeFilmImpactTransformer("t-fi-wave", "fi-wave-impact", "FI: Wave Impacts", "Wave distortion wipe.", [{ key: "amplitude", label: "Amplitude", type: "range", default: 50, min: 0, max: 200, step: 1, unit: "px" }]);
var makeImmersive = (id, kind, name, description) => ({
  id,
  kind,
  name,
  category: "immersive-video",
  description,
  defaultDuration: 0.75,
  controls: [durationControl, { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" }]
});
var FI_VR_CHROMA_LEAKS = makeImmersive("t-vr-chroma", "vr-chroma-leaks", "FI: Chroma Leaks", "360\xB0 chromatic leak transition.");
var FI_VR_GRADIENT_WIPE = makeImmersive("t-vr-gradient", "vr-gradient-wipe", "FI: Gradient Wipe", "Gradient wipe for 360\xB0 content.");
var FI_VR_IRIS_WIPE = makeImmersive("t-vr-iris", "vr-iris-wipe", "FI: Iris Wipe", "Iris wipe adapted for 360\xB0 projection.");
var FI_VR_RANDOM_BLOCKS = makeImmersive("t-vr-random-blocks", "vr-random-blocks", "FI: Random Blocks", "Random block dissolve for 360\xB0.");
var FI_VR_SPHERICAL_BLUR = makeImmersive("t-vr-spherical-blur", "vr-spherical-blur", "FI: Spherical Blur", "Spherical blur transition for VR.");
var DISABLED_TRANSITION_CATEGORIES = /* @__PURE__ */ new Set([
  "film-impact-smart-tools",
  "film-impact-transformers"
]);
var DISABLED_TRANSITION_KINDS = new Set(
  [
    FI_MOTION_CAMERA2,
    FI_MOTION_TWEEN2,
    FI_SHAPE_FLOW2,
    FI_3D_ROLL2,
    FI_3D_SPIN2,
    FI_FILM_ROLL2,
    FI_LOUVER2,
    FI_MIRROR_IMPACT2,
    FI_PAGE_PEEL_IMPACT2,
    FI_PANEL_WIPE2,
    FI_PLATEAU_WIPE2,
    FI_SLICE2,
    FI_SPLIT_IMPACT2,
    FI_STRETCH_WIPE2,
    FI_WAVE2
  ].filter((t) => DISABLED_TRANSITION_CATEGORIES.has(t.category)).map((t) => t.kind)
);

// src/features/editor/transitions/family-map.ts
var FAMILY_OF_KIND = {
  // blend
  fade: "blend",
  "cross-dissolve": "blend",
  "additive-dissolve": "blend",
  "non-additive-dissolve": "blend",
  "film-dissolve": "blend",
  "dip-to-black": "blend",
  "dip-to-white": "blend",
  "fi-mosaic-impact": "blend",
  // wipe
  wipe: "wipe",
  checkerboard: "wipe",
  clockWipe: "wipe",
  inset: "wipe",
  pinwheel: "wipe",
  "radial-wipe": "wipe",
  "random-blocks": "wipe",
  "random-wipe": "wipe",
  "spiral-boxes": "wipe",
  "wedge-wipe": "wipe",
  "center-split": "wipe",
  circle: "wipe",
  "iris-round": "wipe",
  "iris-box": "wipe",
  "iris-diamond": "wipe",
  "iris-cross": "wipe",
  "fi-typewriter-impact": "wipe",
  "fi-burn-chroma": "wipe",
  "fi-chaos": "wipe",
  "fi-star-wipe-impact": "wipe",
  "fi-shape-flow": "wipe",
  "fi-panel-wipe": "wipe",
  "fi-plateau-wipe": "wipe",
  "fi-stretch-wipe": "wipe",
  "fi-wave-impact": "wipe",
  "vr-gradient-wipe": "wipe",
  "vr-iris-wipe": "wipe",
  "vr-random-blocks": "wipe",
  // transform
  slide: "transform",
  push: "transform",
  whip: "transform",
  "band-slide": "transform",
  "cross-zoom": "transform",
  "fi-block-motion": "transform",
  "fi-pop-motion": "transform",
  "fi-pull-motion": "transform",
  "fi-spring-motion": "transform",
  "fi-stretch-impact": "transform",
  "fi-motion-camera": "transform",
  "fi-motion-tween": "transform",
  "fi-film-roll": "transform",
  "fi-mirror-impact": "transform",
  "fi-slice": "transform",
  "fi-split-impact": "transform",
  // distortion
  "fi-earthquake": "distortion",
  "fi-flicker": "distortion",
  "fi-glitch-2": "distortion",
  "fi-liquid-distortion": "distortion",
  "fi-vhs-damage": "distortion",
  "fi-blur-to-color": "distortion",
  "vr-spherical-blur": "distortion",
  // perspective
  "page-peel": "perspective",
  "page-turn": "perspective",
  "fi-flip-motion": "perspective",
  "fi-fold-motion": "perspective",
  "fi-spin-motion": "perspective",
  "fi-3d-roll": "perspective",
  "fi-3d-spin": "perspective",
  "fi-louver": "perspective",
  "fi-page-peel-impact": "perspective",
  // overlay
  "vr-chroma-leaks": "overlay"
};
function getFamily(kind) {
  return FAMILY_OF_KIND[kind];
}

// src/features/editor/transitions/renderers/index.ts
function getTargetCanvas(req) {
  if (req.targetCanvas) return req.targetCanvas;
  const canvas = document.createElement("canvas");
  canvas.width = req.size.width;
  canvas.height = req.size.height;
  req.targetCanvas = canvas;
  return canvas;
}
function makeFamilyRenderer(family) {
  return {
    family,
    render(req, engine) {
      const texA = engine.uploadToSlot("A", req.outgoing);
      const texB = engine.uploadToSlot("B", req.incoming);
      if (!texA || !texB) {
        throw new Error(
          `FamilyRenderer(${family}): failed to upload source textures for '${req.kind}'.`
        );
      }
      const result = engine.execute(
        req.kind,
        texA,
        texB,
        req.progress,
        req.size,
        req.easing ?? "linear",
        req.controls,
        req.extraTexture ?? void 0
      );
      if (!result) {
        throw new Error(
          `FamilyRenderer(${family}): engine returned no frame for '${req.kind}'.`
        );
      }
      const target = getTargetCanvas(req);
      engine.blitToTargetCanvas(result, req.size, target);
      return target;
    }
  };
}
function createFamilyRenderers() {
  return {
    blend: makeFamilyRenderer("blend"),
    wipe: makeFamilyRenderer("wipe"),
    transform: makeFamilyRenderer("transform"),
    distortion: makeFamilyRenderer("distortion"),
    perspective: makeFamilyRenderer("perspective"),
    overlay: makeFamilyRenderer("overlay")
  };
}

// src/features/editor/transitions/pipeline.ts
var RENDERERS = createFamilyRenderers();
function resolveParameters(kind, params) {
  const controls = {};
  if (hasTransitionShader(kind)) {
    const shader2 = getTransitionShader(kind);
    const defaults = shader2.defaultUniforms;
    if (defaults) Object.assign(controls, defaults);
  }
  if (params) Object.assign(controls, params);
  return controls;
}

// src/features/editor/render/export/snapshot.ts
var FONT_WEIGHT_SUFFIXES = [
  "regular",
  "bold",
  "light",
  "medium",
  "semibold",
  "demibold",
  "extrabold",
  "ultrabold",
  "black",
  "heavy",
  "thin",
  "extralight",
  "ultralight",
  "italic",
  "oblique"
];
function normalizeFamily(name) {
  const lower = name.trim().toLowerCase();
  for (const suffix of FONT_WEIGHT_SUFFIXES) {
    for (const sep of ["-", " "]) {
      const needle = sep + suffix;
      if (lower.endsWith(needle)) {
        return lower.slice(0, lower.length - needle.length).trim();
      }
    }
  }
  return lower;
}
function createExportSnapshot(projectOverride) {
  const project = projectOverride ?? engineStore.getState();
  const rootSeq = project.sequences[project.rootSequenceId];
  if (!rootSeq) throw new Error("No root sequence found");
  const fps = rootSeq.fps ?? 30;
  const { width, height } = rootSeq.canvas ?? { width: 1080, height: 1920 };
  const markIn = project.ui?.markIn ?? null;
  const markOut = project.ui?.markOut ?? null;
  const allClips = Object.values(project.clips);
  const naturalEndMs = allClips.length > 0 ? Math.max(...allClips.map((c) => c?.display?.to ?? 0)) : 0;
  const startMs = markIn ?? 0;
  const endMs = markOut ?? (naturalEndMs > 0 ? naturalEndMs : rootSeq.duration);
  const startFrame = Math.floor(startMs / 1e3 * fps);
  const endFrame = Math.ceil(endMs / 1e3 * fps);
  const totalFrames = Math.max(0, endFrame - startFrame);
  console.log(`[Snapshot] markIn=${markIn} markOut=${markOut} naturalEndMs=${naturalEndMs} rootSeq.duration=${rootSeq.duration}`);
  console.log(`[Snapshot] startMs=${startMs} endMs=${endMs} startFrame=${startFrame} endFrame=${endFrame} totalFrames=${totalFrames} fps=${fps}`);
  const tracks = Object.values(project.tracks).filter((t) => !t.hidden).map((t) => ({
    id: t.id,
    type: t.type,
    group: t.group,
    name: t.name,
    order: t.order,
    locked: t.locked,
    muted: t.muted,
    hidden: t.hidden,
    clipIds: [...t.clipIds]
  }));
  const safeTrim = (clip) => {
    const hardEnd = (clip.sourceDuration ?? (clip.trim.to - clip.trim.from) / 1e3) * 1e3;
    let from = Math.min(Math.max(clip.trim.from, 0), hardEnd);
    let to = Math.min(Math.max(clip.trim.to, from + 100), hardEnd);
    if (!(to > from)) {
      console.error("[Snapshot] Invalid clip state detected", {
        id: clip.id,
        trim: clip.trim,
        sourceDuration: clip.sourceDuration
      });
      to = Math.max(from + 100, hardEnd);
    }
    return { from, to };
  };
  const clips = Object.values(project.clips).map((c) => ({
    id: c.id,
    type: c.type,
    trackId: c.trackId,
    name: c.name,
    display: { from: c.display.from, to: c.display.to },
    trim: safeTrim(c),
    transform: { ...c.transform },
    details: canonicalizeClipMasks(canonicalizeCropDetails(deepCopyDetails(c.details), width, height), width, height),
    appliedEffects: c.appliedEffects.map((e) => ({
      id: e.id,
      kind: e.kind,
      params: canonicalizeEffectMasks({ ...e.params }, width, height),
      enabled: e.enabled
    })),
    keyframeIds: [...c.keyframeIds],
    sourceFps: c.sourceFps,
    sourceDuration: c.sourceDuration,
    isMerged: c.isMerged,
    mergedClipData: c.mergedClipData?.map((child) => ({
      id: child.id,
      type: child.type,
      trackId: child.trackId,
      name: child.name,
      display: { from: child.display.from, to: child.display.to },
      trim: safeTrim(child),
      transform: { ...child.transform },
      details: canonicalizeClipMasks(canonicalizeCropDetails(deepCopyDetails(child.details), width, height), width, height),
      appliedEffects: child.appliedEffects.map((e) => ({
        id: e.id,
        kind: e.kind,
        params: canonicalizeEffectMasks({ ...e.params }, width, height),
        enabled: e.enabled
      })),
      keyframeIds: [...child.keyframeIds],
      sourceFps: child.sourceFps,
      sourceDuration: child.sourceDuration,
      isMerged: child.isMerged,
      mergedClipData: child.mergedClipData?.map((grandchild) => ({
        id: grandchild.id,
        type: grandchild.type,
        trackId: grandchild.trackId,
        name: grandchild.name,
        display: { from: grandchild.display.from, to: grandchild.display.to },
        trim: safeTrim(grandchild),
        transform: { ...grandchild.transform },
        details: canonicalizeClipMasks(canonicalizeCropDetails(deepCopyDetails(grandchild.details), width, height), width, height),
        appliedEffects: grandchild.appliedEffects.map((e) => ({
          id: e.id,
          kind: e.kind,
          params: canonicalizeEffectMasks({ ...e.params }, width, height),
          enabled: e.enabled
        })),
        keyframeIds: [...grandchild.keyframeIds],
        sourceFps: grandchild.sourceFps,
        sourceDuration: grandchild.sourceDuration
      }))
    }))
  }));
  const clipIdSet = new Set(clips.map((c) => c.id));
  const transitions = Object.values(project.transitions).filter((t) => t && clipIdSet.has(t.outgoingClipId)).map((t) => ({
    id: t.id,
    kind: t.kind,
    // Single source of truth: family + shader + resolved controls are
    // computed here so Rust receives fully-resolved values and never has to
    // guess defaults or re-derive the family.
    family: getFamily(t.kind) ?? "",
    shader: t.kind,
    outgoingClipId: t.outgoingClipId,
    incomingClipId: t.incomingClipId,
    durationMs: t.durationMs,
    alignment: t.alignment,
    easing: t.easing,
    params: { ...t.params },
    resolvedControls: resolveParameters(t.kind, t.params),
    reverse: t.reverse,
    // Editor placement (IN / OUT / BETWEEN) — the native runtime needs it to
    // anchor edge transitions at the correct clip edge and blend against
    // opaque black. Mirrors the engine's inference for legacy data.
    placement: t.placement ?? (t.incomingClipId ? "BETWEEN" : "OUT")
  }));
  const clipsById = new Map(clips.map((c) => [c.id, c]));
  const keyframesByClip = {};
  for (const [clipId, propMap] of Object.entries(project.keyframesByClip ?? {})) {
    if (!clipsById.has(clipId)) {
      console.warn(`[Snapshot] Dropping orphaned keyframe tracks for deleted clip ${clipId}`);
      continue;
    }
    keyframesByClip[clipId] = canonicalizeClipKeyframes(clipId, propMap, clipsById.get(clipId));
  }
  const usedFontFamilies = /* @__PURE__ */ new Set();
  for (const clip of clips) {
    if (clip.type !== "text" && clip.type !== "caption") continue;
    const family = clip.details?.fontFamily;
    if (typeof family === "string" && family.trim()) usedFontFamilies.add(family.trim());
    const wordMap = clip.details?.wordFontFamilies;
    if (wordMap && typeof wordMap === "object") {
      for (const v of Object.values(wordMap)) {
        if (typeof v === "string" && v.trim()) usedFontFamilies.add(v.trim());
      }
    }
  }
  const weightValue = (w) => {
    if (typeof w === "number" && Number.isFinite(w)) return Math.round(w);
    const s = String(w ?? "").trim().toLowerCase();
    const n = Number.parseInt(s, 10);
    if (!Number.isNaN(n)) return n;
    switch (s) {
      case "thin":
        return 100;
      case "extralight":
      case "extra-light":
      case "ultralight":
        return 200;
      case "light":
        return 300;
      case "normal":
      case "regular":
        return 400;
      case "medium":
        return 500;
      case "semibold":
      case "semi-bold":
      case "demibold":
        return 600;
      case "bold":
        return 700;
      case "extrabold":
      case "extra-bold":
      case "ultrabold":
        return 800;
      case "black":
      case "heavy":
        return 900;
      default:
        return 400;
    }
  };
  const WEIGHT_SUFFIX = {
    100: "Thin",
    200: "ExtraLight",
    300: "Light",
    400: "Regular",
    500: "Medium",
    600: "SemiBold",
    700: "Bold",
    800: "ExtraBold",
    900: "Black"
  };
  const requiredFaces = /* @__PURE__ */ new Map();
  const requireFace = (family, weight, style) => {
    if (typeof family !== "string" || !family.trim()) return;
    const key = family.trim().toLowerCase();
    const set = requiredFaces.get(key) ?? /* @__PURE__ */ new Set();
    const italic = String(style ?? "").trim().toLowerCase() === "italic";
    set.add(`${weightValue(weight)}|${italic}`);
    requiredFaces.set(key, set);
  };
  for (const clip of clips) {
    if (clip.type !== "text" && clip.type !== "caption") continue;
    const d = clip.details ?? {};
    requireFace(d.fontFamily, d.fontWeight, d.fontStyle);
    const wWeights = d.wordWeights;
    const wStyles = d.wordFontStyles;
    const fams = d.wordFontFamilies;
    if (fams && typeof fams === "object") {
      for (const [k, v] of Object.entries(fams)) {
        requireFace(v, wWeights?.[k], wStyles?.[k] ?? d.fontStyle);
      }
    }
    if (wStyles && typeof wStyles === "object") {
      for (const [k, v] of Object.entries(wStyles)) {
        if (fams && k in fams) continue;
        if (String(v ?? "").trim().toLowerCase() === "italic") {
          requireFace(d.fontFamily, wWeights?.[k] ?? d.fontWeight, v);
        }
      }
    }
  }
  const fontMap = /* @__PURE__ */ new Map();
  const registerFont = (name, postScriptName, url) => {
    const lower = name.toLowerCase();
    if (!fontMap.has(lower)) fontMap.set(lower, { name, postScriptName, url });
    if (postScriptName) {
      const psNorm = normalizeFamily(postScriptName);
      if (psNorm && psNorm !== lower && !fontMap.has(psNorm)) {
        fontMap.set(psNorm, { name, postScriptName, url });
      }
    }
  };
  for (const f of project.fonts ?? []) {
    if (!f.name) continue;
    registerFont(f.name, f.postScriptName ?? "", f.url);
  }
  const deriveTtfUrl = (defName, postScriptName) => {
    const slug = defName.toLowerCase().replace(/[^a-z0-9]/g, "");
    return `https://raw.githubusercontent.com/google/fonts/main/ofl/${slug}/${postScriptName}.ttf`;
  };
  for (const family of usedFontFamilies) {
    const exact = family.toLowerCase();
    const norm = normalizeFamily(family);
    if (fontMap.has(exact) || fontMap.has(norm)) continue;
    const def = FONT_DEFINITIONS.find((d) => normalizeFamily(d.name) === norm);
    if (!def || def.source === "unavailable") continue;
    const postScriptName = def.postScriptName && def.postScriptName.trim() ? def.postScriptName.trim() : `${def.name.replace(/\s+/g, "")}-Regular`;
    const url = def.url && def.url.endsWith(".ttf") ? def.url : deriveTtfUrl(def.name, postScriptName);
    registerFont(def.name, postScriptName, url);
  }
  for (const [key, entry] of [...fontMap.entries()]) {
    const needsFix = !entry.url || !/\.ttf(\?|#|$)/i.test(entry.url) && !/\.otf(\?|#|$)/i.test(entry.url);
    if (!needsFix) continue;
    const def = FONT_DEFINITIONS.find((d) => normalizeFamily(d.name) === normalizeFamily(entry.name));
    if (!def || def.source === "unavailable") continue;
    const postScriptName = def.postScriptName && def.postScriptName.trim() ? def.postScriptName.trim() : `${def.name.replace(/\s+/g, "")}-Regular`;
    const fixedUrl = def.url && def.url.endsWith(".ttf") ? def.url : deriveTtfUrl(def.name, postScriptName);
    if (fixedUrl !== entry.url || postScriptName !== entry.postScriptName) {
      console.warn(`[Snapshot] Fixing font asset for "${entry.name}": ${entry.url ?? "(none)"} \u2192 ${fixedUrl}`);
    }
    const fixed = { ...entry, postScriptName, url: fixedUrl };
    fontMap.set(key, fixed);
  }
  const fonts = [...fontMap.values()];
  const famDef = (familyLower) => FONT_DEFINITIONS.find((d) => normalizeFamily(d.name).toLowerCase() === familyLower);
  const psHasItalic = (ps) => /italic|oblique/i.test(ps);
  const psWeight = (ps) => {
    const lower = ps.toLowerCase();
    if (/-thin\b|-thin$|thin-/.test(lower)) return 100;
    if (/extralight|ultralight/.test(lower)) return 200;
    if (/light/.test(lower)) return 300;
    if (/medium/.test(lower)) return 500;
    if (/semibold|demibold|semi-bold/.test(lower)) return 600;
    if (/extrabold|ultrabold/.test(lower)) return 800;
    if (/black|heavy/.test(lower)) return 900;
    if (/bold/.test(lower)) return 700;
    if (/regular|book|normal/.test(lower)) return 400;
    return null;
  };
  for (const [familyLower, faces] of requiredFaces) {
    for (const faceKey of faces) {
      const [wStr, italStr] = faceKey.split("|");
      const weight = Number.parseInt(wStr, 10) || 400;
      const italic = italStr === "true";
      const alreadyCovered = fonts.some((f) => {
        if (normalizeFamily(f.name).toLowerCase() !== familyLower) return false;
        const ps2 = f.postScriptName || "";
        const w = psWeight(ps2);
        const italicOk = !italic || psHasItalic(ps2);
        const weightOk = weight === 400 ? w === null || w === 400 || w === weight : w === null || w === weight;
        return italicOk && weightOk;
      });
      if (alreadyCovered) continue;
      const def = famDef(familyLower);
      if (!def || def.source === "unavailable") continue;
      const isVariable = /variable/i.test(def.name);
      if (def.source === "local" && isVariable) continue;
      let ps;
      if (italic && weight === 400) {
        ps = `${def.name.replace(/\s+/g, "")}-Italic`;
      } else {
        const suffix = WEIGHT_SUFFIX[weight] ?? "Regular";
        ps = `${def.name.replace(/\s+/g, "")}-${suffix}${italic ? "Italic" : ""}`;
      }
      const url = def.url && def.url.endsWith(".ttf") ? def.url : deriveTtfUrl(def.name, ps);
      fonts.push({ name: def.name, postScriptName: ps, url });
    }
  }
  const snapshot = {
    version: SNAPSHOT_VERSION,
    evaluatorVersion: EVALUATOR_VERSION,
    sceneRevision: 0,
    id: project.id,
    name: project.name,
    fps,
    width,
    height,
    durationMs: rootSeq.duration,
    startFrame,
    endFrame,
    totalFrames,
    background: project.background ?? { type: "color", value: "#000000" },
    tracks,
    clips,
    transitions,
    keyframesByClip,
    fonts,
    globalGrading: project.globalGrading ?? { enabled: false, params: {} }
  };
  recordSnapshot(snapshot);
  return snapshot;
}
function deepCopyDetails(details) {
  const copy = {};
  for (const [key, value] of Object.entries(details)) {
    if (value === void 0 || value === null) {
      copy[key] = value;
    } else if (Array.isArray(value)) {
      copy[key] = value.map((item) => {
        if (item && typeof item === "object" && !Array.isArray(item)) {
          return { ...item };
        }
        return item;
      });
    } else if (typeof value === "object") {
      copy[key] = { ...value };
    } else {
      copy[key] = value;
    }
  }
  return copy;
}

// src/features/editor/render/shared/evaluation-input.ts
var SnapshotEvaluationInput = class {
  constructor(snapshot) {
    this.snapshot = snapshot;
    this.sceneRevision = {
      scene: this.snapshot.sceneRevision,
      clips: /* @__PURE__ */ new Map()
    };
  }
  get fps() {
    return this.snapshot.fps;
  }
  get width() {
    return this.snapshot.width;
  }
  get height() {
    return this.snapshot.height;
  }
  get background() {
    return this.snapshot.background;
  }
  get globalGrading() {
    return this.snapshot.globalGrading;
  }
  getActiveClips(timeMs) {
    return this.snapshot.clips.filter(
      (c) => timeMs >= c.display.from && timeMs < c.display.to
    );
  }
  getAllClips() {
    return this.snapshot.clips;
  }
  getDuration() {
    return this.snapshot.durationMs;
  }
  getTrackOrder() {
    return new Map(this.snapshot.tracks.map((t, i) => [t.id, i]));
  }
  getTransitions() {
    return this.snapshot.transitions;
  }
  getKeyframes(clipId) {
    return this.snapshot.keyframesByClip[clipId];
  }
  getFonts() {
    return this.snapshot.fonts;
  }
};

// src/features/editor/render/shared/clip-box.ts
function resolveClipBox(clip, canvasWidth, canvasHeight) {
  const isTextType = clip.type === "text" || clip.type === "caption";
  const width = isTextType ? Number(clip.details.width) || canvasWidth : canvasWidth;
  const height = isTextType ? Number(clip.details.height) || Number(clip.details.fontSize) || canvasHeight : canvasHeight;
  return { width, height };
}

// src/features/editor/render/shared/compile-cache.ts
function computeNodeHash(data) {
  const str = JSON.stringify(data);
  let hash = 0;
  for (let i = 0; i < str.length; i++) {
    const char = str.charCodeAt(i);
    hash = (hash << 5) - hash + char | 0;
  }
  return hash.toString(36);
}
var DefaultCompileCache = class {
  constructor() {
    this.cache = /* @__PURE__ */ new Map();
  }
  getNode(hash) {
    return this.cache.get(hash) ?? null;
  }
  setNode(hash, node) {
    this.cache.set(hash, node);
  }
  invalidateNode(hash) {
    this.cache.delete(hash);
  }
  clear() {
    this.cache.clear();
  }
  get size() {
    return this.cache.size;
  }
};

// src/features/editor/render/shared/compile-scene.ts
var SCHEMA_VERSION = 1;
var ENGINE_VERSION = 1;
var STUB_RENDERER = {
  render() {
  }
};
var cache = new DefaultCompileCache();
function compileScene(input) {
  const nodes = [];
  const allClips = getAllClips(input);
  for (const clip of allClips) {
    const node = compileClipNode(clip, input);
    if (node) nodes.push(node);
  }
  for (const clip of allClips) {
    if (clip.type === "audio") {
      const audioNode = compileAudioNode(clip, input);
      if (audioNode) nodes.push(audioNode);
    }
  }
  const transitions = input.getTransitions();
  for (const transition of transitions) {
    const transitionNode = compileTransitionNode(transition, allClips);
    if (transitionNode) nodes.push(transitionNode);
  }
  for (const clip of allClips) {
    if (clip.appliedEffects) {
      for (let i = 0; i < clip.appliedEffects.length; i++) {
        const effect = clip.appliedEffects[i];
        if (effect.enabled) {
          const effectNode = compileEffectNode(clip, effect, i);
          if (effectNode) nodes.push(effectNode);
        }
      }
    }
  }
  const nodeIndex = /* @__PURE__ */ new Map();
  const effectIndex = /* @__PURE__ */ new Map();
  for (const node of nodes) {
    nodeIndex.set(node.id, node);
    if (node.kind === "effect") {
      const existing = effectIndex.get(node.parentClipId) ?? [];
      existing.push(node);
      effectIndex.set(node.parentClipId, existing);
    }
  }
  return {
    version: 1,
    schemaVersion: SCHEMA_VERSION,
    engineVersion: ENGINE_VERSION,
    width: input.width,
    height: input.height,
    fps: input.fps,
    durationMs: input.getDuration(),
    background: input.background,
    nodes,
    nodeIndex,
    effectIndex
  };
}
function getAllClips(input) {
  return input.getAllClips();
}
function compileClipNode(clip, input) {
  const hashData = {
    id: clip.id,
    type: clip.type,
    display: clip.display,
    trim: clip.trim,
    transform: clip.transform,
    details: clip.details,
    appliedEffects: clip.appliedEffects
  };
  const hash = computeNodeHash(hashData);
  const cached = cache.getNode(hash);
  if (cached && (cached.kind === "video" || cached.kind === "caption")) {
    return cached;
  }
  let node = null;
  if (clip.type === "video" || clip.type === "image") {
    node = compileVideoNode(clip, hash, input);
  } else if (clip.type === "text" || clip.type === "caption") {
    node = compileCaptionNode(clip, hash, input);
  }
  if (node) {
    cache.setNode(hash, node);
  }
  return node;
}
function compileVideoNode(clip, hash, input) {
  const trackOrder = input.getTrackOrder();
  const trackIndex = trackOrder.get(clip.trackId) ?? 0;
  const box = resolveClipBox(clip, input.width, input.height);
  return {
    kind: "video",
    id: clip.id,
    revision: 1,
    hash,
    dependencies: [],
    zIndex: trackIndex * 1e3,
    trackOrder: trackIndex,
    src: clip.details.src ?? "",
    displayFrom: clip.display.from,
    displayTo: clip.display.to,
    trimFrom: clip.trim.from,
    trimTo: clip.trim.to,
    staticTransform: {
      anchorX: clip.transform.anchorX ?? 0.5,
      anchorY: clip.transform.anchorY ?? 0.5,
      width: box.width,
      height: box.height
    },
    crop: null,
    effectIds: (clip.appliedEffects ?? []).filter((e) => e.enabled).map((e) => e.id),
    tracks: {
      x: compilePropertyTrack(clip, "x", input),
      y: compilePropertyTrack(clip, "y", input),
      scaleX: compilePropertyTrack(clip, "scaleX", input),
      scaleY: compilePropertyTrack(clip, "scaleY", input),
      rotate: compilePropertyTrack(clip, "rotate", input),
      opacity: compilePropertyTrack(clip, "opacity", input)
    },
    renderer: STUB_RENDERER
  };
}
function compileCaptionNode(clip, hash, input) {
  const trackOrder = input.getTrackOrder();
  const trackIndex = trackOrder.get(clip.trackId) ?? 0;
  const box = resolveClipBox(clip, input.width, input.height);
  const words = clip.details.words ?? [];
  const lineBreaks = clip.details.lineBreaks ?? [];
  const wordBehavior = clip.details.wordBehavior ?? "plain";
  const perWordStaggerMs = clip.details.perWordStaggerMs ?? 0;
  const animationDuration = (clip.details.animationDuration ?? 200) / 1e3;
  const typography = {
    fontFamily: clip.details.fontFamily || "Inter",
    fontWeight: clip.details.fontWeight || "normal",
    fontStyle: clip.details.fontStyle || "normal",
    fontSize: clip.details.fontSize || "16px",
    lineHeight: clip.details.lineHeight || "normal",
    letterSpacing: clip.details.letterSpacing || "normal",
    wordSpacing: clip.details.wordSpacing || "normal",
    textAlign: clip.details.textAlign || "center",
    color: clip.details.color || "#ffffff",
    textShadow: "none",
    WebkitTextStroke: "none",
    paintOrder: "stroke fill",
    textTransform: clip.details.textTransform || "none",
    wordWrap: clip.details.wordWrap || "break-word",
    wordBreak: clip.details.wordBreak || "normal",
    direction: clip.details.direction || "ltr",
    writingMode: clip.details.writingMode || "horizontal-tb",
    maxWidth: clip.details.maxWidth || 600,
    textDecoration: clip.details.textDecoration || "none"
  };
  return {
    kind: "caption",
    id: clip.id,
    revision: 1,
    hash,
    dependencies: [],
    displayFrom: clip.display.from,
    displayTo: clip.display.to,
    zIndex: trackIndex * 1e3,
    trackOrder: trackIndex,
    layoutMode: "straight",
    words,
    lineBreaks: lineBreaks.map((idx, i) => ({ afterWordIndex: idx, lineIndex: i })),
    wordBehavior,
    perWordStaggerMs,
    animationDuration,
    typography,
    staticTransform: {
      anchorX: clip.transform.anchorX ?? 0.5,
      anchorY: clip.transform.anchorY ?? 0.5,
      width: box.width,
      height: box.height
    },
    tracks: {
      x: compilePropertyTrack(clip, "x", input),
      y: compilePropertyTrack(clip, "y", input),
      opacity: compilePropertyTrack(clip, "opacity", input)
    },
    renderer: STUB_RENDERER
  };
}
function compileAudioNode(clip, input) {
  if (clip.type !== "audio") return null;
  const src = clip.details.src ?? "";
  if (!src) return null;
  const hashData = {
    id: clip.id,
    type: clip.type,
    src,
    trim: clip.trim,
    display: clip.display,
    volume: clip.details.volume,
    playbackRate: clip.details.playbackRate
  };
  const hash = computeNodeHash(hashData);
  const cached = cache.getNode(hash);
  if (cached && cached.kind === "audio") {
    return cached;
  }
  const node = {
    kind: "audio",
    id: `${clip.id}_audio`,
    revision: 1,
    hash,
    dependencies: [clip.id],
    src,
    trimFromMs: clip.trim.from,
    trimToMs: clip.trim.to,
    startMs: clip.display.from,
    fadeInMs: 0,
    fadeOutMs: 0,
    tracks: {
      volume: compilePropertyTrack(clip, "volume", input),
      playbackRate: compilePropertyTrack(clip, "playbackRate", input)
    }
  };
  cache.setNode(hash, node);
  return node;
}
function compileTransitionNode(transition, allClips) {
  const hashData = {
    id: transition.id,
    kind: transition.kind,
    outgoingClipId: transition.outgoingClipId,
    incomingClipId: transition.incomingClipId,
    durationMs: transition.durationMs,
    easing: transition.easing,
    params: transition.params
  };
  const hash = computeNodeHash(hashData);
  const cached = cache.getNode(hash);
  if (cached && cached.kind === "transition") {
    return cached;
  }
  const outgoingClip = allClips.find((c) => c.id === transition.outgoingClipId);
  const outgoingEnd = outgoingClip?.display.to ?? 0;
  const node = {
    kind: "transition",
    id: transition.id,
    revision: 1,
    hash,
    outgoingClipId: transition.outgoingClipId,
    incomingClipId: transition.incomingClipId,
    durationMs: transition.durationMs,
    timeRange: {
      start: outgoingEnd - transition.durationMs,
      end: outgoingEnd
    },
    easing: transition.easing,
    params: transition.params
  };
  cache.setNode(hash, node);
  return node;
}
function compileEffectNode(clip, effect, order) {
  const hashData = {
    clipId: clip.id,
    effectId: effect.id,
    kind: effect.kind,
    params: effect.params,
    order
  };
  const hash = computeNodeHash(hashData);
  const cached = cache.getNode(hash);
  if (cached && cached.kind === "effect") {
    return cached;
  }
  const node = {
    kind: "effect",
    id: effect.id,
    revision: 1,
    hash,
    parentClipId: clip.id,
    effectKind: effect.kind,
    order,
    params: sanitizeEffectParams(effect.params, effect.id),
    execution: "css"
  };
  cache.setNode(hash, node);
  return node;
}
function sanitizeEffectParams(params, effectId) {
  const out = {};
  for (const [key, value] of Object.entries(params)) {
    const sanitized = sanitizeParamValue(key, value, effectId);
    if (sanitized !== void 0) out[key] = sanitized;
  }
  return out;
}
function sanitizeParamValue(key, value, effectId) {
  if (typeof value === "number" || typeof value === "string" || typeof value === "boolean" || value === null) {
    return value;
  }
  if (Array.isArray(value)) {
    const mapped = [];
    for (const item of value) {
      const sanitized = sanitizeParamValue(key, item, effectId);
      if (sanitized !== void 0) mapped.push(sanitized);
    }
    return mapped;
  }
  if (typeof value === "object") {
    const proto = Object.getPrototypeOf(value);
    if (proto === Object.prototype || proto === null) {
      return sanitizeEffectParamsShallow(value, effectId);
    }
  }
  dbg(
    "validator",
    `compile-scene: dropping non-serializable effect param`,
    { effectId, key, valueType: typeof value }
  );
  return void 0;
}
function sanitizeEffectParamsShallow(source, effectId) {
  const out = {};
  for (const [key, value] of Object.entries(source)) {
    const sanitized = sanitizeParamValue(key, value, effectId);
    if (sanitized !== void 0) out[key] = sanitized;
  }
  return out;
}
function compilePropertyTrack(clip, property, input) {
  const defaultValue = getDefaultValue(clip, property);
  const keyframesData = input.getKeyframes(clip.id)?.[property];
  if (!keyframesData || keyframesData.keyframes.length === 0) {
    return { staticValue: defaultValue, keyframes: null };
  }
  return {
    staticValue: defaultValue,
    keyframes: keyframesData.keyframes.map((kf) => ({
      time: kf.time,
      value: typeof kf.value === "number" ? kf.value : Number(kf.value) || 0,
      interpolation: kf.interpolation
    }))
  };
}
function getDefaultValue(clip, property) {
  switch (property) {
    case "x":
      return clip.transform.x;
    case "y":
      return clip.transform.y;
    case "scaleX":
      return clip.transform.scaleX;
    case "scaleY":
      return clip.transform.scaleY;
    case "rotate":
      return clip.transform.rotate;
    case "opacity":
      return clip.transform.opacity;
    case "volume":
      return (clip.details.volume ?? 100) / 100;
    case "playbackRate":
      return clip.details.playbackRate ?? 1;
    default:
      return 0;
  }
}

// src/features/editor/utils/video-effects-utils.ts
init_video_effects();

// src/features/editor/audio/graph/types.ts
function identityChain() {
  return {
    nodes: [{ id: "bypass", type: "gain", params: { gain: 1 } }],
    edges: [],
    input: "bypass",
    output: "bypass"
  };
}

// src/features/editor/data/audio-effects.ts
function pv(params, key, fallback) {
  const v = params[key];
  return v !== void 0 && v !== null ? v : fallback;
}
function pvBool(params, key, fallback) {
  const v = params[key];
  if (v === void 0 || v === null) return fallback;
  if (typeof v === "boolean") return v;
  if (typeof v === "number") return v !== 0;
  if (typeof v === "string") return v !== "" && v !== "false" && v !== "0";
  return fallback;
}
function dbToGain(db) {
  return Math.pow(10, Math.max(-96, db) / 20);
}
function series(nodes) {
  return {
    nodes,
    edges: nodes.slice(1).map((n, i) => ({ from: nodes[i].id, to: n.id })),
    input: nodes[0].id,
    output: nodes[nodes.length - 1].id
  };
}
var AMPLIFY_GAIN = {
  id: "audio-amplify-gain",
  kind: "amplify-gain",
  name: "Amplify / Gain",
  category: "volume",
  description: "Boosts or attenuates clip level in dB before other processing. Linked mode applies one GainNode; unlinked routes per-channel gains through an explicit splitter/merger with channel-indexed edges.",
  implementation: "native-webaudio",
  status: "production",
  phase: 1,
  controls: [
    // Linked mode only — with link OFF this slider would be a dead control
    // (the unlinked topology routes per-channel gains instead). Phase 2.
    { key: "gainDb", label: "Linked Gain", type: "range", default: 0, min: -60, max: 24, step: 0.1, unit: "dB", animatable: true, requires: { channelLink: true } },
    { key: "channelLink", label: "Channel Link", type: "toggle", default: true },
    { key: "leftGainDb", label: "Left Gain", type: "range", default: 0, min: -60, max: 24, step: 0.1, unit: "dB", animatable: true, requires: { channelLink: false } },
    { key: "rightGainDb", label: "Right Gain", type: "range", default: 0, min: -60, max: 24, step: 0.1, unit: "dB", animatable: true, requires: { channelLink: false } }
  ],
  buildChain: (params) => {
    if (pvBool(params, "channelLink", true)) {
      return series([{ id: "gain", type: "gain", params: { gain: dbToGain(pv(params, "gainDb", 0)) } }]);
    }
    return {
      nodes: [
        { id: "up", type: "gain", params: {
          gain: 1,
          channelCount: 2,
          channelCountMode: "explicit",
          channelInterpretation: "speakers"
        } },
        { id: "split", type: "channel-splitter" },
        { id: "gl", type: "gain", params: { gain: dbToGain(pv(params, "leftGainDb", 0)) } },
        { id: "gr", type: "gain", params: { gain: dbToGain(pv(params, "rightGainDb", 0)) } },
        { id: "merge", type: "channel-merger" }
      ],
      edges: [
        { from: "up", to: "split" },
        { from: "split", to: "gl", fromChannel: 0 },
        { from: "split", to: "gr", fromChannel: 1 },
        { from: "gl", to: "merge", toChannel: 0 },
        { from: "gr", to: "merge", toChannel: 1 }
      ],
      input: "up",
      output: "merge"
    };
  },
  automationTargets: {
    // Linked mode only — unlinked uses the per-channel bindings below.
    gainDb: { node: "gain", param: "gain", domain: "db", transform: "db", requires: { channelLink: true } },
    // Unlinked-mode nodes exist only in the splitter/merger topology — the
    // scheduler skips bindings whose `requires` contract is unmet.
    leftGainDb: { node: "gl", param: "gain", domain: "db", transform: "db", requires: { channelLink: false } },
    rightGainDb: { node: "gr", param: "gain", domain: "db", transform: "db", requires: { channelLink: false } }
  }
};
var PEAK_NORMALIZE = {
  id: "audio-normalize",
  kind: "normalize",
  name: "Normalize (Peak)",
  category: "volume",
  description: "One-shot measurement + fixed makeup gain. The runtime measures the decoded buffer with measurePeak(), stores __measuredPeakDb, and computeNormalizeGain() derives the static gain honoring BOTH boost and cut limits and the channel-link policy.",
  implementation: "native-webaudio",
  status: "production",
  phase: 1,
  controls: [
    { key: "targetPeakDb", label: "Target Peak", type: "range", default: -1, min: -24, max: 0, step: 0.1, unit: "dBFS" },
    { key: "maxBoostDb", label: "Max Boost", type: "range", default: 24, min: 0, max: 36, step: 0.5, unit: "dB", advanced: true },
    { key: "maxCutDb", label: "Max Cut", type: "range", default: 36, min: 6, max: 60, step: 1, unit: "dB", advanced: true },
    { key: "normalizeChannelsTogether", label: "Normalize Channels Together", type: "toggle", default: true, advanced: true }
  ],
  buildChain: (params) => {
    const target = pv(params, "targetPeakDb", -1);
    const maxBoost = pv(params, "maxBoostDb", 24);
    const maxCut = pv(params, "maxCutDb", 36);
    const measured = pv(params, "__measuredPeakDb", -6);
    const linked = pv(params, "normalizeChannelsTogether", true);
    if (linked) {
      const raw = target - measured;
      const gainDb = Math.max(-maxCut, Math.min(maxBoost, raw));
      return series([{ id: "gain", type: "gain", params: { gain: dbToGain(gainDb) } }]);
    }
    const mL = pv(params, "__measuredPeakL", measured);
    const mR = pv(params, "__measuredPeakR", measured);
    const gL = Math.max(-maxCut, Math.min(maxBoost, target - mL));
    const gR = Math.max(-maxCut, Math.min(maxBoost, target - mR));
    return {
      nodes: [
        { id: "split", type: "channel-splitter" },
        { id: "gl", type: "gain", params: { gain: dbToGain(gL) } },
        { id: "gr", type: "gain", params: { gain: dbToGain(gR) } },
        { id: "merge", type: "channel-merger" }
      ],
      edges: [
        { from: "split", to: "gl", fromChannel: 0 },
        { from: "split", to: "gr", fromChannel: 1 },
        { from: "gl", to: "merge", toChannel: 0 },
        { from: "gr", to: "merge", toChannel: 1 }
      ],
      input: "split",
      output: "merge"
    };
  }
};
var LOUDNESS_NORMALIZE = {
  id: "audio-loudness-normalize",
  kind: "loudness-normalize",
  name: "Loudness Normalize (LUFS)",
  category: "volume",
  description: "BS.1770 / EBU R128 loudness normalization. Host-side two-pass: (1) measure integrated-LUFS of the source via K-weighting + channel weighting + absolute/relative gating, (2) apply target gain, (3) measure true-peak and re-apply makeup if ceiling is exceeded (up to 3 iterations). When the limiter engages, the final integrated-LUFS may land SHORT of target \u2014 this is the standard tradeoff in broadcast loudness processing. The chain system supplies __measuredLufs to buildChain from the host's measurement; if missing, defaults to -18 LUFS and the effect behaves as a static gain (legacy preview behavior).",
  implementation: "wasm",
  status: "production",
  phase: 7,
  controls: [
    { key: "targetLufs", label: "Target Loudness", type: "range", default: -14, min: -36, max: -8, step: 0.5, unit: "LUFS" },
    { key: "truePeakCeiling", label: "True Peak Ceiling", type: "range", default: -1, min: -9, max: 0, step: 0.1, unit: "dBTP" }
  ],
  buildChain: (params) => {
    const measured = pv(params, "__measuredLufs", -18);
    const diff = pv(params, "targetLufs", -14) - measured;
    return series([
      { id: "gain", type: "gain", params: { gain: dbToGain(diff) } },
      // Safety stage: only ever attenuates peaks above ceiling.
      { id: "limiter", type: "worklet", params: {
        processor: "limiter-processor",
        thresholdDb: pv(params, "truePeakCeiling", -1),
        ceilingDb: pv(params, "truePeakCeiling", -1),
        lookaheadMs: 2.5,
        releaseMs: 50
      } }
    ]);
  },
  tailSeconds: () => 0.15
};
var BASS_TREBLE = {
  id: "audio-bass-treble",
  kind: "bass-treble",
  name: "Bass & Treble",
  category: "eq",
  description: "Two-shelf tone control (lowshelf + highshelf BiquadFilters). NOTE: native shelf filters do not implement Q \u2014 there is deliberately no slope control here; a slope parameter requires a custom filter and is intentionally absent rather than fake.",
  implementation: "native-webaudio",
  status: "production",
  phase: 2,
  controls: [
    { key: "bassGain", label: "Bass", type: "range", default: 0, min: -12, max: 12, step: 0.1, unit: "dB", animatable: true },
    { key: "bassFreq", label: "Bass Freq", type: "range", default: 120, min: 40, max: 400, step: 1, unit: "Hz", animatable: true },
    { key: "trebleGain", label: "Treble", type: "range", default: 0, min: -12, max: 12, step: 0.1, unit: "dB", animatable: true },
    { key: "trebleFreq", label: "Treble Freq", type: "range", default: 8e3, min: 2e3, max: 16e3, step: 50, unit: "Hz", animatable: true }
  ],
  buildChain: (params) => series([
    { id: "lowshelf", type: "biquad", params: { type: "lowshelf", frequency: pv(params, "bassFreq", 120), gain: pv(params, "bassGain", 0) } },
    { id: "highshelf", type: "biquad", params: { type: "highshelf", frequency: pv(params, "trebleFreq", 8e3), gain: pv(params, "trebleGain", 0) } }
  ]),
  automationTargets: {
    bassGain: { node: "lowshelf", param: "gain", domain: "db", transform: "none" },
    bassFreq: { node: "lowshelf", param: "frequency", domain: "freq", transform: "none" },
    trebleGain: { node: "highshelf", param: "gain", domain: "db", transform: "none" },
    trebleFreq: { node: "highshelf", param: "frequency", domain: "freq", transform: "none" }
  }
};
function bandControls(spec) {
  const n = spec.label.replace(/\D/g, "") || "?";
  const on = { [`${spec.prefix}Enable`]: true };
  const list = [
    { key: `${spec.prefix}Enable`, label: `${spec.label} On`, type: "toggle", default: false },
    {
      key: `${spec.prefix}Type`,
      label: `${spec.label} Type`,
      type: "select",
      default: spec.defaultType,
      requires: on,
      options: spec.types.map((t) => ({ label: t.label, value: t.value })),
      advanced: true
    },
    { key: `${spec.prefix}Freq`, label: `${spec.label} Freq`, type: "range", default: spec.defaultFreq, min: 20, max: 2e4, step: 1, unit: "Hz", animatable: true, requires: on }
  ];
  const hasGain = spec.types.some((t) => ["lowshelf", "highshelf", "peaking"].includes(t.value));
  const qTypes = ["peaking", "notch", "bandpass", "highpass", "lowpass"];
  const hasQ = spec.types.some((t) => qTypes.includes(t.value));
  if (hasGain) {
    list.push({ key: `${spec.prefix}Gain`, label: `${spec.label} Gain`, type: "range", default: 0, min: -18, max: 18, step: 0.1, unit: "dB", animatable: true, requires: { ...on, ...spec.gainRequires ?? {} } });
  }
  if (hasQ) {
    list.push({ key: `${spec.prefix}Q`, label: `${spec.label} Resonance (Q)`, type: "range", default: 1, min: 0.1, max: 12, step: 0.01, animatable: true, requires: on, advanced: true });
  }
  void n;
  return list;
}
function bandNode(prefix, params) {
  const type = pv(params, `${prefix}Type`, "peaking");
  const node = {
    id: `bi-${prefix}`,
    type: "biquad",
    params: { type, frequency: pv(params, `${prefix}Freq`, 1e3) }
  };
  if (["lowshelf", "highshelf", "peaking"].includes(type)) {
    node.params.gain = pv(params, `${prefix}Gain`, 0);
  }
  if (["peaking", "notch", "bandpass", "highpass", "lowpass"].includes(type)) {
    node.params.Q = pv(params, `${prefix}Q`, 1);
  }
  return node;
}
var PARAMETRIC_EQ = {
  id: "audio-parametric-eq",
  kind: "parametric-eq",
  name: "Parametric EQ",
  category: "eq",
  description: "Seven-band parametric equalizer with a dedicated HPF. Declared default topology: High Pass 80 Hz ON \u2192 Low Shelf 120 Hz ON \u2192 four peaking bands OFF \u2192 High Shelf OFF. Disabled bands drop out of the chain entirely. Band curves render live in the controls panel via getFrequencyResponse().",
  implementation: "native-webaudio",
  status: "production",
  phase: 2,
  controls: [
    { key: "hpfEnable", label: "High Pass On", type: "toggle", default: true },
    { key: "hpfFreq", label: "High Pass Freq", type: "range", default: 80, min: 20, max: 2e4, step: 1, unit: "Hz", animatable: true },
    { key: "hpfQ", label: "High Pass Resonance", type: "range", default: 0.7, min: 0.1, max: 12, step: 0.01, animatable: true, advanced: true },
    ...bandControls({
      prefix: "lowShelf",
      label: "Low Shelf",
      types: [{ label: "Low Shelf", value: "lowshelf" }, { label: "Peaking", value: "peaking" }],
      defaultType: "lowshelf",
      defaultFreq: 120,
      qApplies: false
    }),
    ...bandControls({
      prefix: "band1",
      label: "Band 1",
      types: [{ label: "Peaking", value: "peaking" }, { label: "Notch", value: "notch" }, { label: "Band Pass", value: "bandpass" }],
      defaultType: "peaking",
      defaultFreq: 500,
      qApplies: true
    }),
    ...bandControls({
      prefix: "band2",
      label: "Band 2",
      types: [{ label: "Peaking", value: "peaking" }, { label: "Notch", value: "notch" }],
      defaultType: "peaking",
      defaultFreq: 1500,
      qApplies: true
    }),
    ...bandControls({
      prefix: "band3",
      label: "Band 3",
      types: [{ label: "Peaking", value: "peaking" }, { label: "Notch", value: "notch" }],
      defaultType: "peaking",
      defaultFreq: 4e3,
      qApplies: true
    }),
    ...bandControls({
      prefix: "band4",
      label: "Band 4",
      types: [{ label: "Peaking", value: "peaking" }, { label: "Band Pass", value: "bandpass" }],
      defaultType: "peaking",
      defaultFreq: 9e3,
      qApplies: true
    }),
    ...bandControls({
      prefix: "highShelf",
      label: "High Shelf",
      types: [{ label: "High Shelf", value: "highshelf" }, { label: "Low Pass", value: "lowpass" }],
      defaultType: "highshelf",
      defaultFreq: 12e3,
      qApplies: false,
      gainRequires: { highShelfType: "highshelf" }
    })
  ],
  buildChain: (params) => {
    const nodes = [];
    if (pv(params, "hpfEnable", true)) {
      nodes.push({ id: "bi-hpf", type: "biquad", params: {
        type: "highpass",
        frequency: pv(params, "hpfFreq", 80),
        Q: pv(params, "hpfQ", 0.7)
      } });
    }
    for (const prefix of ["lowShelf", "band1", "band2", "band3", "band4", "highShelf"]) {
      if (pv(params, `${prefix}Enable`, false)) nodes.push(bandNode(prefix, params));
    }
    return series(nodes.length ? nodes : [{ id: "bypass", type: "gain", params: { gain: 1 } }]);
  },
  // Automation bindings are generated per band so the registry can never
  // drift from the generated control set (audit rule: no lying sliders).
  // Bands are topology-conditional — each binding carries the `requires`
  // contract of its band-enable toggle (skipped when the band is off).
  automationTargets: (() => {
    const t = {
      hpfFreq: { node: "bi-hpf", param: "frequency", domain: "freq", transform: "none", requires: { hpfEnable: true } },
      hpfQ: { node: "bi-hpf", param: "Q", domain: "linear", transform: "none", requires: { hpfEnable: true } }
    };
    for (const prefix of ["lowShelf", "band1", "band2", "band3", "band4", "highShelf"]) {
      const on = { [`${prefix}Enable`]: true };
      t[`${prefix}Freq`] = { node: `bi-${prefix}`, param: "frequency", domain: "freq", transform: "none", requires: on };
      t[`${prefix}Gain`] = { node: `bi-${prefix}`, param: "gain", domain: "db", transform: "none", requires: on };
      t[`${prefix}Q`] = { node: `bi-${prefix}`, param: "Q", domain: "linear", transform: "none", requires: on };
    }
    return t;
  })()
};
var COMPRESSOR = {
  id: "audio-compressor",
  kind: "compressor",
  name: "Compressor",
  category: "dynamics",
  description: "DynamicsCompressorNode with input trim, makeup gain and explicit parallel dry/wet topology (both branches declared in the graph \u2014 no implicit taps). Transfer curve renders live in the panel.",
  implementation: "native-webaudio",
  status: "production",
  phase: 3,
  controls: [
    { key: "thresholdDb", label: "Threshold", type: "range", default: -18, min: -60, max: 0, step: 0.1, unit: "dB", animatable: true },
    { key: "ratio", label: "Ratio", type: "range", default: 4, min: 1, max: 20, step: 0.1, unit: ":1", animatable: true },
    { key: "attackMs", label: "Attack", type: "range", default: 10, min: 0, max: 500, step: 0.1, unit: "ms", animatable: true },
    { key: "releaseMs", label: "Release", type: "range", default: 100, min: 10, max: 2e3, step: 1, unit: "ms", animatable: true },
    { key: "kneeDb", label: "Knee", type: "range", default: 6, min: 0, max: 40, step: 0.1, unit: "dB", advanced: true },
    { key: "makeupGainDb", label: "Makeup Gain", type: "range", default: 0, min: -12, max: 24, step: 0.1, unit: "dB", animatable: true, advanced: true },
    { key: "inputGainDb", label: "Input Gain", type: "range", default: 0, min: -12, max: 12, step: 0.1, unit: "dB", animatable: true, advanced: true },
    { key: "mix", label: "Dry/Wet Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true, advanced: true }
  ],
  buildChain: (params) => ({
    nodes: [
      { id: "inTrim", type: "gain", params: { gain: dbToGain(pv(params, "inputGainDb", 0)) } },
      { id: "comp", type: "dynamics-compressor", params: {
        threshold: pv(params, "thresholdDb", -18),
        knee: pv(params, "kneeDb", 6),
        ratio: pv(params, "ratio", 4),
        attack: pv(params, "attackMs", 10) / 1e3,
        release: pv(params, "releaseMs", 100) / 1e3
      } },
      { id: "makeup", type: "gain", params: { gain: dbToGain(pv(params, "makeupGainDb", 0)) } },
      { id: "wet", type: "gain", params: { gain: pv(params, "mix", 100) / 100 } },
      { id: "dryTap", type: "gain", params: { gain: 1 - pv(params, "mix", 100) / 100 } },
      { id: "sum", type: "gain", params: { gain: 1 } }
    ],
    edges: [
      { from: "inTrim", to: "comp" },
      { from: "comp", to: "makeup" },
      { from: "inTrim", to: "dryTap" },
      { from: "makeup", to: "wet" },
      { from: "wet", to: "sum" },
      { from: "dryTap", to: "sum" }
    ],
    input: "inTrim",
    output: "sum"
  }),
  automationTargets: {
    thresholdDb: { node: "comp", param: "threshold", domain: "db", transform: "none" },
    ratio: { node: "comp", param: "ratio", domain: "linear", transform: "none" },
    attackMs: { node: "comp", param: "attack", domain: "time", transform: "msSec" },
    releaseMs: { node: "comp", param: "release", domain: "time", transform: "msSec" },
    makeupGainDb: { node: "makeup", param: "gain", domain: "db", transform: "db" },
    inputGainDb: { node: "inTrim", param: "gain", domain: "db", transform: "db" },
    // Parallel dry/wet pair — both branches are declared, both are bound.
    mix: [
      { node: "wet", param: "gain", domain: "linear", transform: "pct" },
      { node: "dryTap", param: "gain", domain: "linear", transform: "invPct" }
    ]
  }
};
var LIMITER = {
  id: "audio-limiter",
  kind: "limiter",
  name: "Limiter",
  category: "dynamics",
  description: "True brickwall lookahead limiter running as an AudioWorkletProcessor: input feeds a delay line; the peak detector watches the LOOKAHEAD copy so gain reduction begins BEFORE transients arrive; release smooths recovery; a final hard safety clip guarantees output \u2264 ceiling. Latency equals the lookahead window and is reported for A/V sync compensation.",
  implementation: "worklet",
  status: "production",
  phase: 3,
  controls: [
    { key: "ceilingDb", label: "Ceiling", type: "range", default: -1, min: -12, max: 0, step: 0.1, unit: "dBFS", animatable: true },
    { key: "thresholdDb", label: "Threshold", type: "range", default: -1.5, min: -24, max: 0, step: 0.1, unit: "dB", animatable: true },
    { key: "releaseMs", label: "Release", type: "range", default: 100, min: 10, max: 1e3, step: 1, unit: "ms", animatable: true },
    { key: "lookaheadMs", label: "Lookahead", type: "range", default: 5, min: 0.5, max: 20, step: 0.5, unit: "ms" },
    { key: "outputGainDb", label: "Output Gain", type: "range", default: 0, min: -12, max: 6, step: 0.1, unit: "dB", animatable: true, advanced: true }
  ],
  buildChain: (params) => {
    const ceiling = pv(params, "ceilingDb", -1);
    const threshold = Math.min(pv(params, "thresholdDb", -1.5), ceiling);
    return series([
      { id: "inGain", type: "gain", params: { gain: dbToGain(pv(params, "outputGainDb", 0)) } },
      { id: "limiter", type: "worklet", params: {
        processor: "limiter-processor",
        thresholdDb: threshold,
        ceilingDb: ceiling,
        lookaheadMs: pv(params, "lookaheadMs", 5),
        releaseMs: pv(params, "releaseMs", 100)
      } }
    ]);
  },
  latencySamples: (params, sampleRate) => Math.ceil(pv(params, "lookaheadMs", 5) / 1e3 * sampleRate),
  tailSeconds: (params) => pv(params, "releaseMs", 100) / 1e3,
  // Worklet k-rate AudioParams (declared by LookaheadLimiterProcessor).
  automationTargets: {
    ceilingDb: { node: "limiter", param: "ceilingDb", domain: "db", transform: "none" },
    thresholdDb: { node: "limiter", param: "thresholdDb", domain: "db", transform: "none" },
    releaseMs: { node: "limiter", param: "releaseMs", domain: "time", transform: "none" },
    // Output gain is the inGain node BEFORE the brickwall (order matters —
    // it must never push peaks past the ceiling after limiting).
    outputGainDb: { node: "inGain", param: "gain", domain: "db", transform: "db" }
  }
};
var NOISE_GATE = {
  id: "audio-noise-gate",
  kind: "noise-gate",
  name: "Noise Gate",
  category: "dynamics",
  description: "Hysteretic envelope gate as a real AudioWorkletProcessor: opens at Threshold, closes at Threshold \u2212 Hysteresis, holds open through Hold, closes toward Range (not \u2212\u221E) with Attack/Release smoothing for click-free operation.",
  implementation: "worklet",
  status: "production",
  phase: 3,
  controls: [
    { key: "thresholdDb", label: "Threshold", type: "range", default: -45, min: -80, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "attackMs", label: "Attack", type: "range", default: 5, min: 0.1, max: 100, step: 0.1, unit: "ms", animatable: true },
    { key: "holdMs", label: "Hold", type: "range", default: 50, min: 0, max: 500, step: 1, unit: "ms" },
    { key: "releaseMs", label: "Release", type: "range", default: 150, min: 5, max: 2e3, step: 1, unit: "ms", animatable: true },
    { key: "rangeDb", label: "Range", type: "range", default: -60, min: -80, max: 0, step: 1, unit: "dB", animatable: true },
    { key: "hysteresisDb", label: "Hysteresis", type: "range", default: 3, min: 0, max: 12, step: 0.5, unit: "dB", advanced: true }
  ],
  buildChain: (params) => series([
    { id: "gate", type: "worklet", params: {
      processor: "gate-processor",
      thresholdDb: pv(params, "thresholdDb", -45),
      attackMs: pv(params, "attackMs", 5),
      holdMs: pv(params, "holdMs", 50),
      releaseMs: pv(params, "releaseMs", 150),
      rangeDb: pv(params, "rangeDb", -60),
      hysteresisDb: pv(params, "hysteresisDb", 3)
    } }
  ]),
  automationTargets: {
    thresholdDb: { node: "gate", param: "thresholdDb", domain: "db", transform: "none" },
    attackMs: { node: "gate", param: "attackMs", domain: "time", transform: "none" },
    releaseMs: { node: "gate", param: "releaseMs", domain: "time", transform: "none" },
    rangeDb: { node: "gate", param: "rangeDb", domain: "db", transform: "none" }
  }
};
var EXPANDER = {
  id: "audio-expander",
  kind: "expander",
  name: "Expander",
  category: "dynamics",
  description: "Downward expander as a real AudioWorkletProcessor with soft knee: levels below Threshold are attenuated by the expansion Ratio, floored by Range. Ratio select maps '1:N' \u2192 numeric N inside the processor message layer.",
  implementation: "worklet",
  status: "production",
  phase: 3,
  controls: [
    { key: "thresholdDb", label: "Threshold", type: "range", default: -40, min: -80, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "ratio", label: "Ratio", type: "select", default: "1:2", options: [
      { label: "1:1.5 (gentle)", value: "1:1.5" },
      { label: "1:2", value: "1:2" },
      { label: "1:3", value: "1:3" },
      { label: "1:4 (heavy)", value: "1:4" }
    ] },
    { key: "attackMs", label: "Attack", type: "range", default: 5, min: 0.1, max: 100, step: 0.1, unit: "ms", animatable: true },
    { key: "releaseMs", label: "Release", type: "range", default: 100, min: 5, max: 1e3, step: 1, unit: "ms", animatable: true },
    { key: "rangeDb", label: "Range", type: "range", default: -24, min: -60, max: 0, step: 1, unit: "dB" },
    { key: "kneeDb", label: "Knee", type: "range", default: 6, min: 0, max: 24, step: 0.5, unit: "dB", advanced: true }
  ],
  buildChain: (params) => {
    const ratioStr = String(pv(params, "ratio", "1:2"));
    const ratio = Number(ratioStr.split(":")[1]) || 2;
    return series([
      { id: "exp", type: "worklet", params: {
        processor: "expander-processor",
        thresholdDb: pv(params, "thresholdDb", -40),
        ratio,
        attackMs: pv(params, "attackMs", 5),
        releaseMs: pv(params, "releaseMs", 100),
        rangeDb: pv(params, "rangeDb", -24),
        kneeDb: pv(params, "kneeDb", 6)
      } }
    ]);
  },
  automationTargets: {
    thresholdDb: { node: "exp", param: "thresholdDb", domain: "db", transform: "none" },
    attackMs: { node: "exp", param: "attackMs", domain: "time", transform: "none" },
    releaseMs: { node: "exp", param: "releaseMs", domain: "time", transform: "none" }
  }
};
var DE_ESSER = {
  id: "audio-de-esser",
  kind: "de-esser",
  name: "De-esser",
  category: "dynamics",
  description: "Split-band de-esser as a real AudioWorkletProcessor: a 2nd-order high-pass detector (RBJ biquad at Frequency) watches the sibilance band; exceeding Threshold ducks FULL-BAND gain up to Max Reduction with Attack/Release smoothing. Program path stays phase-coherent (single gain element).",
  implementation: "worklet",
  status: "production",
  phase: 4,
  controls: [
    { key: "freqHz", label: "Frequency", type: "range", default: 6500, min: 3e3, max: 1e4, step: 10, unit: "Hz", animatable: true },
    { key: "bandwidthOct", label: "Bandwidth", type: "range", default: 1, min: 0.25, max: 3, step: 0.05, unit: "oct" },
    { key: "thresholdDb", label: "Threshold", type: "range", default: -30, min: -60, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "reductionDb", label: "Max Reduction", type: "range", default: -8, min: -24, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "attackMs", label: "Attack", type: "range", default: 1, min: 0.1, max: 20, step: 0.1, unit: "ms" },
    { key: "releaseMs", label: "Release", type: "range", default: 60, min: 10, max: 500, step: 1, unit: "ms" }
  ],
  buildChain: (params) => series([
    { id: "ds", type: "worklet", params: {
      processor: "deesser-processor",
      freqHz: pv(params, "freqHz", 6500),
      bandwidthOct: pv(params, "bandwidthOct", 1),
      thresholdDb: pv(params, "thresholdDb", -30),
      reductionDb: pv(params, "reductionDb", -8),
      attackMs: pv(params, "attackMs", 1),
      releaseMs: pv(params, "releaseMs", 60)
    } }
  ]),
  automationTargets: {
    freqHz: { node: "ds", param: "freqHz", domain: "freq", transform: "none" },
    thresholdDb: { node: "ds", param: "thresholdDb", domain: "db", transform: "none" },
    reductionDb: { node: "ds", param: "reductionDb", domain: "db", transform: "none" }
  }
};
var DE_HUM = {
  id: "audio-de-hum",
  kind: "de-hum",
  name: "De-hum",
  category: "cleanup",
  description: "Removes mains hum (50/60 Hz) and harmonics. Contract topology (AUDIO_DSP_CONTRACT \xA710): the hum estimate h = x \u2212 notched is blended back with gain 10^(\u2212reduction/20), i.e. y = notched + 10^(\u2212reductionDb/20)\xB7h. Reduction 0 dB is a bit-identical bypass; the reduction control is genuinely automatable (exponential ramps on humGain are exactly linear-in-dB).",
  implementation: "native-webaudio",
  status: "production",
  phase: 4,
  controls: [
    { key: "baseFreq", label: "Base Frequency", type: "select", default: "60", options: [
      { label: "50 Hz (EU/Asia)", value: "50" },
      { label: "60 Hz (US)", value: "60" }
    ] },
    { key: "harmonics", label: "Harmonics", type: "range", default: 4, min: 1, max: 8, step: 1 },
    { key: "reductionDb", label: "Reduction", type: "range", default: 12, min: 0, max: 24, step: 0.5, unit: "dB", animatable: true },
    { key: "notchQ", label: "Sharpness (Q)", type: "range", default: 18, min: 1, max: 30, step: 0.5, advanced: true }
  ],
  automationTargets: {
    // humGain.gain = 10^(−reductionDb/20): exponential ramps == linear-in-dB.
    reductionDb: { node: "humGain", param: "gain", domain: "db", transform: "negDb" }
  },
  buildChain: (params) => {
    const base = Number(pv(params, "baseFreq", "60"));
    const harmonics = Math.round(pv(params, "harmonics", 4));
    const q = pv(params, "notchQ", 18);
    const reductionDb = pv(params, "reductionDb", 12);
    const nodes = [
      { id: "in", type: "gain", params: { gain: 1 } }
    ];
    let lastNotch = "in";
    let notchCount = 0;
    for (let h = 1; h <= harmonics; h++) {
      const f = base * h;
      if (f > 18e3) break;
      const id = `notch${h}`;
      nodes.push({ id, type: "biquad", params: { type: "notch", frequency: f, Q: q } });
      lastNotch = id;
      notchCount++;
    }
    if (notchCount === 0) {
      return series([{ id: "bypass", type: "gain", params: { gain: 1 } }]);
    }
    nodes.push(
      { id: "hNeg", type: "gain", params: { gain: -1 } },
      { id: "hSum", type: "gain", params: { gain: 1 } },
      { id: "humGain", type: "gain", params: { gain: Math.pow(10, -reductionDb / 20) } },
      { id: "out", type: "gain", params: { gain: 1 } }
    );
    const edges = [
      { from: "in", to: lastNotch },
      { from: "in", to: "hSum" },
      { from: lastNotch, to: "hNeg" },
      { from: "hNeg", to: "hSum" },
      { from: "hSum", to: "humGain" },
      { from: lastNotch, to: "out" },
      { from: "humGain", to: "out" }
    ];
    return { nodes, edges, input: "in", output: "out" };
  }
};
var SPECTRAL_NOISE_REDUCTION = {
  id: "audio-noise-reduction",
  kind: "noise-reduction",
  name: "Noise Reduction (Spectral)",
  category: "cleanup",
  description: "Real STFT spectral subtraction (AudioWorklet). A per-bin running spectral-noise floor is tracked and subtracted from each frame's magnitude spectrum; the attenuation depth is set by Reduction, with Sensitivity controlling how fast the floor tracks. Frequency/Temporal smoothing shape the gain envelope across bins and time.",
  implementation: "worklet",
  status: "production",
  phase: 4,
  controls: [
    { key: "amountDb", label: "Reduction", type: "range", default: -12, min: -36, max: 0, step: 1, unit: "dB", animatable: true },
    { key: "sensitivity", label: "Sensitivity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "freqSmoothing", label: "Frequency Smoothing", type: "range", default: 30, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "temporalSmoothing", label: "Temporal Smoothing", type: "range", default: 40, min: 0, max: 100, step: 1, unit: "%", animatable: true }
  ],
  buildChain: (params) => series([
    { id: "nr", type: "worklet", params: {
      processor: "spectral-nr-processor",
      amountDb: pv(params, "amountDb", -12),
      sensitivity: pv(params, "sensitivity", 50),
      freqSmoothing: pv(params, "freqSmoothing", 30),
      temporalSmoothing: pv(params, "temporalSmoothing", 40)
    } }
  ]),
  automationTargets: {
    amountDb: { node: "nr", param: "amountDb", domain: "db", transform: "none" },
    sensitivity: { node: "nr", param: "sensitivity", domain: "linear", transform: "none" },
    freqSmoothing: { node: "nr", param: "freqSmoothing", domain: "linear", transform: "none" },
    temporalSmoothing: { node: "nr", param: "temporalSmoothing", domain: "linear", transform: "none" }
  },
  latencySamples: (_p, sr) => 512
  // N(1024)-HOP(512) @ 48k ≈ 10.7 ms (hop-gated STFT)
};
var SPEECH_FOCUS = {
  id: "audio-speech-focus",
  kind: "speech-focus",
  name: "Speech Focus \u2014 Voice EQ",
  category: "cleanup",
  description: "Voice EQ / speech enhancement. Not source separation \u2014 does not isolate voice from arbitrary background. Improves dialog clarity through a multi-stage native biquad chain: (1) HPF removes sub-bass rumble scaled by Amount, (2) low-mid dip reduces muddiness scaled by Amount, (3) presence boost at 3 kHz enhances intelligibility scaled by Clarity, (4) controlled compressor (DynamicsCompressorNode) stabilizes the level scaled by Amount, (5) gentle high-frequency roll-off shaped by Background Suppression. Every control is mapped to a measurable DSP change.",
  implementation: "native-webaudio",
  status: "production",
  phase: 4,
  controls: [
    { key: "amount", label: "Amount", type: "range", default: 70, min: 0, max: 100, step: 1, unit: "%" },
    { key: "clarity", label: "Voice Clarity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" },
    { key: "backgroundSuppression", label: "Background Suppression", type: "range", default: 60, min: 0, max: 100, step: 1, unit: "%" }
  ],
  buildChain: (params) => {
    const amount = pv(params, "amount", 70) / 100;
    const clarity = pv(params, "clarity", 50) / 100;
    const bg = pv(params, "backgroundSuppression", 60) / 100;
    const hpfFreq = 60 + amount * 80;
    const lowmidGainDb = -amount * 5;
    const presenceGainDb = clarity * 6;
    const lpfFreq = Math.max(3e3, 18e3 - bg * 1e4);
    const compThresholdDb = -30 - amount * 20;
    const compRatio = 1 + amount * 5;
    const compMakeupDb = amount * 4;
    return series([
      { id: "hpf", type: "biquad", params: { type: "highpass", frequency: hpfFreq, Q: 0.7 } },
      { id: "lowmid", type: "biquad", params: { type: "peaking", frequency: 250, gain: lowmidGainDb, Q: 0.8 } },
      { id: "presence", type: "biquad", params: { type: "peaking", frequency: 3e3, gain: presenceGainDb, Q: 0.9 } },
      { id: "compressor", type: "dynamics-compressor", params: {
        threshold: compThresholdDb,
        knee: 6,
        ratio: compRatio,
        attack: 5e-3,
        release: 0.1
      } },
      { id: "makeup", type: "gain", params: { gain: dbToGain(compMakeupDb) } },
      { id: "lpf", type: "biquad", params: { type: "lowpass", frequency: lpfFreq, Q: 0.707 } }
    ]);
  }
};
var STEREO_TOOLS = {
  id: "audio-stereo-tools",
  kind: "stereo-tools",
  name: "Stereo Tools",
  category: "spatial",
  description: "Pan/balance, true M/S stereo width, swap, mono fold-down and per-channel phase invert \u2014 ALL expressed as native splitter/gain/merger graphs with explicit channel-index edges (mid = (L+R)/2 via inline edge gains; side scaled by Width; L\u2032=M+S\u2032, R\u2032=M\u2212S\u2032 recombined into merger channels). Conditional topology: mono fold omits the side path entirely; swap crosses the merger routing. No custom node types required.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "pan", label: "Pan", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "widthPct", label: "Stereo Width", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true },
    { key: "swapChannels", label: "Swap L/R", type: "toggle", default: false },
    { key: "monoFold", label: "Mono", type: "toggle", default: false },
    { key: "invertPhaseL", label: "Invert Left Phase", type: "toggle", default: false },
    { key: "invertPhaseR", label: "Invert Right Phase", type: "toggle", default: false }
  ],
  buildChain: (params) => {
    const mono = pv(params, "monoFold", false);
    const swap = pv(params, "swapChannels", false);
    const width = pv(params, "widthPct", 100) / 100;
    const nodes = [
      { id: "split", type: "channel-splitter" },
      { id: "invL", type: "gain", params: { gain: pv(params, "invertPhaseL", false) ? -1 : 1 } },
      { id: "invR", type: "gain", params: { gain: pv(params, "invertPhaseR", false) ? -1 : 1 } },
      { id: "m1", type: "gain", params: { gain: 0.5 } },
      // L × ½
      { id: "m2", type: "gain", params: { gain: 0.5 } },
      // R × ½
      { id: "mid", type: "gain", params: { gain: 1 } }
      // sums m1+m2 → Mid
    ];
    const edges = [
      { from: "split", to: "invL", fromChannel: 0 },
      { from: "split", to: "invR", fromChannel: 1 },
      { from: "invL", to: "m1" },
      { from: "invR", to: "m2" },
      { from: "m1", to: "mid" },
      { from: "m2", to: "mid" }
    ];
    let lSources = [];
    let rSources = [];
    if (mono) {
      lSources = [{ id: "mid" }];
      rSources = [{ id: "mid" }];
    } else {
      nodes.push(
        { id: "s1", type: "gain", params: { gain: 0.5 } },
        // L × ½
        { id: "s2", type: "gain", params: { gain: -0.5 } },
        // R × −½
        { id: "side", type: "gain", params: { gain: 1 } },
        // sums s1+s2 → Side
        { id: "sideW", type: "gain", params: { gain: width } },
        { id: "sideNeg", type: "gain", params: { gain: -1 } }
      );
      edges.push(
        { from: "invL", to: "s1" },
        { from: "invR", to: "s2" },
        { from: "s1", to: "side" },
        { from: "s2", to: "side" },
        { from: "side", to: "sideW" },
        { from: "sideW", to: "sideNeg" }
      );
      lSources = [{ id: "mid" }, { id: "sideW" }];
      rSources = [{ id: "mid" }, { id: "sideNeg" }];
    }
    nodes.push({ id: "panner", type: "stereo-panner", params: { pan: pv(params, "pan", 0) / 100 } });
    const mergeTargets = swap ? [rSources, lSources] : [lSources, rSources];
    nodes.push({ id: "outMerge", type: "channel-merger" });
    for (const s of mergeTargets[0]) edges.push({ from: s.id, to: "outMerge", toChannel: 0 });
    for (const s of mergeTargets[1]) edges.push({ from: s.id, to: "outMerge", toChannel: 1 });
    edges.push({ from: "outMerge", to: "panner" });
    return { nodes, edges, input: "split", output: "panner" };
  },
  automationTargets: {
    pan: { node: "panner", param: "pan", domain: "linear", transform: "pct" },
    // Gain-compensated M/S (contract §3.7): width scales the side path only.
    widthPct: { node: "sideW", param: "gain", domain: "linear", transform: "pct" }
  }
};
var REVERB = {
  id: "audio-reverb",
  kind: "reverb",
  name: "Reverb",
  category: "creative",
  description: "Convolution reverb: deterministic synthesized IR (room size preset, decay, damping \u2014 seeded PRNG so preview and export produce IDENTICAL tails) into ConvolverNode, mixed against an EXPLICITLY DECLARED dry branch. Tail seconds reported so exports pad render length past clip end. AUTOMATION NOTE (contract lock): roomSize/decay/damping define the impulse response and are STATIC (IR topology); wet/dry/pre-delay automate identically in preview and export.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "roomSize", label: "Room Size", type: "select", default: "room", options: [
      { label: "Small Room", value: "room" },
      { label: "Studio", value: "studio" },
      { label: "Chamber", value: "chamber" },
      { label: "Hall", value: "hall" },
      { label: "Cathedral", value: "cathedral" },
      { label: "Plate", value: "plate" }
    ] },
    { key: "decaySec", label: "Decay", type: "range", default: 1.8, min: 0.1, max: 8, step: 0.1, unit: "s" },
    { key: "preDelayMs", label: "Pre-delay", type: "range", default: 20, min: 0, max: 200, step: 1, unit: "ms", animatable: true },
    { key: "damping", label: "Damping", type: "range", default: 40, min: 0, max: 100, step: 1, unit: "%" },
    { key: "wetPct", label: "Wet", type: "range", default: 25, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "dryPct", label: "Dry", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true }
  ],
  buildChain: (params) => ({
    nodes: [
      { id: "input", type: "gain", params: { gain: 1 } },
      { id: "predelay", type: "delay", params: { delayTime: pv(params, "preDelayMs", 20) / 1e3, maxDelayTime: 0.25 } },
      { id: "convolver", type: "convolver", params: {
        irRoomSize: pv(params, "roomSize", "room"),
        irDecaySec: pv(params, "decaySec", 1.8),
        irDamping: pv(params, "damping", 40) / 100
      } },
      { id: "wet", type: "gain", params: { gain: pv(params, "wetPct", 25) / 100 } },
      { id: "dry", type: "gain", params: { gain: pv(params, "dryPct", 100) / 100 } },
      { id: "sum", type: "gain", params: { gain: 1 } }
    ],
    edges: [
      { from: "input", to: "predelay" },
      { from: "predelay", to: "convolver" },
      { from: "convolver", to: "wet" },
      { from: "input", to: "dry" },
      // explicit dry tap — no implicit runtime behavior
      { from: "wet", to: "sum" },
      { from: "dry", to: "sum" }
    ],
    input: "input",
    output: "sum"
  }),
  tailSeconds: (params) => pv(params, "preDelayMs", 20) / 1e3 + pv(params, "decaySec", 1.8),
  // Convolver IR is topology-locked (contract: IR params are static); only
  // the gains and pre-delay automate.
  automationTargets: {
    preDelayMs: { node: "predelay", param: "delayTime", domain: "time", transform: "msSec" },
    wetPct: { node: "wet", param: "gain", domain: "linear", transform: "pct" },
    dryPct: { node: "dry", param: "gain", domain: "linear", transform: "pct" }
  }
};
var DELAY_ECHO = {
  id: "audio-delay",
  kind: "delay",
  name: "Delay / Echo",
  category: "creative",
  description: "Feedback delay with band-limited loop and TRUE ping-pong expressed declaratively (audit fix #20 \u2014 DelayNode has no pingPong parameter): normal mode runs one delay line into a merger; ping-pong mode crosses feedback L\u2192R\u2192L through channel-indexed merger hops. Cycles are legal because each contains DelayNodes. Tail computed from feedback factor. AUTOMATION NOTE (contract lock): delay-time keyframes interpolate smoothly per DSP block \u2014 continuously changing the delay time produces pitch/Doppler modulation by design; accuracy is block, not sample.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "timeMs", label: "Delay Time", type: "range", default: 250, min: 10, max: 2e3, step: 1, unit: "ms", animatable: true },
    { key: "feedbackPct", label: "Feedback", type: "range", default: 35, min: 0, max: 95, step: 1, unit: "%", animatable: true },
    { key: "pingPong", label: "Ping Pong", type: "toggle", default: false },
    { key: "lowCutHz", label: "Low Cut", type: "range", default: 200, min: 20, max: 2e3, step: 10, unit: "Hz", animatable: true },
    { key: "highCutHz", label: "High Cut", type: "range", default: 8e3, min: 1e3, max: 16e3, step: 100, unit: "Hz", animatable: true },
    { key: "wetPct", label: "Wet", type: "range", default: 20, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "dryPct", label: "Dry", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true }
  ],
  buildChain: (params) => {
    const tSec = pv(params, "timeMs", 250) / 1e3;
    const fb = pv(params, "feedbackPct", 35) / 100;
    const loHz = pv(params, "lowCutHz", 200);
    const hiHz = pv(params, "highCutHz", 8e3);
    const nodes = [
      { id: "input", type: "gain", params: { gain: 1 } },
      { id: "dl", type: "delay", params: { delayTime: tSec, maxDelayTime: 2 } },
      { id: "lo", type: "biquad", params: { type: "highpass", frequency: loHz, Q: 0.7 } },
      { id: "hi", type: "biquad", params: { type: "lowpass", frequency: hiHz, Q: 0.7 } },
      { id: "fb", type: "gain", params: { gain: fb } },
      { id: "wet", type: "gain", params: { gain: pv(params, "wetPct", 20) / 100 } },
      { id: "dry", type: "gain", params: { gain: pv(params, "dryPct", 100) / 100 } },
      { id: "sum", type: "gain", params: { gain: 1 } },
      { id: "outMerge", type: "channel-merger" }
    ];
    const edges = [
      { from: "input", to: "dl" },
      { from: "dl", to: "lo" },
      { from: "lo", to: "hi" },
      { from: "hi", to: "fb" },
      { from: "wet", to: "sum" },
      { from: "input", to: "dry" },
      { from: "dry", to: "sum" }
    ];
    if (pv(params, "pingPong", false)) {
      nodes.push(
        { id: "dr", type: "delay", params: { delayTime: tSec, maxDelayTime: 2 } },
        { id: "lo2", type: "biquad", params: { type: "highpass", frequency: loHz, Q: 0.7 } },
        { id: "hi2", type: "biquad", params: { type: "lowpass", frequency: hiHz, Q: 0.7 } },
        { id: "fb2", type: "gain", params: { gain: fb } }
      );
      edges.push(
        { from: "fb", to: "dr" },
        // L-line echo → right delay
        { from: "dr", to: "lo2" },
        // mirror filter chain
        { from: "lo2", to: "hi2" },
        { from: "hi2", to: "fb2" },
        { from: "fb2", to: "dl" },
        // R-line echo → left delay (the ping-pong)
        { from: "hi", to: "outMerge", toChannel: 0 },
        // current L echo
        { from: "hi2", to: "outMerge", toChannel: 1 }
        // current R echo
      );
    } else {
      edges.push(
        { from: "fb", to: "dl" },
        { from: "hi", to: "outMerge", toChannel: 0 },
        { from: "hi", to: "outMerge", toChannel: 1 }
      );
    }
    edges.push({ from: "outMerge", to: "wet" });
    return { nodes, edges, input: "input", output: "sum" };
  },
  tailSeconds: (params) => {
    const fb = pv(params, "feedbackPct", 35) / 100;
    if (fb >= 0.999) return 4;
    const tSec = pv(params, "timeMs", 250) / 1e3;
    const iters = Math.log(1e-3) / Math.log(Math.max(fb, 1e-3));
    return Math.min(8, tSec * iters);
  },
  automationTargets: {
    timeMs: { node: "dl", param: "delayTime", domain: "time", transform: "msSec" },
    feedbackPct: { node: "fb", param: "gain", domain: "linear", transform: "pct" },
    wetPct: { node: "wet", param: "gain", domain: "linear", transform: "pct" },
    dryPct: { node: "dry", param: "gain", domain: "linear", transform: "pct" },
    lowCutHz: { node: "lo", param: "frequency", domain: "freq", transform: "none" },
    highCutHz: { node: "hi", param: "frequency", domain: "freq", transform: "none" }
  }
};
var CHORUS = {
  id: "audio-chorus",
  kind: "chorus",
  name: "Chorus",
  category: "creative",
  description: "Dual LFO-modulated delay lines (~25 ms base) with per-channel Spread offsetting the right line's base time and an independent phase-offset LFO. Mix is an EXPLICIT wet/dry pair (audit fixes #21/#22). All controls feed the graph.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "rateHz", label: "Rate", type: "range", default: 1.5, min: 0.05, max: 8, step: 0.05, unit: "Hz", animatable: true },
    { key: "depthPct", label: "Depth", type: "range", default: 30, min: 0, max: 100, step: 1, unit: "%" },
    { key: "spreadMs", label: "Stereo Spread", type: "range", default: 8, min: 0, max: 30, step: 0.5, unit: "ms" },
    { key: "mixPct", label: "Mix", type: "range", default: 40, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "waveform", label: "Waveform", type: "select", default: "sine", options: [
      { label: "Sine", value: "sine" },
      { label: "Triangle", value: "triangle" }
    ] }
  ],
  automationTargets: {
    rateHz: [
      { node: "lfoL", param: "frequency", domain: "freq", transform: "none" },
      { node: "lfoR", param: "frequency", domain: "freq", transform: "none" }
    ],
    mixPct: [
      { node: "wet", param: "gain", domain: "linear", transform: "pct" },
      { node: "dry", param: "gain", domain: "linear", transform: "invPct" }
    ]
  },
  buildChain: (params) => {
    const rate = pv(params, "rateHz", 1.5);
    const wave = pv(params, "waveform", "sine");
    const depthMod = pv(params, "depthPct", 30) / 100 * 5e-3;
    const baseL = 0.025;
    const baseR = 0.025 + pv(params, "spreadMs", 8) / 1e3;
    const mix = pv(params, "mixPct", 40) / 100;
    return {
      nodes: [
        { id: "input", type: "gain", params: { gain: 1 } },
        { id: "dl", type: "delay", params: { delayTime: baseL, maxDelayTime: 0.1 } },
        { id: "dr", type: "delay", params: { delayTime: baseR, maxDelayTime: 0.1 } },
        { id: "lfoL", type: "oscillator", params: { type: wave, frequency: rate } },
        { id: "lfoR", type: "oscillator", params: { type: wave, frequency: rate, phaseDeg: 90 } },
        { id: "depthL", type: "gain", params: { gain: depthMod } },
        { id: "depthR", type: "gain", params: { gain: depthMod } },
        { id: "mergeWet", type: "channel-merger" },
        { id: "wet", type: "gain", params: { gain: mix } },
        { id: "dry", type: "gain", params: { gain: 1 } },
        { id: "sum", type: "gain", params: { gain: 1 } }
      ],
      edges: [
        { from: "input", to: "dl" },
        { from: "input", to: "dr" },
        { from: "lfoL", to: "depthL" },
        { from: "lfoR", to: "depthR" },
        { from: "depthL", to: "dl", toParam: "delayTime" },
        { from: "depthR", to: "dr", toParam: "delayTime" },
        { from: "dl", to: "mergeWet", toChannel: 0 },
        { from: "dr", to: "mergeWet", toChannel: 1 },
        { from: "mergeWet", to: "wet" },
        { from: "wet", to: "sum" },
        { from: "input", to: "dry" },
        { from: "dry", to: "sum" }
      ],
      input: "input",
      output: "sum"
    };
  }
};
var FLANGER = {
  id: "audio-flanger",
  kind: "flanger",
  name: "Flanger",
  category: "creative",
  description: "Short modulated delay (~5 ms) with strong feedback producing comb-filter jet sweeps. L/R Phase Offset is REALIZED as a delayed oscillator start (phase-shifted second LFO); feedback loop contains DelayNodes (cycle-legal); Mix drives explicit wet/dry gains.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "rateHz", label: "Rate", type: "range", default: 0.5, min: 0.05, max: 5, step: 0.05, unit: "Hz", animatable: true },
    { key: "depthPct", label: "Depth", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" },
    { key: "feedbackPct", label: "Feedback", type: "range", default: 45, min: 0, max: 90, step: 1, unit: "%", animatable: true },
    { key: "phaseDeg", label: "L/R Phase Offset", type: "range", default: 90, min: 0, max: 180, step: 5 },
    { key: "mixPct", label: "Mix", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "waveform", label: "Waveform", type: "select", default: "sine", options: [
      { label: "Sine", value: "sine" },
      { label: "Triangle", value: "triangle" }
    ] }
  ],
  automationTargets: {
    rateHz: [
      { node: "lfoL", param: "frequency", domain: "freq", transform: "none" },
      { node: "lfoR", param: "frequency", domain: "freq", transform: "none" }
    ],
    feedbackPct: [
      { node: "fbL", param: "gain", domain: "linear", transform: "pct" },
      { node: "fbR", param: "gain", domain: "linear", transform: "pct" }
    ],
    mixPct: [
      { node: "wet", param: "gain", domain: "linear", transform: "pct" },
      { node: "dry", param: "gain", domain: "linear", transform: "invPct" }
    ]
  },
  buildChain: (params) => {
    const rate = pv(params, "rateHz", 0.5);
    const wave = pv(params, "waveform", "sine");
    const depthMod = pv(params, "depthPct", 50) / 100 * 2e-3;
    const mix = pv(params, "mixPct", 50) / 100;
    return {
      nodes: [
        { id: "input", type: "gain", params: { gain: 1 } },
        { id: "dl", type: "delay", params: { delayTime: 5e-3, maxDelayTime: 0.02 } },
        { id: "dr", type: "delay", params: { delayTime: 5e-3, maxDelayTime: 0.02 } },
        { id: "lfoL", type: "oscillator", params: { type: wave, frequency: rate } },
        { id: "lfoR", type: "oscillator", params: { type: wave, frequency: rate, phaseDeg: pv(params, "phaseDeg", 90) } },
        { id: "depthL", type: "gain", params: { gain: depthMod } },
        { id: "depthR", type: "gain", params: { gain: depthMod } },
        { id: "fbL", type: "gain", params: { gain: pv(params, "feedbackPct", 45) / 100 } },
        { id: "fbR", type: "gain", params: { gain: pv(params, "feedbackPct", 45) / 100 } },
        { id: "mergeWet", type: "channel-merger" },
        { id: "wet", type: "gain", params: { gain: mix } },
        { id: "dry", type: "gain", params: { gain: 1 } },
        { id: "sum", type: "gain", params: { gain: 1 } }
      ],
      edges: [
        { from: "input", to: "dl" },
        { from: "input", to: "dr" },
        { from: "lfoL", to: "depthL" },
        { from: "lfoR", to: "depthR" },
        { from: "depthL", to: "dl", toParam: "delayTime" },
        { from: "depthR", to: "dr", toParam: "delayTime" },
        { from: "dl", to: "fbL" },
        { from: "dr", to: "fbR" },
        { from: "fbL", to: "dl" },
        // cycles contain DelayNodes — legal
        { from: "fbR", to: "dr" },
        { from: "dl", to: "mergeWet", toChannel: 0 },
        { from: "dr", to: "mergeWet", toChannel: 1 },
        { from: "mergeWet", to: "wet" },
        { from: "wet", to: "sum" },
        { from: "input", to: "dry" },
        { from: "dry", to: "sum" }
      ],
      input: "input",
      output: "sum"
    };
  }
};
var PHASER = {
  id: "audio-phaser",
  kind: "phaser",
  name: "Phaser",
  category: "creative",
  description: "Cascaded all-pass stages whose CENTER FREQUENCIES are swept by ONE shared LFO through \u2192AudioParam modulation edges (audit fixes #23: the previously phantom 'input' node exists; Rate/Depth/Feedback now drive the graph). Feedback loop includes a 1 ms delay element making the cycle Web-Audio-legal. Stage frequencies spread logarithmically around Center.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "stages", label: "Stages", type: "select", default: "4", options: [
      { label: "2", value: "2" },
      { label: "4", value: "4" },
      { label: "6", value: "6" },
      { label: "8", value: "8" }
    ] },
    { key: "rateHz", label: "Rate", type: "range", default: 0.8, min: 0.05, max: 6, step: 0.05, unit: "Hz", animatable: true },
    { key: "depthPct", label: "Depth", type: "range", default: 60, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "centerHz", label: "Center Frequency", type: "range", default: 800, min: 100, max: 4e3, step: 10, unit: "Hz" },
    { key: "spread", label: "Spread", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" },
    { key: "feedbackPct", label: "Feedback", type: "range", default: 30, min: 0, max: 80, step: 1, unit: "%", animatable: true },
    { key: "mixPct", label: "Mix", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true }
  ],
  automationTargets: {
    rateHz: { node: "lfo", param: "frequency", domain: "freq", transform: "none" },
    depthPct: { node: "depth", param: "gain", domain: "linear", transform: "pct" },
    feedbackPct: { node: "fb", param: "gain", domain: "linear", transform: "pct" },
    mixPct: [
      { node: "wet", param: "gain", domain: "linear", transform: "pct" },
      { node: "dry", param: "gain", domain: "linear", transform: "invPct" }
    ]
  },
  buildChain: (params) => {
    const count = Number(pv(params, "stages", "4"));
    const center = pv(params, "centerHz", 800);
    const spreadFactor = pv(params, "spread", 50) / 50;
    const mix = pv(params, "mixPct", 50) / 100;
    const nodes = [
      { id: "input", type: "gain", params: { gain: 1 } },
      { id: "lfo", type: "oscillator", params: { type: "sine", frequency: pv(params, "rateHz", 0.8) } },
      // Raw ±1 LFO; per-stage edge gains scale to each band's center (Hz).
      { id: "depth", type: "gain", params: { gain: pv(params, "depthPct", 60) / 100 } }
    ];
    const edges = [
      { from: "lfo", to: "depth" }
    ];
    const stageIds = [];
    for (let i = 1; i <= count; i++) {
      const id = `ap${i}`;
      stageIds.push(id);
      const pos = count > 1 ? (i - 1) / (count - 1) - 0.5 : 0;
      const f = Math.max(40, center * Math.pow(2, pos * spreadFactor));
      nodes.push({ id, type: "biquad", params: { type: "allpass", frequency: f, Q: 1 } });
      const modGain = Math.min(f * 0.9, Math.max(0, f - 20));
      edges.push({ from: "depth", to: id, toParam: "frequency", gain: modGain });
    }
    nodes.push({ id: "loopDelay", type: "delay", params: { delayTime: 1e-3, maxDelayTime: 2e-3 } });
    edges.push({ from: "input", to: stageIds[0] });
    for (let i = 1; i < stageIds.length; i++) edges.push({ from: stageIds[i - 1], to: stageIds[i] });
    edges.push(
      { from: stageIds[stageIds.length - 1], to: "loopDelay" },
      { from: "loopDelay", to: "fb" }
    );
    nodes.push({ id: "fb", type: "gain", params: { gain: pv(params, "feedbackPct", 30) / 100 } });
    edges.push({ from: "fb", to: stageIds[0] });
    nodes.push(
      { id: "wet", type: "gain", params: { gain: mix } },
      { id: "dry", type: "gain", params: { gain: 1 } },
      { id: "sum", type: "gain", params: { gain: 1 } }
    );
    edges.push(
      { from: stageIds[stageIds.length - 1], to: "wet" },
      { from: "wet", to: "sum" },
      { from: "input", to: "dry" },
      { from: "dry", to: "sum" }
    );
    return { nodes, edges, input: "input", output: "sum" };
  }
};
var SATURATION = {
  id: "audio-saturation",
  // Kind deliberately namespaced with the "audio-" prefix: the plain
  // "saturation" kind belongs to the VIDEO Saturation effect, and the old
  // collision made the audio pipeline compile a waveshaper for video clips
  // that only wanted the color effect (doubling/echoing audio). Old projects
  // carrying the audio effect are migrated on load (engine-core
  // migrateAudioSaturationKinds).
  kind: "audio-saturation",
  name: "Distortion / Saturation",
  category: "creative",
  description: "WaveShaperNode nonlinear waveshaping (curve names expanded to Float32Array curves by the node factory \u2014 soft/tube/tape/overdrive/hard/foldback/bit-crush), 4\xD7 oversampled, tone low-pass, and an EXPLICIT parallel dry branch driven by Mix (audit fix #24).",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "mode", label: "Mode", type: "select", default: "soft-clip", options: [
      { label: "Soft Clip", value: "soft-clip" },
      { label: "Tube", value: "tube" },
      { label: "Tape", value: "tape" },
      { label: "Overdrive", value: "overdrive" },
      { label: "Hard Clip", value: "hard-clip" },
      { label: "Foldback", value: "foldback" },
      { label: "Bit Crush", value: "bit-crush" }
    ] },
    { key: "drive", label: "Drive", type: "range", default: 20, min: 0, max: 100, step: 1, unit: "%" },
    { key: "toneHz", label: "Tone", type: "range", default: 12e3, min: 1e3, max: 18e3, step: 100, unit: "Hz", animatable: true },
    { key: "bias", label: "Bias", type: "range", default: 0, min: -50, max: 50, step: 1 },
    { key: "mixPct", label: "Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "outputGainDb", label: "Output", type: "range", default: 0, min: -24, max: 6, step: 0.1, unit: "dB", animatable: true }
  ],
  buildChain: (params) => {
    const mix = pv(params, "mixPct", 100) / 100;
    return {
      nodes: [
        { id: "input", type: "gain", params: { gain: 1 } },
        { id: "shaper", type: "waveshaper", params: {
          curve: pv(params, "mode", "soft-clip"),
          drive: pv(params, "drive", 20) / 100,
          bias: pv(params, "bias", 0) / 100
        } },
        { id: "tone", type: "biquad", params: { type: "lowpass", frequency: pv(params, "toneHz", 12e3), Q: 0.7 } },
        { id: "wet", type: "gain", params: { gain: mix } },
        { id: "dry", type: "gain", params: { gain: 1 - mix } },
        { id: "out", type: "gain", params: { gain: dbToGain(pv(params, "outputGainDb", 0)) } }
      ],
      edges: [
        { from: "input", to: "shaper" },
        { from: "shaper", to: "tone" },
        { from: "tone", to: "wet" },
        { from: "input", to: "dry" },
        { from: "wet", to: "out" },
        { from: "dry", to: "out" }
      ],
      input: "input",
      output: "out"
    };
  },
  automationTargets: {
    // WaveShaper curve/drive are topology (rebuild) params — static.
    toneHz: { node: "tone", param: "frequency", domain: "freq", transform: "none" },
    mixPct: [
      { node: "wet", param: "gain", domain: "linear", transform: "pct" },
      { node: "dry", param: "gain", domain: "linear", transform: "invPct" }
    ],
    outputGainDb: { node: "out", param: "gain", domain: "db", transform: "db" }
  }
};
var PITCH_SHIFT = {
  id: "audio-pitch-shift",
  kind: "pitch-shift",
  name: "Pitch Shift",
  category: "time-pitch",
  description: "Real phase-vocoder pitch shift (AudioWorklet): STFT with per-bin phase unwrapping (Laroche/Dolson) resynthesizes the signal at a new pitch WITHOUT changing duration. Semitones + Cents combine into the shift ratio. NOTE: Preserve Formants and Quality are NOT honored \u2014 the worklet is fixed-config (1024 FFT, 256 hop, no formant preservation). These controls are accepted in the def so existing presets/UI don't break, but they are unavailable. A follow-up work item is required to wire Quality to varying FFT size and Preserve Formants to spectral-envelope-preserving pitch shift.",
  implementation: "worklet",
  status: "production",
  phase: 6,
  controls: [
    { key: "semitones", label: "Semitones", type: "range", default: 0, min: -24, max: 24, step: 1, unit: "st", animatable: true },
    { key: "cents", label: "Cents", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "preserveFormants", label: "Preserve Formants (unavailable \u2014 see description)", type: "toggle", default: true },
    { key: "quality", label: "Quality (unavailable \u2014 see description)", type: "select", default: "balanced", options: [
      { label: "Draft (fast)", value: "draft" },
      { label: "Balanced", value: "balanced" },
      { label: "High (slow)", value: "high" }
    ] }
  ],
  automationTargets: {
    semitones: { node: "ps", param: "semitones", domain: "linear", transform: "none" },
    cents: { node: "ps", param: "cents", domain: "linear", transform: "none" }
  },
  latencySamples: (_p, sr) => 768,
  // N(1024)-HOP(256) @ 48k ≈ 16 ms (hop-gated PV)
  buildChain: (params) => series([
    { id: "ps", type: "worklet", params: {
      processor: "pitch-processor",
      semitones: pv(params, "semitones", 0),
      cents: pv(params, "cents", 0),
      // preserveFormants and quality are accepted in the message envelope
      // for forward compatibility, but the current worklet is fixed-config.
      preserveFormants: pv(params, "preserveFormants", true),
      quality: pv(params, "quality", "balanced")
    } }
  ])
};
var TIME_STRETCH = {
  id: "audio-time-stretch",
  kind: "time-stretch",
  name: "Time Stretch",
  category: "time-pitch",
  description: "CLIP TRANSFORM \u2014 NOT a chain effect. Changing speed alters the TIME MAPPING itself (clip duration, timeline alignment, playhead mapping, keyframes, A/V sync, trims), so it is applied at the clip level: preservePitch=false maps directly to BufferSource.playbackRate (native, instantaneous, pitch-changes-with-speed); preservePitch=true pre-renders the source via WSOLA (Waveform-Similarity Overlap-Add) and replaces the clip's source buffer (pitch preserved, processing time proportional to stretch). The chain system refuses to insert this effect. The host (audio/time-stretch/apply.ts) handles the buffer replacement and duration update.",
  implementation: "wasm",
  status: "production",
  phase: 6,
  clipTransform: true,
  controls: [
    { key: "speedPct", label: "Speed", type: "range", default: 100, min: 25, max: 400, step: 1, unit: "%" },
    { key: "preservePitch", label: "Preserve Pitch", type: "toggle", default: true },
    { key: "quality", label: "Quality", type: "select", default: "balanced", options: [
      { label: "Draft (fast)", value: "draft" },
      { label: "Balanced", value: "balanced" },
      { label: "High (slow)", value: "high" }
    ] }
  ],
  buildChain: () => identityChain()
};
var LOUDNESS_METER = {
  id: "audio-loudness-meter",
  kind: "loudness-meter",
  name: "LUFS Meter",
  category: "analysis",
  description: "Panel measurement tool (Momentary/Short-term/Integrated LUFS, LRA, True Peak per BS.1770). Feeds 'Normalize to Target' on the Loudness Normalizer. Never inserted into a chain \u2014 buildChain is identity and APPLY_EFFECT rejects analysis kinds.",
  implementation: "analysis",
  status: "analysis",
  phase: 7,
  controls: [
    { key: "targetLufs", label: "Target", type: "range", default: -14, min: -36, max: -8, step: 0.5, unit: "LUFS" },
    { key: "showTruePeak", label: "Show True Peak", type: "toggle", default: true },
    { key: "showLra", label: "Show Loudness Range", type: "toggle", default: true }
  ],
  buildChain: () => identityChain()
};
var SPECTRUM_ANALYZER = {
  id: "audio-spectrum-analyzer",
  kind: "spectrum-analyzer",
  name: "Spectrum / Spectrogram",
  category: "analysis",
  description: "AnalyserNode-driven visualization set (waveform / FFT spectrum / spectrogram) hosting clipping detection (detectClipping markers) and silence detection (detectSilence \u2192 split/remove/markers). Settings are analysis configuration, not chain parameters.",
  implementation: "analysis",
  status: "analysis",
  phase: 7,
  controls: [
    { key: "viewMode", label: "View", type: "select", default: "spectrum", options: [
      { label: "Waveform", value: "waveform" },
      { label: "Spectrum", value: "spectrum" },
      { label: "Spectrogram", value: "spectrogram" }
    ] },
    { key: "fftSize", label: "FFT Size", type: "select", default: "2048", options: [
      { label: "512", value: "512" },
      { label: "1024", value: "1024" },
      { label: "2048", value: "2048" },
      { label: "4096", value: "4096" },
      { label: "8192", value: "8192" }
    ] },
    { key: "smoothing", label: "Smoothing", type: "range", default: 0.8, min: 0, max: 0.95, step: 0.05 },
    { key: "clipThresholdDb", label: "Clip Threshold", type: "range", default: -0.3, min: -3, max: 0, step: 0.05, unit: "dBFS" },
    { key: "silenceThresholdDb", label: "Silence Threshold", type: "range", default: -45, min: -80, max: -20, step: 1, unit: "dB" },
    { key: "silenceMinMs", label: "Min Silence Duration", type: "range", default: 500, min: 100, max: 5e3, step: 50, unit: "ms" }
  ],
  buildChain: () => identityChain()
};
var AUDIO_EFFECTS = [
  AMPLIFY_GAIN,
  PEAK_NORMALIZE,
  LOUDNESS_NORMALIZE,
  BASS_TREBLE,
  PARAMETRIC_EQ,
  COMPRESSOR,
  LIMITER,
  NOISE_GATE,
  EXPANDER,
  DE_ESSER,
  DE_HUM,
  SPECTRAL_NOISE_REDUCTION,
  SPEECH_FOCUS,
  STEREO_TOOLS,
  REVERB,
  DELAY_ECHO,
  CHORUS,
  FLANGER,
  PHASER,
  SATURATION,
  PITCH_SHIFT,
  TIME_STRETCH,
  LOUDNESS_METER,
  SPECTRUM_ANALYZER
];
function isAudioEffectKind(kind) {
  return AUDIO_EFFECTS.some((e) => e.kind === kind);
}

// src/features/editor/utils/video-effects-utils.ts
function buildEffectStyle(applied) {
  const filters = [];
  const style = {};
  for (const eff of applied) {
    if (eff.params?.__muted) continue;
    if (isAudioEffectKind(eff.kind)) continue;
    const def = getEffectDef(eff.kind);
    if (!def) continue;
    try {
      const result = def.buildFilter(eff.params ?? {});
      if (result.filter && result.filter.trim()) {
        filters.push(result.filter.trim());
      }
      if (result.style) {
        Object.assign(style, result.style);
      }
    } catch {
    }
  }
  return {
    filter: filters.join(" ") || "",
    style
  };
}

// src/features/editor/render/shared/caption-layout.ts
var EMPTY_LAYOUT = {
  lines: [],
  totalLineCount: 0,
  layoutMode: "straight",
  wordBehavior: "plain",
  perWordStaggerMs: 0,
  animationDuration: 0.3
};
function computeBreakLineBreaks(words, _wb) {
  if (words.length <= 1) return [];
  const powerIdx = words.findIndex((w) => w.is_power || w.is_keyword);
  if (powerIdx < 0) return [];
  const beforeCount = powerIdx;
  const afterCount = words.length - powerIdx - 1;
  if (beforeCount === 0 && afterCount === 0) return [];
  const breaks = [];
  if (beforeCount > 0) breaks.push(powerIdx);
  if (afterCount > 0) breaks.push(powerIdx + 1);
  return breaks;
}
function computeLineBreaks(words, details) {
  const manualBreaks = details.lineBreaks || [];
  const wb = details.wordBehavior;
  if (wb?.layoutMode === "break" && manualBreaks.length === 0) {
    return computeBreakLineBreaks(words, wb);
  }
  return manualBreaks;
}
function splitIntoRows(words, lineBreaks) {
  if (!lineBreaks || lineBreaks.length === 0) {
    return [{ words, startIndex: 0 }];
  }
  const rows = [];
  let lastIdx = 0;
  for (const breakAfter of lineBreaks) {
    rows.push({
      words: words.slice(lastIdx, breakAfter),
      startIndex: lastIdx
    });
    lastIdx = breakAfter;
  }
  rows.push({ words: words.slice(lastIdx), startIndex: lastIdx });
  return rows.filter((r) => r.words.length > 0);
}
function resolveLineAlignment(details, wordIndices) {
  const wordTextAligns = details.wordTextAligns ?? {};
  for (const idx of wordIndices) {
    const override = wordTextAligns[idx];
    if (override === "left" || override === "center" || override === "right" || override === "justify") {
      return { align: override, alignSource: "per-word", alignWord: idx };
    }
  }
  const global = details.textAlign ?? "center";
  const align = global === "left" || global === "center" || global === "right" || global === "justify" ? global : "center";
  return { align, alignSource: "global", alignWord: void 0 };
}
function evaluateCaptionLayout(clip, timeMs, _canvasWidth, _canvasHeight) {
  if (clip.type !== "caption") return null;
  const words = clip.details.words;
  if (!words || words.length === 0) return EMPTY_LAYOUT;
  const details = clip.details;
  const wordBehavior = details.wordBehavior;
  const layoutMode = wordBehavior?.layoutMode ?? "straight";
  const perWordStaggerMs = details.perWordStaggerMs ?? 0;
  const animationDuration = (details.animationDuration ?? 200) / 1e3;
  const lineBreaks = computeLineBreaks(words, details);
  const rows = splitIntoRows(words, lineBreaks);
  const lines = rows.map((row, lineIndex) => {
    const evaluatedWords = row.words.map((wordData, positionInLine) => {
      const wordIndex = row.startIndex + positionInLine;
      const isActive = timeMs >= wordData.start && timeMs < wordData.end;
      const isAppeared = timeMs >= wordData.start;
      return {
        index: wordIndex,
        text: wordData.word,
        startMs: wordData.start,
        endMs: wordData.end,
        isActive,
        isAppeared,
        isKeyword: wordData.is_keyword ?? false,
        isPower: wordData.is_power ?? false,
        lineIndex,
        positionInLine,
        lineWordCount: row.words.length,
        color: "#ffffff",
        opacity: isActive ? 1 : wordBehavior?.inactiveWordOpacity ?? 0.4,
        scale: 1,
        rotation: 0,
        translateX: 0,
        translateY: 0,
        textShadow: "none",
        stroke: "none",
        gradient: null,
        fontFamily: details.fontFamily || "Inter",
        fontWeight: details.fontWeight || "normal",
        fontStyle: details.fontStyle || "normal",
        fontSize: details.fontSize ?? 32
      };
    });
    const resolvedAlign = resolveLineAlignment(
      details,
      row.words.map((_, positionInLine) => row.startIndex + positionInLine)
    );
    return {
      lineIndex,
      words: evaluatedWords,
      alignment: resolvedAlign.align,
      alignSource: resolvedAlign.alignSource,
      alignWord: resolvedAlign.alignWord
    };
  });
  return {
    lines,
    totalLineCount: lines.length,
    layoutMode,
    wordBehavior: wordBehavior?.mode ?? "plain",
    perWordStaggerMs,
    animationDuration
  };
}

// src/features/editor/render/shared/canonical.ts
var SCHEMA_VERSION2 = Object.freeze({
  schemaMajor: 1,
  schemaMinor: 1,
  schemaPatch: 0
});
var WHITE = { r: 255, g: 255, b: 255, a: 255 };
function parseColor(color) {
  const value = color?.trim() ?? "";
  if (value.startsWith("#")) {
    const hex = value.slice(1);
    if (hex.length === 3) {
      const [r, g, b] = hex.split("").map((c) => parseInt(c + c, 16));
      if ([r, g, b].every((n) => Number.isFinite(n))) return { r, g, b, a: 255 };
      return WHITE;
    }
    if (hex.length === 6) {
      const r = parseInt(hex.slice(0, 2), 16);
      const g = parseInt(hex.slice(2, 4), 16);
      const b = parseInt(hex.slice(4, 6), 16);
      if ([r, g, b].every((n) => Number.isFinite(n))) return { r, g, b, a: 255 };
      return WHITE;
    }
    if (hex.length === 8) {
      const r = parseInt(hex.slice(0, 2), 16);
      const g = parseInt(hex.slice(2, 4), 16);
      const b = parseInt(hex.slice(4, 6), 16);
      const a = parseInt(hex.slice(6, 8), 16);
      if ([r, g, b, a].every((n) => Number.isFinite(n))) return { r, g, b, a };
      return WHITE;
    }
    return WHITE;
  }
  const rgba = value.match(/rgba?\(\s*([0-9.]+)[,\s]+([0-9.]+)[,\s]+([0-9.]+)(?:[,\s/]+([0-9.]+))?\s*\)/i);
  if (rgba) {
    const r = clampChannel(Math.round(Number(rgba[1])));
    const g = clampChannel(Math.round(Number(rgba[2])));
    const b = clampChannel(Math.round(Number(rgba[3])));
    const a = rgba[4] === void 0 ? 255 : clampChannel(Math.round(Number(rgba[4]) * 255));
    return { r, g, b, a };
  }
  return WHITE;
}
function clampChannel(n) {
  return Math.max(0, Math.min(255, n));
}
var DEFAULT_TRANSFORM = Object.freeze({
  x: 0,
  y: 0,
  scaleX: 1,
  scaleY: 1,
  rotate: 0,
  anchorX: 0.5,
  anchorY: 0.5,
  flipX: false,
  flipY: false
});
var DEFAULT_ANIM_OUTPUT = Object.freeze({
  opacity: 1,
  offsetX: 0,
  offsetY: 0,
  scale: 1,
  rotationDeg: 0,
  blur: 0
});
function serializeCanonicalWord(input) {
  return {
    index: input.index,
    text: input.text,
    startMs: input.startMs,
    endMs: input.endMs,
    x: input.x,
    y: input.y,
    width: input.width,
    height: input.height,
    lineIndex: input.lineIndex,
    positionInLine: input.positionInLine,
    lineWordCount: input.lineWordCount,
    fontFamily: input.fontFamily,
    fontSize: input.fontSize,
    fontWeight: input.fontWeight,
    fontStyle: input.fontStyle,
    letterSpacing: input.letterSpacing,
    lineHeight: input.lineHeight,
    wordSpacing: input.wordSpacing,
    textAlign: input.textAlign,
    underline: input.underline,
    strikethrough: input.strikethrough,
    fillColor: parseColor(input.fillColor),
    fillGradient: input.fillGradient ?? null,
    backgroundGradient: input.backgroundGradient ?? null,
    stroke: input.stroke ?? null,
    shadow: input.shadow ?? null,
    glow: input.glow ?? null,
    backgroundColor: input.backgroundColor ?? null,
    backgroundOpacity: input.backgroundOpacity ?? 0,
    borderRadius: input.borderRadius ?? 0,
    padding: input.padding ?? 0,
    border: input.border ?? null,
    opacity: input.opacity ?? 1,
    rotationDeg: input.rotationDeg ?? 0,
    scale: input.scale ?? 1,
    offsetX: input.offsetX ?? 0,
    offsetY: input.offsetY ?? 0,
    skewXDeg: input.skewXDeg ?? 0,
    skewYDeg: input.skewYDeg ?? 0,
    anchorX: input.anchorX ?? 0.5,
    anchorY: input.anchorY ?? 0.5,
    blur: input.blur ?? 0,
    isActive: input.isActive,
    isAppeared: input.isAppeared,
    isKeyword: input.isKeyword,
    isPower: input.isPower,
    highlight: input.highlight ?? null,
    reveal: input.reveal ?? null,
    blendMode: input.blendMode ?? "normal",
    clipOpacity: input.clipOpacity ?? 1,
    clipTransform: input.clipTransform ?? DEFAULT_TRANSFORM,
    animation: input.animation ?? null,
    animOutput: input.animOutput ?? DEFAULT_ANIM_OUTPUT
  };
}

// src/features/editor/render/shared/caption-word-evaluator.ts
function clampInterpolate(input, inputRange, outputRange, easing) {
  const [i0, i1] = inputRange;
  const [o0, o1] = outputRange;
  const span = i1 - i0;
  let t = span === 0 ? 0 : (input - i0) / span;
  if (input <= i0) t = 0;
  else if (input >= i1) t = 1;
  if (easing) t = easing(t);
  return o0 + (o1 - o0) * t;
}
var SETTLED_STATE = Object.freeze({
  opacity: 1,
  scale: 1,
  translateX: 0,
  translateY: 0
});
var createInterpolationHelpers = (currentFrame, startAtFrame, endAtFrame) => {
  const safe = Number.isFinite(startAtFrame) && Number.isFinite(endAtFrame) && endAtFrame > startAtFrame;
  const interpolateScale = (from, to) => {
    if (!safe) return to;
    return clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to]);
  };
  const interpolateOpacity = (from, to) => {
    if (!safe) return to;
    return clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to]);
  };
  const interpolatePulse = () => {
    if (!safe) return 1;
    const midFrame = (startAtFrame + endAtFrame) / 2;
    if (currentFrame <= midFrame) {
      return clampInterpolate(currentFrame, [startAtFrame, midFrame], [1, 1.2]);
    }
    return clampInterpolate(currentFrame, [midFrame, endAtFrame], [1.2, 1]);
  };
  const handleMidFrameAnimation = (scaleFrom, scaleTo, opacityFrom, opacityTo) => {
    if (!safe) return { scale: scaleTo, opacity: opacityTo };
    const midFrame = startAtFrame + (endAtFrame - startAtFrame) / 2;
    const result = {};
    if (currentFrame <= midFrame) {
      result.scale = clampInterpolate(
        currentFrame,
        [startAtFrame, midFrame],
        [scaleFrom, scaleTo]
      );
      if (opacityFrom !== void 0 && opacityTo !== void 0) {
        result.opacity = clampInterpolate(
          currentFrame,
          [startAtFrame, midFrame],
          [opacityFrom, opacityTo]
        );
      }
    } else {
      result.scale = clampInterpolate(
        currentFrame,
        [midFrame, endAtFrame],
        [scaleTo, scaleFrom]
      );
    }
    return result;
  };
  return {
    interpolateScale,
    interpolateOpacity,
    interpolatePulse,
    handleMidFrameAnimation
  };
};
var createAnimationFunctions = (currentFrame, startAtFrame, endAtFrame) => {
  const {
    interpolateScale,
    interpolateOpacity,
    interpolatePulse,
    handleMidFrameAnimation
  } = createInterpolationHelpers(currentFrame, startAtFrame, endAtFrame);
  const fadeIn = (from = 0, to = 1) => ({
    opacity: interpolateOpacity(from, to)
  });
  const scaleAnim = (from, to = 1, easing) => ({
    scale: !Number.isFinite(startAtFrame) || !Number.isFinite(endAtFrame) || !(endAtFrame > startAtFrame) ? to : clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to], easing)
  });
  const translateXAnim = (from, to = 0) => ({
    translateX: interpolateScale(from, to)
  });
  const translateYAnim = (from, to, easing) => ({
    translateY: !Number.isFinite(startAtFrame) || !Number.isFinite(endAtFrame) || !(endAtFrame > startAtFrame) ? to : clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to], easing || ((t) => t))
  });
  const midFrameAnim = (scaleFrom, scaleTo, opacityFrom, opacityTo) => handleMidFrameAnimation(scaleFrom, scaleTo, opacityFrom, opacityTo);
  const pulseAnim = () => ({
    scale: interpolatePulse()
  });
  return {
    fadeIn,
    scaleAnim,
    translateXAnim,
    translateYAnim,
    midFrameAnim,
    pulseAnim,
    interpolateOpacity
  };
};
var ANIMATION_FUNCTIONS = {
  none: () => ({}),
  "fade-in-full": ({ fadeIn }) => fadeIn(),
  "fade-in-partial-05": ({ fadeIn }) => fadeIn(0.5),
  "fade-in-partial-07": ({ fadeIn }) => fadeIn(0.7),
  "scale-up-0": ({ scaleAnim }) => scaleAnim(0),
  "scale-up-08": ({ scaleAnim }) => scaleAnim(0.8),
  "scale-down-12": ({ scaleAnim }) => scaleAnim(1.2),
  "scale-down-14": ({ scaleAnim }) => scaleAnim(1.4),
  "translate-x": ({ translateXAnim }) => translateXAnim(30, 0),
  "translate-y": ({ translateYAnim }) => translateYAnim(0, 10, (t) => t * t),
  jump: ({ scaleAnim, translateXAnim }) => ({
    ...scaleAnim(0.8),
    ...translateXAnim(30, 0)
  }),
  pulse: ({ pulseAnim }) => pulseAnim(),
  // Power Word Detection animation types (frame-based equivalents)
  fadeIn: ({ fadeIn }) => fadeIn(0, 1),
  slideUp: ({ fadeIn, translateYAnim }) => ({
    ...fadeIn(0, 1),
    ...translateYAnim(30, 0)
  }),
  scalePop: ({ fadeIn, scaleAnim }) => ({
    ...fadeIn(0, 1),
    ...scaleAnim(0.6, 1, (t) => {
      const c1 = 1.70158;
      const c3 = c1 + 1;
      return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
    })
  }),
  slideUpImpact: ({ fadeIn, translateYAnim, scaleAnim }) => ({
    ...fadeIn(0, 1),
    ...translateYAnim(30, 0, (t) => {
      const c1 = 1.70158;
      const c3 = c1 + 1;
      return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
    }),
    ...scaleAnim(0.85, 1, (t) => {
      const c1 = 1.70158;
      const c3 = c1 + 1;
      return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
    })
  }),
  bounce: ({ fadeIn, translateYAnim }) => ({
    ...fadeIn(0, 1),
    ...translateYAnim(-40, 0, (t) => {
      const c4 = 2 * Math.PI / 3;
      return t === 0 ? 0 : t === 1 ? 1 : Math.pow(2, -10 * t) * Math.sin((t * 10 - 0.75) * c4) + 1;
    })
  }),
  pulseGlow: ({ fadeIn, pulseAnim }) => ({
    ...fadeIn(0, 1),
    ...pulseAnim()
  }),
  wordReveal: ({ interpolateOpacity }) => ({
    opacity: interpolateOpacity(0, 1),
    filter: `blur(${interpolateOpacity(8, 0)}px)`
  }),
  karaoke: ({ fadeIn, scaleAnim }) => ({
    ...fadeIn(0.3, 1),
    ...scaleAnim(0.9, 1)
  }),
  typeIn: ({ fadeIn }) => fadeIn(0, 1),
  staggeredLineReveal: ({ fadeIn, translateXAnim }) => ({
    ...fadeIn(0, 1),
    ...translateXAnim(-20, 0)
  })
};
function evaluateWordAnimationAtFrame(startMs, endMs, index, frame, fps, animationKey, perWordStaggerMs, animationDurationSec) {
  const startSec = startMs / 1e3;
  const endSec = endMs / 1e3;
  const startFrame = Math.round(startSec * fps);
  const endFrame = Math.round(endSec * fps);
  const isActive = frame >= startFrame && frame <= endFrame;
  const isAppeared = frame > startFrame;
  const staggerFrames = Math.round(perWordStaggerMs * index / 1e3 * fps);
  const animStartFrame = startFrame + staggerFrames;
  const animEndFrame = animStartFrame + Math.round(animationDurationSec * fps);
  const progress = animEndFrame > animStartFrame ? Math.max(0, Math.min(1, (frame - animStartFrame) / (animEndFrame - animStartFrame))) : 1;
  if (frame >= animEndFrame) {
    return {
      opacity: 1,
      scale: 1,
      translateX: 0,
      translateY: 0,
      blur: 0,
      isActive,
      isAppeared,
      animStartFrame,
      animEndFrame,
      progress: 1
    };
  }
  const animFn = ANIMATION_FUNCTIONS[animationKey];
  if (!animFn) {
    return {
      opacity: 1,
      scale: 1,
      translateX: 0,
      translateY: 0,
      blur: 0,
      isActive,
      isAppeared,
      animStartFrame,
      animEndFrame,
      progress
    };
  }
  const helpers = createAnimationFunctions(frame, animStartFrame, animEndFrame);
  const state = { ...SETTLED_STATE, ...animFn(helpers) };
  const blur = typeof state.filter === "string" && state.filter.includes("blur(") ? parseFloat(state.filter.replace(/[^0-9.]/g, "")) || 0 : 0;
  return {
    opacity: state.opacity,
    scale: state.scale,
    translateX: state.translateX,
    translateY: state.translateY,
    blur,
    isActive,
    isAppeared,
    animStartFrame,
    animEndFrame,
    progress
  };
}
function animationKindFor(key) {
  const k = key.toLowerCase();
  if (k === "none" || k === "" || k === "plain") return "none";
  if (k.includes("slideupimpact")) return "slide-up-impact";
  if (k.includes("staggeredlinereveal")) return "staggered-line-reveal";
  if (k.includes("wordreveal")) return "word-reveal";
  if (k.includes("pulseglow") || k === "pulse") return "pulse-glow";
  if (k.includes("karaoke")) return "karaoke";
  if (k.includes("typein") || k.includes("typewriter")) return "type-in";
  if (k.includes("slideup")) return "slide-up";
  if (k.includes("slidedown")) return "slide-down";
  if (k.includes("slideleft")) return "slide-left";
  if (k.includes("slideright")) return "slide-right";
  if (k.includes("scalepop") || k.includes("scale") || k.includes("jump")) return "scale-pop";
  if (k.includes("bounce")) return "bounce";
  if (k.includes("fade") || k.includes("captionanimation")) return "fade-in";
  return "fade-in";
}
var LAYOUT_VERSION = 1;
function computeLayoutHash(layout, words) {
  const parts = [];
  parts.push(`v=${layout.version}`);
  parts.push(`box=${layout.boxWidth.toFixed(6)},${layout.boxHeight.toFixed(6)}`);
  parts.push(`baseline=${layout.baseline.toFixed(6)}`);
  parts.push(`pivot=${layout.pivot.x.toFixed(6)},${layout.pivot.y.toFixed(6)}`);
  parts.push(`bounds=${layout.contentBounds.x0.toFixed(6)},${layout.contentBounds.y0.toFixed(6)},${layout.contentBounds.x1.toFixed(6)},${layout.contentBounds.y1.toFixed(6)}`);
  for (const lm of layout.lineMetrics) {
    parts.push(`line=${lm.lineIndex},${lm.height.toFixed(6)},${lm.width.toFixed(6)},${lm.startX.toFixed(6)},${lm.startY.toFixed(6)},${lm.wordCount}`);
  }
  for (const w of words) {
    parts.push(`w=${w.lineIndex},${w.x.toFixed(6)},${w.y.toFixed(6)},${w.width.toFixed(6)},${w.height.toFixed(6)}`);
  }
  return sha256HexSync(parts.join("|"));
}
function sha256HexSync(message) {
  const msg = new TextEncoder().encode(message);
  const K = [
    1116352408,
    1899447441,
    3049323471,
    3921009573,
    961987163,
    1508970993,
    2453635748,
    2870763221,
    3624381080,
    310598401,
    607225278,
    1426881987,
    1925078388,
    2162078206,
    2614888103,
    3248222580,
    3835390401,
    4022224774,
    264347078,
    604807628,
    770255983,
    1249150122,
    1555081692,
    1996064986,
    2554220882,
    2821834349,
    2952996808,
    3210313671,
    3336571891,
    3584528711,
    113926993,
    338241895,
    666307205,
    773529912,
    1294757372,
    1396182291,
    1695183700,
    1986661051,
    2177026350,
    2456956037,
    2730485921,
    2820302411,
    3259730800,
    3345764771,
    3516065817,
    3600352804,
    4094571909,
    275423344,
    430227734,
    506948616,
    659060556,
    883997877,
    958139571,
    1322822218,
    1537002063,
    1747873779,
    1955562222,
    2024104815,
    2227730452,
    2361852424,
    2428436474,
    2756734187,
    3204031479,
    3329325298
  ];
  const h0 = 1779033703, h1 = 3144134277, h2 = 1013904242, h3 = 2773480762;
  const h4 = 1359893119, h5 = 2600822924, h6 = 528734635, h7 = 1541459225;
  const l = msg.length;
  const bitLen = l * 8;
  const paddedLen = (l + 8 >> 6 << 6) + 64;
  const buf = new Uint8Array(paddedLen);
  buf.set(msg, 0);
  buf[l] = 128;
  const dv = new DataView(buf.buffer);
  dv.setUint32(paddedLen - 8, Math.floor(bitLen / 4294967296));
  dv.setUint32(paddedLen - 4, bitLen >>> 0);
  const H = [h0, h1, h2, h3, h4, h5, h6, h7];
  const W = new Int32Array(64);
  const rotr = (x, n) => x >>> n | x << 32 - n;
  const s0 = (x) => rotr(x, 7) ^ rotr(x, 18) ^ x >>> 3;
  const s1 = (x) => rotr(x, 17) ^ rotr(x, 19) ^ x >>> 10;
  const S0 = (x) => rotr(x, 2) ^ rotr(x, 13) ^ rotr(x, 22);
  const S1 = (x) => rotr(x, 6) ^ rotr(x, 11) ^ rotr(x, 25);
  const ch = (x, y, z) => x & y ^ ~x & z;
  const maj = (x, y, z) => x & y ^ x & z ^ y & z;
  const add = (...xs) => xs.reduce((a, b) => a + b | 0, 0) | 0;
  for (let off = 0; off < paddedLen; off += 64) {
    for (let i = 0; i < 16; i++) W[i] = dv.getInt32(off + i * 4);
    for (let i = 16; i < 64; i++) W[i] = add(W[i - 16], s0(W[i - 15]), W[i - 7], s1(W[i - 2]));
    let [a, b, c, d, e, f, g, h] = H;
    for (let i = 0; i < 64; i++) {
      const t1 = add(h, S1(e), ch(e, f, g), K[i], W[i]);
      const t2 = add(S0(a), maj(a, b, c));
      h = g;
      g = f;
      f = e;
      e = add(d, t1);
      d = c;
      c = b;
      b = a;
      a = add(t1, t2);
    }
    H[0] = add(H[0], a);
    H[1] = add(H[1], b);
    H[2] = add(H[2], c);
    H[3] = add(H[3], d);
    H[4] = add(H[4], e);
    H[5] = add(H[5], f);
    H[6] = add(H[6], g);
    H[7] = add(H[7], h);
  }
  return H.map((x) => (x >>> 0).toString(16).padStart(8, "0")).join("");
}
function resolveWordColor(args) {
  const { perWordColors, wordIndex } = args;
  const override = perWordColors && wordIndex !== void 0 ? perWordColors[wordIndex] : void 0;
  if (override) return override;
  const mode = args.wordBehavior?.mode ?? "plain";
  if (mode === "keywordHighlight") {
    if (args.isKeyword) {
      return args.isKeywordColor !== "transparent" ? args.isKeywordColor : args.wordBehavior?.activeWordColor ?? args.activeColor;
    }
    return args.color;
  }
  if (mode === "currentWord") {
    if (args.isActive) return args.wordBehavior?.activeWordColor ?? args.activeColor;
    if (args.isAppeared) return args.appearedColor;
    return args.color;
  }
  if (mode === "bubbleHighlight" || mode === "singleWordPunch") {
    if (args.isKeyword) return args.wordBehavior?.activeWordColor ?? "#FFFFFF";
    return args.color;
  }
  if (mode === "blurInactive" || mode === "glass") {
    return args.color;
  }
  if (args.isActive) return args.wordBehavior?.activeWordColor ?? args.activeColor;
  if (args.isAppeared) return args.appearedColor;
  return args.color;
}
function resolveWordOpacity(args) {
  if (args.mode === "blurInactive") {
    if (args.animOpacity < 1) return args.animOpacity;
    if (!args.isAppeared) return args.inactiveWordOpacity ?? 0.4;
    return args.animOpacity;
  }
  if (args.mode === "glass") return args.isActive ? 1 : 0.7;
  return args.animOpacity;
}
function evaluateCaptionWordAtTime(clip, timeMs, fps, canvasWidth, canvasHeight, placement) {
  if (clip.type !== "caption") return null;
  const details = clip.details;
  const layout = evaluateCaptionLayout(clip, timeMs, canvasWidth, canvasHeight);
  if (!layout || layout.lines.length === 0) return null;
  const words = details.words;
  const wordBehavior = details.wordBehavior;
  const animationKey = details.animation ?? "none";
  const animationDuration = (details.animationDuration ?? 200) / 1e3;
  const perWordStaggerMs = details.perWordStaggerMs ?? 0;
  const color = details.color ?? "#FFFFFF";
  const activeColor = details.activeColor ?? "#FFD700";
  const appearedColor = details.appearedColor ?? "#FFFFFF";
  const isKeywordColor = details.isKeywordColor ?? "transparent";
  const wordColors = details.wordColors ?? {};
  const wordOpacities = details.wordOpacities ?? {};
  const wordSizes = details.wordSizes ?? {};
  const wordWeights = details.wordWeights ?? {};
  const wordFontFamilies = details.wordFontFamilies ?? {};
  const wordFontStyles = details.wordFontStyles ?? {};
  const wordLetterSpacings = details.wordLetterSpacings ?? {};
  const frame = Math.round(timeMs / 1e3 * fps);
  const resolved = [];
  const clipLineHeight = details.lineHeight;
  const lineHeightFor = (fontSizeValue) => {
    if (clipLineHeight !== void 0 && Number.isFinite(clipLineHeight) && clipLineHeight > 0) {
      if (clipLineHeight > fontSizeValue * 3) return fontSizeValue * 1.2;
      if (clipLineHeight <= 10) return fontSizeValue * clipLineHeight;
      return clipLineHeight;
    }
    return fontSizeValue * 1.2;
  };
  const textTransform = details.textTransform ?? "none";
  const applyTextTransform = (w) => {
    switch (textTransform) {
      case "uppercase":
        return w.toUpperCase();
      case "lowercase":
        return w.toLowerCase();
      case "capitalize":
        return w.length > 0 ? w.charAt(0).toUpperCase() + w.slice(1) : w;
      default:
        return w;
    }
  };
  for (const line of layout.lines) {
    for (const word of line.words) {
      const anim = evaluateWordAnimationAtFrame(
        word.startMs,
        word.endMs,
        word.index,
        frame,
        fps,
        animationKey,
        perWordStaggerMs,
        animationDuration
      );
      const key = String(word.index);
      const isKeyword = word.isKeyword || word.isPower;
      const mode = wordBehavior?.mode ?? "plain";
      const fillColor = resolveWordColor({
        isKeyword,
        isActive: word.isActive,
        isAppeared: word.isAppeared,
        wordBehavior,
        color,
        activeColor,
        appearedColor,
        isKeywordColor,
        perWordColors: wordColors,
        wordIndex: word.index
      });
      const fontSize = wordSizes[key] ?? word.fontSize;
      const fontWeight = wordWeights[key] ?? word.fontWeight;
      const fontFamily = wordFontFamilies[key] ?? word.fontFamily;
      const fontStyle = wordFontStyles[key] ?? word.fontStyle;
      const letterSpacingRaw = wordLetterSpacings[key] ?? (parseFloat(String(details.letterSpacing ?? 0)) || 0);
      const letterSpacing = letterSpacingRaw !== 0 ? letterSpacingRaw : mode === "retroPixel" ? 2 : 0;
      const resolvedText = applyTextTransform(word.text);
      const baseOpacity = resolveWordOpacity({
        mode,
        isActive: word.isActive,
        isAppeared: word.isAppeared,
        animOpacity: anim.opacity,
        inactiveWordOpacity: wordBehavior?.inactiveWordOpacity
      });
      const opacityRaw = wordOpacities[key] ?? baseOpacity;
      const opacity = typeof opacityRaw === "string" ? parseFloat(opacityRaw) || baseOpacity : opacityRaw;
      resolved.push({
        index: word.index,
        text: resolvedText,
        startMs: word.startMs,
        endMs: word.endMs,
        lineIndex: word.lineIndex,
        positionInLine: word.positionInLine,
        lineWordCount: word.lineWordCount,
        x: 0,
        y: 0,
        // Width includes letter-spacing on every character (CSS letter-spacing
        // applies after each char, including the last) — mirrors native
        // layout_caption_ts_parity: measure(text) + ls * char_count.
        width: resolvedText.length * fontSize * 0.6 + resolvedText.length * letterSpacing,
        height: lineHeightFor(fontSize),
        isActive: word.isActive,
        isAppeared: word.isAppeared,
        isKeyword,
        isPower: word.isPower,
        fillColor,
        opacity,
        fontSize,
        fontWeight,
        fontFamily,
        fontStyle,
        letterSpacing,
        lineHeight: lineHeightFor(fontSize),
        wordSpacing: 0,
        textAlign: line.alignment ?? "center",
        textShadow: word.textShadow,
        stroke: word.stroke,
        gradient: word.gradient,
        animationState: anim
      });
    }
  }
  const lineHeights = layout.lines.map(
    (line) => line.words.length > 0 ? resolved[line.words[0].index].height : 0
  );
  const totalHeight = lineHeights.reduce((sum, h) => sum + h, 0);
  const boxWidth = Number(details.width) > 0 ? Number(details.width) : canvasWidth;
  const boxHeight = totalHeight;
  const boxX = placement?.x ?? 0;
  const boxY = placement?.y ?? 0;
  const anchorX = placement?.anchorX ?? 0.5;
  const anchorY = placement?.anchorY ?? 0.5;
  const lineMetrics = [];
  let cursor = 0;
  const clipFontSize = details.fontSize ?? 32;
  const spaceAdvance = clipFontSize * 0.6;
  const wordSpacingExtra = typeof details.wordSpacing === "number" ? details.wordSpacing : parseFloat(String(details.wordSpacing ?? 0)) || 0;
  for (const line of layout.lines) {
    const lineWords = resolved.slice(cursor, cursor + line.words.length);
    cursor += line.words.length;
    const gapSum = (spaceAdvance + wordSpacingExtra) * Math.max(0, lineWords.length - 1);
    const lineWidth = lineWords.reduce((sum, w) => sum + w.width, 0) + gapSum;
    let x = 0;
    switch (line.alignment) {
      case "center":
        x = (boxWidth - lineWidth) / 2;
        break;
      case "right":
        x = boxWidth - lineWidth;
        break;
      default:
        x = 0;
    }
    const first = lineWords[0];
    const startY = first ? first.lineIndex * first.height : 0;
    lineMetrics.push({
      lineIndex: first?.lineIndex ?? 0,
      height: first?.height ?? 0,
      width: lineWidth,
      startX: x,
      startY,
      wordCount: lineWords.length
    });
    for (const w of lineWords) {
      w.x = boxX + x + w.width / 2;
      w.y = boxY + w.lineIndex * w.height + w.height / 2;
      x += w.width + spaceAdvance + wordSpacingExtra;
    }
  }
  const contentBounds = {
    x0: boxX,
    y0: boxY,
    x1: boxX + boxWidth,
    y1: boxY + boxHeight
  };
  const baseline = boxY + (lineMetrics[0]?.height ?? 0) * 0.8;
  const layoutBase = {
    version: LAYOUT_VERSION,
    boxWidth,
    boxHeight,
    baseline,
    contentBounds,
    pivot: {
      x: boxX + anchorX * boxWidth,
      y: boxY + anchorY * boxHeight
    },
    lineMetrics,
    lineCount: lineMetrics.length,
    wordCount: resolved.length
  };
  const layoutResult = {
    ...layoutBase,
    layoutHash: computeLayoutHash(layoutBase, resolved)
  };
  return {
    words: resolved,
    layoutMode: layout.layoutMode,
    animationDuration,
    perWordStaggerMs,
    layout: layoutResult
  };
}
function withAlpha(color, opacity) {
  if (opacity >= 1) return color;
  const clamped = Math.max(0, Math.min(1, opacity));
  return { r: color.r, g: color.g, b: color.b, a: Math.round(color.a * clamped) };
}
function resolvedWordToCanonical(word, clip) {
  const details = clip.details;
  const animationKey = details.animation ?? "none";
  const animationDurationSec = (details.animationDuration ?? 200) / 1e3;
  const perWordStaggerMs = details.perWordStaggerMs ?? 0;
  const anim = word.animationState;
  const kind = animationKindFor(animationKey);
  const progress = anim.progress;
  const textDecoration = details.textDecoration ?? "none";
  const underline = textDecoration.includes("underline");
  const strikethrough = textDecoration.includes("line-through");
  let stroke = void 0;
  const effects = details.effects;
  const strokeObj = effects?.stroke;
  if (strokeObj?.enabled) {
    const layers = strokeObj.layers;
    const layer0 = layers?.[0];
    if (layer0) {
      stroke = {
        width: layer0.width ?? 1,
        color: withAlpha(
          parseColor(layer0.color ?? "#000000"),
          layer0.opacity ?? 1
        )
      };
    }
  }
  if (!stroke) {
    const bw = details.borderWidth ?? 0;
    if (bw > 0) {
      stroke = {
        width: bw,
        color: parseColor(details.borderColor ?? "#000000")
      };
    }
  }
  let shadow = void 0;
  const boxShadow2 = details.boxShadow2;
  if (boxShadow2?.enabled) {
    shadow = {
      x: boxShadow2.x ?? 0,
      y: boxShadow2.y ?? 0,
      blur: boxShadow2.blur ?? 0,
      color: withAlpha(
        parseColor(boxShadow2.color ?? "#000000"),
        boxShadow2.opacity ?? 1
      )
    };
  }
  if (!shadow) {
    const boxShadow = details.boxShadow;
    if (boxShadow) {
      shadow = {
        x: boxShadow.x ?? 0,
        y: boxShadow.y ?? 0,
        blur: boxShadow.blur ?? 0,
        color: parseColor(boxShadow.color ?? "#000000")
      };
    }
  }
  let glow = void 0;
  const glowObj = details.glow;
  if (glowObj?.enabled) {
    glow = {
      amount: glowObj.opacity ?? 1,
      radius: glowObj.blur ?? 18,
      color: parseColor(glowObj.color ?? "#c4b5fd")
    };
  }
  if (!glow && effects?.glow) {
    const glowEffect = effects.glow;
    if (glowEffect.enabled) {
      const layers = glowEffect.layers;
      const layer0 = layers?.[0];
      if (layer0) {
        glow = {
          amount: layer0.opacity ?? 1,
          radius: layer0.blur ?? 18,
          color: parseColor(layer0.color ?? "#ffffff")
        };
      }
    }
  }
  let fillGradient = void 0;
  const tg = details.textGradient;
  if (tg?.enabled) {
    const stopsArr = tg.stops;
    const stops = stopsArr && stopsArr.length > 0 ? stopsArr.map((s) => ({
      position: s.position ?? 0,
      color: parseColor(s.color ?? "#ffffff")
    })) : [
      { position: 0, color: parseColor(tg.colorA ?? "#ffffff") },
      { position: 1, color: parseColor(tg.colorB ?? "#c4b5fd") }
    ];
    fillGradient = {
      angle: tg.angle ?? 90,
      stops
    };
  }
  let backgroundGradient = void 0;
  const boxGradientType = details.boxGradientType;
  if (boxGradientType) {
    backgroundGradient = {
      angle: details.boxGradientAngle ?? 90,
      stops: [
        { position: 0, color: parseColor(details.boxGradientColorA ?? "#000000") },
        { position: 1, color: parseColor(details.boxGradientColorB ?? "#000000") }
      ]
    };
  }
  const boxEnabled = details.boxBackgroundEnabled === true;
  const boxOverrides = details.wordBoxes ?? details.wordBackgrounds;
  const wo = boxOverrides?.[String(word.index)];
  const boxColorRaw = wo?.color ?? (boxEnabled ? details.boxColor ?? "transparent" : void 0) ?? (details.backgroundColor ?? void 0);
  const boxBackgroundOn = !!boxColorRaw && boxColorRaw !== "transparent" && (boxEnabled || wo !== void 0);
  const boxBackgroundColor = boxBackgroundOn ? boxColorRaw : void 0;
  const boxBackgroundOpacity = wo?.opacity ?? details.boxOpacity ?? details.backgroundOpacity ?? void 0;
  const boxRadiusVal = wo?.radius ?? details.boxRadius ?? details.borderRadius ?? void 0;
  const boxPadVal = wo?.padding ?? details.boxPaddingX ?? details.boxPaddingY ?? details.padding ?? details.containerPaddingX ?? details.containerPaddingY;
  const boxBorderWidth = wo?.borderWidth ?? details.boxBorderWidth;
  const boxBorderColor = wo?.borderColor ?? details.boxBorderColor ?? "#ffffff";
  const input = {
    index: word.index,
    text: word.text,
    startMs: word.startMs,
    endMs: word.endMs,
    x: word.x,
    y: word.y,
    width: word.width,
    height: word.height,
    lineIndex: word.lineIndex,
    positionInLine: word.positionInLine,
    lineWordCount: word.lineWordCount,
    fontFamily: word.fontFamily,
    fontSize: word.fontSize,
    fontWeight: word.fontWeight,
    fontStyle: word.fontStyle,
    letterSpacing: word.letterSpacing,
    lineHeight: word.lineHeight,
    wordSpacing: word.wordSpacing,
    textAlign: word.textAlign,
    underline,
    strikethrough,
    fillColor: word.fillColor,
    fillGradient,
    backgroundGradient,
    stroke,
    shadow,
    glow,
    backgroundColor: boxBackgroundColor,
    backgroundOpacity: boxBackgroundOpacity,
    borderRadius: boxRadiusVal,
    padding: boxPadVal,
    border: boxBorderWidth && boxBorderWidth > 0 ? { width: boxBorderWidth, color: parseColor(boxBorderColor ?? "#ffffff") } : void 0,
    isActive: word.isActive,
    isAppeared: word.isAppeared,
    isKeyword: word.isKeyword,
    isPower: word.isPower,
    opacity: word.opacity,
    rotationDeg: 0,
    scale: anim.scale,
    offsetX: anim.translateX,
    offsetY: anim.translateY,
    skewXDeg: 0,
    skewYDeg: 0,
    anchorX: 0.5,
    anchorY: 0.5,
    blur: anim.blur,
    animation: kind === "none" ? null : {
      kind,
      name: animationKey === "none" ? null : animationKey,
      phase: anim.isActive ? "in" : "loop",
      progress,
      easing: "ease-out",
      delayMs: perWordStaggerMs * word.index,
      durationMs: animationDurationSec * 1e3,
      order: word.positionInLine
    },
    animOutput: {
      opacity: anim.opacity,
      offsetX: anim.translateX,
      offsetY: anim.translateY,
      scale: anim.scale,
      rotationDeg: 0,
      blur: anim.blur
    }
  };
  return serializeCanonicalWord(input);
}

// src/features/editor/render/shared/caption-box-style.ts
function applyOpacityToColor(color, opacity) {
  if (!color || opacity >= 1) return color;
  if (color.startsWith("#") && color.length === 7) {
    const r = parseInt(color.slice(1, 3), 16);
    const g = parseInt(color.slice(3, 5), 16);
    const b = parseInt(color.slice(5, 7), 16);
    return `rgba(${r}, ${g}, ${b}, ${opacity})`;
  }
  return color;
}
function buildCaptionBoxStyle(inputs) {
  const {
    enabled,
    fillType,
    solidColor,
    solidOpacity,
    gradientColorA,
    gradientColorB,
    gradientAngle,
    gradientType,
    padX,
    padY,
    radiusTL,
    radiusTR,
    radiusBR,
    radiusBL,
    blur,
    borderWidth,
    borderColor,
    shadow,
    scale = 1
  } = inputs;
  if (!enabled) return {};
  const rounded = (v) => scale === 1 ? v : Math.max(1, Math.round(v * scale));
  let backgroundColor;
  if (fillType === "glass") {
    backgroundColor = `rgba(255, 255, 255, ${solidOpacity * 0.15})`;
  } else if (fillType === "solid") {
    backgroundColor = solidColor && solidColor !== "transparent" ? applyOpacityToColor(solidColor, solidOpacity) : void 0;
  }
  const gradientOn = fillType === "gradient" && (gradientColorA || gradientColorB);
  const backgroundImage = gradientOn && gradientColorA && gradientColorB ? gradientType === "radial" ? `radial-gradient(circle, ${gradientColorA}, ${gradientColorB})` : `linear-gradient(${gradientAngle ?? 90}deg, ${gradientColorA}, ${gradientColorB})` : void 0;
  const boxShadow = shadow?.enabled ? `${shadow.x ?? 0}px ${shadow.y ?? 0}px ${shadow.blur ?? 0}px ${applyOpacityToColor(
    shadow.color ?? "#000000",
    shadow.opacity ?? 1
  )}` : void 0;
  const blurOn = blur > 0 || fillType === "glass";
  const backdropFilter = blurOn ? `blur(${fillType === "glass" ? Math.max(blur, 12) : blur}px)` : void 0;
  return {
    backgroundColor,
    backgroundImage,
    boxShadow,
    backdropFilter,
    WebkitBackdropFilter: backdropFilter,
    borderRadius: `${rounded(radiusTL)}px ${rounded(radiusTR)}px ${rounded(
      radiusBR
    )}px ${rounded(radiusBL)}px`,
    border: borderWidth && borderWidth > 0 ? `${borderWidth}px solid ${borderColor ?? "#ffffff"}` : void 0,
    padding: padX > 0 || padY > 0 ? `${rounded(padY)}px ${rounded(padX)}px` : void 0
  };
}

// src/features/editor/render/shared/evaluation-cache.ts
var EvaluationCache = class {
  constructor() {
    this.cache = /* @__PURE__ */ new Map();
    this.hits = 0;
    this.misses = 0;
  }
  static key(clipId, clipRevision, timeMs, evalVersion) {
    return `${clipId}:${clipRevision ?? "none"}:${timeMs}:${evalVersion}`;
  }
  get(key) {
    const result = this.cache.get(key);
    if (result) {
      this.hits++;
      return result;
    }
    this.misses++;
    return null;
  }
  set(key, result) {
    this.cache.set(key, result);
  }
  invalidateClip(clipId) {
    for (const k of this.cache.keys()) {
      if (k.startsWith(clipId + ":")) this.cache.delete(k);
    }
  }
  invalidateAll() {
    this.cache.clear();
  }
  stats() {
    const total = this.hits + this.misses;
    return {
      size: this.cache.size,
      hits: this.hits,
      misses: this.misses,
      ratio: total > 0 ? this.hits / total : 0
    };
  }
};

// src/features/editor/render/shared/preview-evaluation.ts
function applyOpacityToColor2(color, opacity) {
  if (opacity === void 0 || opacity === null) return color;
  const o = Math.max(0, Math.min(1, Number(opacity)));
  if (color.startsWith("#")) {
    const hex = color.slice(1);
    const expanded = hex.length === 3 ? hex.split("").map((c) => c + c).join("") : hex;
    if (expanded.length !== 6) return color;
    const r = parseInt(expanded.slice(0, 2), 16);
    const g = parseInt(expanded.slice(2, 4), 16);
    const b = parseInt(expanded.slice(4, 6), 16);
    return `rgba(${r}, ${g}, ${b}, ${o})`;
  }
  if (color.startsWith("rgb(")) {
    return color.replace("rgb(", "rgba(").replace(")", `, ${o})`);
  }
  if (color.startsWith("rgba(")) {
    return color.replace(/,[\s]*[0-9.]+\)$/, `, ${o})`);
  }
  return color;
}
function cubicBezierLocal(t, p1x, p1y, p2x, p2y) {
  const cx = 3 * p1x;
  const bx = 3 * (p2x - p1x) - cx;
  const ax = 1 - cx - bx;
  const cy = 3 * p1y;
  const by = 3 * (p2y - p1y) - cy;
  const ay = 1 - cy - by;
  const sampleCurveX = (tt) => ((ax * tt + bx) * tt + cx) * tt;
  const sampleCurveDerivativeX = (tt) => (3 * ax * tt + 2 * bx) * tt + cx;
  const solveCurveX = (x) => {
    let t2 = x;
    for (let i = 0; i < 8; i++) {
      const x2 = sampleCurveX(t2) - x;
      if (Math.abs(x2) < 1e-6) break;
      const d2 = sampleCurveDerivativeX(t2);
      if (Math.abs(d2) < 1e-12) break;
      t2 -= x2 / d2;
    }
    return t2;
  };
  const solvedT = solveCurveX(t);
  return ((ay * solvedT + by) * solvedT + cy) * solvedT;
}
function evaluatePresetLocal(presetId, _params, u) {
  const t = Math.max(0, Math.min(1, u));
  if (t <= 0) return 0;
  if (t >= 1) return 1;
  switch (presetId) {
    case "quadIn":
      return Math.pow(t, 2);
    case "quadOut":
      return 1 - Math.pow(1 - t, 2);
    case "quadInOut":
      return t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;
    case "cubicIn":
      return Math.pow(t, 3);
    case "cubicOut":
      return 1 - Math.pow(1 - t, 3);
    case "cubicInOut":
      return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
    case "quartIn":
      return Math.pow(t, 4);
    case "quartOut":
      return 1 - Math.pow(1 - t, 4);
    case "quartInOut":
      return t < 0.5 ? 8 * t * t * t * t : 1 - Math.pow(-2 * t + 2, 4) / 2;
    case "quintIn":
      return Math.pow(t, 5);
    case "quintOut":
      return 1 - Math.pow(1 - t, 5);
    case "quintInOut":
      return t < 0.5 ? 16 * t * t * t * t * t : 1 - Math.pow(-2 * t + 2, 5) / 2;
    case "sineIn":
      return 1 - Math.cos(t * Math.PI / 2);
    case "sineOut":
      return Math.sin(t * Math.PI / 2);
    case "sineInOut":
      return -(Math.cos(Math.PI * t) - 1) / 2;
    case "expoIn":
      return t === 0 ? 0 : Math.pow(2, 10 * t - 10);
    case "expoOut":
      return t === 1 ? 1 : 1 - Math.pow(2, -10 * t);
    case "expoInOut": {
      if (t === 0) return 0;
      if (t === 1) return 1;
      return t < 0.5 ? Math.pow(2, 20 * t - 10) / 2 : (2 - Math.pow(2, -20 * t + 10)) / 2;
    }
    case "circOut":
      return Math.sqrt(1 - Math.pow(t - 1, 2));
    case "ease":
      return cubicBezierLocal(t, 0.25, 0.1, 0.25, 1);
    case "easeIn":
      return cubicBezierLocal(t, 0.42, 0, 1, 1);
    case "easeOut":
      return cubicBezierLocal(t, 0, 0, 0.58, 1);
    case "easeInOut":
      return cubicBezierLocal(t, 0.42, 0, 0.58, 1);
    case "snappy":
      return cubicBezierLocal(t, 0.22, 1, 0.36, 1);
    case "backIn":
      return t * t * ((1.70158 + 1) * t - 1.70158);
    case "backOut": {
      const tt = t - 1;
      return tt * tt * ((1.70158 + 1) * tt + 1.70158) + 1;
    }
    case "backInOut": {
      const s1 = 1.70158 * 1.525;
      if (t < 0.5) {
        const tt2 = t * 2;
        return tt2 * tt2 * ((s1 + 1) * tt2 - s1) / 2;
      }
      const tt = t * 2 - 2;
      return (tt * tt * ((s1 + 1) * tt + s1) + 2) / 2;
    }
    case "overshoot": {
      const tt = t - 1;
      return tt * tt * ((1.2 + 1) * tt + 1.2) + 1;
    }
    case "elastic":
    case "elasticOut": {
      if (t <= 0) return 0;
      if (t >= 1) return 1;
      const p2 = 0.3 * (2 / 2.5), s = p2 / 4, decay = Math.exp(-2 * t * 1.2);
      const base = 1 * Math.pow(2, -10 * t) * Math.sin((t - s) * (2 * Math.PI) / p2) + 1;
      return decay * base + (1 - decay) * t;
    }
    case "elasticIn": {
      const out = (() => {
        const tt = 1 - t;
        if (tt <= 0) return 0;
        if (tt >= 1) return 1;
        const p2 = 0.3 * (2 / 2.5), s = p2 / 4, decay = Math.exp(-2 * tt * 1.2);
        const base = 1 * Math.pow(2, -10 * tt) * Math.sin((tt - s) * (2 * Math.PI) / p2) + 1;
        return decay * base + (1 - decay) * tt;
      })();
      return 1 - out;
    }
    case "bounceOut": {
      const n1 = 7.5625, d1 = 2.75;
      let tt = t;
      if (tt < 1 / d1) return n1 * tt * tt;
      if (tt < 2 / d1) {
        tt -= 1.5 / d1;
        return n1 * tt * tt + 0.75;
      }
      if (tt < 2.5 / d1) {
        tt -= 2.25 / d1;
        return n1 * tt * tt + 0.9375;
      }
      tt -= 2.625 / d1;
      return n1 * tt * tt + 0.984375;
    }
    case "bounceIn": {
      const n1 = 7.5625, d1 = 2.75;
      const fn = (tt) => {
        if (tt < 1 / d1) return n1 * tt * tt;
        if (tt < 2 / d1) {
          const x2 = tt - 1.5 / d1;
          return n1 * x2 * x2 + 0.75;
        }
        if (tt < 2.5 / d1) {
          const x2 = tt - 2.25 / d1;
          return n1 * x2 * x2 + 0.9375;
        }
        const x = tt - 2.625 / d1;
        return n1 * x * x + 0.984375;
      };
      return 1 - fn(1 - t);
    }
    case "bounceInOut": {
      const n1 = 7.5625, d1 = 2.75;
      const bo = (tt) => {
        if (tt < 1 / d1) return n1 * tt * tt;
        if (tt < 2 / d1) {
          const x2 = tt - 1.5 / d1;
          return n1 * x2 * x2 + 0.75;
        }
        if (tt < 2.5 / d1) {
          const x2 = tt - 2.25 / d1;
          return n1 * x2 * x2 + 0.9375;
        }
        const x = tt - 2.625 / d1;
        return n1 * x * x + 0.984375;
      };
      const bi = (tt) => 1 - bo(1 - tt);
      if (t < 0.5) return bi(t * 2) / 2;
      return bo(t * 2 - 1) / 2 + 0.5;
    }
    case "spring": {
      const p2 = 0.3 * (2 / (170 / 70)), s = p2 / 4, decay = Math.exp(-(12 / 6) * t * 1.2);
      if (t <= 0) return 0;
      if (t >= 1) return 1;
      const base = Math.pow(2, -10 * t) * Math.sin((t - s) * (2 * Math.PI) / p2) + 1;
      return decay * base + (1 - decay) * t;
    }
    case "linear":
    default:
      return t;
  }
}
function segmentProgressLocal(k0, k1, u) {
  const raw = k0.outgoingInterpolation ?? k0.interpolation ?? "linear";
  const mode = String(raw);
  switch (mode) {
    case "hold":
    case "step":
      return 0;
    case "bezier": {
      const outH = k0.outHandle ?? k0.handles?.out ?? [0.42, 0];
      const inH = k1.inHandle ?? k0.handles?.in ?? [0.58, 1];
      return cubicBezierLocal(u, outH[0], outH[1], inH[0], inH[1]);
    }
    case "preset": {
      const pid = k0.presetId;
      const pp = k0.presetParams;
      return evaluatePresetLocal(pid, pp, u);
    }
    case "ease-in":
      return cubicBezierLocal(u, 0.42, 0, 1, 1);
    case "ease-out":
      return cubicBezierLocal(u, 0, 0, 0.58, 1);
    case "ease-in-out":
      return cubicBezierLocal(u, 0.42, 0, 0.58, 1);
    case "ease":
      return cubicBezierLocal(u, 0.25, 0.1, 0.25, 1);
    default:
      return u;
  }
}
function interpolateKeyframes(keyframes, timeMs, defaultValue) {
  if (keyframes.length === 0) return defaultValue;
  const toNumber = (v) => typeof v === "number" ? v : Number(v) || 0;
  let prev = keyframes[0];
  let next = keyframes[keyframes.length - 1];
  for (let i = 0; i < keyframes.length; i++) {
    const kf = keyframes[i];
    if (kf.time <= timeMs) {
      prev = kf;
      next = keyframes[i + 1] ?? kf;
    }
    if (kf.time > timeMs) {
      next = kf;
      break;
    }
  }
  if (timeMs >= next.time) return toNumber(next.value);
  if (timeMs <= prev.time) return toNumber(prev.value);
  const rawMode = prev.outgoingInterpolation ?? prev.interpolation ?? "linear";
  if (String(rawMode) === "hold" || String(rawMode) === "step") return toNumber(prev.value);
  const t = (timeMs - prev.time) / (next.time - prev.time);
  const yRaw = segmentProgressLocal(prev, next, t);
  const y = Number.isFinite(yRaw) ? yRaw : t;
  return toNumber(prev.value) + (toNumber(next.value) - toNumber(prev.value)) * y;
}
function evaluateTypography(details) {
  const effects = details.effects;
  const boxShadow = details.boxShadow;
  const glow = details.glow;
  const textShadows = [];
  if (effects?.shadow?.enabled) {
    for (const l of effects.shadow.layers ?? []) {
      if (l.enabled === false) continue;
      const color = applyOpacityToColor2(l.color ?? "#000000", l.opacity ?? 0.5);
      textShadows.push(`${l.x}px ${l.y}px ${l.blur}px ${color}`);
    }
  } else if (boxShadow) {
    textShadows.push(
      `${boxShadow.x}px ${boxShadow.y}px ${boxShadow.blur}px ${boxShadow.color}`
    );
  }
  if (effects?.glow?.enabled) {
    for (const l of effects.glow.layers ?? []) {
      if (l.enabled === false) continue;
      const intensity = l.intensity ?? 1;
      const r = l.blur * intensity + (l.spread ?? 0);
      const color = applyOpacityToColor2(l.color ?? "#FFFFFF", l.opacity ?? 1);
      textShadows.push(
        `0 0 ${r}px ${color}, 0 0 ${r * 0.5}px ${color}`
      );
    }
  } else if (glow?.enabled) {
    textShadows.push(
      `0 0 ${glow.blur ?? 18}px ${applyOpacityToColor2(glow.color ?? "#c4b5fd", glow.opacity ?? 1)}`
    );
  }
  let strokeColor = "transparent";
  let strokeWidth = 0;
  if (effects?.stroke?.enabled) {
    for (const l of effects.stroke.layers ?? []) {
      if (l.enabled === false) continue;
      strokeColor = applyOpacityToColor2(l.color ?? "#000000", l.opacity ?? 1);
      strokeWidth = l.width;
      break;
    }
  } else if (details.borderWidth > 0) {
    strokeColor = details.borderColor || "transparent";
    strokeWidth = details.borderWidth;
  }
  const gradient = details.textGradient;
  const gradientBackground = gradient?.gradient || (gradient?.type === "radial" ? `radial-gradient(circle, ${gradient.colorA || "#ffffff"}, ${gradient.colorB || "#c4b5fd"})` : `linear-gradient(${gradient?.angle ?? 90}deg, ${gradient?.colorA || "#ffffff"}, ${gradient?.colorB || "#c4b5fd"})`);
  const useBoxBackground = Boolean(details.boxBackgroundEnabled);
  const boxColor = details.boxColor;
  const boxOpacity = details.boxOpacity !== void 0 ? Number(details.boxOpacity) : 0.8;
  const boxPadX = details.boxPaddingX ?? 16;
  const boxPadY = details.boxPaddingY ?? 16;
  const boxRadius = details.boxRadius ?? 8;
  const boxRadiusTL = details.boxRadiusTL ?? boxRadius;
  const boxRadiusTR = details.boxRadiusTR ?? boxRadius;
  const boxRadiusBL = details.boxRadiusBL ?? boxRadius;
  const boxRadiusBR = details.boxRadiusBR ?? boxRadius;
  const boxBlur = details.boxBlur ?? 0;
  const boxBorderWidth = details.boxBorderWidth ?? 0;
  const boxBorderColor = details.boxBorderColor ?? "#ffffff";
  const boxStyle = buildCaptionBoxStyle({
    enabled: useBoxBackground,
    fillType: details.boxStyle ?? "solid",
    solidColor: boxColor ?? "",
    solidOpacity: boxOpacity,
    gradientColorA: details.boxGradientColorA,
    gradientColorB: details.boxGradientColorB,
    gradientAngle: details.boxGradientAngle,
    gradientType: details.boxGradientType,
    padX: boxPadX,
    padY: boxPadY,
    radiusTL: boxRadiusTL,
    radiusTR: boxRadiusTR,
    radiusBR: boxRadiusBR,
    radiusBL: boxRadiusBL,
    blur: boxBlur,
    borderWidth: boxBorderWidth,
    borderColor: boxBorderColor,
    shadow: details.boxShadow2
  });
  const boxStyleAny = boxStyle;
  return {
    fontFamily: details.fontFamily || "Inter",
    fontWeight: details.fontWeight || "normal",
    fontStyle: details.fontStyle || "normal",
    fontSize: details.fontSize || "16px",
    lineHeight: details.lineHeight || "normal",
    letterSpacing: details.letterSpacing || "normal",
    wordSpacing: details.wordSpacing || "normal",
    textAlign: details.textAlign || "left",
    color: details.color || "#000000",
    textShadow: textShadows.join(", "),
    WebkitTextStroke: strokeWidth ? `${strokeWidth}px ${strokeColor}` : "none",
    paintOrder: "stroke fill",
    textTransform: details.textTransform || "none",
    wordWrap: details.wordWrap || "break-word",
    wordBreak: details.wordBreak || "normal",
    direction: details.direction || "ltr",
    writingMode: details.writingMode || "horizontal-tb",
    maxWidth: details.maxWidth || details.width || 600,
    textDecoration: details.textDecoration || "none",
    backgroundImage: gradient?.enabled ? gradientBackground : boxStyleAny.backgroundImage,
    backgroundClip: gradient?.enabled ? "text" : void 0,
    WebkitBackgroundClip: gradient?.enabled ? "text" : void 0,
    WebkitTextFillColor: gradient?.enabled ? "transparent" : void 0,
    padding: boxStyleAny.padding,
    backgroundColor: boxStyleAny.backgroundColor,
    borderRadius: boxStyleAny.borderRadius,
    border: boxStyleAny.border,
    boxShadow: boxStyleAny.boxShadow,
    backdropFilter: boxStyleAny.backdropFilter,
    WebkitBackdropFilter: boxStyleAny.WebkitBackdropFilter
  };
}
function evaluateTransform(clip, canvasWidth, canvasHeight, timeMs, snapshot) {
  const transform = clip.transform;
  let x = transform.x;
  let y = transform.y;
  let scaleX = transform.scaleX;
  let scaleY = transform.scaleY;
  let rotate = transform.rotate;
  let anchorX = transform.anchorX ?? 0.5;
  let anchorY = transform.anchorY ?? 0.5;
  const keyframes = snapshot.keyframesByClip[clip.id];
  if (keyframes) {
    if (keyframes.x) {
      x = interpolateKeyframes(keyframes.x.keyframes, timeMs, keyframes.x.defaultValue);
    }
    if (keyframes.y) {
      y = interpolateKeyframes(keyframes.y.keyframes, timeMs, keyframes.y.defaultValue);
    }
    if (keyframes.scaleX) {
      scaleX = interpolateKeyframes(keyframes.scaleX.keyframes, timeMs, keyframes.scaleX.defaultValue);
    }
    if (keyframes.scaleY) {
      scaleY = interpolateKeyframes(keyframes.scaleY.keyframes, timeMs, keyframes.scaleY.defaultValue);
    }
    if (keyframes.rotate) {
      rotate = interpolateKeyframes(keyframes.rotate.keyframes, timeMs, keyframes.rotate.defaultValue);
    }
    if (keyframes.anchorX) {
      anchorX = interpolateKeyframes(keyframes.anchorX.keyframes, timeMs, keyframes.anchorX.defaultValue);
    }
    if (keyframes.anchorY) {
      anchorY = interpolateKeyframes(keyframes.anchorY.keyframes, timeMs, keyframes.anchorY.defaultValue);
    }
  }
  const box = resolveClipBox(clip, canvasWidth, canvasHeight);
  return {
    x,
    y,
    width: box.width,
    height: box.height,
    scaleX,
    scaleY,
    rotate,
    anchorX,
    anchorY
  };
}
function evaluateEffects(clip, timeMs, snapshot) {
  const details = clip.details;
  const blur = details.blur ?? 0;
  const brightness = details.brightness ?? 100;
  const contrast = details.contrast ?? 100;
  const saturation = details.saturation ?? 100;
  const baseFilter = `blur(${blur}px) brightness(${brightness}%) contrast(${contrast}%) saturate(${saturation}%)`;
  const appliedEffects = clip.appliedEffects ?? [];
  const effectResult = buildEffectStyle(appliedEffects);
  const combinedFilters = [baseFilter, effectResult.filter].filter(Boolean).join(" ");
  let opacity = clip.transform.opacity;
  const keyframes = snapshot.keyframesByClip[clip.id];
  if (keyframes?.opacity) {
    opacity = interpolateKeyframes(
      keyframes.opacity.keyframes,
      timeMs,
      keyframes.opacity.defaultValue
    );
  }
  let clipPath = "none";
  const cropLeft = Number(details.cropLeft ?? 0) * 100;
  const cropRight = Number(details.cropRight ?? 0) * 100;
  const cropTop = Number(details.cropTop ?? 0) * 100;
  const cropBottom = Number(details.cropBottom ?? 0) * 100;
  if (cropLeft || cropRight || cropTop || cropBottom) {
    clipPath = `inset(${cropTop}% ${cropRight}% ${cropBottom}% ${cropLeft}%)`;
  }
  return {
    effects: { filter: effectResult.filter, style: effectResult.style },
    filter: combinedFilters,
    opacity,
    clipPath
  };
}
function evaluateClipAtTime(clip, timeMs, snapshot) {
  const canvasWidth = snapshot.width;
  const canvasHeight = snapshot.height;
  const transform = evaluateTransform(clip, canvasWidth, canvasHeight, timeMs, snapshot);
  const { effects, filter, opacity, clipPath } = evaluateEffects(clip, timeMs, snapshot);
  const isTextType = clip.type === "text" || clip.type === "caption";
  const typography = isTextType ? evaluateTypography(clip.details) : null;
  return {
    transform,
    typography,
    effects,
    opacity,
    filter,
    clipPath
  };
}
var sceneCache = new EvaluationCache();
function evaluateSceneAtTime(input, timeMs) {
  const trackOrder = input.getTrackOrder();
  const activeClips = input.getActiveClips(timeMs);
  const evaluatedClips = activeClips.map((clip, index) => {
    const clipRev = input.sceneRevision.clips.get(clip.id);
    const key = EvaluationCache.key(clip.id, clipRev, timeMs, EVALUATOR_VERSION);
    const cached = sceneCache.get(key);
    if (cached) return cached;
    const evaluated = evaluateClipCanonical(clip, timeMs, input, index, trackOrder);
    sceneCache.set(key, evaluated);
    return evaluated;
  });
  const audioGraph = buildAudioGraph(evaluatedClips);
  return {
    version: EVALUATOR_VERSION,
    revision: input.sceneRevision,
    timeMs,
    fps: input.fps,
    width: input.width,
    height: input.height,
    background: input.background,
    clips: evaluatedClips,
    audioGraph
  };
}
function evaluateClipCanonical(clip, timeMs, input, zIndex, trackOrder) {
  const trackIndex = trackOrder.get(clip.trackId) ?? 0;
  const adaptedSnapshot = {
    id: "",
    name: "",
    version: 1,
    evaluatorVersion: EVALUATOR_VERSION,
    sceneRevision: 0,
    fps: input.fps,
    width: input.width,
    height: input.height,
    durationMs: 0,
    startFrame: 0,
    endFrame: 0,
    totalFrames: 0,
    background: input.background,
    tracks: [],
    clips: [],
    transitions: [],
    keyframesByClip: {},
    fonts: [],
    globalGrading: input.globalGrading
  };
  const evaluation = evaluateClipAtTime(
    clip,
    timeMs,
    adaptedSnapshot
  );
  const effects = {
    steps: (clip.appliedEffects ?? []).filter((e) => e.enabled).map((e, i) => ({
      kind: e.kind,
      order: i,
      params: e.params,
      execution: "css",
      apply: () => {
      }
    }))
  };
  const crop = evaluateCrop(clip);
  const compositing = {
    opacity: evaluation.opacity,
    blendMode: "normal"
  };
  const resolvedRenderStyle = buildResolvedRenderStyle(evaluation);
  const media = evaluateMedia(clip);
  const captionCanvasW = evaluation.transform.width;
  const captionCanvasH = evaluation.transform.height;
  const captionLayout = clip.type === "caption" ? evaluateCaptionLayout(clip, timeMs, captionCanvasW, captionCanvasH) : null;
  const wordEvaluation = clip.type === "caption" ? evaluateCaptionWordAtTime(clip, timeMs, input.fps, captionCanvasW, captionCanvasH, {
    x: evaluation.transform.x,
    y: evaluation.transform.y,
    anchorX: evaluation.transform.anchorX,
    anchorY: evaluation.transform.anchorY
  }) : null;
  const canonicalWords = wordEvaluation && wordEvaluation.words.length > 0 ? wordEvaluation.words.map((w) => resolvedWordToCanonical(w, clip)) : null;
  return {
    clipId: clip.id,
    type: clip.type,
    visible: true,
    zIndex: zIndex + trackIndex * 1e3,
    transform: evaluation.transform,
    compositing,
    effects,
    crop,
    typography: evaluation.typography,
    captionLayout,
    captionLayoutResult: wordEvaluation ? wordEvaluation.layout : null,
    canonicalWords,
    media,
    resolvedRenderStyle,
    transitionOpacity: 1
  };
}
function evaluateCrop(clip) {
  const details = clip.details;
  const cropLeft = Number(details.cropLeft ?? 0) * 100;
  const cropRight = Number(details.cropRight ?? 0) * 100;
  const cropTop = Number(details.cropTop ?? 0) * 100;
  const cropBottom = Number(details.cropBottom ?? 0) * 100;
  if (!cropLeft && !cropRight && !cropTop && !cropBottom) return null;
  return {
    top: cropTop,
    right: cropRight,
    bottom: cropBottom,
    left: cropLeft,
    asClipPath: `inset(${cropTop}% ${cropRight}% ${cropBottom}% ${cropLeft}%)`
  };
}
function evaluateMedia(clip) {
  if (clip.type !== "video" && clip.type !== "image") return null;
  const details = clip.details;
  return {
    src: details.src ?? null,
    trimFrom: clip.trim.from,
    trimTo: clip.trim.to
  };
}
function parseCssFilters(filterString) {
  if (!filterString || filterString === "none") return [];
  const filters = [];
  const regex = /(\w[\w-]*)\(([^)]+)\)/g;
  let match;
  while ((match = regex.exec(filterString)) !== null) {
    const kind = match[1];
    const valueStr = match[2].replace(/px|deg|%/g, "");
    const value = parseFloat(valueStr);
    if (!isNaN(value)) {
      filters.push({ kind, value });
    }
  }
  return filters;
}
function parseTextShadows(shadowString) {
  if (!shadowString || shadowString === "none") return [];
  const shadows = [];
  const parts = shadowString.split(/,(?![^(]*\))/);
  for (const part of parts) {
    const trimmed = part.trim();
    const match = trimmed.match(/(-?[\d.]+)px\s+(-?[\d.]+)px\s+(-?[\d.]+)px\s+(.+)/);
    if (match) {
      shadows.push({
        x: parseFloat(match[1]),
        y: parseFloat(match[2]),
        blur: parseFloat(match[3]),
        color: match[4].trim()
      });
    }
  }
  return shadows;
}
function parseTextStroke(strokeString) {
  if (!strokeString || strokeString === "none") return [];
  const match = strokeString.match(/([\d.]+)px\s+(.+)/);
  if (match) {
    return [{ color: match[2].trim(), width: parseFloat(match[1]) }];
  }
  return [];
}
function buildResolvedRenderStyle(evaluation) {
  const filters = parseCssFilters(evaluation.filter);
  const shadows = evaluation.typography ? parseTextShadows(evaluation.typography.textShadow) : [];
  const strokes = evaluation.typography ? parseTextStroke(evaluation.typography.WebkitTextStroke) : [];
  let fill = null;
  if (evaluation.typography) {
    const t = evaluation.typography;
    fill = {
      color: t.color,
      backgroundImage: t.backgroundImage ?? null,
      backgroundClip: t.backgroundClip ?? null,
      WebkitBackgroundClip: t.WebkitBackgroundClip ?? null,
      WebkitTextFillColor: t.WebkitTextFillColor ?? null,
      padding: t.padding ?? null,
      backgroundColor: t.backgroundColor ?? null,
      borderRadius: t.borderRadius ?? null,
      border: t.border ?? null
    };
  }
  return { filters, shadows, strokes, fill };
}
function buildAudioGraph(clips) {
  const nodes = clips.filter((c) => c.type === "audio" || c.type === "video").map((c) => ({
    id: c.clipId,
    src: c.media?.src ?? "",
    volume: c.compositing.opacity,
    playbackRate: 1,
    fadeInMs: 0,
    fadeOutMs: 0,
    trimFromMs: c.media?.trimFrom ?? 0,
    trimToMs: c.media?.trimTo ?? 0,
    startMs: 0
  }));
  return { nodes, connections: [] };
}

// src/features/editor/render/shared/render-instruction-builder.ts
function buildRenderInstructions(scene, media) {
  const mediaMap = new Map(media.map((m) => [m.nodeId, m]));
  const instructions = [];
  for (const clip of scene.clips) {
    if (!clip.visible) continue;
    const style = clip.resolvedRenderStyle;
    const mediaFrame = mediaMap.get(clip.clipId);
    const base = buildBaseInstruction(clip, style, scene, mediaFrame?.image ?? null);
    switch (clip.type) {
      case "video": {
        if (!clip.media?.src) break;
        instructions.push({
          ...base,
          kind: "drawVideo",
          src: clip.media.src,
          localTimeMs: scene.timeMs - clip.media.trimFrom
        });
        break;
      }
      case "image": {
        if (!clip.media?.src) break;
        instructions.push({
          ...base,
          kind: "drawImage",
          src: clip.media.src
        });
        break;
      }
      case "text":
      case "caption": {
        if (!clip.typography) break;
        const words = buildCaptionWords(clip);
        instructions.push({
          ...base,
          kind: "drawText",
          text: "",
          typography: {
            fontFamily: clip.typography.fontFamily,
            fontWeight: clip.typography.fontWeight,
            fontStyle: clip.typography.fontStyle,
            fontSize: typeof clip.typography.fontSize === "number" ? clip.typography.fontSize : parseFloat(String(clip.typography.fontSize)) || 24,
            color: clip.typography.color,
            textAlign: clip.typography.textAlign,
            textShadow: clip.typography.textShadow,
            WebkitTextStroke: clip.typography.WebkitTextStroke,
            paintOrder: clip.typography.paintOrder,
            backgroundImage: clip.typography.backgroundImage ?? null,
            backgroundClip: clip.typography.backgroundClip ?? null,
            WebkitBackgroundClip: clip.typography.WebkitBackgroundClip ?? null,
            WebkitTextFillColor: clip.typography.WebkitTextFillColor ?? null,
            padding: clip.typography.padding ?? null,
            backgroundColor: clip.typography.backgroundColor ?? null,
            borderRadius: clip.typography.borderRadius ?? null,
            border: clip.typography.border ?? null
          },
          words,
          staticTransform: {
            width: clip.transform.width,
            height: clip.transform.height
          },
          layout: clip.captionLayoutResult ? {
            pivotX: clip.captionLayoutResult.pivot.x,
            pivotY: clip.captionLayoutResult.pivot.y,
            boxWidth: clip.captionLayoutResult.boxWidth,
            boxHeight: clip.captionLayoutResult.boxHeight
          } : null
        });
        break;
      }
    }
  }
  return instructions.sort((a, b) => a.renderOrder - b.renderOrder);
}
function buildBaseInstruction(clip, style, scene, image) {
  return {
    renderOrder: clip.zIndex,
    nodeId: clip.clipId,
    opacity: clip.compositing.opacity,
    transitionOpacity: clip.transitionOpacity,
    filter: filtersToCssString(style.filters),
    image,
    transform: {
      x: clip.transform.x,
      y: clip.transform.y,
      scaleX: clip.transform.scaleX,
      scaleY: clip.transform.scaleY,
      rotate: clip.transform.rotate,
      anchorX: clip.transform.anchorX,
      anchorY: clip.transform.anchorY,
      width: clip.transform.width,
      height: clip.transform.height
    },
    crop: clip.crop ? {
      top: clip.crop.top,
      right: clip.crop.right,
      bottom: clip.crop.bottom,
      left: clip.crop.left
    } : null
  };
}
function filtersToCssString(filters) {
  if (filters.length === 0) return "";
  return filters.map((f) => {
    switch (f.kind) {
      case "blur":
        return `blur(${f.value}px)`;
      case "brightness":
        return `brightness(${f.value})`;
      case "contrast":
        return `contrast(${f.value})`;
      case "saturate":
        return `saturate(${f.value})`;
      case "hue-rotate":
        return `hue-rotate(${f.value}deg)`;
      case "sepia":
        return `sepia(${f.value})`;
      case "grayscale":
        return `grayscale(${f.value})`;
      case "invert":
        return `invert(${f.value})`;
      default:
        return `${f.kind}(${f.value})`;
    }
  }).join(" ");
}
function buildCaptionWords(clip) {
  if (!clip.canonicalWords || clip.canonicalWords.length === 0) return [];
  return clip.canonicalWords.map((w) => ({
    text: w.text,
    x: w.x,
    y: w.y,
    width: w.width,
    height: w.height,
    isActive: w.isActive,
    color: canonicalColorToCss(w.fillColor),
    opacity: w.opacity,
    fontSize: w.fontSize,
    fontWeight: w.fontWeight,
    fontStyle: w.fontStyle,
    fontFamily: w.fontFamily,
    textShadow: w.shadow ? canonicalShadowToCss(w.shadow) : "none",
    stroke: w.stroke ? canonicalStrokeToCss(w.stroke) : "none",
    gradient: w.fillGradient ? canonicalGradientToCss(w.fillGradient) : null,
    scale: w.scale,
    translateX: w.offsetX,
    translateY: w.offsetY,
    blur: w.blur,
    underline: w.underline,
    strikethrough: w.strikethrough,
    backgroundColor: w.backgroundColor ?? null,
    backgroundOpacity: w.backgroundOpacity,
    borderRadius: w.borderRadius,
    padding: w.padding,
    borderWidth: w.border?.width ?? 0,
    borderColor: w.border ? canonicalColorToCss(w.border.color) : null,
    boxShadow: w.shadow ? {
      x: w.shadow.x,
      y: w.shadow.y,
      blur: w.shadow.blur,
      color: canonicalColorToCss(w.shadow.color)
    } : null
  }));
}
function canonicalColorToCss(c) {
  return `rgba(${c.r}, ${c.g}, ${c.b}, ${c.a})`;
}
function canonicalShadowToCss(s) {
  return `${s.x}px ${s.y}px ${s.blur}px ${canonicalColorToCss(s.color)}`;
}
function canonicalStrokeToCss(s) {
  return `${s.width}px ${canonicalColorToCss(s.color)}`;
}
function canonicalGradientToCss(g) {
  const stops = g.stops.map((stop) => `${canonicalColorToCss(stop.color)} ${stop.position}%`).join(", ");
  return `linear-gradient(${g.angle}deg, ${stops})`;
}

// src/features/editor/render/shared/renderers/canvas-renderer.ts
var CanvasRenderer = class {
  constructor() {
    this.name = "canvas2d";
    this.canvas = null;
    this.ctx = null;
    this.lastDrawOperations = { drawImage: 0, fillText: 0, filters: 0, composite: 0 };
  }
  async initialize(width, height) {
    this.canvas = document.createElement("canvas");
    this.canvas.width = width;
    this.canvas.height = height;
    this.ctx = this.canvas.getContext("2d");
  }
  getCanvas() {
    return this.canvas;
  }
  getLastDrawOperations() {
    return { ...this.lastDrawOperations };
  }
  dispose() {
    this.canvas = null;
    this.ctx = null;
  }
  capabilities() {
    return {
      cssFilters: true,
      blendModes: true,
      masks: "clip-path",
      gpuEffects: false,
      transitions: false
    };
  }
  /**
   * Render a single frame from EvaluatedFrame + SceneIR + MediaFrame[].
   *
   * Effect execution order (fixed, documented):
   *   1. Crop
   *   2. Transform
   *   3. Per-node Opacity
   *   4. Per-node Effects (from effectIndex)
   *   5. Rasterization (drawImage / fillRect)
   *   6. Text Overlay (fillText)
   *   7. Scene Compositing (handled by caller via globalCompositeOperation)
   */
  renderFromFrame(frame, scene, media) {
    if (!this.ctx || !this.canvas) throw new Error("Not initialized");
    const ctx = this.ctx;
    const debug = isDebugEnabled();
    let drawImageCount = 0;
    let effectsAppliedCount = 0;
    let textDrawCount = 0;
    const mediaMap = /* @__PURE__ */ new Map();
    for (const mf of media) {
      mediaMap.set(mf.nodeId, mf.image);
    }
    ctx.clearRect(0, 0, scene.width, scene.height);
    if (scene.background.type === "color") {
      ctx.fillStyle = scene.background.value;
      ctx.fillRect(0, 0, scene.width, scene.height);
    }
    const sortedNodes = [];
    for (const [nodeId, state] of frame.nodeStates) {
      const node = scene.nodeIndex.get(nodeId);
      if (node && (node.kind === "video" || node.kind === "caption")) {
        sortedNodes.push(node);
      }
    }
    sortedNodes.sort((a, b) => {
      const aZ = a.zIndex + a.trackOrder * 1e3;
      const bZ = b.zIndex + b.trackOrder * 1e3;
      return aZ - bZ;
    });
    for (const node of sortedNodes) {
      const state = frame.nodeStates.get(node.id);
      if (!state) continue;
      ctx.save();
      if (node.kind === "video" && node.crop) {
        this.applyCrop(ctx, node.crop, scene.width, scene.height);
      }
      ctx.translate(scene.width / 2, scene.height / 2);
      ctx.translate(state.x, state.y);
      ctx.scale(state.scaleX, state.scaleY);
      if (state.rotate !== 0) {
        ctx.rotate(state.rotate * Math.PI / 180);
      }
      ctx.translate(-scene.width / 2, -scene.height / 2);
      ctx.globalAlpha = state.opacity * state.transitionOpacity;
      const effects = scene.effectIndex.get(node.id) ?? [];
      for (const effect of effects) {
        this.applyEffect(ctx, effect, state);
        effectsAppliedCount++;
        if (debug) {
          console.log(
            `[Render] APPLY EFFECT effect=${effect.effectKind} clipId=${node.id} params=`,
            effect.params
          );
        }
      }
      if (node.kind === "video") {
        const imageSource = mediaMap.get(node.id);
        if (imageSource) {
          ctx.drawImage(
            imageSource,
            0,
            0,
            node.staticTransform.width,
            node.staticTransform.height
          );
          drawImageCount++;
          if (debug) {
            console.log(
              `[Render] DRAW VIDEO clipId=${node.id} src=`,
              node.src?.substring(0, 50),
              `drawn=true`
            );
          }
        } else if (debug) {
          console.log(
            `[Render] DRAW VIDEO clipId=${node.id} drawn=false (no media resolved)`
          );
        }
      }
      if (node.kind === "caption") {
        this.renderCaptionNode(ctx, node, scene);
        textDrawCount++;
        if (debug) {
          const activeWords = node.words.filter((w) => w.isActive).length;
          console.log(
            `[Render] DRAW CAPTION captionId=${node.id} words=${activeWords}`
          );
        }
      }
      ctx.restore();
    }
    this.lastDrawOperations = {
      drawImage: drawImageCount,
      fillText: textDrawCount,
      filters: effectsAppliedCount,
      composite: 1
    };
    if (debug) {
      console.log(
        `[Render] Frame ${frame.frame}: drawImage=${drawImageCount} effects=${effectsAppliedCount} text=${textDrawCount} totalNodes=${sortedNodes.length}`
      );
    }
  }
  /**
   * Render a single frame from RenderInstruction[] + EvaluatedScene.
   *
   * Dumb executor: executes precomputed instructions. Zero evaluation logic.
   * This is the new export path — instruction builder is a pure function.
   */
  renderFromInstructions(instructions, scene) {
    if (!this.ctx || !this.canvas) throw new Error("Not initialized");
    const ctx = this.ctx;
    let drawImageCount = 0;
    let textDrawCount = 0;
    ctx.clearRect(0, 0, scene.width, scene.height);
    if (scene.background.type === "color") {
      ctx.fillStyle = scene.background.value;
      ctx.fillRect(0, 0, scene.width, scene.height);
    }
    const sorted = [...instructions].sort((a, b) => a.renderOrder - b.renderOrder);
    for (const inst of sorted) {
      ctx.save();
      if (inst.crop) {
        const path = new Path2D();
        path.rect(
          inst.crop.left,
          inst.crop.top,
          scene.width - inst.crop.left - inst.crop.right,
          scene.height - inst.crop.top - inst.crop.bottom
        );
        ctx.clip(path);
      }
      if (inst.kind === "drawText") {
        const pivotX = inst.layout?.pivotX ?? inst.transform.x;
        const pivotY = inst.layout?.pivotY ?? inst.transform.y;
        ctx.translate(pivotX, pivotY);
        ctx.scale(inst.transform.scaleX, inst.transform.scaleY);
        if (inst.transform.rotate !== 0) {
          ctx.rotate(inst.transform.rotate * Math.PI / 180);
        }
        ctx.translate(-pivotX, -pivotY);
      } else {
        ctx.translate(inst.transform.x, inst.transform.y);
        ctx.translate(
          inst.transform.anchorX * inst.transform.width,
          inst.transform.anchorY * inst.transform.height
        );
        ctx.scale(inst.transform.scaleX, inst.transform.scaleY);
        if (inst.transform.rotate !== 0) {
          ctx.rotate(inst.transform.rotate * Math.PI / 180);
        }
        ctx.translate(
          -inst.transform.anchorX * inst.transform.width,
          -inst.transform.anchorY * inst.transform.height
        );
      }
      if (inst.filter) {
        ctx.filter = inst.filter;
      }
      ctx.globalAlpha = inst.opacity;
      if (inst.kind === "drawVideo" || inst.kind === "drawImage") {
        if (inst.image) {
          ctx.drawImage(inst.image, 0, 0, inst.transform.width, inst.transform.height);
          drawImageCount++;
        }
      } else if (inst.kind === "drawText") {
        this.renderTextInstruction(ctx, inst);
        textDrawCount++;
      }
      ctx.restore();
    }
    this.lastDrawOperations = {
      drawImage: drawImageCount,
      fillText: textDrawCount,
      filters: 0,
      composite: 1
    };
  }
  renderTextInstruction(ctx, inst) {
    const { words, typography } = inst;
    ctx.save();
    const fontWeight = typography.fontWeight ?? "normal";
    const fontSize = typography.fontSize ?? 24;
    const fontFamily = typography.fontFamily ?? "sans-serif";
    ctx.font = `${fontWeight} ${fontSize}px ${fontFamily}`;
    ctx.fillStyle = typography.color ?? "#ffffff";
    ctx.textAlign = typography.textAlign ?? "center";
    ctx.textBaseline = "middle";
    const active = words.filter((w) => w.isActive);
    const bgColors = new Set(
      active.map((w) => w.backgroundColor).filter((c) => !!c && c !== "transparent")
    );
    if (bgColors.size > 0) {
      const pad = active[0]?.padding ?? 0;
      const radius = active[0]?.borderRadius ?? 0;
      const bWidth = active[0]?.borderWidth ?? 0;
      const bColor = active[0]?.borderColor;
      const boxShadow = active[0]?.boxShadow;
      const unified = bgColors.size === 1 && active.every((w) => (w.backgroundColor ?? null) === active[0].backgroundColor);
      if (unified) {
        let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
        for (const w of active) {
          x0 = Math.min(x0, w.x - w.width / 2);
          y0 = Math.min(y0, w.y - w.height / 2);
          x1 = Math.max(x1, w.x + w.width / 2);
          y1 = Math.max(y1, w.y + w.height / 2);
        }
        this.paintBox(
          ctx,
          x0 - pad,
          y0 - pad,
          x1 - x0 + 2 * pad,
          y1 - y0 + 2 * pad,
          radius,
          active[0].backgroundColor ?? "#000000",
          active[0].backgroundOpacity,
          bWidth,
          bColor,
          boxShadow
        );
      } else {
        for (const w of active) {
          const bg = w.backgroundColor;
          if (!bg || bg === "transparent") continue;
          const wPad = w.padding ?? pad;
          ctx.save();
          if ((w.scale ?? 1) !== 1 || w.translateX || w.translateY) {
            ctx.translate(w.x + (w.translateX ?? 0), w.y + (w.translateY ?? 0));
            ctx.scale(w.scale ?? 1, w.scale ?? 1);
            ctx.translate(-w.x, -w.y);
          }
          this.paintBox(
            ctx,
            w.x - w.width / 2 - wPad,
            w.y - w.height / 2 - wPad,
            w.width + 2 * wPad,
            w.height + 2 * wPad,
            w.borderRadius ?? 0,
            bg,
            w.backgroundOpacity,
            w.borderWidth ?? 0,
            w.borderColor,
            w.boxShadow
          );
          ctx.restore();
        }
      }
    }
    for (const word of words) {
      if (!word.isActive) continue;
      ctx.save();
      if ((word.scale ?? 1) !== 1 || word.translateX || word.translateY) {
        ctx.translate(word.x + (word.translateX ?? 0), word.y + (word.translateY ?? 0));
        ctx.scale(word.scale ?? 1, word.scale ?? 1);
        ctx.translate(-word.x, -word.y);
      }
      if (word.blur && word.blur > 0) {
        ctx.filter = `blur(${word.blur}px)`;
      }
      ctx.font = `${word.fontWeight} ${word.fontSize}px ${word.fontFamily}`;
      const g = word.gradient ? parseLinearGradient(word.gradient, word.x, word.y, word.width, word.height, ctx) : null;
      ctx.fillStyle = g ?? word.color;
      ctx.globalAlpha = word.opacity;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      if (word.stroke && word.stroke !== "none") {
        const [strokeW, strokeColor] = parseCssStroke(word.stroke);
        ctx.strokeStyle = strokeColor;
        ctx.lineWidth = strokeW;
        ctx.miterLimit = 2;
        ctx.strokeText(word.text, word.x, word.y);
      }
      ctx.fillText(word.text, word.x, word.y);
      if (word.underline) {
        const y = word.y + Math.max(2, word.fontSize * 0.08);
        drawDecorationLine(ctx, word.x - word.width / 2, y, word.width, word.opacity, word.color, word.fontSize);
      }
      if (word.strikethrough) {
        const y = word.y - word.fontSize * 0.15;
        drawDecorationLine(ctx, word.x - word.width / 2, y, word.width, word.opacity, word.color, word.fontSize);
      }
      ctx.restore();
    }
    ctx.restore();
  }
  /**
   * Paint one rounded box (background + optional border + drop shadow),
   * mirroring buildCaptionBoxStyle on the canvas.
   */
  paintBox(ctx, x, y, w, h, radius, color, opacity, borderWidth, borderColor, shadow) {
    ctx.save();
    const r = Math.max(0, Math.min(radius, Math.min(w, h) / 2));
    if (shadow && (shadow.blur > 0 || shadow.x !== 0 || shadow.y !== 0)) {
      ctx.shadowOffsetX = shadow.x;
      ctx.shadowOffsetY = shadow.y;
      ctx.shadowBlur = shadow.blur;
      ctx.shadowColor = shadow.color;
    }
    traceRoundedRect(ctx, x, y, w, h, r);
    ctx.globalAlpha = Math.max(0, Math.min(1, opacity > 0 ? opacity : 1));
    ctx.fillStyle = color;
    ctx.fill();
    ctx.shadowOffsetX = 0;
    ctx.shadowOffsetY = 0;
    ctx.shadowBlur = 0;
    if (borderWidth > 0 && borderColor) {
      ctx.strokeStyle = borderColor;
      ctx.lineWidth = borderWidth;
      ctx.stroke();
    }
    ctx.restore();
  }
  applyCrop(ctx, crop, width, height) {
    const path = new Path2D();
    path.rect(
      crop.left,
      crop.top,
      width - crop.left - crop.right,
      height - crop.top - crop.bottom
    );
    ctx.clip(path);
  }
  applyEffect(ctx, effect, _state) {
    if (effect.execution === "css") {
      const filters = [];
      const p2 = effect.params;
      if (effect.effectKind === "blur" && typeof p2.radius === "number") {
        filters.push(`blur(${p2.radius}px)`);
      }
      if (effect.effectKind === "brightness" && typeof p2.amount === "number") {
        filters.push(`brightness(${p2.amount})`);
      }
      if (effect.effectKind === "contrast" && typeof p2.amount === "number") {
        filters.push(`contrast(${p2.amount})`);
      }
      if (effect.effectKind === "saturate" && typeof p2.amount === "number") {
        filters.push(`saturate(${p2.amount})`);
      }
      if (effect.effectKind === "hue-rotate" && typeof p2.degrees === "number") {
        filters.push(`hue-rotate(${p2.degrees}deg)`);
      }
      if (effect.effectKind === "sepia" && typeof p2.amount === "number") {
        filters.push(`sepia(${p2.amount})`);
      }
      if (effect.effectKind === "grayscale" && typeof p2.amount === "number") {
        filters.push(`grayscale(${p2.amount})`);
      }
      if (effect.effectKind === "invert" && typeof p2.amount === "number") {
        filters.push(`invert(${p2.amount})`);
      }
      if (filters.length > 0) {
        const existing = ctx.filter;
        ctx.filter = existing === "none" ? filters.join(" ") : `${existing} ${filters.join(" ")}`;
      }
    }
  }
  renderCaptionNode(ctx, node, scene) {
    const t = node.typography;
    ctx.font = `${t.fontStyle} ${t.fontWeight} ${t.fontSize}px ${t.fontFamily}`;
    ctx.fillStyle = t.color;
    ctx.textAlign = t.textAlign;
    ctx.textBaseline = "middle";
    if (t.textShadow && t.textShadow !== "none") {
      ctx.shadowColor = "rgba(0,0,0,0.5)";
      ctx.shadowBlur = 4;
      ctx.shadowOffsetX = 2;
      ctx.shadowOffsetY = 2;
    }
    if (t.WebkitTextStroke && t.WebkitTextStroke !== "none") {
      const strokeParts = String(t.WebkitTextStroke).match(/([\d.]+)px\s+(.+)/);
      if (strokeParts) {
        const strokeWidth = parseFloat(strokeParts[1]);
        const strokeColor = strokeParts[2];
        ctx.strokeStyle = strokeColor;
        ctx.lineWidth = strokeWidth * 2;
      }
    }
    for (const word of node.words) {
      if (!word.isActive) continue;
      const wordWidth = node.staticTransform.width / Math.max(word.lineWordCount, 1);
      const wordX = (scene.width - node.staticTransform.width) / 2 + word.positionInLine * wordWidth;
      const lineHeight = typeof t.fontSize === "number" ? t.fontSize * 1.3 : 24 * 1.3;
      const wordY = (scene.height - node.staticTransform.height) / 2 + word.lineIndex * lineHeight;
      if (t.WebkitTextStroke && t.WebkitTextStroke !== "none") {
        ctx.strokeText(word.text, wordX, wordY, wordWidth);
      }
      ctx.fillText(word.text, wordX, wordY, wordWidth);
    }
    ctx.shadowColor = "transparent";
    ctx.shadowBlur = 0;
    ctx.shadowOffsetX = 0;
    ctx.shadowOffsetY = 0;
  }
};
function traceRoundedRect(ctx, x, y, w, h, r) {
  const rr = Math.max(0, Math.min(r, Math.min(w, h) / 2));
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.lineTo(x + w - rr, y);
  ctx.arcTo(x + w, y, x + w, y + rr, rr);
  ctx.lineTo(x + w, y + h - rr);
  ctx.arcTo(x + w, y + h, x + w - rr, y + h, rr);
  ctx.lineTo(x + rr, y + h);
  ctx.arcTo(x, y + h, x, y + h - rr, rr);
  ctx.lineTo(x, y + rr);
  ctx.arcTo(x, y, x + rr, y, rr);
  ctx.closePath();
}
function parseLinearGradient(css, cx, cy, width, height, ctx) {
  const m = css.trim().match(/^linear-gradient\((\d+)deg,(.+)\)$/);
  if (!m) return null;
  const angle = parseFloat(m[1] || "90") * Math.PI / 180;
  const stopRe = /rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([\d.]+)\s*)?\)\s+([\d.]+)%/g;
  const stops = [];
  let mm;
  while (mm = stopRe.exec(m[2])) {
    const a = mm[4] !== void 0 ? parseFloat(mm[4]) : 1;
    stops.push({
      pos: parseFloat(mm[5]) / 100,
      color: `rgba(${mm[1]}, ${mm[2]}, ${mm[3]}, ${a})`
    });
  }
  if (stops.length < 2) return null;
  const dx = Math.sin(angle);
  const dy = -Math.cos(angle);
  const len = Math.abs(dx) * width + Math.abs(dy) * height;
  const grad = ctx.createLinearGradient(
    cx - dx * len / 2,
    cy - dy * len / 2,
    cx + dx * len / 2,
    cy + dy * len / 2
  );
  for (const s of stops) {
    grad.addColorStop(Math.max(0, Math.min(1, s.pos)), s.color);
  }
  return grad;
}
function parseCssStroke(css) {
  const m = css.trim().match(/^([\d.]+)px\s+(.+)$/);
  if (!m) return [2, css.trim()];
  return [parseFloat(m[1]), m[2].trim()];
}
function drawDecorationLine(ctx, x, y, width, opacity, color, fontSize) {
  ctx.save();
  ctx.beginPath();
  ctx.strokeStyle = color;
  ctx.lineWidth = Math.max(1, Math.round(fontSize * 0.06));
  ctx.globalAlpha = ctx.globalAlpha * Math.max(0, Math.min(1, opacity));
  ctx.moveTo(x, y);
  ctx.lineTo(x + width, y);
  ctx.stroke();
  ctx.restore();
}

// src/features/editor/render/shared/golden-harness.ts
async function renderSnapshotFrameToRgba(snapshot, frameIndex, resolveMedia) {
  const input = new SnapshotEvaluationInput(snapshot);
  const scene = compileScene(input);
  const timeMs = frameIndex / snapshot.fps * 1e3;
  const evaluated = evaluateSceneAtTime(input, timeMs);
  const media = [];
  for (const clip of evaluated.clips) {
    if (clip.type !== "video" && clip.type !== "image") continue;
    if (!resolveMedia) continue;
    const node = scene.nodeIndex.get(clip.clipId);
    if (!node || node.kind !== "video") continue;
    const local = timeMs - node.displayFrom + node.trimFrom;
    const image = await resolveMedia(clip.clipId, local);
    if (image) media.push({ nodeId: node.id, image, timestampMs: timeMs });
  }
  const renderer = new CanvasRenderer();
  await renderer.initialize(snapshot.width, snapshot.height);
  const instructions = buildRenderInstructions(evaluated, media);
  renderer.renderFromInstructions(instructions, evaluated);
  const canvas = renderer.getCanvas();
  const ctx = canvas.getContext("2d");
  const imageData = ctx.getImageData(0, 0, snapshot.width, snapshot.height);
  renderer.dispose();
  return new Uint8Array(imageData.data.buffer.slice(0));
}

// ../../verify/parity/scene-harness.ts
function toBase64(bytes) {
  let s = "";
  const CHUNK = 32768;
  for (let i = 0; i < bytes.length; i += CHUNK) {
    s += String.fromCharCode(...bytes.subarray(i, i + CHUNK));
  }
  return btoa(s);
}
async function renderSceneRef(spec) {
  const snapshot = createExportSnapshot(spec.project);
  const resolveMedia = async (nodeId) => {
    if (nodeId !== "img1") return null;
    const canvas = document.createElement("canvas");
    canvas.width = 64;
    canvas.height = 64;
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = "rgb(255,0,0)";
    ctx.fillRect(0, 0, 64, 64);
    return canvas;
  };
  const rgba = await renderSnapshotFrameToRgba(snapshot, spec.frameIndex, resolveMedia);
  const input = new SnapshotEvaluationInput(snapshot);
  const timeMs = spec.frameIndex / snapshot.fps * 1e3;
  const evaluated = evaluateSceneAtTime(input, timeMs);
  const first = (evaluated.clips ?? [])[0];
  const snapFirst = Object.values(snapshot.clips ?? {})[0];
  const scene = compileScene(input);
  const node = Array.from(scene.nodeIndex?.values?.() ?? [])[0];
  const diag = {
    fps: snapshot.fps,
    timeMs,
    snapshotClips: Object.keys(snapshot.clips ?? {}).length,
    evaluatedClips: (evaluated.clips ?? []).map((c) => `${c.type}:${c.clipId}`),
    snapshotFirstTransform: snapFirst?.transform,
    compiledNodeTracks: node?.tracks ? {
      scaleX: node.tracks.scaleX?.staticValue,
      x: node.tracks.x?.staticValue,
      opacity: node.tracks.opacity?.staticValue
    } : void 0,
    firstTransform: first?.transform,
    firstCompositing: first?.compositing
  };
  return { b64: toBase64(rgba), w: snapshot.width, h: snapshot.height, diag };
}
window.renderSceneRef = renderSceneRef;
export {
  renderSceneRef
};
