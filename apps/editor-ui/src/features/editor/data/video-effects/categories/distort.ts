import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const HORIZONTAL_FLIP: VideoEffectDef = {
  id: "transform-hflip",
  kind: "horizontal-flip",
  name: "Horizontal Flip",
  category: "transform",
  description: "Mirrors the image left to right without resampling loss.",
  controls: [],
  buildFilter: () => ({ style: { transform: "scaleX(-1)" } }),
};

export const VERTICAL_FLIP: VideoEffectDef = {
  id: "transform-vflip",
  kind: "vertical-flip",
  name: "Vertical Flip",
  category: "transform",
  description: "Mirrors the image top to bottom without resampling loss.",
  controls: [],
  buildFilter: () => ({ style: { transform: "scaleY(-1)" } }),
};

export const LENS_DISTORTION: VideoEffectDef = {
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

export const MAGNIFY: VideoEffectDef = {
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

export const MIRROR: VideoEffectDef = {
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

export const OFFSET: VideoEffectDef = {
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

export const SPHERIZE: VideoEffectDef = {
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

export const TURBULENT_DISPLACE: VideoEffectDef = {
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

export const TWIRL: VideoEffectDef = {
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

export const WAVE_WARP: VideoEffectDef = {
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

export const CORNER_PIN: VideoEffectDef = {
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

