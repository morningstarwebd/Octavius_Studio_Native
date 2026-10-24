import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const ECHO_GLOW: VideoEffectDef = {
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

export const EDGE_GLOW: VideoEffectDef = {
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

export const GLINT: VideoEffectDef = {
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

export const LIGHT_LEAKS: VideoEffectDef = {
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

export const RGB_SPLIT: VideoEffectDef = {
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

export const VOLUMETRIC_RAYS: VideoEffectDef = {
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

export const WONDER_GLOW: VideoEffectDef = {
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

export const LENS_FLARE: VideoEffectDef = {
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

