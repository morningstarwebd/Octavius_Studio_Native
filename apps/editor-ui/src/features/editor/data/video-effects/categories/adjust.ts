import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const EXTRACT: VideoEffectDef = {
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

export const LEVELS: VideoEffectDef = {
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

export const LIGHTING_EFFECTS: VideoEffectDef = {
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

export const PROCAMP: VideoEffectDef = {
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

