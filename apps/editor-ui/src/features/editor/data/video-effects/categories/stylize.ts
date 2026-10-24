import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const POSTERIZE: VideoEffectDef = {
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

export const SEPIA: VideoEffectDef = {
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

export const BRUSH_STROKES: VideoEffectDef = {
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

export const COLOR_EMBOSS: VideoEffectDef = {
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

export const ROUGHEN_EDGES: VideoEffectDef = {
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

export const MOSAIC: VideoEffectDef = {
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

export const FIND_EDGES: VideoEffectDef = {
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

export const STROBE: VideoEffectDef = {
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

export const STROKE: VideoEffectDef = {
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

export const GLOW: VideoEffectDef = {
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

export const INVERT: VideoEffectDef = {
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

export const MEDIAN: VideoEffectDef = {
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

export const ALPHA_GLOW: VideoEffectDef = {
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

export const BEVEL_ALPHA: VideoEffectDef = {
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

export const BLOCK_DISSOLVE: VideoEffectDef = {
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

