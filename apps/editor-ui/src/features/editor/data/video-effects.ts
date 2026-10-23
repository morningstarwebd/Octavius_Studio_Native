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
 *   keying | lights | noise-grain | perspective | stylize | time |
 *   transform | transition-effect | utility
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
  | "lights"
  | "noise-grain"
  | "perspective"
  | "stylize"
  | "time"
  | "transform"
  | "transition-effect"
  | "utility"

export type EffectControlType = "range" | "color" | "select" | "toggle" | "text";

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

/**
 * A CSS number: at most two decimals, with the trailing zeros dropped.
 *
 * `blur(0.00px)` is not the same string as `blur(0px)`, and the panel's
 * "an effect at zero strength must render nothing" check looks at the
 * literal arguments - so a zero must stay a bare `0`.
 */
function cssNum(n: number): string {
	return String(Number(n.toFixed(2)));
}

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

/**
 * THE BROWSER STAND-IN CONVENTION (Blur & Sharpen).
 *
 * The Rust renderer is the definition of these effects: the donor kernels
 * in `renderer/src/vendor/blur.rs` are the real implementation, and the
 * native preview renders them.
 *
 * `buildFilter` is the BROWSER approximation - the CSS stand-in used by the
 * export path and by browser-rendered clip layers. CSS cannot express an
 * iris gather, a per-channel bleed, a luminance-variable blur or a focus
 * field, so each stand-in composes the closest CSS primitives AND says so.
 *
 * WHY THIS WAS REWRITTEN
 * -----------------------
 * Six of the ten Blur & Sharpen entries used to emit the IDENTICAL
 * `blur(Npx)` string, Sharpen and Median emitted NOTHING at all, and Unsharp
 * Mask emitted a `contrast()` - which is not an unsharp mask. The panel
 * therefore showed a row of effects that all looked the same, or did not
 * look like anything.
 *
 * Each stand-in is now DISTINCT (so the row reads as ten effects, not one
 * effect ten times) and each does SOMETHING (so nothing renders as a no-op).
 * None of them is the donor kernel - the Rust renderer is - and the
 * difference is documented here rather than left to be discovered.
 *
 * Each stand-in names the donor behaviour it is standing in for.
 */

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
    // The donor's smear axis is `(sin(dir), -cos(dir))` (donor
    // `gpufx.rs:310`), so angle 0 smears UPWARD and angle 90 smears
    // RIGHTWARD. The CSS stand-in stretches along `rotate(theta)`'s axis, so
    // it needs `theta = angle - 90` to point where the donor points.
    const axis = angle - 90;
    return {
      filter: `blur(${(len * 0.3).toFixed(1)}px)`,
      style: {
        transform: `rotate(${axis}deg) scaleX(${1 + len * 0.02}) rotate(${-axis}deg)`,
      },
    };
  },
};

/**
 * Canonical default for the Gaussian Blur "repeat edge pixels" option.
 *
 * The catalogue, the Rust evaluator (`effect_eval.rs` → a missing value maps
 * to 1.0) and the browser GPU wrapper (`!== false ? 1 : 0`) all treat a
 * MISSING value as TRUE. The Gaussian Blur panel fallback used to say FALSE,
 * so an effect with no explicit value behaved differently in the panel than
 * in every renderer.
 */
export const GAUSSIAN_BLUR_REPEAT_EDGE_DEFAULT = true;

