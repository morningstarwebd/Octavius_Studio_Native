/**
 * video-effects.ts
 * ─────────────────────────────────────────────────────────────
 * Complete Video Effects Registry for AutoCaptionSoftware editor.
 *
 * HOW IT WORKS:
 *  1. Each effect defines `controls[]` — the sliders / pickers shown in the
 *     Effect Controls Panel.
 *  2. Each effect exposes a `buildFilter(params)` function that returns a
 *     CSS filter string (or object with style overrides) applied to the clip's
 *     container div at render time.
 *  3. To apply an effect to a clip, dispatch EDIT_OBJECT:
 *       dispatch(EDIT_OBJECT, {
 *         payload: {
 *           [clipId]: {
 *             details: {
 *               appliedEffects: [{ kind: "gaussian-blur", params: { radius: 10 } }]
 *             }
 *           }
 *         }
 *       });
 *  4. The player's applyEffectsToStyle() helper (see video-effects-utils.ts)
 *     merges all applied effects into one CSS filter string for the container.
 *
 * CATEGORIES (matching Premiere Pro panel order):
 *   adjust | blur-sharpen | channel | color-correction | distort |
 *   film-impact-essential | film-impact-lights | film-impact-motion |
 *   film-impact-tools | generate | image-control | immersive-video |
 *   keying | noise-grain | perspective | stylize | time | transform |
 *   transition-effect | utility
 */

// ─── Types ────────────────────────────────────────────────────────────────────

export type EffectCategory =
  | "adjust"
  | "blur-sharpen"
  | "channel"
  | "color-correction"
  | "distort"
  | "film-impact-essential"
  | "film-impact-lights"
  | "film-impact-motion"
  | "film-impact-tools"
  | "generate"
  | "image-control"
  | "immersive-video"
  | "keying"
  | "noise-grain"
  | "perspective"
  | "stylize"
  | "time"
  | "transform"
  | "transition-effect"
  | "utility"

export type EffectControlType = "range" | "color" | "select" | "toggle";

export interface EffectControl {
  key: string;
  label: string;
  type: EffectControlType;
  default: number | string | boolean;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  options?: { label: string; value: string }[];
  animatable?: boolean;
  description?: string;
}

export interface AppliedEffect {
  id: string;
  kind: string;
  params: Record<string, number | string | boolean>;
  /**
   * Optional here (legacy/loose producer contract); the canonical engine
   * definition in engine/engine-core.ts requires it. All consumers treat
   * `undefined` as enabled (`enabled !== false`).
   */
  enabled?: boolean;
}

export type EffectExecutionMode = "css" | "webgl" | "webgpu" | "canvas2d";

export interface EffectExecutionProfile {
  preferred: EffectExecutionMode;
  fallback: EffectExecutionMode[];
  supportsKeyframes: boolean;
  complexity: "low" | "medium" | "high";
  estimatedMemory: number;
}

export interface VideoEffectDef {
  id: string;
  kind: string;
  name: string;
  category: EffectCategory;
  description: string;
  controls: EffectControl[];
  buildFilter: (params: Record<string, any>) => {
    filter?: string;
    style?: Record<string, string | number>;
  };
  executionProfile?: EffectExecutionProfile;
}

// ─── Helper ───────────────────────────────────────────────────────────────────

function p<T>(params: Record<string, any>, key: string, fallback: T): T {
  // Support nested keys like "basicCorrection.whiteBalance.temperature"
  if (key.includes(".")) {
    const keys = key.split(".");
    let value: any = params;
    for (const k of keys) {
      if (value && typeof value === "object" && k in value) {
        value = value[k];
      } else {
        return fallback;
      }
    }
    return value !== undefined ? (value as T) : fallback;
  }
  return params[key] !== undefined ? (params[key] as T) : fallback;
}

// ─── Execution Profile Helpers ───────────────────────────────────────────────

export const EXECUTION_PROFILES: Record<string, EffectExecutionProfile> = {
  css: {
    preferred: "css",
    fallback: ["webgl", "canvas2d"],
    supportsKeyframes: true,
    complexity: "low",
    estimatedMemory: 0,
  },
  webgl: {
    preferred: "webgl",
    fallback: ["css", "canvas2d"],
    supportsKeyframes: true,
    complexity: "medium",
    estimatedMemory: 16 * 1024 * 1024,
  },
  webglAdvanced: {
    preferred: "webgl",
    fallback: ["css", "canvas2d"],
    supportsKeyframes: true,
    complexity: "high",
    estimatedMemory: 32 * 1024 * 1024,
  },
  gpu: {
    preferred: "webgpu",
    fallback: ["webgl", "css"],
    supportsKeyframes: true,
    complexity: "high",
    estimatedMemory: 64 * 1024 * 1024,
  },
};

export function getExecutionProfile(
  complexity: "low" | "medium" | "high" = "medium"
): EffectExecutionProfile {
  switch (complexity) {
    case "low":
      return EXECUTION_PROFILES.css;
    case "high":
      return EXECUTION_PROFILES.webglAdvanced;
    default:
      return EXECUTION_PROFILES.webgl;
  }
}

// ─────────────────────────────────────────────────────────────────────────────
// ADJUST
// ─────────────────────────────────────────────────────────────────────────────

