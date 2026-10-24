import type { VideoEffectDef } from "../types";
import { EXECUTION_PROFILES, getExecutionProfile, p, cssNum } from "../profiles";

export const POSTERIZE_TIME: VideoEffectDef = {
  id: "time-posterize-time",
  kind: "posterize-time",
  name: "Posterize Time",
  category: "time",
  description:
    "Shows a new frame only at the effect's frame rate (donor temporal.rs posterize_time): the source seek is quantized to floor(t·rate)/rate through the shared temporal frame cache. Special frames are re-used, not interpolated.",
  controls: [
    { key: "rate", label: "Frame Rate", type: "range", default: 12, min: 1, max: 60, step: 0.5, unit: "fps", animatable: true },
  ],
  buildFilter: () => ({}),
};

export const ECHO_TEMPORAL: VideoEffectDef = {
  id: "time-echo",
  kind: "echo",
  name: "Echo",
  category: "time",
  description:
    "Composites copies of the clip from earlier (negative Echo Time) or later frames (donor temporal.rs echo): count 0–30, each weighted start·decay^k, combined with the donor's seven Echo Operators (Add/Maximum/Minimum/Screen/Composite In Back/Composite In Front/Blend) via the shared temporal frame cache.",
  controls: [
    { key: "time", label: "Echo Time", type: "range", default: -0.033, min: -2, max: 2, step: 0.001, unit: "s", animatable: true },
    { key: "count", label: "Number Of Echoes", type: "range", default: 1, min: 0, max: 30, step: 1, animatable: true },
    { key: "startIntensity", label: "Starting Intensity", type: "range", default: 1, min: 0, max: 1, step: 0.01, animatable: true },
    { key: "decay", label: "Decay", type: "range", default: 1, min: 0, max: 2, step: 0.01, animatable: true },
    { key: "operator", label: "Echo Operator", type: "select", default: "add", options: [
      { label: "Add", value: "add" },
      { label: "Maximum", value: "maximum" },
      { label: "Minimum", value: "minimum" },
      { label: "Screen", value: "screen" },
      { label: "Composite In Back", value: "composite-in-back" },
      { label: "Composite In Front", value: "composite-in-front" },
      { label: "Blend", value: "blend" },
    ] },
  ],
  buildFilter: () => ({}),
};