const GAUSSIAN_BLUR: VideoEffectDef = {
  id: "blur-gaussian",
  kind: "gaussian-blur",
  name: "Gaussian Blur",
  category: "blur-sharpen",
  description: "Classic smooth Gaussian blur. Use for backgrounds, censoring or soft focus.",
  controls: [
    { key: "bluriness", label: "Bluriness", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "px", animatable: true },
    { key: "dimensions", label: "Dimensions", type: "select", default: "both", options: [{ label: "Both", value: "both" }, { label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] },
    { key: "repeatEdgePixels", label: "Repeat Edge Pixels", type: "toggle", default: GAUSSIAN_BLUR_REPEAT_EDGE_DEFAULT },
  ],
  buildFilter: (params) => {
    // ONE AUTHORITY PER EFFECT: the native renderer blurs with the donor's
    // SIGMA, `blurriness * px_scale * 0.5` (donor `gpufx.rs:293`), and CSS's
    // `blur(Npx)` is a Gaussian of sigma N - so the stand-in uses the SAME
    // sigma the native path renders.
    const v = p(params, "bluriness", 0) * 0.5;
    return { filter: `blur(${cssNum(v)}px)` };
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
  // The donor's sharpen is a Laplacian/unsharp kernel, which CSS has no
  // equivalent for. The closest CSS stand-in is a local-contrast lift: the
  // `contrast()` raises the tonal separation and the `brightness()` puts the
  // mid-tone back where the Laplacian would have left it.
  //
  // This used to emit an EMPTY filter, so Sharpen rendered NOTHING in the
  // browser - the effect looked broken rather than approximate.
  buildFilter: (params) => {
    const amount = p(params, "sharpenAmount", 0) / 100;
    const contrast = 1 + amount * 0.6;
    const brightness = 1 + amount * 0.06;
    return {
      filter: `contrast(${contrast.toFixed(3)}) brightness(${brightness.toFixed(3)})`,
    };
  },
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
  // The donor's unsharp mask is a blurred copy subtracted from the
  // original (donor `vfx/blur.rs` / `effects.rs:804-814`): local contrast
  // plus edge brightness, with a THRESHOLD so flat areas are untouched.
  //
  // CSS has no threshold, so the stand-in is a contrast lift plus a
  // saturation lift, and it is applied AFTER a blur so the mask has
  // something to sharpen against.
  buildFilter: (params) => {
    const amount = p(params, "amount", 0) / 100;
    const radius = p(params, "radius", 1.0);
    const contrast = 1 + amount * 0.8;
    const saturate = 1 + amount * 0.25;
    const soft = Math.min(1.5, radius * 0.2);
    return {
      filter: `blur(${soft.toFixed(2)}px) contrast(${contrast.toFixed(3)}) saturate(${saturate.toFixed(3)})`,
    };
  },
};

// REMOVED: REDUCE_INTERLACE_FICKER (reduce-interlace-flicker) — permanently
// removed from the effects registry per product decision. Renderer branches
// for this kind elsewhere are dead code kept only so old projects don't crash.

// ── Donor-adopted blur (Batch B): real CPU kernels in the native renderer
// (vendor/blur.rs). Browser buildFilter approximations are preview stand-ins;
// the desktop native preview and export run the vendored donor math. ──

const BOKEH_BLUR: VideoEffectDef = {
  id: "blur-bokeh",
  kind: "bokeh-blur",
  name: "Bokeh Blur",
  category: "blur-sharpen",
  description: "Lens-iris shaped gather blur with highlight bloom into iris-shaped discs.",
  controls: [
    { key: "amount", label: "Blur Amount", type: "range", default: 60, min: 10, max: 500, step: 1, unit: "px", animatable: true },
    { key: "shape", label: "Iris Shape", type: "select", default: "hexagon", options: [{ label: "Circle", value: "circle" }, { label: "Triangle", value: "triangle" }, { label: "Square", value: "square" }, { label: "Pentagon", value: "pentagon" }, { label: "Hexagon", value: "hexagon" }, { label: "Octagon", value: "octagon" }] },
    { key: "rotation", label: "Iris Rotation", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "highlight", label: "Highlight Brightness", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "threshold", label: "Highlight Threshold", type: "range", default: 80, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  // The donor's bokeh is an IRIS GATHER with a HIGHLIGHT BOOST (donor
  // `vfx/blur.rs:39-51`): bright points bloom into iris-shaped discs while
  // the rest of the frame blurs. CSS has no iris, so the stand-in is the
  // gather plus the energy lift the boost performs.
  buildFilter: (params) => {
    const v = p(params, "amount", 60) * 0.3;
    const highlight = p(params, "highlight", 50) / 100;
    const brightness = 1 + highlight * 0.35;
    return {
      filter: `blur(${v.toFixed(1)}px) brightness(${brightness.toFixed(3)})`,
    };
  },
};

const CHANNEL_BLUR: VideoEffectDef = {
  id: "blur-channel",
  kind: "channel-blur",
  name: "Channel Blur",
  category: "blur-sharpen",
  description: "Independent Gaussian blur per red, green, blue and alpha channel.",
  controls: [
    { key: "red", label: "Red Blurriness", type: "range", default: 100, min: 0, max: 1000, step: 1, unit: "px", animatable: true },
    { key: "green", label: "Green Blurriness", type: "range", default: 100, min: 0, max: 1000, step: 1, unit: "px", animatable: true },
    { key: "blue", label: "Blue Blurriness", type: "range", default: 100, min: 0, max: 1000, step: 1, unit: "px", animatable: true },
    { key: "alpha", label: "Alpha Blurriness", type: "range", default: 100, min: 0, max: 1000, step: 1, unit: "px", animatable: true },
    { key: "repeatEdgePixels", label: "Repeat Edge Pixels", type: "toggle", default: false },
    { key: "dimensions", label: "Blur Dimensions", type: "select", default: "both", options: [{ label: "Horizontal and Vertical", value: "both" }, { label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] },
  ],
  // The donor's channel blur is an INDEPENDENT Gaussian per R/G/B/A
  // (donor `vfx/blur.rs:94-112`): the channels bleed into each other at
  // different rates, which is what leaves coloured fringes at edges. CSS has
  // no per-channel blur, so the stand-in is the bleed plus the saturation
  // lift that keeps the separated channels visible instead of averaging
  // straight to grey.
  buildFilter: (params) => {
    // The donor's channel blur blurs each channel with sigma
    // `value * px_scale * 0.5` (donor `vfx/blur.rs:98`). CSS has no
    // per-channel blur, so the stand-in is the bleed at the donor's sigma.
    const v =
      Math.max(p(params, "red", 100), p(params, "green", 100), p(params, "blue", 100)) * 0.5;
    const saturate = 1 + Math.min(v / 12, 0.6);
    return {
      filter: `blur(${v.toFixed(1)}px) saturate(${saturate.toFixed(3)})`,
    };
  },
};

const COMPOUND_BLUR: VideoEffectDef = {
  id: "blur-compound",
  kind: "compound-blur",
  name: "Compound Blur",
  category: "blur-sharpen",
  description: "Blur amount per pixel mapped from this layer's own luminance. Cross-track blur layers are not supported.",
  controls: [
    { key: "max", label: "Maximum Blur", type: "range", default: 100, min: 20, max: 500, step: 1, unit: "px", animatable: true },
    { key: "invert", label: "Invert Blur", type: "toggle", default: false },
  ],
  // The donor's compound blur maps THIS LAYER'S LUMINANCE through a
  // five-level variable-blur stack (donor `vfx/blur.rs:136-163`): the
  // bright parts of the frame blur most, the dark parts stay sharp. CSS has
  // no per-pixel radius, so the stand-in is the blur plus the contrast
  // compression the luminance mapping performs.
  buildFilter: (params) => {
    // The donor's compound blur uses sigma `max * px_scale * 0.5`
    // (donor `vfx/blur.rs:137`).
    const v = p(params, "max", 100) * 0.5;
    const contrast = 1 + Math.min(v / 30, 0.4);
    return {
      filter: `blur(${v.toFixed(1)}px) contrast(${contrast.toFixed(3)})`,
    };
  },
};

const FOCUS_BLUR: VideoEffectDef = {
  id: "blur-focus",
  kind: "focus-blur",
  name: "Focus Blur",
  category: "blur-sharpen",
  description: "Sharp inside a radial or linear focus area, blurring smoothly outside it.",
  controls: [
    { key: "shape", label: "Focus Shape", type: "select", default: "radial", options: [{ label: "Radial", value: "radial" }, { label: "Linear", value: "linear" }] },
    { key: "centerX", label: "Focus X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Focus Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "angle", label: "Angle", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "size", label: "Focus Size", type: "range", default: 1000, min: 200, max: 4000, step: 1, unit: "px", animatable: true },
    { key: "feather", label: "Feather", type: "range", default: 1000, min: 200, max: 4000, step: 1, unit: "px", animatable: true },
    { key: "amount", label: "Blur Amount", type: "range", default: 100, min: 20, max: 500, step: 1, unit: "px", animatable: true },
    { key: "show", label: "Show Focus Area", type: "toggle", default: false },
  ],
  // The donor's focus blur keeps a FOCUS AREA sharp and blurs outward
  // through the same five-level stack (donor `vfx/blur.rs:165-190`). CSS
  // cannot mask by radius, so the stand-in blurs the frame and lifts the
  // brightness of what is meant to stay in focus.
  buildFilter: (params) => {
    // The donor's focus blur uses sigma `amount * px_scale * 0.5`
    // (donor `vfx/blur.rs:166`).
    const v = p(params, "amount", 100) * 0.5;
    const size = p(params, "size", 200);
    const feather = p(params, "feather", 200);
    // A wider focus area means less of the frame is blurred.
    const lift = 1 + (feather / Math.max(1, size)) * 0.12;
    return {
      filter: `blur(${v.toFixed(1)}px) brightness(${lift.toFixed(3)})`,
    };
  },
};

// ─────────────────────────────────────────────────────────────────────────────
// IMAGE CONTROL (Wave 1 donor-adopted: real CPU kernels in the native renderer,
// vendor/color.rs). Browser buildFilter approximations are preview stand-ins;
// the desktop native preview and export run the vendored donor math.
// ─────────────────────────────────────────────────────────────────────────────

const BLACK_WHITE: VideoEffectDef = {
  id: "ic-black-white",
  kind: "black-white",
  name: "Black & White",
  category: "image-control",
  description: "Converts the image to grayscale using broadcast luma.",
  controls: [],
  buildFilter: () => ({ filter: "grayscale(1)" }),
};

const COLOR_PASS: VideoEffectDef = {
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

const GAMMA_CORRECTION: VideoEffectDef = {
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

const CHANNEL_MIX: VideoEffectDef = {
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

const COLOR_REPLACE: VideoEffectDef = {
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
    { key: "shape", label: "Shape", type: "select", default: "circle", options: [{ label: "Circle", value: "circle" }, { label: "Square", value: "square" }] },
    { key: "feather", label: "Feather", type: "range", default: 0, min: 0, max: 200, step: 1, unit: "px", animatable: true },
    { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "mode", label: "Blending Mode", type: "select", default: "normal", options: [{ label: "Normal", value: "normal" }, { label: "Add", value: "add" }, { label: "Screen", value: "screen" }, { label: "Multiply", value: "multiply" }, { label: "Overlay", value: "overlay" }] },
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
    { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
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
    { key: "blend", label: "Blend With Original", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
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
    { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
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
    { key: "displacementKind", label: "Displacement", type: "select", default: "turbulent", options: [{ label: "Turbulent", value: "turbulent" }, { label: "Bulge", value: "bulge" }, { label: "Twist", value: "twist" }, { label: "Turbulent Smoother", value: "turbulent-smoother" }, { label: "Bulge Smoother", value: "bulge-smoother" }, { label: "Twist Smoother", value: "twist-smoother" }, { label: "Vertical", value: "vertical" }, { label: "Horizontal", value: "horizontal" }, { label: "Cross", value: "cross" }] },
    { key: "displacement", label: "Amount", type: "range", default: 50, min: 0, max: 500, step: 1, animatable: true },
    { key: "size", label: "Size", type: "range", default: 50, min: 1, max: 200, step: 1, animatable: true },
    { key: "offsetX", label: "Offset X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "offsetY", label: "Offset Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "offset", label: "Offset (Legacy)", type: "range", default: 0, min: 0, max: 100, step: 0.1, animatable: true },
    { key: "complexity", label: "Complexity", type: "range", default: 1, min: 1, max: 10, step: 0.5, animatable: true },
    { key: "evolution", label: "Evolution", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "cycle", label: "Cycle Evolution", type: "toggle", default: false },
    { key: "cycleRevs", label: "Cycle Revolutions", type: "range", default: 1, min: 1, max: 20, step: 1, animatable: true },
    { key: "seed", label: "Random Seed", type: "range", default: 1, min: 0, max: 1000, step: 1, animatable: true },
    { key: "pinning", label: "Pinning", type: "select", default: "all", options: [{ label: "None", value: "none" }, { label: "Pin All", value: "all" }, { label: "Pin Horizontal", value: "horizontal" }, { label: "Pin Vertical", value: "vertical" }] },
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

const CORNER_PIN: VideoEffectDef = {
  id: "distort-corner-pin",
  kind: "corner-pin",
  name: "Corner Pin",
  category: "distort",
  description: "Projective warp moving the layer corners to four points.",
  controls: [
    { key: "upperLeftX", label: "Upper Left X", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "upperLeftY", label: "Upper Left Y", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "upperRightX", label: "Upper Right X", type: "range", default: 100, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "upperRightY", label: "Upper Right Y", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "lowerRightX", label: "Lower Right X", type: "range", default: 100, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "lowerRightY", label: "Lower Right Y", type: "range", default: 100, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "lowerLeftX", label: "Lower Left X", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "lowerLeftY", label: "Lower Left Y", type: "range", default: 100, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

// ─────────────────────────────────────────────────────────────────────────────
// KEYING (Batch C donor-adopted: real CPU kernels in the native renderer,
// vendor/keying.rs). No CSS preview approximation exists for keying, so the
// browser preview is intentionally empty and the desktop native preview plus
// export run the vendored donor math. Ultra Key carries the full donor spill
// + color-correction stage (donor vfx/color.rs:324-351) and matte contrast.
// ─────────────────────────────────────────────────────────────────────────────

const ULTRA_KEY: VideoEffectDef = {
  id: "key-ultra",
  kind: "ultra-key",
  name: "Ultra Key",
  category: "keying",
  description: "Chroma key with tolerance, spill suppression and matte output modes.",
  controls: [
    { key: "keyColor", label: "Key Color", type: "color", default: "#00cc33" },
    { key: "output", label: "Output", type: "select", default: "composite", options: [{ label: "Composite", value: "composite" }, { label: "Alpha Channel", value: "alpha" }, { label: "Color Channel", value: "color" }] },
    { key: "setting", label: "Setting", type: "select", default: "default", options: [{ label: "Default", value: "default" }, { label: "Relaxed", value: "relaxed" }, { label: "Aggressive", value: "aggressive" }, { label: "Custom", value: "custom" }] },
    { key: "transparency", label: "Transparency", type: "range", default: 45, min: 0, max: 100, step: 1, animatable: true },
    { key: "highlight", label: "Highlight", type: "range", default: 10, min: 0, max: 100, step: 1, animatable: true },
    { key: "shadow", label: "Shadow", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
    { key: "tolerance", label: "Tolerance", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
    { key: "pedestal", label: "Pedestal", type: "range", default: 10, min: 0, max: 100, step: 1, animatable: true },
    { key: "choke", label: "Choke", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    { key: "soften", label: "Soften", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    { key: "contrast", label: "Matte Contrast", type: "range", default: 0, min: 0, max: 100, step: 1, animatable: true },
    { key: "mid_point", label: "Contrast Mid Point", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
    { key: "spill", label: "Spill", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
    { key: "desaturate", label: "Spill Desaturate", type: "range", default: 25, min: 0, max: 100, step: 1, animatable: true },
    { key: "range", label: "Spill Range", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
    { key: "spill_luma", label: "Spill Luma Comp", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
    { key: "cc_saturation", label: "CC Saturation", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true },
    { key: "cc_hue", label: "CC Hue", type: "range", default: 0, min: -180, max: 180, step: 1, unit: "°", animatable: true },
    { key: "cc_luminance", label: "CC Luminance", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const COLOR_KEY: VideoEffectDef = {
  id: "key-color",
  kind: "color-key",
  name: "Color Key",
  category: "keying",
  description: "Keys out a single color with tolerance and edge feather.",
  controls: [
    { key: "color", label: "Key Color", type: "color", default: "#0000ff" },
    { key: "tolerance", label: "Color Tolerance", type: "range", default: 0, min: 0, max: 255, step: 1, animatable: true },
    { key: "feather", label: "Edge Feather", type: "range", default: 0, min: 0, max: 50, step: 0.1, animatable: true },
  ],
  buildFilter: () => ({}),
};

const LUMA_KEY: VideoEffectDef = {
  id: "key-luma",
  kind: "luma-key",
  name: "Luma Key",
  category: "keying",
  description: "Keys out brightness ranges between a cutoff and a threshold.",
  controls: [
    { key: "threshold", label: "Threshold", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "cutoff", label: "Cutoff", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const ALPHA_ADJUST: VideoEffectDef = {
  id: "key-alpha",
  kind: "alpha-adjust",
  name: "Alpha Adjust",
  category: "keying",
  description: "Scales, ignores or inverts the alpha channel, with a matte-only view mode.",
  controls: [
    { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "ignore", label: "Ignore Alpha", type: "toggle", default: false },
    { key: "invert", label: "Invert Alpha", type: "toggle", default: false },
    { key: "mask_only", label: "Mask Only", type: "toggle", default: false },
  ],
  buildFilter: (params) => {
    const o = p(params, "opacity", 100) / 100;
    return { style: { opacity: String(o) } };
  },
};

const LOGO_CUTOUT: VideoEffectDef = {
  id: "key-logo",
  kind: "logo-cutout",
  name: "Logo Cutout",
  category: "keying",
  description: "Removes a solid background by color differencing, with fringe removal.",
  controls: [
    { key: "background", label: "Background", type: "select", default: "white", options: [{ label: "White", value: "white" }, { label: "Black", value: "black" }, { label: "Custom Color", value: "custom" }] },
    { key: "color", label: "Background Color", type: "color", default: "#ffffff" },
    { key: "threshold", label: "Threshold", type: "range", default: 5, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "softness", label: "Softness", type: "range", default: 10, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "unmultiply", label: "Remove Fringe", type: "toggle", default: true },
    { key: "invert", label: "Invert", type: "toggle", default: false },
  ],
  buildFilter: () => ({}),
};

// ─────────────────────────────────────────────────────────────────────────────
// TRANSFORM (Wave 1 donor-adopted: lossless flips in the native renderer)
// ─────────────────────────────────────────────────────────────────────────────

const HORIZONTAL_FLIP: VideoEffectDef = {
  id: "transform-hflip",
  kind: "horizontal-flip",
  name: "Horizontal Flip",
  category: "transform",
  description: "Mirrors the image left to right without resampling loss.",
  controls: [],
  buildFilter: () => ({ style: { transform: "scaleX(-1)" } }),
};

const VERTICAL_FLIP: VideoEffectDef = {
  id: "transform-vflip",
  kind: "vertical-flip",
  name: "Vertical Flip",
  category: "transform",
  description: "Mirrors the image top to bottom without resampling loss.",
  controls: [],
  buildFilter: () => ({ style: { transform: "scaleY(-1)" } }),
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

// ─────────────────────────────────────────────────────────────────────────────
// STYLIZE (Wave 3 donor-adopted: real CPU kernels in the native renderer,
// vendor/stylize.rs). Browser buildFilters are preview stand-ins; empty where
// CSS cannot approximate the donor algorithm. The desktop native preview and
// export run the vendored donor math.
// ─────────────────────────────────────────────────────────────────────────────

const BRUSH_STROKES: VideoEffectDef = {
  id: "stylize-brush-strokes",
  kind: "brush-strokes",
  name: "Brush Strokes",
  category: "stylize",
  description: "Painterly directional strokes with bristle texture and paint-surface modes.",
  controls: [
    { key: "angle", label: "Stroke Angle", type: "range", default: 135, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "size", label: "Brush Size", type: "range", default: 2, min: 0, max: 5, step: 0.1, animatable: true },
    { key: "length", label: "Stroke Length", type: "range", default: 10, min: 0, max: 40, step: 1, animatable: true },
    { key: "density", label: "Stroke Density", type: "range", default: 1, min: 0, max: 2, step: 0.01, animatable: true },
    { key: "randomness", label: "Stroke Randomness", type: "range", default: 1, min: 0, max: 2, step: 0.01, animatable: true },
    { key: "surface", label: "Paint Surface", type: "select", default: "original", options: [{ label: "Paint On Original Image", value: "original" }, { label: "Paint On Transparent", value: "transparent" }, { label: "Paint On White", value: "white" }, { label: "Paint On Black", value: "black" }] },
    { key: "blend", label: "Blend With Original", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const COLOR_EMBOSS: VideoEffectDef = {
  id: "stylize-color-emboss",
  kind: "color-emboss",
  name: "Color Emboss",
  category: "stylize",
  description: "Emboss relief that keeps the picture's colours.",
  controls: [
    { key: "direction", label: "Direction", type: "range", default: 45, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "relief", label: "Relief", type: "range", default: 1, min: 0, max: 10, step: 0.05, animatable: true },
    { key: "contrast", label: "Contrast", type: "range", default: 100, min: 0, max: 500, step: 1, unit: "%", animatable: true },
    { key: "blend", label: "Blend With Original", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const ROUGHEN_EDGES: VideoEffectDef = {
  id: "stylize-roughen-edges",
  kind: "roughen-edges",
  name: "Roughen Edges",
  category: "stylize",
  description: "Fractal-eroded alpha edges: roughen, cut, spiky, rusty and photocopy modes.",
  controls: [
    { key: "edgeType", label: "Edge Type", type: "select", default: "roughen", options: [{ label: "Roughen", value: "roughen" }, { label: "Roughen Color", value: "roughen-color" }, { label: "Cut", value: "cut" }, { label: "Spiky", value: "spiky" }, { label: "Rusty", value: "rusty" }, { label: "Rusty Color", value: "rusty-color" }, { label: "Photocopy", value: "photocopy" }, { label: "Photocopy Color", value: "photocopy-color" }] },
    { key: "edgeColor", label: "Edge Color", type: "color", default: "#cc8033" },
    { key: "border", label: "Border", type: "range", default: 8, min: 0, max: 500, step: 1, unit: "px", animatable: true },
    { key: "sharpness", label: "Edge Sharpness", type: "range", default: 1, min: 0, max: 10, step: 0.1, animatable: true },
    { key: "influence", label: "Fractal Influence", type: "range", default: 1, min: 0, max: 1, step: 0.01, animatable: true },
    { key: "scale", label: "Scale", type: "range", default: 100, min: 10, max: 1000, step: 0.1, unit: "%", animatable: true },
    { key: "stretch", label: "Stretch Width or Height", type: "range", default: 0, min: -10, max: 10, step: 0.05, animatable: true },
    { key: "offsetX", label: "Turbulence Offset X", type: "range", default: 0, min: -2000, max: 2000, step: 1, unit: "px", animatable: true },
    { key: "offsetY", label: "Turbulence Offset Y", type: "range", default: 0, min: -2000, max: 2000, step: 1, unit: "px", animatable: true },
    { key: "complexity", label: "Complexity", type: "range", default: 2, min: 1, max: 10, step: 1, animatable: true },
    { key: "evolution", label: "Evolution", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "seed", label: "Seed", type: "range", default: 0, min: 0, max: 9999, step: 1 },
  ],
  buildFilter: () => ({}),
};

const MOSAIC: VideoEffectDef = {
  id: "stylize-mosaic",
  kind: "mosaic",
  name: "Mosaic",
  category: "stylize",
  description: "Solid-block pixelation with optional soft interpolation between block colours.",
  controls: [
    { key: "horizontal", label: "Horizontal Blocks", type: "range", default: 10, min: 1, max: 200, step: 1, animatable: true },
    { key: "vertical", label: "Vertical Blocks", type: "range", default: 10, min: 1, max: 200, step: 1, animatable: true },
    { key: "softness", label: "Softness", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const FIND_EDGES: VideoEffectDef = {
  id: "stylize-find-edges",
  kind: "find-edges",
  name: "Find Edges",
  category: "stylize",
  description: "Sobel edge magnitude rendered as grayscale, with invert and blend.",
  controls: [
    { key: "invert", label: "Invert", type: "toggle", default: false },
    { key: "blend", label: "Blend With Original", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const STROBE: VideoEffectDef = {
  id: "stylize-strobe",
  kind: "strobe",
  name: "Strobe Light",
  category: "stylize",
  description: "Recolours the frame while the strobe gate is open, on a fixed period.",
  controls: [
    { key: "color", label: "Strobe Color", type: "color", default: "#ffffff" },
    { key: "blend", label: "Blend With Original", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "duration", label: "Strobe Duration (secs)", type: "range", default: 0.05, min: 0, max: 1, step: 0.01, animatable: true },
    { key: "period", label: "Strobe Period (secs)", type: "range", default: 0.5, min: 0, max: 2, step: 0.01, animatable: true },
  ],
  buildFilter: () => ({}),
};

const STROKE: VideoEffectDef = {
  id: "utility-stroke",
  kind: "stroke",
  name: "Stroke",
  category: "utility",
  description: "Solid outline around the layer's alpha, outside, centred or inside the edge.",
  controls: [
    { key: "color", label: "Color", type: "color", default: "#ffffff" },
    { key: "width", label: "Width", type: "range", default: 4, min: 0, max: 100, step: 1, unit: "px", animatable: true },
    { key: "position", label: "Position", type: "select", default: "outside", options: [{ label: "Outside", value: "outside" }, { label: "Center", value: "center" }, { label: "Inside", value: "inside" }] },
    { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "only", label: "Stroke Only", type: "toggle", default: false },
  ],
  buildFilter: (params) => {
    const w = p(params, "width", 4);
    const c = p(params, "color", "#ffffff");
    return { filter: `drop-shadow(0 0 ${w * 0.5}px ${c})` };
  },
};

// ─────────────────────────────────────────────────────────────────────────────
// LIGHTS & GLOWS (Wave 3 Batch 2 donor-adopted: real CPU kernels in the
// native renderer, vendor/lights.rs). Browser buildFilters are preview
// stand-ins; CSS cannot approximate these algorithms so they are empty.
// The desktop native preview and export run the vendored donor math.
// ─────────────────────────────────────────────────────────────────────────────

const ECHO_GLOW: VideoEffectDef = {
  id: "lights-echo-glow",
  kind: "echo-glow",
  name: "Echo Glow",
  category: "lights",
  description: "Glow repeated in widening echoes that fade by decay.",
  controls: [
    { key: "threshold", label: "Threshold", type: "range", default: 60, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "echoes", label: "Echoes", type: "range", default: 4, min: 1, max: 12, step: 1, animatable: true },
    { key: "radius", label: "Radius", type: "range", default: 12, min: 0, max: 500, step: 1, unit: "px", animatable: true },
    { key: "spread", label: "Spread", type: "range", default: 1.8, min: 1, max: 4, step: 0.05, animatable: true },
    { key: "intensity", label: "Intensity", type: "range", default: 100, min: 0, max: 400, step: 1, unit: "%", animatable: true },
    { key: "decay", label: "Decay", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "color", label: "Glow Color", type: "color", default: "#ffd999" },
  ],
  buildFilter: () => ({}),
};

const EDGE_GLOW: VideoEffectDef = {
  id: "lights-edge-glow",
  kind: "edge-glow",
  name: "Edge Glow",
  category: "lights",
  description: "Coloured glow along the picture's edges.",
  controls: [
    { key: "threshold", label: "Edge Threshold", type: "range", default: 20, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "width", label: "Edge Width", type: "range", default: 2, min: 0, max: 50, step: 0.5, unit: "px", animatable: true },
    { key: "radius", label: "Glow Radius", type: "range", default: 10, min: 0, max: 500, step: 1, unit: "px", animatable: true },
    { key: "intensity", label: "Intensity", type: "range", default: 150, min: 0, max: 400, step: 1, unit: "%", animatable: true },
    { key: "color", label: "Glow Color", type: "color", default: "#4dccff" },
    { key: "only", label: "Glow Only", type: "toggle", default: false },
  ],
  buildFilter: () => ({}),
};

const GLINT: VideoEffectDef = {
  id: "lights-glint",
  kind: "glint",
  name: "Glint",
  category: "lights",
  description: "Star streaks radiating from the brightest points.",
  controls: [
    { key: "threshold", label: "Threshold", type: "range", default: 75, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "rays", label: "Rays", type: "select", default: "4", options: [{ label: "2", value: "2" }, { label: "4", value: "4" }, { label: "6", value: "6" }, { label: "8", value: "8" }] },
    { key: "length", label: "Length", type: "range", default: 60, min: 0, max: 400, step: 1, unit: "px", animatable: true },
    { key: "rotation", label: "Rotation", type: "range", default: 45, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "intensity", label: "Intensity", type: "range", default: 100, min: 0, max: 400, step: 1, unit: "%", animatable: true },
    { key: "color", label: "Color", type: "color", default: "#ffffff" },
    { key: "colorize", label: "Colorize", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const LIGHT_LEAKS: VideoEffectDef = {
  id: "lights-light-leaks",
  kind: "light-leaks",
  name: "Light Leaks",
  category: "lights",
  description: "Drifting warm coloured light washes, animated by speed.",
  controls: [
    { key: "c1", label: "Color 1", type: "color", default: "#ff731a" },
    { key: "c2", label: "Color 2", type: "color", default: "#ff2659" },
    { key: "intensity", label: "Intensity", type: "range", default: 70, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "scale", label: "Scale", type: "range", default: 100, min: 20, max: 400, step: 1, unit: "%", animatable: true },
    { key: "direction", label: "Direction", type: "range", default: 30, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "speed", label: "Speed", type: "range", default: 1, min: 0, max: 5, step: 0.05, animatable: true },
    { key: "seed", label: "Seed", type: "range", default: 0, min: 0, max: 9999, step: 1 },
    { key: "mode", label: "Blending Mode", type: "select", default: "screen", options: [{ label: "Screen", value: "screen" }, { label: "Add", value: "add" }, { label: "Overlay", value: "overlay" }] },
  ],
  buildFilter: () => ({}),
};

const RGB_SPLIT: VideoEffectDef = {
  id: "lights-rgb-split",
  kind: "rgb-split",
  name: "RGB Split",
  category: "lights",
  description: "Red and blue sampled from opposite offsets, linear or radial.",
  controls: [
    { key: "mode", label: "Mode", type: "select", default: "linear", options: [{ label: "Linear", value: "linear" }, { label: "Radial", value: "radial" }] },
    { key: "amount", label: "Amount", type: "range", default: 10, min: 0, max: 100, step: 0.5, unit: "px", animatable: true },
    { key: "angle", label: "Angle", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "blend", label: "Blend With Original", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const VOLUMETRIC_RAYS: VideoEffectDef = {
  id: "lights-volumetric-rays",
  kind: "volumetric-rays",
  name: "Volumetric Rays",
  category: "lights",
  description: "Light shafts radiating from a source point.",
  controls: [
    { key: "centerX", label: "Source X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Source Y", type: "range", default: 25, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "threshold", label: "Threshold", type: "range", default: 60, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "length", label: "Ray Length", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "intensity", label: "Intensity", type: "range", default: 100, min: 0, max: 400, step: 1, unit: "%", animatable: true },
    { key: "color", label: "Ray Color", type: "color", default: "#fff2cc" },
    { key: "only", label: "Rays Only", type: "toggle", default: false },
  ],
  buildFilter: () => ({}),
};

const WONDER_GLOW: VideoEffectDef = {
  id: "lights-wonder-glow",
  kind: "wonder-glow",
  name: "Wonder Glow",
  category: "lights",
  description: "Rich multi-scale glow with saturation and colour controls.",
  controls: [
    { key: "threshold", label: "Threshold", type: "range", default: 60, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "radius", label: "Radius", type: "range", default: 25, min: 0, max: 200, step: 1, unit: "px", animatable: true },
    { key: "intensity", label: "Intensity", type: "range", default: 100, min: 0, max: 400, step: 1, unit: "%", animatable: true },
    { key: "saturation", label: "Saturation", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true },
    { key: "useColor", label: "Use Glow Color", type: "toggle", default: false },
    { key: "color", label: "Glow Color", type: "color", default: "#ffcc80" },
    { key: "mode", label: "Blending Mode", type: "select", default: "add", options: [{ label: "Add", value: "add" }, { label: "Screen", value: "screen" }] },
  ],
  buildFilter: () => ({}),
};

const LENS_FLARE: VideoEffectDef = {
  id: "lights-lens-flare",
  kind: "lens-flare",
  name: "Lens Flare",
  category: "lights",
  description: "Core glow, halo, ghosts and streak for a lens type.",
  controls: [
    { key: "centerX", label: "Flare Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Flare Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "brightness", label: "Flare Brightness", type: "range", default: 100, min: 0, max: 300, step: 1, unit: "%", animatable: true },
    { key: "blend", label: "Blend With Original", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "lensType", label: "Lens Type", type: "select", default: "zoom", options: [{ label: "50-300mm Zoom", value: "zoom" }, { label: "35mm Prime", value: "prime35" }, { label: "105mm Prime", value: "prime105" }, { label: "Anamorphic", value: "anamorphic" }] },
    { key: "color", label: "Flare Color", type: "color", default: "#ffe6bf" },
    { key: "size", label: "Size", type: "range", default: 100, min: 10, max: 300, step: 1, unit: "%", animatable: true },
    { key: "ghosts", label: "Ghosts", type: "range", default: 3, min: 0, max: 8, step: 1, animatable: true },
  ],
  buildFilter: () => ({}),
};

// ─────────────────────────────────────────────────────────────────────────────
// GENERATE + PERSPECTIVE (Wave 3 Batch 3 donor-adopted: real CPU kernels in
// the native renderer, vendor/generate.rs + vendor/perspective.rs). Browser
// buildFilters are preview stand-ins; CSS cannot approximate these
// algorithms so they are empty. The desktop native preview and export run
// the vendored donor math.
// ─────────────────────────────────────────────────────────────────────────────

const GRADIENT: VideoEffectDef = {
  id: "generate-gradient",
  kind: "gradient",
  name: "Gradient",
  category: "generate",
  description: "Linear, radial, reflected or diamond ramp with midpoint and scatter.",
  controls: [
    { key: "startX", label: "Gradient Start X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "startY", label: "Gradient Start Y", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "startColor", label: "Start Color", type: "color", default: "#000000" },
    { key: "endX", label: "Gradient End X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "endY", label: "Gradient End Y", type: "range", default: 100, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "endColor", label: "End Color", type: "color", default: "#ffffff" },
    { key: "shape", label: "Gradient Shape", type: "select", default: "linear", options: [{ label: "Linear", value: "linear" }, { label: "Radial", value: "radial" }, { label: "Reflected", value: "reflected" }, { label: "Diamond", value: "diamond" }] },
    { key: "scatter", label: "Gradient Scatter", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "midpoint", label: "Midpoint", type: "range", default: 50, min: 1, max: 99, step: 1, unit: "%", animatable: true },
    { key: "blend", label: "Blend With Original", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const FOUR_COLOR_GRADIENT: VideoEffectDef = {
  id: "generate-four-color",
  kind: "four-color-gradient",
  name: "4-Color Gradient",
  category: "generate",
  description: "Inverse-distance blend of four corner colours filled over the image.",
  controls: [
    { key: "c1", label: "Color 1", type: "color", default: "#ffff00" },
    { key: "c2", label: "Color 2", type: "color", default: "#00ff00" },
    { key: "c3", label: "Color 3", type: "color", default: "#ff00ff" },
    { key: "c4", label: "Color 4", type: "color", default: "#0000ff" },
    { key: "blend", label: "Blend", type: "range", default: 100, min: 1, max: 1000, step: 1, animatable: true },
    { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const LONG_SHADOW: VideoEffectDef = {
  id: "perspective-long-shadow",
  kind: "long-shadow",
  name: "Long Shadow",
  category: "perspective",
  description: "Extruded, optionally fading shadow behind the layer's alpha.",
  controls: [
    { key: "angle", label: "Angle", type: "range", default: 135, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "length", label: "Length", type: "range", default: 100, min: 0, max: 600, step: 1, unit: "px", animatable: true },
    { key: "color", label: "Shadow Color", type: "color", default: "#000000" },
    { key: "opacity", label: "Opacity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "fade", label: "Fade", type: "toggle", default: true },
    { key: "only", label: "Shadow Only", type: "toggle", default: false },
  ],
  buildFilter: () => ({}),
};

const DROP_SHADOW: VideoEffectDef = {
  id: "perspective-drop-shadow",
  kind: "drop-shadow",
  name: "Drop Shadow",
  category: "perspective",
  description: "Translated, tinted, softened copy of the alpha under the layer.",
  controls: [
    { key: "color", label: "Shadow Color", type: "color", default: "#000000" },
    { key: "opacity", label: "Opacity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "direction", label: "Direction", type: "range", default: 135, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "distance", label: "Distance", type: "range", default: 5, min: 0, max: 120, step: 0.5, unit: "px", animatable: true },
    { key: "softness", label: "Softness", type: "range", default: 0, min: 0, max: 250, step: 1, unit: "px", animatable: true },
    { key: "only", label: "Shadow Only", type: "toggle", default: false },
  ],
  buildFilter: (params) => {
    const d = p(params, "distance", 5);
    const c = p(params, "color", "#000000");
    return { filter: `drop-shadow(0 0 ${Math.min(d, 24)}px ${c})` };
  },
};

const BASIC_3D: VideoEffectDef = {
  id: "perspective-basic-3d",
  kind: "basic-3d",
  name: "Basic 3D",
  category: "perspective",
  description: "Inverse-perspective swivel and tilt of the layer in 3D.",
  controls: [
    { key: "swivel", label: "Swivel", type: "range", default: 0, min: -90, max: 90, step: 0.5, unit: "°", animatable: true },
    { key: "tilt", label: "Tilt", type: "range", default: 0, min: -90, max: 90, step: 0.5, unit: "°", animatable: true },
    { key: "distance", label: "Distance to Image", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
  ],
  buildFilter: () => ({}),
};

// ─────────────────────────────────────────────────────────────────────────────
// BATCH-5 GENERATE ADOPTIONS (donor-adopted: real CPU kernels in the native
// renderer, vendor/adopted.rs — Grid, Circle, Replicate, Median, Ramp from
// filmcraft-main/crates/render/src/effects.rs). Browser buildFilters are
// preview stand-ins; the desktop native preview and export run the vendored
// donor math.
// ─────────────────────────────────────────────────────────────────────────────

const GRID: VideoEffectDef = {
  id: "generate-grid",
  kind: "grid",
  name: "Grid",
  category: "generate",
  description: "Centered grid lines over fixed-size cells.",
  controls: [
    { key: "size", label: "Cell Size", type: "range", default: 60, min: 1, max: 400, step: 1, unit: "px", animatable: true },
    { key: "border", label: "Border", type: "range", default: 2, min: 0, max: 20, step: 0.5, unit: "px", animatable: true },
    { key: "color", label: "Color", type: "color", default: "#ffffff" },
    { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const CIRCLE: VideoEffectDef = {
  id: "generate-circle",
  kind: "circle",
  name: "Circle",
  category: "generate",
  description: "Filled disc composited over the layer.",
  controls: [
    { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "radius", label: "Radius", type: "range", default: 75, min: 0, max: 400, step: 1, unit: "px", animatable: true },
    { key: "color", label: "Color", type: "color", default: "#ffffff" },
    { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const REPLICATE: VideoEffectDef = {
  id: "stylize-replicate",
  kind: "replicate",
  name: "Replicate",
  category: "stylize",
  description: "Tiles the layer into a grid of shrunken copies.",
  controls: [
    { key: "count", label: "Count", type: "range", default: 2, min: 2, max: 16, step: 1, animatable: true },
  ],
  buildFilter: () => ({}),
};

const MEDIAN: VideoEffectDef = {
  id: "blur-median",
  kind: "median",
  name: "Median",
  category: "blur-sharpen",
  description: "Per-channel box median for salt-and-pepper denoise.",
  controls: [
    { key: "radius", label: "Radius", type: "range", default: 0, min: 0, max: 4, step: 1, animatable: true },
  ],
  // The donor's median is a PER-CHANNEL box median: it removes isolated
  // bright or dark pixels (salt and pepper) by taking each channel's
  // median independently, which is why the donor calls it a per-channel box
  // median.
  //
  // CSS has no median filter. The closest stand-in for "kill the outliers,
  // keep the tone" is a blur (which averages the outliers away) followed by
  // a contrast lift (which restores the separation the averaging cost).
  //
  // This used to emit NOTHING, so Median rendered as a no-op in the browser.
  buildFilter: (params) => {
    const radius = p(params, "radius", 0);
    if (radius <= 0) return {};
    const soften = Math.min(2.0, radius * 0.5);
    const contrast = 1 + radius * 0.08;
    return {
      filter: `blur(${soften.toFixed(2)}px) contrast(${contrast.toFixed(3)})`,
    };
  },
};

const RAMP: VideoEffectDef = {
  id: "generate-ramp",
  kind: "ramp",
  name: "Ramp",
  category: "generate",
  description: "Linear or radial gradient filled over the layer.",
  controls: [
    { key: "startX", label: "Start X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "startY", label: "Start Y", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "startColor", label: "Start Color", type: "color", default: "#000000" },
    { key: "endX", label: "End X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "endY", label: "End Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "endColor", label: "End Color", type: "color", default: "#ffffff" },
    { key: "shape", label: "Ramp Shape", type: "select", default: "linear", options: [{ label: "Linear Ramp", value: "linear" }, { label: "Radial Ramp", value: "radial" }] },
    { key: "blend", label: "Blend With Original", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

// ─────────────────────────────────────────────────────────────────────────────
// BATCH-6 GPUFX ADOPTIONS (donor-adopted: real CPU kernels in the native
// renderer, vendor/adopted.rs — Crop, Edge Feather, Leave Color,
// Change to Color, Transform from filmcraft-main/crates/render/src/gpufx.rs).
// Browser buildFilters are preview stand-ins; the desktop native preview and
// export run the vendored donor math.
// ─────────────────────────────────────────────────────────────────────────────

const CROP: VideoEffectDef = {
  id: "transform-crop",
  kind: "crop",
  name: "Crop",
  category: "transform",
  description: "Crops the frame edges with feather, optionally zooming to fill.",
  controls: [
    { key: "left", label: "Left", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "top", label: "Top", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "right", label: "Right", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "bottom", label: "Bottom", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "zoom", label: "Zoom", type: "toggle", default: false },
    { key: "feather", label: "Edge Feather", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "px", animatable: true },
  ],
  buildFilter: () => ({}),
};

const EDGE_FEATHER: VideoEffectDef = {
  id: "transform-edge-feather",
  kind: "edge-feather",
  name: "Edge Feather",
  category: "transform",
  description: "Softens the frame edges toward transparency.",
  controls: [
    { key: "amount", label: "Amount", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const LEAVE_COLOR: VideoEffectDef = {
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

const CHANGE_TO_COLOR: VideoEffectDef = {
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

// ─────────────────────────────────────────────────────────────────────────────
// BATCH-7 STYLIZE ADOPTIONS (donor-adopted: real CPU kernels in the native
// renderer, vendor/adopted.rs — Ellipse, Checkerboard, Cell Pattern,
// Paint Bucket, Bevel Alpha, Alpha Glow, Block Dissolve from
// filmcraft-main/crates/render/src/vfx/{stylize,lights}.rs + effects.rs).
// Browser buildFilters are preview stand-ins; the desktop native preview and
// export run the vendored donor math.
// ─────────────────────────────────────────────────────────────────────────────

const ELLIPSE: VideoEffectDef = {
  id: "generate-ellipse",
  kind: "ellipse",
  name: "Ellipse",
  category: "generate",
  description: "Anti-aliased elliptical ring with inner and outer colors.",
  controls: [
    { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "width", label: "Width", type: "range", default: 200, min: 1, max: 1000, step: 1, unit: "px", animatable: true },
    { key: "height", label: "Height", type: "range", default: 200, min: 1, max: 1000, step: 1, unit: "px", animatable: true },
    { key: "thickness", label: "Thickness", type: "range", default: 8, min: 0.5, max: 100, step: 0.5, unit: "px", animatable: true },
    { key: "softness", label: "Softness", type: "range", default: 15, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "inside", label: "Inside Color", type: "color", default: "#ffffff" },
    { key: "outside", label: "Outside Color", type: "color", default: "#0080ff" },
    { key: "composite", label: "Composite on Original", type: "toggle", default: false },
  ],
  buildFilter: () => ({}),
};

const CHECKERBOARD: VideoEffectDef = {
  id: "generate-checkerboard",
  kind: "checkerboard",
  name: "Checkerboard",
  category: "generate",
  description: "Checkerboard of color and transparency with blend modes.",
  controls: [
    { key: "anchorX", label: "Anchor X", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "anchorY", label: "Anchor Y", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "width", label: "Width", type: "range", default: 64, min: 1, max: 400, step: 1, unit: "px", animatable: true },
    { key: "height", label: "Height", type: "range", default: 64, min: 1, max: 400, step: 1, unit: "px", animatable: true },
    { key: "square", label: "Square (Width Only)", type: "toggle", default: true },
    { key: "feather", label: "Feather", type: "range", default: 0, min: 0, max: 20, step: 0.5, unit: "px", animatable: true },
    { key: "color", label: "Color", type: "color", default: "#ffffff" },
    { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "mode", label: "Blending Mode", type: "select", default: "none", options: [{ label: "None", value: "none" }, { label: "Normal", value: "normal" }, { label: "Add", value: "add" }, { label: "Multiply", value: "multiply" }, { label: "Screen", value: "screen" }, { label: "Overlay", value: "overlay" }] },
  ],
  buildFilter: () => ({}),
};

const CELL_PATTERN: VideoEffectDef = {
  id: "generate-cell-pattern",
  kind: "cell-pattern",
  name: "Cell Pattern",
  category: "generate",
  description: "Worley-noise cellular patterns with contrast shaping.",
  controls: [
    { key: "pattern", label: "Cell Pattern", type: "select", default: "bubbles", options: [{ label: "Bubbles", value: "bubbles" }, { label: "Crystals", value: "crystals" }, { label: "Plates", value: "plates" }, { label: "Static Plates", value: "static-plates" }, { label: "Crystallize", value: "crystallize" }, { label: "Pillow", value: "pillow" }, { label: "Mixed Crystals", value: "mixed-crystals" }, { label: "Tubular", value: "tubular" }] },
    { key: "invert", label: "Invert", type: "toggle", default: false },
    { key: "contrast", label: "Contrast", type: "range", default: 100, min: 0, max: 400, step: 1, unit: "%", animatable: true },
    { key: "overflow", label: "Overflow", type: "select", default: "clip", options: [{ label: "Clip", value: "clip" }, { label: "Soft Clamp", value: "soft-clamp" }, { label: "Wrap Back", value: "wrap-back" }] },
    { key: "disperse", label: "Disperse", type: "range", default: 1, min: 0, max: 1.5, step: 0.05, animatable: true },
    { key: "size", label: "Size", type: "range", default: 60, min: 1, max: 200, step: 1, unit: "px", animatable: true },
    { key: "offsetX", label: "Offset X", type: "range", default: 0, min: -500, max: 500, step: 1, unit: "px", animatable: true },
    { key: "offsetY", label: "Offset Y", type: "range", default: 0, min: -500, max: 500, step: 1, unit: "px", animatable: true },
    { key: "evolution", label: "Evolution", type: "range", default: 0, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "seed", label: "Random Seed", type: "range", default: 0, min: 0, max: 1000, step: 1, animatable: true },
  ],
  buildFilter: () => ({}),
};

const PAINT_BUCKET: VideoEffectDef = {
  id: "stylize-paint-bucket",
  kind: "paint-bucket",
  name: "Paint Bucket",
  category: "stylize",
  description: "Flood-fills a similar-color region from a fill point.",
  controls: [
    { key: "pointX", label: "Fill Point X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "pointY", label: "Fill Point Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "selector", label: "Fill Selector", type: "select", default: "color-alpha", options: [{ label: "Color & Alpha", value: "color-alpha" }, { label: "Straight Color", value: "straight-color" }, { label: "Transparency", value: "transparency" }, { label: "Opacity", value: "opacity" }] },
    { key: "tolerance", label: "Tolerance", type: "range", default: 10, min: 0, max: 100, step: 1, animatable: true },
    { key: "invert", label: "Invert Fill", type: "toggle", default: false },
    { key: "color", label: "Color", type: "color", default: "#ff0000" },
    { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "mode", label: "Blending Mode", type: "select", default: "normal", options: [{ label: "Normal", value: "normal" }, { label: "Behind", value: "behind" }, { label: "Add", value: "add" }, { label: "Multiply", value: "multiply" }, { label: "Screen", value: "screen" }] },
  ],
  buildFilter: () => ({}),
};

const BEVEL_ALPHA: VideoEffectDef = {
  id: "stylize-bevel-alpha",
  kind: "bevel-alpha",
  name: "Bevel Alpha",
  category: "stylize",
  description: "Embosses transparency edges with directional shading.",
  controls: [
    { key: "thickness", label: "Thickness", type: "range", default: 2, min: 0, max: 50, step: 0.5, unit: "px", animatable: true },
    { key: "angle", label: "Angle", type: "range", default: -60, min: -180, max: 180, step: 1, unit: "°", animatable: true },
    { key: "intensity", label: "Intensity", type: "range", default: 40, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const ALPHA_GLOW: VideoEffectDef = {
  id: "lights-alpha-glow",
  kind: "alpha-glow",
  name: "Alpha Glow",
  category: "lights",
  description: "Glows outward from transparency edges, fading between two colors.",
  controls: [
    { key: "glow", label: "Glow", type: "range", default: 30, min: 0, max: 100, step: 1, unit: "px", animatable: true },
    { key: "brightness", label: "Brightness", type: "range", default: 252, min: 0, max: 255, step: 1, animatable: true },
    { key: "startColor", label: "Start Color", type: "color", default: "#ffffff" },
    { key: "endColor", label: "End Color", type: "color", default: "#ffffff" },
    { key: "useEnd", label: "Use End Color", type: "toggle", default: false },
    { key: "fadeOut", label: "Fade Out", type: "toggle", default: true },
  ],
  buildFilter: () => ({}),
};

// ─────────────────────────────────────────────────────────────────────────────
// BATCH-8 TEXT BURN-IN (donor-adopted: single-line raster in the native
// renderer, vendor/adopted.rs `burn_text` over the bundled Inter fallback).
// The `text` control type carries authored strings; the desktop native
// preview and export rasterize them. Timecode text is generated from clip
// time + sequence fps at evaluation.
// ─────────────────────────────────────────────────────────────────────────────

const SIMPLE_TEXT: VideoEffectDef = {
  id: "utility-simple-text",
  kind: "simple-text",
  name: "Simple Text",
  category: "utility",
  description: "Single block of text burned into the clip.",
  controls: [
    { key: "text", label: "Text", type: "text", default: "Simple Text" },
    { key: "positionX", label: "Position X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "positionY", label: "Position Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "size", label: "Size", type: "range", default: 64, min: 2, max: 300, step: 1, unit: "px", animatable: true },
    { key: "alignment", label: "Alignment", type: "select", default: "center", options: [{ label: "Left", value: "left" }, { label: "Center", value: "center" }, { label: "Right", value: "right" }] },
    { key: "color", label: "Color", type: "color", default: "#ffffff" },
    { key: "backgroundOpacity", label: "Background Opacity", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const TIMECODE: VideoEffectDef = {
  id: "utility-timecode",
  kind: "timecode",
  name: "Timecode",
  category: "utility",
  description: "Sequence timecode burned into the clip.",
  controls: [
    { key: "positionX", label: "Position X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "positionY", label: "Position Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "size", label: "Size", type: "range", default: 15, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const CLIP_NAME: VideoEffectDef = {
  id: "utility-clip-name",
  kind: "clip-name",
  name: "Clip Name",
  category: "utility",
  description: "Owning clip's name burned into the frame.",
  controls: [
    { key: "positionX", label: "Position X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "positionY", label: "Position Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "size", label: "Size", type: "range", default: 15, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

// ─────────────────────────────────────────────────────────────────────────────
// TEMPORAL (Phase 6 donor-adopted: real multi-frame kernels in the native
// renderer, vendor/temporal.rs + the shared TemporalFrameCache). These effects
// look at OTHER frames — the browser preview is a static stand-in; the desktop
// native preview and export run the vendored donor math end to end.
// ─────────────────────────────────────────────────────────────────────────────

const POSTERIZE_TIME: VideoEffectDef = {
  id: "time-posterize-time",
  kind: "posterize-time",
  name: "Posterize Time",
  category: "time",
  description:
    "Shows a new frame only at the effect's frame rate (donor temporal.rs posterize_time): the source seek is quantized to floor(t·rate)/rate through the shared temporal frame cache. Special frames are re-used, not interpolated.",
  controls: [
    { key: "rate", label: "Frame Rate", type: "range", default: 12, min: 1, max: 60, step: 0.5, unit: "fps", animatable: true },
  ],
  buildFilter: () => ({}),
};

const ECHO_TEMPORAL: VideoEffectDef = {
  id: "time-echo",
  kind: "echo",
  name: "Echo",
  category: "time",
  description:
    "Composites copies of the clip from earlier (negative Echo Time) or later frames (donor temporal.rs echo): count 0–30, each weighted start·decay^k, combined with the donor's seven Echo Operators (Add/Maximum/Minimum/Screen/Composite In Back/Composite In Front/Blend) via the shared temporal frame cache.",
  controls: [
    { key: "time", label: "Echo Time", type: "range", default: -0.033, min: -2, max: 2, step: 0.001, unit: "s", animatable: true },
    { key: "count", label: "Number Of Echoes", type: "range", default: 1, min: 0, max: 30, step: 1, animatable: true },
    { key: "startIntensity", label: "Starting Intensity", type: "range", default: 1, min: 0, max: 1, step: 0.01, animatable: true },
    { key: "decay", label: "Decay", type: "range", default: 1, min: 0, max: 2, step: 0.01, animatable: true },
    { key: "operator", label: "Echo Operator", type: "select", default: "add", options: [
      { label: "Add", value: "add" },
      { label: "Maximum", value: "maximum" },
      { label: "Minimum", value: "minimum" },
      { label: "Screen", value: "screen" },
      { label: "Composite In Back", value: "composite-in-back" },
      { label: "Composite In Front", value: "composite-in-front" },
      { label: "Blend", value: "blend" },
    ] },
  ],
  buildFilter: () => ({}),
};

const LINEAR_WIPE_FX: VideoEffectDef = {  id: "stylize-linear-wipe",
  kind: "linear-wipe",
  name: "Linear Wipe",
  category: "stylize",
  description: "Directional reveal by completion with feather.",
  controls: [
    { key: "completion", label: "Transition Completion", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "angle", label: "Wipe Angle", type: "range", default: 90, min: 0, max: 360, step: 1, unit: "°", animatable: true },
    { key: "feather", label: "Feather", type: "range", default: 0, min: 0, max: 400, step: 1, unit: "px", animatable: true },
  ],
  buildFilter: () => ({}),
};

const LIGHTNING: VideoEffectDef = {
  id: "stylize-lightning",
  kind: "lightning",
  name: "Lightning",
  category: "stylize",
  description: "Seeded, re-striking bolt with branches, glow and core colors.",
  controls: [
    { key: "startX", label: "Start X", type: "range", default: 10, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "startY", label: "Start Y", type: "range", default: 10, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "endX", label: "End X", type: "range", default: 90, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "endY", label: "End Y", type: "range", default: 90, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "segments", label: "Segments", type: "range", default: 7, min: 1, max: 40, step: 1, animatable: true },
    { key: "amplitude", label: "Amplitude", type: "range", default: 10, min: 0, max: 100, step: 1, animatable: true },
    { key: "detail", label: "Detail Level", type: "range", default: 2, min: 0, max: 6, step: 1, animatable: true },
    { key: "detailAmplitude", label: "Detail Amplitude", type: "range", default: 0.3, min: 0, max: 1, step: 0.05, animatable: true },
    { key: "branching", label: "Branching", type: "range", default: 0.3, min: 0, max: 1, step: 0.05, animatable: true },
    { key: "speed", label: "Speed", type: "range", default: 10, min: 0, max: 100, step: 1, animatable: true },
    { key: "width", label: "Width", type: "range", default: 10, min: 0.5, max: 60, step: 0.5, unit: "px", animatable: true },
    { key: "core", label: "Core Width", type: "range", default: 0.4, min: 0, max: 1, step: 0.05, animatable: true },
    { key: "outside", label: "Outside Color", type: "color", default: "#594dff" },
    { key: "inside", label: "Inside Color", type: "color", default: "#ffffff" },
    { key: "seed", label: "Random Seed", type: "range", default: 0, min: 0, max: 1000, step: 1, animatable: true },
    { key: "mode", label: "Blending Mode", type: "select", default: "add", options: [{ label: "Normal", value: "normal" }, { label: "Add", value: "add" }, { label: "Screen", value: "screen" }, { label: "Multiply", value: "multiply" }, { label: "Overlay", value: "overlay" }] },
  ],
  buildFilter: () => ({}),
};

const METADATA_BURNIN: VideoEffectDef = {
  id: "utility-metadata-burnin",
  kind: "metadata-burnin",
  name: "Metadata Burn-in",
  category: "utility",
  description: "Sequence timecode, clip name or frame number with a prefix.",
  controls: [
    { key: "source", label: "Source", type: "select", default: "sequence-timecode", options: [{ label: "Sequence Timecode", value: "sequence-timecode" }, { label: "Clip Name", value: "clip-name" }, { label: "Frame Number", value: "frame-number" }] },
    { key: "prefix", label: "Prefix", type: "text", default: "" },
    { key: "alignment", label: "Alignment", type: "select", default: "bottom-center", options: [{ label: "Bottom Center", value: "bottom-center" }, { label: "Bottom Left", value: "bottom-left" }, { label: "Bottom Right", value: "bottom-right" }, { label: "Top Center", value: "top-center" }, { label: "Top Left", value: "top-left" }, { label: "Top Right", value: "top-right" }, { label: "Custom Position", value: "custom" }] },
    { key: "positionX", label: "Position X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "positionY", label: "Position Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "size", label: "Size", type: "range", default: 6, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "color", label: "Color", type: "color", default: "#ffffff" },
    { key: "opacity", label: "Opacity", type: "range", default: 60, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

const BLOCK_DISSOLVE: VideoEffectDef = {
  id: "stylize-block-dissolve",
  kind: "block-dissolve",
  name: "Block Dissolve",
  category: "stylize",
  description: "Random blocks vanish as completion rises.",
  controls: [
    { key: "completion", label: "Transition Completion", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "blockW", label: "Block Width", type: "range", default: 1, min: 1, max: 200, step: 1, unit: "px", animatable: true },
    { key: "blockH", label: "Block Height", type: "range", default: 1, min: 1, max: 200, step: 1, unit: "px", animatable: true },
    { key: "feather", label: "Feather", type: "range", default: 0, min: 0, max: 20, step: 0.5, unit: "px", animatable: true },
    { key: "soft", label: "Soft Edges (Best Quality)", type: "toggle", default: true },
  ],
  buildFilter: () => ({}),
};

const TRANSFORM_FX: VideoEffectDef = {  id: "transform-fx",
  kind: "transform",
  name: "Transform",
  category: "transform",
  description: "Anchor, position, scale, skew, rotation and opacity in one effect.",
  controls: [
    { key: "anchorX", label: "Anchor X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "anchorY", label: "Anchor Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "positionX", label: "Position X", type: "range", default: 50, min: -100, max: 200, step: 0.5, unit: "%", animatable: true },
    { key: "positionY", label: "Position Y", type: "range", default: 50, min: -100, max: 200, step: 0.5, unit: "%", animatable: true },
    { key: "uniformScale", label: "Uniform Scale", type: "toggle", default: true },
    { key: "scaleWidth", label: "Scale Width", type: "range", default: 100, min: 0, max: 600, step: 0.5, unit: "%", animatable: true },
    { key: "scaleHeight", label: "Scale Height", type: "range", default: 100, min: 0, max: 600, step: 0.5, unit: "%", animatable: true },
    { key: "skew", label: "Skew", type: "range", default: 0, min: -70, max: 70, step: 0.5, unit: "°", animatable: true },
    { key: "skewAxis", label: "Skew Axis", type: "range", default: 0, min: -180, max: 180, step: 0.5, unit: "°", animatable: true },
    { key: "rotation", label: "Rotation", type: "range", default: 0, min: -360, max: 360, step: 0.5, unit: "°", animatable: true },
    { key: "opacity", label: "Opacity", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: () => ({}),
};

// ─────────────────────────────────────────────────────────────────────────────
// TRANSFORM PRESETS (Wave 4 donor-adopted: real CPU kernels in the native
// renderer, vendor/transform.rs). Easing/clip-progress is resolved at
// evaluation from clip-local time; browser CSS shows a static stand-in for
// the neutral transform. The desktop native preview and export run the
// vendored donor math.
// ─────────────────────────────────────────────────────────────────────────────

const GROW: VideoEffectDef = {
  id: "transform-grow",
  kind: "grow",
  name: "Grow",
  category: "transform",
  description: "Scales the clip across its length, from Scale From to Scale To.",
  controls: [
    { key: "from", label: "Scale From", type: "range", default: 100, min: 1, max: 1000, step: 0.1, unit: "%", animatable: true },
    { key: "to", label: "Scale To", type: "range", default: 120, min: 1, max: 1000, step: 0.1, unit: "%", animatable: true },
    { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "easing", label: "Easing", type: "select", default: "linear", options: [{ label: "Linear", value: "linear" }, { label: "Ease In", value: "ease-in" }, { label: "Ease Out", value: "ease-out" }, { label: "Ease In and Out", value: "ease-in-out" }] },
  ],
  buildFilter: () => ({}),
};

const SHRINK: VideoEffectDef = {
  id: "transform-shrink",
  kind: "shrink",
  name: "Shrink",
  category: "transform",
  description: "Scales the clip down across its length, from Scale From to Scale To.",
  controls: [
    { key: "from", label: "Scale From", type: "range", default: 120, min: 1, max: 1000, step: 0.1, unit: "%", animatable: true },
    { key: "to", label: "Scale To", type: "range", default: 100, min: 1, max: 1000, step: 0.1, unit: "%", animatable: true },
    { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "easing", label: "Easing", type: "select", default: "linear", options: [{ label: "Linear", value: "linear" }, { label: "Ease In", value: "ease-in" }, { label: "Ease Out", value: "ease-out" }, { label: "Ease In and Out", value: "ease-in-out" }] },
  ],
  buildFilter: () => ({}),
};

const MOVE_FX: VideoEffectDef = {
  id: "transform-move",
  kind: "move",
  name: "Move",
  category: "transform",
  description: "Slides the clip from Offset From to Offset To with optional motion blur.",
  controls: [
    { key: "fromX", label: "Offset From X", type: "range", default: -100, min: -2000, max: 2000, step: 1, unit: "px", animatable: true },
    { key: "fromY", label: "Offset From Y", type: "range", default: 0, min: -2000, max: 2000, step: 1, unit: "px", animatable: true },
    { key: "toX", label: "Offset To X", type: "range", default: 0, min: -2000, max: 2000, step: 1, unit: "px", animatable: true },
    { key: "toY", label: "Offset To Y", type: "range", default: 0, min: -2000, max: 2000, step: 1, unit: "px", animatable: true },
    { key: "easing", label: "Easing", type: "select", default: "ease-in-out", options: [{ label: "Linear", value: "linear" }, { label: "Ease In", value: "ease-in" }, { label: "Ease Out", value: "ease-out" }, { label: "Ease In and Out", value: "ease-in-out" }] },
    { key: "motionBlur", label: "Motion Blur", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const x = p(params, "fromX", -100);
    const y = p(params, "fromY", 0);
    return { style: { transform: `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)` } };
  },
};

const SPIN: VideoEffectDef = {
  id: "transform-spin",
  kind: "spin",
  name: "Spin",
  category: "transform",
  description: "Rotates the clip across its length with optional scale.",
  controls: [
    { key: "amount", label: "Rotation Amount", type: "range", default: 360, min: -720, max: 720, step: 0.1, unit: "°", animatable: true },
    { key: "centerX", label: "Center X", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "centerY", label: "Center Y", type: "range", default: 50, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "easing", label: "Easing", type: "select", default: "ease-in-out", options: [{ label: "Linear", value: "linear" }, { label: "Ease In", value: "ease-in" }, { label: "Ease Out", value: "ease-out" }, { label: "Ease In and Out", value: "ease-in-out" }] },
    { key: "scale", label: "Scale", type: "range", default: 100, min: 1, max: 1000, step: 0.1, unit: "%", animatable: true },
  ],
  buildFilter: (params) => {
    const a = p(params, "amount", 360);
    return { style: { transform: `rotate(${a.toFixed(1)}deg)` } };
  },
};

const WIGGLE: VideoEffectDef = {
  id: "transform-wiggle",
  kind: "wiggle",
  name: "Wiggle",
  category: "transform",
  description: "Smooth random jitter of position, rotation and scale.",
  controls: [
    { key: "frequency", label: "Frequency", type: "range", default: 2, min: 0, max: 10, step: 0.1, unit: "Hz", animatable: true },
    { key: "amount", label: "Position Amount", type: "range", default: 20, min: 0, max: 200, step: 1, unit: "px", animatable: true },
    { key: "rotation", label: "Rotation Amount", type: "range", default: 0, min: 0, max: 45, step: 0.1, unit: "°", animatable: true },
    { key: "scale", label: "Scale Amount", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "dimensions", label: "Dimensions", type: "select", default: "both", options: [{ label: "Horizontal and Vertical", value: "both" }, { label: "Horizontal", value: "horizontal" }, { label: "Vertical", value: "vertical" }] },
    { key: "seed", label: "Seed", type: "range", default: 0, min: 0, max: 9999, step: 1 },
  ],
  buildFilter: () => ({}),
};

const CAMERA_SHAKE: VideoEffectDef = {
  id: "transform-camera-shake",
  kind: "camera-shake",
  name: "Camera Shake",
  category: "transform",
  description: "Layered smooth noise on position, rotation and zoom with optional motion blur.",
  controls: [
    { key: "amount", label: "Position Amount", type: "range", default: 20, min: 0, max: 200, step: 1, unit: "px", animatable: true },
    { key: "rotation", label: "Rotation Amount", type: "range", default: 1, min: 0, max: 10, step: 0.1, unit: "°", animatable: true },
    { key: "zoom", label: "Zoom Amount", type: "range", default: 5, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "frequency", label: "Frequency", type: "range", default: 4, min: 0.1, max: 20, step: 0.1, unit: "Hz", animatable: true },
    { key: "complexity", label: "Complexity", type: "range", default: 3, min: 1, max: 6, step: 1, animatable: true },
    { key: "motionBlur", label: "Motion Blur", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "seed", label: "Seed", type: "range", default: 0, min: 0, max: 9999, step: 1 },
  ],
  buildFilter: () => ({}),
};

const ROTATE_3D: VideoEffectDef = {
  id: "transform-rotate-3d",
  kind: "rotate-3d",
  name: "3D Rotate",
  category: "transform",
  description: "Inverse-perspective rotation in 3D with a hide-back-face option.",
  controls: [
    { key: "rotX", label: "X Rotation", type: "range", default: 0, min: -180, max: 180, step: 0.5, unit: "°", animatable: true },
    { key: "rotY", label: "Y Rotation", type: "range", default: 0, min: -180, max: 180, step: 0.5, unit: "°", animatable: true },
    { key: "rotZ", label: "Z Rotation", type: "range", default: 0, min: -180, max: 180, step: 0.5, unit: "°", animatable: true },
    { key: "perspective", label: "Perspective", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
    { key: "z", label: "Z Position", type: "range", default: 0, min: -2000, max: 2000, step: 10, animatable: true },
    { key: "hideBack", label: "Hide Back Face", type: "toggle", default: false },
  ],
  buildFilter: () => ({}),
};

const SPACER: VideoEffectDef = {
  id: "transform-spacer",
  kind: "spacer",
  name: "Spacer",
  category: "transform",
  description: "Insets the clip inside margins with rounded corners and an optional background fill.",
  controls: [
    { key: "left", label: "Left", type: "range", default: 40, min: 0, max: 400, step: 1, unit: "px", animatable: true },
    { key: "top", label: "Top", type: "range", default: 40, min: 0, max: 400, step: 1, unit: "px", animatable: true },
    { key: "right", label: "Right", type: "range", default: 40, min: 0, max: 400, step: 1, unit: "px", animatable: true },
    { key: "bottom", label: "Bottom", type: "range", default: 40, min: 0, max: 400, step: 1, unit: "px", animatable: true },
    { key: "uniform", label: "Uniform Spacing", type: "toggle", default: true },
    { key: "radius", label: "Corner Radius", type: "range", default: 0, min: 0, max: 200, step: 1, unit: "px", animatable: true },
    { key: "fill", label: "Fill Background", type: "toggle", default: false },
    { key: "color", label: "Background Color", type: "color", default: "#000000" },
  ],
  buildFilter: () => ({}),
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

// ─── Donor ports: vendor/color.rs ────────────────────────────────────────────

const VIGNETTE: VideoEffectDef = {
  id: "color-vignette",
  kind: "vignette",
  name: "Vignette",
  category: "color-correction",
  description: "Darkens (negative Amount) or brightens the frame edges towards the chosen color.",
  controls: [
    { key: "amount", label: "Amount", type: "range", default: -50, min: -100, max: 100, step: 1, unit: "%", animatable: true },
    { key: "midpoint", label: "Midpoint", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "roundness", label: "Roundness", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "feather", label: "Feather", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "color", label: "Color", type: "color", default: "#000000" },
  ],
  buildFilter: (params) => {
    // Preview approximation only: a radial-gradient overlay is the closest
    // CSS analogue. The CPU/WebGL kernel in the Rust renderer is authoritative.
    const amt = p(params, "amount", -50);
    const mid = Math.min(100, Math.max(0, p(params, "midpoint", 50)));
    const feather = Math.min(100, Math.max(0, p(params, "feather", 50)));
    const color = p(params, "color", "#000000");
    const a = Math.min(100, Math.max(0, Math.abs(amt) + 20)) / 100;
    const inner = Math.max(0, (mid - feather * 0.5));
    const outer = Math.min(100, (mid + feather * 0.5) + 20);
    // Negative Amount darkens towards the color; positive Amount lightens
    // towards white, which has no CSS gradient analogue.
    const style: Record<string, string> = {};
    if (amt < 0) {
      const hex = Math.round(a * 255).toString(16).padStart(2, "0");
      style.background = `radial-gradient(ellipse 75% 75% at 50% 50%, transparent ${inner.toFixed(1)}%, ${color}${hex} ${outer.toFixed(1)}%)`;
    }
    return { style };
  },
};

const CINEON_CONVERTER: VideoEffectDef = {
  id: "utility-cineon",
  kind: "cineon-converter",
  name: "Cineon Converter",
  category: "utility",
  description: "Kodak Cineon printing-density conversion between Log and Linear.",
  controls: [
    {
      key: "conversion",
      label: "Conversion Type",
      type: "select",
      default: "logToLinear",
      options: [
        { label: "Log to Linear", value: "logToLinear" },
        { label: "Linear to Log", value: "linearToLog" },
        { label: "Log to Log", value: "logToLog" },
      ],
    },
    { key: "black10", label: "10 Bit Black Point", type: "range", default: 95, min: 0, max: 1023, step: 1, animatable: true },
    { key: "blackInternal", label: "Internal Black Point", type: "range", default: 0, min: 0, max: 255, step: 1, animatable: true },
    { key: "white10", label: "10 Bit White Point", type: "range", default: 685, min: 0, max: 1023, step: 1, animatable: true },
    { key: "whiteInternal", label: "Internal White Point", type: "range", default: 255, min: 0, max: 255, step: 1, animatable: true },
    { key: "gamma", label: "Gamma", type: "range", default: 1.7, min: 0.1, max: 5, step: 0.01, animatable: true },
    { key: "rolloff", label: "Highlight Rolloff", type: "range", default: 20, min: 0, max: 255, step: 1, animatable: true },
  ],
  buildFilter: (params) => {
    // The print-density model is only expressible on pixels, so the preview
    // applies no CSS approximation; the Rust kernel is authoritative.
    return {};
  },
};

const NOISE: VideoEffectDef = {
  id: "noise-grain-noise",
  kind: "noise",
  name: "Noise",
  category: "noise-grain",
  description: "Per-frame random film grain in display space, with optional color.",
  controls: [
    { key: "amount", label: "Amount", type: "range", default: 10, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "color", label: "Use Color Noise", type: "toggle", default: false },
    { key: "clip", label: "Clipping", type: "toggle", default: false },
    { key: "grainSize", label: "Grain Size", type: "range", default: 1, min: 1, max: 10, step: 1, unit: "px", animatable: true },
  ],
  buildFilter: (params) => {
    // Grain is a per-pixel operation with no CSS analogue; the Rust kernel
    // is authoritative.
    return {};
  },
};

// ─── Donor ports: vendor/rounded_crop.rs ─────────────────────────────────────

const ROUNDED_CROP: VideoEffectDef = {
  id: "image-control-rounded-crop",
  kind: "rounded-crop",
  name: "Rounded Crop",
  category: "image-control",
  description: "Crops the frame edges with rounded corners, feather and an optional border.",
  controls: [
    { key: "left", label: "Left", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "top", label: "Top", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "right", label: "Right", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "bottom", label: "Bottom", type: "range", default: 0, min: 0, max: 100, step: 0.5, unit: "%", animatable: true },
    { key: "radius", label: "Roundness", type: "range", default: 40, min: 0, max: 400, step: 1, unit: "px", animatable: true },
    { key: "feather", label: "Feather", type: "range", default: 0, min: 0, max: 200, step: 1, unit: "px", animatable: true },
    { key: "border", label: "Border Width", type: "range", default: 0, min: 0, max: 200, step: 1, unit: "px", animatable: true },
    { key: "borderColor", label: "Border Color", type: "color", default: "#ffffff" },
  ],
  buildFilter: (params) => {
    // Preview approximation only: a CSS border-radius can express the corner
    // rounding but not the crop percentage, feather or border band. The
    // Rust kernel is authoritative.
    const r = p(params, "radius", 40) * 0.5;
    return { style: { borderRadius: `${r.toFixed(2)}%` } };
  },
};

// ─── Donor ports: vendor/clone.rs ────────────────────────────────────────────

const CLONE: VideoEffectDef = {
  id: "utility-clone",
  kind: "clone",
  name: "Clone",
  category: "utility",
  description: "Repeats the layer in a grid of tiles, optionally mirrored alternately.",
  controls: [
    { key: "columns", label: "Columns", type: "range", default: 2, min: 1, max: 16, step: 1, animatable: false },
    { key: "rows", label: "Rows", type: "range", default: 1, min: 1, max: 16, step: 1, animatable: false },
    { key: "gap", label: "Gap", type: "range", default: 0, min: 0, max: 500, step: 1, unit: "px", animatable: true },
    { key: "mirror", label: "Mirror Alternate", type: "toggle", default: false },
  ],
  buildFilter: (params) => {
    // Tiling is a resample; the Rust kernel is authoritative.
    return {};
  },
};

// ─── Donor ports: vendor/auto_align.rs ───────────────────────────────────────

const AUTO_ALIGN: VideoEffectDef = {
  id: "utility-auto-align",
  kind: "auto-align",
  name: "Auto Align",
  category: "utility",
  description: "Moves the layer's visible content to the chosen frame edge or centre.",
  controls: [
    {
      key: "horizontal",
      label: "Horizontal Alignment",
      type: "select",
      default: "center",
      options: [
        { label: "None", value: "none" },
        { label: "Left", value: "left" },
        { label: "Center", value: "center" },
        { label: "Right", value: "right" },
      ],
    },
    {
      key: "vertical",
      label: "Vertical Alignment",
      type: "select",
      default: "center",
      options: [
        { label: "None", value: "none" },
        { label: "Top", value: "top" },
        { label: "Center", value: "center" },
        { label: "Bottom", value: "bottom" },
      ],
    },
    { key: "marginX", label: "Horizontal Margin", type: "range", default: 0, min: 0, max: 4000, step: 1, unit: "px", animatable: true },
    { key: "marginY", label: "Vertical Margin", type: "range", default: 0, min: 0, max: 4000, step: 1, unit: "px", animatable: true },
  ],
  buildFilter: (params) => {
    // Moving content to a frame edge needs the alpha bounding box; the Rust
    // kernel is authoritative.
    return {};
  },
};



export const EFFECT_CATEGORY_ORDER: EffectCategory[] = [
  "adjust", "blur-sharpen", "color-correction", "channel", "distort",
  "film-impact-essential", "film-impact-lights", "film-impact-motion", "film-impact-tools",
  "stylize", "transform", "perspective", "time", "generate", "keying",
  "lights",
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
  "lights": "Lights & Glows",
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
]);

const VIDEO_EFFECTS_BASE: VideoEffectDef[] = [
  EXTRACT, LEVELS, LIGHTING_EFFECTS, PROCAMP,
  CAMERA_BLUR, DIRECTIONAL_BLUR, GAUSSIAN_BLUR, SHARPEN, UNSHARP_MASK,
  BOKEH_BLUR, CHANNEL_BLUR, COMPOUND_BLUR, FOCUS_BLUR,
  BLACK_WHITE, COLOR_PASS, GAMMA_CORRECTION, CHANNEL_MIX, COLOR_REPLACE,
  ULTRA_KEY, COLOR_KEY, LUMA_KEY, ALPHA_ADJUST, LOGO_CUTOUT,
  HORIZONTAL_FLIP, VERTICAL_FLIP,
  INVERT,
  ASC_CDL, BRIGHTNESS_EFFECT, CONTRAST_EFFECT, SATURATION_EFFECT, BRIGHTNESS_CONTRAST, COLOR_BALANCE, LUMETRI_COLOR, TINT,
  LENS_DISTORTION, MAGNIFY, MIRROR, OFFSET, SPHERIZE, TURBULENT_DISPLACE, TWIRL, WAVE_WARP, CORNER_PIN,
  FI_ALPHA_FX, FI_BLUR_FX, FI_VIGNETTE_FX, FI_MOSAIC_FX, FI_ROUNDED_CROP_FX, FI_STROKE_FX, FI_LONG_SHADOW_FX,
  FI_RGB_SPLIT_FX, FI_EDGE_GLOW_FX, FI_ECHO_GLOW_FX, FI_BOKEH_BLUR_FX, FI_FOCUS_BLUR_FX, FI_GLINT_FX, FI_LIGHT_LEAKS_FX, FI_VOLUMETRIC_RAYS_FX, FI_WONDER_GLOW_FX,
  FI_CAMERA_SHAKE_FX,
  POSTERIZE, SEPIA,
  BRUSH_STROKES, COLOR_EMBOSS, ROUGHEN_EDGES, MOSAIC, FIND_EDGES, STROBE,
  STROKE, GLOW,
  ECHO_GLOW, EDGE_GLOW, GLINT, LIGHT_LEAKS, RGB_SPLIT, VOLUMETRIC_RAYS,
  WONDER_GLOW, LENS_FLARE,
  GRADIENT, FOUR_COLOR_GRADIENT, LONG_SHADOW, DROP_SHADOW, BASIC_3D,
  GROW, SHRINK, MOVE_FX, SPIN, WIGGLE, CAMERA_SHAKE, ROTATE_3D, SPACER,
  VIGNETTE, CINEON_CONVERTER, NOISE, ROUNDED_CROP, CLONE, AUTO_ALIGN,
  GRID, CIRCLE, REPLICATE, MEDIAN, RAMP,
  CROP, EDGE_FEATHER, LEAVE_COLOR, CHANGE_TO_COLOR, TRANSFORM_FX,
  ELLIPSE, CHECKERBOARD, CELL_PATTERN, PAINT_BUCKET, BEVEL_ALPHA, ALPHA_GLOW, BLOCK_DISSOLVE,
  SIMPLE_TEXT, TIMECODE,
  CLIP_NAME, METADATA_BURNIN,
  LIGHTNING,
  POSTERIZE_TIME, ECHO_TEMPORAL,
  LINEAR_WIPE_FX,
];

/**
 * Kinds whose renderer runs vendored FilmCraft donor math in the native Rust
 * renderer (`rust/export/crates/renderer`), NOT a browser CSS approximation.
 * Covers every non-`fi-*` panel kind (81 of 97); the 16 `fi-*` CSS-FX
 * approximations stay unlabeled. CPU-only kinds with no panel definition
 * (`blur`, `saturate`, `hue-rotate`, `grayscale`, `reduce-interlace-flicker`,
 * removed `video-limiter`) are legacy dispatches, not adopted donor kernels.
 * A kind joins this set only when its donor kernel is vendored, dispatched,
 * preflight-covered and tested — never for registry presence.
 */
export const RUST_ADOPTED_EFFECT_KINDS: ReadonlySet<string> = new Set([
  "extract", "levels", "lighting-effects", "procamp",
  "camera-blur", "directional-blur", "gaussian-blur", "sharpen", "unsharp-mask",
  "bokeh-blur", "channel-blur", "compound-blur", "focus-blur",
  "black-white", "color-pass", "gamma-correction", "channel-mix", "color-replace",
  "ultra-key", "color-key", "luma-key", "alpha-adjust", "logo-cutout",
  "horizontal-flip", "vertical-flip",
  "invert",
  "asc-cdl", "brightness", "contrast", "saturation", "brightness-contrast",
  "color-balance", "lumetri-color", "tint",
  "lens-distortion", "magnify", "mirror", "offset", "spherize",
  "turbulent-displace", "twirl", "wave-warp", "corner-pin",
  "posterize", "sepia",
  "brush-strokes", "color-emboss", "roughen-edges", "mosaic", "find-edges", "strobe",
  "stroke", "glow",
  "echo-glow", "edge-glow", "glint", "light-leaks", "rgb-split", "volumetric-rays",
  "wonder-glow", "lens-flare",
  "gradient", "four-color-gradient", "long-shadow", "drop-shadow", "basic-3d",
  "grow", "shrink", "move", "spin", "wiggle", "camera-shake", "rotate-3d", "spacer",
  "vignette", "cineon-converter", "noise", "rounded-crop", "clone", "auto-align",
  "grid", "circle", "replicate", "median", "ramp",
  "crop", "edge-feather", "leave-color", "change-to-color", "transform",
  "ellipse", "checkerboard", "cell-pattern", "paint-bucket", "bevel-alpha", "alpha-glow", "block-dissolve",
  "simple-text", "timecode",
  "clip-name", "metadata-burnin",
  "lightning",
  "linear-wipe",
  // Phase 6 temporal adoptions (vendor/temporal.rs + shared frame cache)
  "posterize-time",
  "echo",
]);

export const VIDEO_EFFECTS: VideoEffectDef[] = VIDEO_EFFECTS_BASE.map((def) =>
  RUST_ADOPTED_EFFECT_KINDS.has(def.kind) && !def.name.endsWith(" [Rust]")
    ? { ...def, name: `${def.name} [Rust]` }
    : def,
);

// Derived from the full registry so every effect in a disabled category is
// covered automatically (FilmImpact FX + Distort + Stylize).
const DISABLED_EFFECT_KINDS = new Set(
  VIDEO_EFFECTS.filter((e) => DISABLED_EFFECT_CATEGORIES.has(e.category)).map((e) => e.kind)
);

export function isEffectDisabled(kind: string): boolean {
  return DISABLED_EFFECT_KINDS.has(kind);
}