const EXTRACT: VideoEffectDef = {
  id: "adjust-extract",
  kind: "extract",
  name: "Extract",
  category: "adjust",
  description: "Isolates a luminance brightness range. Pixels inside the Black/White input window remain visible; pixels outside are suppressed. Useful for luma key mattes and stylised brightness isolation.",
  controls: [
    { key: "blackInput", label: "Black Input Level", type: "range", default: 0, min: 0, max: 255, step: 1, animatable: true },
    { key: "whiteInput", label: "White Input Level", type: "range", default: 255, min: 0, max: 255, step: 1, animatable: true },
    { key: "softness", label: "Softness", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    { key: "invert", label: "Invert", type: "toggle", default: false },
  ],
  // GPU-only: Extract uses WebGL shaders for exact luminance-window masking.
  // No CSS fallback — the standard effect executor applies the shader.
  buildFilter: () => ({ filter: "" }),
  executionProfile: EXECUTION_PROFILES.webgl,
};

const LEVELS: VideoEffectDef = {
  id: "adjust-levels",
  kind: "levels",
  name: "Levels",
  category: "adjust",
  description: "Adjusts shadows, midtones and highlights independently.",
  controls: [
    { key: "inputBlack", label: "Input Black", type: "range", default: 0, min: 0, max: 255, step: 1, animatable: true },
    { key: "inputWhite", label: "Input White", type: "range", default: 255, min: 0, max: 255, step: 1, animatable: true },
    { key: "gamma", label: "Gamma (Midtones)", type: "range", default: 1.0, min: 0.1, max: 4.0, step: 0.01, animatable: true },
    { key: "outputBlack", label: "Output Black", type: "range", default: 0, min: 0, max: 255, step: 1, animatable: true },
    { key: "outputWhite", label: "Output White", type: "range", default: 255, min: 0, max: 255, step: 1, animatable: true },
  ],
  buildFilter: (params) => {
    // Exact affine part of levels (input AND output ranges):
    //   y = ((x - iB) / (iW - iB)) * (oW - oB) + oB
    // Realized as CSS contrast(C) brightness(B), whose composition is
    // y = B * (C * (x - 0.5) + 0.5) — any affine map. The old approximation
    // dropped outputBlack/outputWhite entirely, so those sliders did nothing
    // in preview (native export always applied them correctly).
    const gamma = p(params, "gamma", 1.0);
    const iB = p(params, "inputBlack", 0) / 255;
    const iW = p(params, "inputWhite", 255) / 255;
    const oB = p(params, "outputBlack", 0) / 255;
    const oW = p(params, "outputWhite", 255) / 255;
    const slope = (oW - oB) / Math.max(0.01, iW - iB);
    const intercept = oB - iB * slope;
    const C = (0.5 * slope) / Math.max(1e-6, intercept + 0.5 * slope);
    const B = slope / C;
    return { filter: `contrast(${C.toFixed(4)}) brightness(${B.toFixed(4)}) contrast(${gamma.toFixed(3)})` };
  },
  executionProfile: EXECUTION_PROFILES.css,
};

const LIGHTING_EFFECTS: VideoEffectDef = {
  id: "adjust-lighting",
  kind: "lighting-effects",
  name: "Lighting Effects",
  category: "adjust",
  description: "Simulates spot or directional lighting on the clip.",
  controls: [
    { key: "intensity", label: "Intensity", type: "range", default: 100, min: 0, max: 300, step: 1, unit: "%", animatable: true },
    { key: "ambientLight", label: "Ambient Light", type: "range", default: 30, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "lightType", label: "Type", type: "select", default: "spot", options: [{ label: "Spot", value: "spot" }, { label: "Directional", value: "directional" }, { label: "Omni", value: "omni" }] },
    { key: "lightColor", label: "Light Color", type: "color", default: "#ffffff", animatable: false },
  ],
  buildFilter: (params) => {
    const intensity = p(params, "intensity", 100) / 100;
    const ambient = p(params, "ambientLight", 30) / 100;
    const brightness = Math.max(0.05, ambient + intensity * 0.7);

    // Light Color tinting: parse hex, derive hue/saturation/luminance.
    // White/gray lights keep the legacy pure-brightness path.
    const rawHex = String(p(params, "lightColor", "#ffffff") ?? "#ffffff");
    const m = /^#?([0-9a-f]{6})$/i.exec(rawHex.trim());
    if (!m) return { filter: `brightness(${brightness.toFixed(3)})` };
    const num = parseInt(m[1], 16);
    const r = ((num >> 16) & 255) / 255;
    const g = ((num >> 8) & 255) / 255;
    const b = (num & 255) / 255;
    const maxc = Math.max(r, g, b);
    const minc = Math.min(r, g, b);
    const sat = maxc > 0 ? (maxc - minc) / maxc : 0;
    if (sat < 0.08) {
      return { filter: `brightness(${brightness.toFixed(3)})` };
    }
    // Hue from RGB (standard formula, degrees)
    let hue: number;
    if (maxc === r) hue = 60 * (((g - b) / (maxc - minc)) % 6);
    else if (maxc === g) hue = 60 * ((b - r) / (maxc - minc) + 2);
    else hue = 60 * ((r - g) / (maxc - minc) + 4);
    if (hue < 0) hue += 360;

    // Tint recipe: partial sepia pulls toward warm base, hue-rotate aims at
    // the target hue, saturate restores punch. Strength scales with the
    // light's saturation and how far intensity is driven above ambient.
    const drive = Math.min(1, Math.abs(intensity - ambient) + 0.35);
    const strength = Math.min(1, sat) * drive;
    const sepiaAmt = (0.65 * strength).toFixed(3);
    const saturate = (1 + 2.5 * strength * sat).toFixed(3);
    return {
      filter: `brightness(${brightness.toFixed(3)}) sepia(${sepiaAmt}) hue-rotate(${hue.toFixed(0)}deg) saturate(${saturate})`,
    };
  },
};

const PROCAMP: VideoEffectDef = {
  id: "adjust-procamp",
  kind: "procamp",
  name: "ProcAmp",
  category: "adjust",
  description: "Quick professional amplifier: brightness, contrast, saturation, hue rotation.",
  controls: [
    { key: "brightness", label: "Brightness", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "contrast", label: "Contrast", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "saturation", label: "Saturation", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "hue", label: "Hue Rotate", type: "range", default: 0, min: -180, max: 180, step: 1, unit: "°", animatable: true },
  ],
  buildFilter: (params) => {
    const br = 1 + p(params, "brightness", 0) / 100;
    const co = 1 + p(params, "contrast", 0) / 100;
    const sa = 1 + p(params, "saturation", 0) / 100;
    const hu = p(params, "hue", 0);
    return { filter: `brightness(${br.toFixed(3)}) contrast(${co.toFixed(3)}) saturate(${sa.toFixed(3)}) hue-rotate(${hu}deg)` };
  },
};

// ─────────────────────────────────────────────────────────────────────────────
// BLUR & SHARPEN
// ─────────────────────────────────────────────────────────────────────────────

const CAMERA_BLUR: VideoEffectDef = {
  id: "blur-camera",
  kind: "camera-blur",
  name: "Camera Blur",
  category: "blur-sharpen",
  description: "Realistic lens blur simulation for depth-of-field effects.",
  controls: [
    { key: "blurPercent", label: "Blur Percent", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const v = p(params, "blurPercent", 0) * 0.3;
    return { filter: `blur(${v.toFixed(1)}px)` };
  },
};

const DIRECTIONAL_BLUR: VideoEffectDef = {
  id: "blur-directional",
  kind: "directional-blur",
  name: "Directional Blur",
  category: "blur-sharpen",
  description: "Blurs in a single direction to simulate motion.",
  controls: [
    { key: "angle", label: "Angle", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "blurLength", label: "Blur Length", type: "range", default: 10, min: 0, max: 200, step: 1, unit: "px", animatable: true },
  ],
  executionProfile: EXECUTION_PROFILES.webgl,
  buildFilter: (params) => {
    const len = p(params, "blurLength", 10);
    const angle = p(params, "angle", 0);
    return {
      filter: `blur(${(len * 0.3).toFixed(1)}px)`,
      style: { transform: `rotate(${angle}deg) scaleX(${1 + len * 0.02}) rotate(-${angle}deg)` },
    };
  },
};

const GAUSSIAN_BLUR: VideoEffectDef = {
  id: "blur-gaussian",
  kind: "gaussian-blur",
  name: "Gaussian Blur",
  category: "blur-sharpen",
  description: "Classic smooth Gaussian blur. Use for backgrounds, censoring or soft focus.",
  controls: [
    { key: "bluriness", label: "Bluriness", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "px", animatable: true },
    { key: "dimensions", label: "Dimensions", type: "select", default: "both", options: [{ label: "Both", value: "both" }, { label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] },
    { key: "repeatEdgePixels", label: "Repeat Edge Pixels", type: "toggle", default: true },
  ],
  buildFilter: (params) => {
    const v = p(params, "bluriness", 0);
    return { filter: `blur(${v}px)` };
  },
  executionProfile: EXECUTION_PROFILES.webgl,
};

const SHARPEN: VideoEffectDef = {
  id: "blur-sharpen",
  kind: "sharpen",
  name: "Sharpen",
  category: "blur-sharpen",
  description: "Enhances edge definition using the same Laplacian kernel as Lumetri sharpening.",
  controls: [
    { key: "sharpenAmount", label: "Amount", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
  ],
  // GPU-only: uses the same Laplacian kernel as the Lumetri sharpen pass
  buildFilter: () => ({ filter: "" }),
  executionProfile: EXECUTION_PROFILES.webgl,
};

const UNSHARP_MASK: VideoEffectDef = {
  id: "blur-unsharp-mask",
  kind: "unsharp-mask",
  name: "Unsharp Mask",
  category: "blur-sharpen",
  description: "Professional sharpening with amount, radius and threshold controls.",
  controls: [
    { key: "amount", label: "Amount", type: "range", default: 0, min: 0, max: 500, step: 1, unit: "%", animatable: true },
    { key: "radius", label: "Radius", type: "range", default: 1.0, min: 0.1, max: 64, step: 0.1, unit: "px", animatable: true },
    { key: "threshold", label: "Threshold", type: "range", default: 0, min: 0, max: 255, step: 1, animatable: true },
  ],
  buildFilter: (params) => {
    const amount = p(params, "amount", 0) / 100;
    const contrast = 1 + amount * 0.3;
    return { filter: `contrast(${contrast.toFixed(3)})` };
  },
};

// REMOVED: REDUCE_INTERLACE_FICKER (reduce-interlace-flicker) — permanently
// removed from the effects registry per product decision. Renderer branches
// for this kind elsewhere are dead code kept only so old projects don't crash.

// ─────────────────────────────────────────────────────────────────────────────
// CHANNEL
// ─────────────────────────────────────────────────────────────────────────────

const INVERT: VideoEffectDef = {
  id: "channel-invert",
  kind: "invert",
  name: "Invert",
  category: "channel",
  description: "Inverts all colors for a negative film look or stylized output.",
  controls: [
    { key: "invertAmount", label: "Invert", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const v = p(params, "invertAmount", 100) / 100;
    return { filter: `invert(${v.toFixed(2)})` };
  },
};

// ─────────────────────────────────────────────────────────────────────────────
// COLOR CORRECTION
// ─────────────────────────────────────────────────────────────────────────────

const ASC_CDL: VideoEffectDef = {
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

const BRIGHTNESS_CONTRAST: VideoEffectDef = {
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

const COLOR_BALANCE: VideoEffectDef = {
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

const LUMETRI_COLOR: VideoEffectDef = {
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
    
    // Always apply at least a default effect so we can see it working
    // If no params, apply a default warm tint
    if (Object.keys(params).length === 0) {
      filters.push("sepia(0.3)");
      filters.push("saturate(1.1)");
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
const TINT: VideoEffectDef = {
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

// REMOVED: VIDEO_LIMITER (video-limiter) — permanently removed from the
// effects registry per product decision. Renderer branches for this kind
// elsewhere are dead code kept only so old projects don't crash.

// ─────────────────────────────────────────────────────────────────────────────
// DISTORT
// ─────────────────────────────────────────────────────────────────────────────

const LENS_DISTORTION: VideoEffectDef = {
  id: "distort-lens",
  kind: "lens-distortion",
  name: "Lens Distortion",
  category: "distort",
  description: "Barrel or pincushion lens distortion for correction or stylization.",
  controls: [
    { key: "curvature", label: "Curvature", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "verticalDecentering", label: "Vertical Offset", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "horizontalDecentering", label: "Horizontal Offset", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
  ],
  buildFilter: (params) => {
    const curv = p(params, "curvature", 0);
    const scale = 1 + curv * 0.005;
    return { style: { transform: `scale(${scale.toFixed(3)})`, borderRadius: curv > 0 ? `${curv * 0.5}%` : "0%" } };
  },
};

const MAGNIFY: VideoEffectDef = {
  id: "distort-magnify",
  kind: "magnify",
  name: "Magnify",
  category: "distort",
  description: "Zooms into a circular region to draw focus.",
  controls: [
    { key: "magnification", label: "Magnification", type: "range", default: 100, min: 10, max: 600, step: 1, unit: "%", animatable: true },
    { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "size", label: "Size", type: "range", default: 100, min: 1, max: 500, step: 1, unit: "px", animatable: true },
  ],
  buildFilter: (params) => {
    const mag = p(params, "magnification", 100) / 100;
    return { style: { transform: `scale(${mag.toFixed(3)})` } };
  },
};

const MIRROR: VideoEffectDef = {
  id: "distort-mirror",
  kind: "mirror",
  name: "Mirror",
  category: "distort",
  description: "Reflects the image for symmetry effects.",
  controls: [
    { key: "reflectionAngle", label: "Reflection Angle", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
  ],
  buildFilter: (params) => {
    const angle = p(params, "reflectionAngle", 0);
    const scaleX = (angle >= 90 && angle <= 270) ? -1 : 1;
    return { style: { transform: `scaleX(${scaleX})` } };
  },
};

const OFFSET: VideoEffectDef = {
  id: "distort-offset",
  kind: "offset",
  name: "Offset",
  category: "distort",
  description: "Shifts the image with wrap-around, useful for seamless motion loops.",
  controls: [
    { key: "shiftX", label: "Shift Horizontal", type: "range", default: 0, min: -2000, max: 2000, step: 1, unit: "px", animatable: true },
    { key: "shiftY", label: "Shift Vertical", type: "range", default: 0, min: -2000, max: 2000, step: 1, unit: "px", animatable: true },
  ],
  buildFilter: (params) => {
    const x = p(params, "shiftX", 0);
    const y = p(params, "shiftY", 0);
    return { style: { transform: `translate(${x}px, ${y}px)` } };
  },
};

const SPHERIZE: VideoEffectDef = {
  id: "distort-spherize",
  kind: "spherize",
  name: "Spherize",
  category: "distort",
  description: "Bulge effect that wraps the image onto a sphere.",
  controls: [
    { key: "radius", label: "Radius", type: "range", default: 100, min: -100, max: 100, step: 1, unit: "%", animatable: true },
    { key: "mode", label: "Mode", type: "select", default: "normal", options: [{ label: "Normal", value: "normal" }, { label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] },
  ],
  buildFilter: (params) => {
    const r = p(params, "radius", 100);
    const scale = 1 + r * 0.003;
    return { style: { borderRadius: `${Math.abs(r) * 0.5}%`, transform: `scale(${scale.toFixed(3)})` } };
  },
};

const TURBULENT_DISPLACE: VideoEffectDef = {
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
    { key: "evolution", label: "Evolution", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
  ],
  buildFilter: (params) => {
    const amt = p(params, "displacement", 50);
    const blur = amt * 0.02;
    return { filter: `blur(${blur.toFixed(1)}px)` };
  },
};

const TWIRL: VideoEffectDef = {
  id: "distort-twirl",
  kind: "twirl",
  name: "Twirl",
  category: "distort",
  description: "Spiral distortion around the center of the clip.",
  controls: [
    { key: "angle", label: "Angle", type: "range", default: 0, min: -999, max: 999, step: 1, unit: "°", animatable: true },
    { key: "radius", label: "Radius", type: "range", default: 100, min: 0, max: 500, step: 1, unit: "px", animatable: true },
    { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const angle = p(params, "angle", 0);
    return { style: { transform: `rotate(${(angle * 0.1).toFixed(2)}deg) scale(${1 + Math.abs(angle) * 0.0002})` } };
  },
};

const WAVE_WARP: VideoEffectDef = {
  id: "distort-wave-warp",
  kind: "wave-warp",
  name: "Wave Warp",
  category: "distort",
  description: "Wave distortion for water ripples, glitch effects or organic motion.",
  controls: [
    { key: "waveType", label: "Wave Type", type: "select", default: "sine", options: [{ label: "Sine", value: "sine" }, { label: "Square", value: "square" }, { label: "Triangle", value: "triangle" }, { label: "Noise", value: "noise" }] },
    { key: "waveHeight", label: "Wave Height", type: "range", default: 50, min: 0, max: 500, step: 1, unit: "px", animatable: true },
    { key: "waveWidth", label: "Wave Width", type: "range", default: 120, min: 1, max: 1000, step: 1, unit: "px", animatable: true },
    { key: "direction", label: "Direction", type: "range", default: 90, min: -180, max: 180, step: 1, unit: "°", animatable: true },
    { key: "waveSpeed", label: "Wave Speed", type: "range", default: 1, min: -10, max: 10, step: 0.1, animatable: true },
    { key: "phase", label: "Phase", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
  ],
  buildFilter: (params) => {
    const h = p(params, "waveHeight", 50) * 0.01;
    return { filter: `blur(${h.toFixed(2)}px)` };
  },
};

// ─────────────────────────────────────────────────────────────────────────────
// FILM IMPACT — ESSENTIAL FX
// ─────────────────────────────────────────────────────────────────────────────

const FI_ALPHA_FX: VideoEffectDef = {
  id: "fi-alpha-fx",
  kind: "fi-alpha-fx",
  name: "FI: Alpha FX",
  category: "film-impact-essential",
  description: "Film Impact alpha transparency effect with custom falloff curves.",
  controls: [
    { key: "alpha", label: "Alpha", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "softness", label: "Softness", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
  ],
  buildFilter: (params) => {
    const alpha = p(params, "alpha", 100) / 100;
    return { style: { opacity: String(alpha) } };
  },
};

const FI_BLUR_FX: VideoEffectDef = {
  id: "fi-blur-fx",
  kind: "fi-blur-fx",
  name: "FI: Blur FX",
  category: "film-impact-essential",
  description: "Film Impact smooth blur with GPU-accelerated quality.",
  controls: [
    { key: "amount", label: "Blur Amount", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "quality", label: "Quality", type: "select", default: "high", options: [{ label: "Draft", value: "draft" }, { label: "Normal", value: "normal" }, { label: "High", value: "high" }] },
  ],
  buildFilter: (params) => {
    const v = p(params, "amount", 0) * 0.3;
    return { filter: `blur(${v.toFixed(1)}px)` };
  },
};

const FI_VIGNETTE_FX: VideoEffectDef = {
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
    { key: "highlight", label: "Highlights", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
  ],
  buildFilter: (params) => {
    const amount = p(params, "amount", 50) / 100;
    const mid = p(params, "midpoint", 50) / 100;
    return {
      style: {
        boxShadow: `inset 0 0 ${(mid * 200).toFixed(0)}px ${(amount * 100).toFixed(0)}px rgba(0,0,0,${amount.toFixed(2)})`,
      },
    };
  },
};

const FI_MOSAIC_FX: VideoEffectDef = {
  id: "fi-mosaic-fx",
  kind: "fi-mosaic-fx",
  name: "FI: Mosaic FX",
  category: "film-impact-essential",
  description: "Pixelation / mosaic censoring or stylistic effect.",
  controls: [
    { key: "blockWidth", label: "Block Width", type: "range", default: 20, min: 1, max: 200, step: 1, unit: "px", animatable: true },
    { key: "blockHeight", label: "Block Height", type: "range", default: 20, min: 1, max: 200, step: 1, unit: "px", animatable: true },
    { key: "sharpColors", label: "Sharp Colors", type: "toggle", default: false },
  ],
  buildFilter: (params) => {
    const w = p(params, "blockWidth", 20);
    const scale = 1 / w;
    return {
      style: {
        imageRendering: "pixelated",
        transform: `scale(${scale.toFixed(4)}) scale(${w})`,
      },
    };
  },
};

const FI_ROUNDED_CROP_FX: VideoEffectDef = {
  id: "fi-rounded-crop-fx",
  kind: "fi-rounded-crop-fx",
  name: "FI: Rounded Crop FX",
  category: "film-impact-essential",
  description: "Crops the clip with rounded corners, useful for social media framing.",
  controls: [
    { key: "radius", label: "Corner Radius", type: "range", default: 0, min: 0, max: 50, step: 0.5, unit: "%", animatable: true },
    { key: "feather", label: "Edge Feather", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
  ],
  buildFilter: (params) => {
    const r = p(params, "radius", 0);
    return { style: { borderRadius: `${r}%`, overflow: "hidden" } };
  },
};

const FI_STROKE_FX: VideoEffectDef = {
  id: "fi-stroke-fx",
  kind: "fi-stroke-fx",
  name: "FI: Stroke FX",
  category: "film-impact-essential",
  description: "Adds a coloured stroke/outline around the clip boundary.",
  controls: [
    { key: "size", label: "Stroke Size", type: "range", default: 4, min: 0, max: 50, step: 1, unit: "px", animatable: true },
    { key: "color", label: "Stroke Color", type: "color", default: "#ffffff" },
    { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const size = p(params, "size", 4);
    const color = p(params, "color", "#ffffff");
    const alpha = p(params, "opacity", 100) / 100;
    return { style: { outline: `${size}px solid ${color}`, outlineOffset: `-${size}px`, opacity: String(alpha) } };
  },
};

const FI_LONG_SHADOW_FX: VideoEffectDef = {
  id: "fi-long-shadow-fx",
  kind: "fi-long-shadow-fx",
  name: "FI: Long Shadow FX",
  category: "film-impact-essential",
  description: "Generates a stylised long flat shadow.",
  controls: [
    { key: "angle", label: "Angle", type: "range", default: 315, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "length", label: "Length", type: "range", default: 100, min: 0, max: 1000, step: 1, unit: "px", animatable: true },
    { key: "color", label: "Shadow Color", type: "color", default: "#000000" },
    { key: "opacity", label: "Opacity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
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
  },
};

// ─────────────────────────────────────────────────────────────────────────────
// FILM IMPACT — LIGHTS & BLURS
// ─────────────────────────────────────────────────────────────────────────────

const FI_RGB_SPLIT_FX: VideoEffectDef = {
  id: "fi-rgb-split-fx",
  kind: "fi-rgb-split-fx",
  name: "FI: RGB Split FX",
  category: "film-impact-lights",
  description: "Chromatic aberration / RGB channel split effect.",
  controls: [
    { key: "amount", label: "Amount", type: "range", default: 0, min: 0, max: 50, step: 0.5, unit: "px", animatable: true },
    { key: "angle", label: "Angle", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
  ],
  buildFilter: (params) => {
    const amt = p(params, "amount", 0);
    return { filter: `blur(${amt * 0.05}px) saturate(${1 + amt * 0.02})` };
  },
};

const FI_EDGE_GLOW_FX: VideoEffectDef = {
  id: "fi-edge-glow-fx",
  kind: "fi-edge-glow-fx",
  name: "FI: Edge Glow FX",
  category: "film-impact-lights",
  description: "Neon glow added to high-contrast edges.",
  controls: [
    { key: "glowRadius", label: "Glow Radius", type: "range", default: 10, min: 0, max: 100, step: 1, unit: "px", animatable: true },
    { key: "glowColor", label: "Glow Color", type: "color", default: "#00ffff" },
    { key: "glowIntensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const r = p(params, "glowRadius", 10);
    const color = p(params, "glowColor", "#00ffff");
    const intensity = p(params, "glowIntensity", 50) / 100;
    return { style: { filter: `drop-shadow(0 0 ${r}px ${color})`, opacity: String(0.5 + intensity * 0.5) } };
  },
};

const FI_ECHO_GLOW_FX: VideoEffectDef = {
  id: "fi-echo-glow-fx",
  kind: "fi-echo-glow-fx",
  name: "FI: Echo Glow FX",
  category: "film-impact-lights",
  description: "Multi-layered glow with echoing falloff.",
  controls: [
    { key: "layers", label: "Layers", type: "range", default: 3, min: 1, max: 8, step: 1, animatable: false },
    { key: "glowSize", label: "Glow Size", type: "range", default: 20, min: 0, max: 200, step: 1, unit: "px", animatable: true },
    { key: "glowColor", label: "Color", type: "color", default: "#ff6600" },
    { key: "falloff", label: "Falloff", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const size = p(params, "glowSize", 20);
    const color = p(params, "glowColor", "#ff6600");
    const layers = Math.round(p(params, "layers", 3));
    const shadows = Array.from({ length: layers }, (_, i) =>
      `0 0 ${size * (i + 1)}px ${color}`
    ).join(", ");
    return { style: { filter: `drop-shadow(0 0 ${size}px ${color})`, boxShadow: shadows } };
  },
};

const FI_BOKEH_BLUR_FX: VideoEffectDef = {
  id: "fi-bokeh-blur-fx",
  kind: "fi-bokeh-blur-fx",
  name: "FI: Bokeh Blur FX",
  category: "film-impact-lights",
  description: "Photographic bokeh blur simulating shallow depth of field.",
  controls: [
    { key: "amount", label: "Amount", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "bokehShape", label: "Shape", type: "select", default: "circle", options: [{ label: "Circle", value: "circle" }, { label: "Hexagon", value: "hexagon" }, { label: "Star", value: "star" }] },
    { key: "highlightBoost", label: "Highlight Boost", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
  ],
  buildFilter: (params) => {
    const v = p(params, "amount", 0) * 0.2;
    const boost = p(params, "highlightBoost", 0) / 100;
    return { filter: `blur(${v.toFixed(1)}px) brightness(${1 + boost * 0.3})` };
  },
};

const FI_FOCUS_BLUR_FX: VideoEffectDef = {
  id: "fi-focus-blur-fx",
  kind: "fi-focus-blur-fx",
  name: "FI: Focus Blur FX",
  category: "film-impact-lights",
  description: "Radial blur that keeps center sharp and blurs edges.",
  controls: [
    { key: "amount", label: "Amount", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "centerX", label: "Focus X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Focus Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "focusSize", label: "Focus Size", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const v = p(params, "amount", 0) * 0.1;
    return { filter: `blur(${v.toFixed(1)}px)` };
  },
};

const FI_GLINT_FX: VideoEffectDef = {
  id: "fi-glint-fx",
  kind: "fi-glint-fx",
  name: "FI: Glint FX",
  category: "film-impact-lights",
  description: "Star-shaped light glint on bright areas.",
  controls: [
    { key: "threshold", label: "Threshold", type: "range", default: 200, min: 0, max: 255, step: 1, animatable: true },
    { key: "length", label: "Glint Length", type: "range", default: 50, min: 0, max: 300, step: 1, unit: "px", animatable: true },
    { key: "rotation", label: "Rotation", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "color", label: "Color", type: "color", default: "#ffffff" },
  ],
  buildFilter: (params) => {
    const len = p(params, "length", 50);
    const color = p(params, "color", "#ffffff");
    return { filter: `drop-shadow(0 0 ${(len * 0.1).toFixed(1)}px ${color}) brightness(1.1)` };
  },
};

const FI_LIGHT_LEAKS_FX: VideoEffectDef = {
  id: "fi-light-leaks-fx",
  kind: "fi-light-leaks-fx",
  name: "FI: Light Leaks FX",
  category: "film-impact-lights",
  description: "Organic light leak overlays in warm or cool tones.",
  controls: [
    { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "warmth", label: "Warmth", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "leakStyle", label: "Style", type: "select", default: "warm", options: [{ label: "Warm", value: "warm" }, { label: "Cool", value: "cool" }, { label: "Flare", value: "flare" }] },
  ],
  buildFilter: (params) => {
    const intensity = p(params, "intensity", 50) / 100;
    const warmth = p(params, "warmth", 0);
    const hue = warmth > 0 ? -20 : 180;
    return { filter: `brightness(${1 + intensity * 0.3}) hue-rotate(${hue * (Math.abs(warmth) / 100)}deg) saturate(${1 + intensity * 0.5})` };
  },
};

const FI_VOLUMETRIC_RAYS_FX: VideoEffectDef = {
  id: "fi-volumetric-rays-fx",
  kind: "fi-volumetric-rays-fx",
  name: "FI: Volumetric Rays FX",
  category: "film-impact-lights",
  description: "God rays / volumetric light shafts emanating from a point.",
  controls: [
    { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "rayLength", label: "Ray Length", type: "range", default: 200, min: 0, max: 1000, step: 10, unit: "px", animatable: true },
    { key: "sourceX", label: "Source X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "sourceY", label: "Source Y", type: "range", default: 10, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "color", label: "Ray Color", type: "color", default: "#fff9e6" },
  ],
  buildFilter: (params) => {
    const intensity = p(params, "intensity", 50) / 100;
    return { filter: `brightness(${1 + intensity * 0.4}) blur(${intensity}px)` };
  },
};

const FI_WONDER_GLOW_FX: VideoEffectDef = {
  id: "fi-wonder-glow-fx",
  kind: "fi-wonder-glow-fx",
  name: "FI: Wonder Glow FX",
  category: "film-impact-lights",
  description: "Dreamy soft glow perfect for music and beauty work.",
  controls: [
    { key: "glowAmount", label: "Glow Amount", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "glowRadius", label: "Glow Radius", type: "range", default: 15, min: 0, max: 100, step: 1, unit: "px", animatable: true },
    { key: "tint", label: "Tint", type: "color", default: "#ffffff" },
    { key: "blendMode", label: "Blend Mode", type: "select", default: "screen", options: [{ label: "Screen", value: "screen" }, { label: "Add", value: "add" }, { label: "Soft Light", value: "soft-light" }] },
  ],
  buildFilter: (params) => {
    const amt = p(params, "glowAmount", 50) / 100;
    const r = p(params, "glowRadius", 15);
    const color = p(params, "tint", "#ffffff");
    return { filter: `blur(${(r * 0.2).toFixed(1)}px) brightness(${1 + amt * 0.3}) drop-shadow(0 0 ${r}px ${color})` };
  },
};

// ─────────────────────────────────────────────────────────────────────────────
// FILM IMPACT — MOTION FX
// ─────────────────────────────────────────────────────────────────────────────

const FI_CAMERA_SHAKE_FX: VideoEffectDef = {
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
    { key: "rotationAmount", label: "Rotation", type: "range", default: 0, min: 0, max: 30, step: 0.5, unit: "°", animatable: true },
  ],
  buildFilter: (params) => {
    const intensity = p(params, "intensity", 10);
    return { style: { transform: `translate(${intensity * 0.05}px, ${intensity * 0.03}px)` } };
  },
};

// ─────────────────────────────────────────────────────────────────────────────
// STYLIZE
// ─────────────────────────────────────────────────────────────────────────────

const POSTERIZE: VideoEffectDef = {
  id: "stylize-posterize",
  kind: "posterize",
  name: "Posterize",
  category: "stylize",
  description: "Reduces the number of tonal levels in each color channel.",
  controls: [
    { key: "levels", label: "Levels", type: "range", default: 6, min: 2, max: 64, step: 1, animatable: true },
  ],
  buildFilter: (params) => {
    const levels = p(params, "levels", 6);
    const contrast = levels < 32 ? 1 + (32 - levels) * 0.05 : 1;
    return { filter: `contrast(${contrast.toFixed(2)}) saturate(${1 + (32 - levels) * 0.02})` };
  },
};

const SEPIA: VideoEffectDef = {
  id: "stylize-sepia",
  kind: "sepia",
  name: "Sepia",
  category: "stylize",
  description: "Applies a warm, vintage brown tone to the clip.",
  controls: [
    { key: "amount", label: "Amount", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const v = p(params, "amount", 100) / 100;
    return { filter: `sepia(${v.toFixed(2)})` };
  },
};

const GLOW: VideoEffectDef = {
  id: "stylize-glow",
  kind: "glow",
  name: "Glow",
  category: "stylize",
  description: "Soft diffuse glow that brightens highlights.",
  controls: [
    { key: "amount", label: "Amount", type: "range", default: 20, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "radius", label: "Radius", type: "range", default: 10, min: 0, max: 50, step: 1, unit: "px", animatable: true },
  ],
  buildFilter: (params) => {
    const amt = p(params, "amount", 20) / 100;
    const r = p(params, "radius", 10);
    return { filter: `blur(${r * 0.3}px) brightness(${1 + amt * 0.4})` };
  },
};

// Standalone simple effects (for quick adjustments panel)
const BRIGHTNESS_EFFECT: VideoEffectDef = {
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

const CONTRAST_EFFECT: VideoEffectDef = {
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

const SATURATION_EFFECT: VideoEffectDef = {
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



export const EFFECT_CATEGORY_ORDER: EffectCategory[] = [
  "adjust", "blur-sharpen", "color-correction", "channel", "distort",
  "film-impact-essential", "film-impact-lights", "film-impact-motion", "film-impact-tools",
  "stylize", "transform", "perspective", "time", "generate", "keying",
  "noise-grain", "image-control", "immersive-video", "transition-effect", "utility"
];

export const EFFECT_CATEGORY_LABELS: Record<EffectCategory, string> = {
  "adjust": "Adjust",
  "blur-sharpen": "Blur & Sharpen",
  "color-correction": "Color Correction",
  "channel": "Channel",
  "distort": "Distort",
  "film-impact-essential": "Film Impact Essential FX",
  "film-impact-lights": "Film Impact Lights & Blurs FX",
  "film-impact-motion": "Film Impact Motion FX",
  "film-impact-tools": "Film Impact Tools FX",
  "generate": "Generate",
  "image-control": "Image Control",
  "immersive-video": "Immersive Video",
  "keying": "Keying",
  "noise-grain": "Noise & Grain",
  "perspective": "Perspective",
  "stylize": "Stylize",
  "time": "Time",
  "transform": "Transform",
  "transition-effect": "Transition Effect",
  "utility": "Utility",
};

export function getEffectsByCategory(category: EffectCategory): VideoEffectDef[] {
  return VIDEO_EFFECTS.filter(e => e.category === category);
}

export function getEffectDef(kind: string): VideoEffectDef | undefined {
  return VIDEO_EFFECTS.find(e => e.kind === kind);
}

// GPU-capable effect kinds (supported by GpuVideoWrapper WebGL shader)
export const GPU_CAPABLE_EFFECTS = [
  "lumetri-color",
  "asc-cdl",
  "brightness-contrast",
  "brightness",
  "contrast",
  "saturation",
  "hue-rotate",
  "hueRotate",
  "sepia",
  "invert",
  "gaussian-blur",
  "camera-blur",
  "directional-blur",
  "unsharp-mask",
  "color-balance",
  "tint",
  "extract",
  "sharpen",
  "levels",
  "procamp",
  "posterize",
  "lighting-effects",
  "glow",
];

export function isGpuCapable(kind: string): boolean {
  return GPU_CAPABLE_EFFECTS.includes(kind);
}

// ─────────────────────────────────────────────────────────────────────────────
// REGISTRY
// ─────────────────────────────────────────────────────────────────────────────

// Effect categories disabled per product decision. Definitions stay in
// the registry and still appear in the Effects panel, but are GRAYED OUT and
// cannot be applied. Renderer support remains so old projects keep rendering.
export const DISABLED_EFFECT_CATEGORIES = new Set<EffectCategory>([
  "film-impact-essential",
  "film-impact-lights",
  "film-impact-motion",
  "film-impact-tools",
  "distort",
  "stylize",
]);

export const VIDEO_EFFECTS: VideoEffectDef[] = [
  EXTRACT, LEVELS, LIGHTING_EFFECTS, PROCAMP,
  CAMERA_BLUR, DIRECTIONAL_BLUR, GAUSSIAN_BLUR, SHARPEN, UNSHARP_MASK,
  INVERT,
  ASC_CDL, BRIGHTNESS_EFFECT, CONTRAST_EFFECT, SATURATION_EFFECT, BRIGHTNESS_CONTRAST, COLOR_BALANCE, LUMETRI_COLOR, TINT,
  LENS_DISTORTION, MAGNIFY, MIRROR, OFFSET, SPHERIZE, TURBULENT_DISPLACE, TWIRL, WAVE_WARP,
  FI_ALPHA_FX, FI_BLUR_FX, FI_VIGNETTE_FX, FI_MOSAIC_FX, FI_ROUNDED_CROP_FX, FI_STROKE_FX, FI_LONG_SHADOW_FX,
  FI_RGB_SPLIT_FX, FI_EDGE_GLOW_FX, FI_ECHO_GLOW_FX, FI_BOKEH_BLUR_FX, FI_FOCUS_BLUR_FX, FI_GLINT_FX, FI_LIGHT_LEAKS_FX, FI_VOLUMETRIC_RAYS_FX, FI_WONDER_GLOW_FX,
  FI_CAMERA_SHAKE_FX,
  POSTERIZE, SEPIA, GLOW,
];

// Derived from the full registry so every effect in a disabled category is
// covered automatically (FilmImpact FX + Distort + Stylize).
const DISABLED_EFFECT_KINDS = new Set(
  VIDEO_EFFECTS.filter((e) => DISABLED_EFFECT_CATEGORIES.has(e.category)).map((e) => e.kind)
);

export function isEffectDisabled(kind: string): boolean {
  return DISABLED_EFFECT_KINDS.has(kind);
}
