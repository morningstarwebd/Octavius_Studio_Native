import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const ULTRA_KEY: VideoEffectDef = {
  id: "key-ultra",
  kind: "ultra-key",
  name: "Chroma Key",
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

export const COLOR_KEY: VideoEffectDef = {
  id: "key-color",
  kind: "color-key",
  name: "Simple Color Key",
  category: "keying",
  description: "Keys out a single color with tolerance and edge feather.",
  controls: [
    { key: "color", label: "Key Color", type: "color", default: "#0000ff" },
    { key: "tolerance", label: "Color Tolerance", type: "range", default: 0, min: 0, max: 255, step: 1, animatable: true },
    { key: "feather", label: "Edge Feather", type: "range", default: 0, min: 0, max: 50, step: 0.1, animatable: true },
  ],
  buildFilter: () => ({}),
};

export const LUMA_KEY: VideoEffectDef = {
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

export const ALPHA_ADJUST: VideoEffectDef = {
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

export const LOGO_CUTOUT: VideoEffectDef = {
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

