import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const LONG_SHADOW: VideoEffectDef = {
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

export const DROP_SHADOW: VideoEffectDef = {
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

export const BASIC_3D: VideoEffectDef = {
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

export const GROW: VideoEffectDef = {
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

export const SHRINK: VideoEffectDef = {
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

export const MOVE_FX: VideoEffectDef = {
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

export const SPIN: VideoEffectDef = {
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

export const WIGGLE: VideoEffectDef = {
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

export const CAMERA_SHAKE: VideoEffectDef = {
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

export const ROTATE_3D: VideoEffectDef = {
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

export const SPACER: VideoEffectDef = {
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

export const VIGNETTE: VideoEffectDef = {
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

export const CINEON_CONVERTER: VideoEffectDef = {
  id: "utility-cineon",
  kind: "cineon-converter",
  name: "Log Density Conversion",
  category: "utility",
  description: "Cineon-style printing-density log/linear conversion (10-bit black/white points, internal levels, gamma, highlight rolloff). Not a general camera-log converter.",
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

export const NOISE: VideoEffectDef = {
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

export const ROUNDED_CROP: VideoEffectDef = {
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

export const CLONE: VideoEffectDef = {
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

export const AUTO_ALIGN: VideoEffectDef = {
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

export const REPLICATE: VideoEffectDef = {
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

export const CROP: VideoEffectDef = {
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

export const EDGE_FEATHER: VideoEffectDef = {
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

export const TRANSFORM_FX: VideoEffectDef = {  id: "transform-fx",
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

export const LINEAR_WIPE_FX: VideoEffectDef = {  id: "stylize-linear-wipe",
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

