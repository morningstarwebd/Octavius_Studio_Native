import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const OCX_ALPHA_FX: VideoEffectDef = {
  id: "ocx-fx-alpha-regal",
  kind: "ocx-fx-alpha-regal",
  name: "Alpha Regal",
  category: "regal-essentials",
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

export const OCX_BLUR_FX: VideoEffectDef = {
  id: "ocx-fx-velvet-blur",
  kind: "ocx-fx-velvet-blur",
  name: "Velvet Blur",
  category: "regal-essentials",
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

export const OCX_VIGNETTE_FX: VideoEffectDef = {
  id: "ocx-fx-noir-vignette",
  kind: "ocx-fx-noir-vignette",
  name: "Noir Vignette",
  category: "regal-essentials",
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

export const OCX_MOSAIC_FX: VideoEffectDef = {
  id: "ocx-fx-marble-mosaic",
  kind: "ocx-fx-marble-mosaic",
  name: "Marble Mosaic",
  category: "regal-essentials",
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

export const OCX_ROUNDED_CROP_FX: VideoEffectDef = {
  id: "ocx-fx-arched-crop",
  kind: "ocx-fx-arched-crop",
  name: "Arched Crop",
  category: "regal-essentials",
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

export const OCX_STROKE_FX: VideoEffectDef = {
  id: "ocx-fx-gilded-stroke",
  kind: "ocx-fx-gilded-stroke",
  name: "Gilded Stroke",
  category: "regal-essentials",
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

export const OCX_LONG_SHADOW_FX: VideoEffectDef = {
  id: "ocx-fx-regal-shadow",
  kind: "ocx-fx-regal-shadow",
  name: "Regal Shadow",
  category: "regal-essentials",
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

export const OCX_RGB_SPLIT_FX: VideoEffectDef = {
  id: "ocx-fx-prism-split",
  kind: "ocx-fx-prism-split",
  name: "Prism Split",
  category: "luminous",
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

export const OCX_EDGE_GLOW_FX: VideoEffectDef = {
  id: "ocx-fx-halo-edge",
  kind: "ocx-fx-halo-edge",
  name: "Halo Edge",
  category: "luminous",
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

export const OCX_ECHO_GLOW_FX: VideoEffectDef = {
  id: "ocx-fx-echo-halo",
  kind: "ocx-fx-echo-halo",
  name: "Echo Halo",
  category: "luminous",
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

export const OCX_BOKEH_BLUR_FX: VideoEffectDef = {
  id: "ocx-fx-bokeh-velvet",
  kind: "ocx-fx-bokeh-velvet",
  name: "Bokeh Velvet",
  category: "luminous",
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

export const OCX_FOCUS_BLUR_FX: VideoEffectDef = {
  id: "ocx-fx-velvet-focus",
  kind: "ocx-fx-velvet-focus",
  name: "Velvet Focus",
  category: "luminous",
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

export const OCX_GLINT_FX: VideoEffectDef = {
  id: "ocx-fx-diamond-glint",
  kind: "ocx-fx-diamond-glint",
  name: "Diamond Glint",
  category: "luminous",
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

export const OCX_LIGHT_LEAKS_FX: VideoEffectDef = {
  id: "ocx-fx-aurora-leaks",
  kind: "ocx-fx-aurora-leaks",
  name: "Aurora Leaks",
  category: "luminous",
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

export const OCX_VOLUMETRIC_RAYS_FX: VideoEffectDef = {
  id: "ocx-fx-celestial-rays",
  kind: "ocx-fx-celestial-rays",
  name: "Celestial Rays",
  category: "luminous",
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

export const OCX_WONDER_GLOW_FX: VideoEffectDef = {
  id: "ocx-fx-stardust-glow",
  kind: "ocx-fx-stardust-glow",
  name: "Stardust Glow",
  category: "luminous",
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

export const OCX_CAMERA_SHAKE_FX: VideoEffectDef = {
  id: "ocx-fx-tempest-shake",
  kind: "ocx-fx-tempest-shake",
  name: "Tempest Shake",
  category: "kinetic",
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

