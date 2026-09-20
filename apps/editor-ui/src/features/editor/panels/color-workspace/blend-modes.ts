/**
 * blend-modes.ts — Premiere Pro 27 blend modes
 * Grouped as Adobe documents them (Normal / Subtractive / Additive /
 * Complex / Difference / HSL). Category separators are rendered as
 * disabled optgroup labels — not selectable.
 */

export interface BlendModeEntry {
  readonly value: string;
  readonly label: string;
}

export interface BlendModeGroup {
  readonly group: string;
  readonly modes: readonly BlendModeEntry[];
}

export const BLEND_MODE_GROUPS: readonly BlendModeGroup[] = [
  {
    group: "Normal",
    modes: [
      { value: "normal", label: "Normal" },
      { value: "dissolve", label: "Dissolve" },
    ],
  },
  {
    group: "Subtractive",
    modes: [
      { value: "darken", label: "Darken" },
      { value: "multiply", label: "Multiply" },
      { value: "color-burn", label: "Color Burn" },
      { value: "linear-burn", label: "Linear Burn" },
      { value: "darker-color", label: "Darker Color" },
    ],
  },
  {
    group: "Additive",
    modes: [
      { value: "lighten", label: "Lighten" },
      { value: "screen", label: "Screen" },
      { value: "color-dodge", label: "Color Dodge" },
      { value: "linear-dodge", label: "Linear Dodge (Add)" },
      { value: "lighter-color", label: "Lighter Color" },
    ],
  },
  {
    group: "Complex",
    modes: [
      { value: "overlay", label: "Overlay" },
      { value: "soft-light", label: "Soft Light" },
      { value: "hard-light", label: "Hard Light" },
      { value: "vivid-light", label: "Vivid Light" },
      { value: "linear-light", label: "Linear Light" },
      { value: "pin-light", label: "Pin Light" },
      { value: "hard-mix", label: "Hard Mix" },
    ],
  },
  {
    group: "Difference",
    modes: [
      { value: "difference", label: "Difference" },
      { value: "exclusion", label: "Exclusion" },
      { value: "subtract", label: "Subtract" },
      { value: "divide", label: "Divide" },
    ],
  },
  {
    group: "HSL",
    modes: [
      { value: "hue", label: "Hue" },
      { value: "saturation", label: "Saturation" },
      { value: "color", label: "Color" },
      { value: "luminosity", label: "Luminosity" },
    ],
  },
] as const satisfies readonly BlendModeGroup[];

export const BLEND_MODES_FLAT: readonly BlendModeEntry[] = BLEND_MODE_GROUPS.flatMap(
  (g) => g.modes,
);
export type BlendMode = (typeof BLEND_MODES_FLAT)[number]["value"];
export const DEFAULT_BLEND_MODE: BlendMode = "normal";

// CSS mix-blend-mode mapping (browsers cover a subset; fall back to normal)
export const CSS_BLEND_MAP: Record<string, string> = {
  normal: "normal",
  dissolve: "normal", // no CSS equivalent — falls back to normal + opacity dither in renderer
  darken: "darken",
  multiply: "multiply",
  "color-burn": "color-burn",
  "linear-burn": "color-burn",
  "darker-color": "darken",
  lighten: "lighten",
  screen: "screen",
  "color-dodge": "color-dodge",
  "linear-dodge": "lighten",
  "lighter-color": "lighten",
  overlay: "overlay",
  "soft-light": "soft-light",
  "hard-light": "hard-light",
  "vivid-light": "hard-light",
  "linear-light": "hard-light",
  "pin-light": "hard-light",
  "hard-mix": "hard-light",
  difference: "difference",
  exclusion: "exclusion",
  subtract: "difference",
  divide: "color-burn",
  hue: "hue",
  saturation: "saturation",
  color: "color",
  luminosity: "luminosity",
};

// Clip details key we persist blend mode under
export const BLEND_MODE_DETAIL_KEY = "blendMode";
