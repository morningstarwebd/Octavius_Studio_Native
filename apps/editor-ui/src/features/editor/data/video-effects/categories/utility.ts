import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const SIMPLE_TEXT: VideoEffectDef = {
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

export const TIMECODE: VideoEffectDef = {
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

export const CLIP_NAME: VideoEffectDef = {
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

export const METADATA_BURNIN: VideoEffectDef = {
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

