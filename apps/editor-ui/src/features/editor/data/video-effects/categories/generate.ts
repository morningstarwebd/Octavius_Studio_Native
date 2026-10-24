import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const GRADIENT: VideoEffectDef = {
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

export const FOUR_COLOR_GRADIENT: VideoEffectDef = {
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

export const LIGHTNING: VideoEffectDef = {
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

export const RAMP: VideoEffectDef = {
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

export const GRID: VideoEffectDef = {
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

export const CIRCLE: VideoEffectDef = {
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

export const ELLIPSE: VideoEffectDef = {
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

export const CHECKERBOARD: VideoEffectDef = {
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

export const CELL_PATTERN: VideoEffectDef = {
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

export const PAINT_BUCKET: VideoEffectDef = {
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

