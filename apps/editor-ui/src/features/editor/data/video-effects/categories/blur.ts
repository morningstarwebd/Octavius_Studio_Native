import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const GAUSSIAN_BLUR_REPEAT_EDGE_DEFAULT = true;

export const CAMERA_BLUR: VideoEffectDef = {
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

export const DIRECTIONAL_BLUR: VideoEffectDef = {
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

export const GAUSSIAN_BLUR: VideoEffectDef = {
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

export const SHARPEN: VideoEffectDef = {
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

export const UNSHARP_MASK: VideoEffectDef = {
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

export const BOKEH_BLUR: VideoEffectDef = {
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

export const CHANNEL_BLUR: VideoEffectDef = {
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

export const COMPOUND_BLUR: VideoEffectDef = {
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

export const FOCUS_BLUR: VideoEffectDef = {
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

