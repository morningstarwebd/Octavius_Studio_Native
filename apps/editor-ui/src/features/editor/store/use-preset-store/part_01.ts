// Part 1 of the split module (mechanical; logic unchanged).
import { createLumetriColorParams } from "../../engine/lumetri-types";

/**
 * FX-2: Lumetri presets must carry the NESTED param tree that the panel,
 * the TS preview (`processLumetriColor` guards on the full section shape)
 * and the Rust flattener all read. The old flat keys (`saturation: 110`)
 * matched nothing: sliders showed defaults, preview no-opped, and export
 * multiplied saturation by 110 instead of 1.10. Built from the factory
 * defaults so every section the guard requires is present.
 */
function lumetriPresetParams(overrides: {
  temperature?: number;
  tint?: number;
  saturation?: number;
  contrast?: number;
  highlights?: number;
  shadows?: number;
}): Record<string, unknown> {
  const params = createLumetriColorParams();
  const wb = params.basicCorrection.whiteBalance;
  const light = params.basicCorrection.light;
  if (overrides.temperature !== undefined) wb.temperature = overrides.temperature;
  if (overrides.tint !== undefined) wb.tint = overrides.tint;
  if (overrides.saturation !== undefined) wb.saturation = overrides.saturation;
  if (overrides.contrast !== undefined) light.contrast = overrides.contrast;
  if (overrides.highlights !== undefined) light.highlights = overrides.highlights;
  if (overrides.shadows !== undefined) light.shadows = overrides.shadows;
  return params as unknown as Record<string, unknown>;
}


/**
 * Effect Preset Interface
 * Represents a saved effect configuration
 */
export interface EffectPreset {
  id: string;
  name: string;
  effectKind: string;
  category: "custom" | "built-in" | "favorites";
  // FX-2: lumetri-color presets carry the NESTED param tree (sections are
  // objects), so the value type can no longer be scalar-only.
  params: Record<string, unknown>;
  createdAt: number;
  isFavorite?: boolean;
}

/**
 * JSON Export Format
 */
export interface PresetExportData {
  version: string;
  exportedAt: string;
  presets: EffectPreset[];
}

/**
 * Storage Keys
 */
export const STORAGE_KEY = "fyap-effect-presets";
export const FAVORITES_KEY = "fyap-favorite-presets";
export const RECENT_KEY = "fyap-recent-presets";

/**
 * Built-in Default Presets
 * Professional effect combinations for quick access
 */
export const DEFAULT_PRESETS: EffectPreset[] = [
  // Lumetri Color Presets
  {
    id: "builtin-warm-sunset",
    name: "Warm Sunset",
    effectKind: "ocx-color-grade",
    category: "built-in",
    params: lumetriPresetParams({ temperature: 20, tint: 10, saturation: 110, contrast: 0, highlights: 5, shadows: 0 }),
    createdAt: 0,
  },
  {
    id: "builtin-cool-night",
    name: "Cool Night",
    effectKind: "ocx-color-grade",
    category: "built-in",
    params: lumetriPresetParams({ temperature: -20, tint: -15, saturation: 90, contrast: 10, highlights: -5, shadows: 10 }),
    createdAt: 0,
  },
  {
    id: "builtin-cinematic",
    name: "Cinematic",
    effectKind: "ocx-color-grade",
    category: "built-in",
    params: lumetriPresetParams({ temperature: -5, tint: 0, saturation: 85, contrast: 25, highlights: 10, shadows: -15 }),
    createdAt: 0,
  },
  {
    id: "builtin-faded-look",
    name: "Faded Look",
    effectKind: "ocx-color-grade",
    category: "built-in",
    params: lumetriPresetParams({ temperature: 5, tint: 0, saturation: 80, contrast: -10, highlights: 0, shadows: 5 }),
    createdAt: 0,
  },
  {
    id: "builtin-orange-teal",
    name: "Orange & Teal",
    effectKind: "ocx-color-grade",
    category: "built-in",
    params: lumetriPresetParams({ temperature: 10, tint: -5, saturation: 120, contrast: 15, highlights: 15, shadows: -10 }),
    createdAt: 0,
  },

  // Brightness/Contrast Presets
  {
    id: "builtin-high-contrast",
    name: "High Contrast",
    effectKind: "brightness-contrast",
    category: "built-in",
    params: {
      brightness: 15,
      contrast: 25,
      useLegacy: false,
    },
    createdAt: 0,
  },
  {
    id: "builtin-subtle-brighten",
    name: "Subtle Brighten",
    effectKind: "brightness-contrast",
    category: "built-in",
    params: {
      brightness: 10,
      contrast: 5,
      useLegacy: false,
    },
    createdAt: 0,
  },
  {
    id: "builtin-dramatic-dark",
    name: "Dramatic Dark",
    effectKind: "brightness-contrast",
    category: "built-in",
    params: {
      brightness: -15,
      contrast: 20,
      useLegacy: false,
    },
    createdAt: 0,
  },

  // Gaussian Blur Presets
  {
    id: "builtin-soft-focus",
    name: "Soft Focus",
    effectKind: "gaussian-blur",
    category: "built-in",
    params: {
      bluriness: 3,
      dimensions: "both",
    },
    createdAt: 0,
  },
  {
    id: "builtin-dreamy",
    name: "Dreamy",
    effectKind: "gaussian-blur",
    category: "built-in",
    params: {
      bluriness: 5,
      dimensions: "both",
    },
    createdAt: 0,
  },
  {
    id: "builtin-blur-background",
    name: "Blur Background",
    effectKind: "gaussian-blur",
    category: "built-in",
    params: {
      bluriness: 8,
      dimensions: "both",
    },
    createdAt: 0,
  },

  // Sepia Presets
  {
    id: "builtin-vintage",
    name: "Vintage",
    effectKind: "sepia",
    category: "built-in",
    params: {
      amount: 30,
    },
    createdAt: 0,
  },
  {
    id: "builtin-sepia-light",
    name: "Light Sepia",
    effectKind: "sepia",
    category: "built-in",
    params: {
      amount: 15,
    },
    createdAt: 0,
  },

  // ProcAmp Presets
  {
    id: "builtin-vibrant",
    name: "Vibrant",
    effectKind: "procamp",
    category: "built-in",
    params: {
      brightness: 5,
      contrast: 15,
      saturation: 25,
      hue: 0,
    },
    createdAt: 0,
  },
  {
    id: "builtin-muted",
    name: "Muted",
    effectKind: "procamp",
    category: "built-in",
    params: {
      brightness: -5,
      contrast: -10,
      saturation: -20,
      hue: 0,
    },
    createdAt: 0,
  },

  // Vignette Presets
  {
    id: "builtin-vignette-subtle",
    name: "Subtle Vignette",
    effectKind: "ocx-fx-noir-vignette",
    category: "built-in",
    params: {
      amount: 30,
      midpoint: 50,
      roundness: 0,
      feather: 50,
      highlight: 0,
    },
    createdAt: 0,
  },
  {
    id: "builtin-vignette-strong",
    name: "Strong Vignette",
    effectKind: "ocx-fx-noir-vignette",
    category: "built-in",
    params: {
      amount: 70,
      midpoint: 40,
      roundness: 0,
      feather: 40,
      highlight: 0,
    },
    createdAt: 0,
  },

  // Color Balance Presets
  {
    id: "builtin-warm-highlight",
    name: "Warm Highlights",
    effectKind: "color-balance",
    category: "built-in",
    // FX-2: Color Balance reads per-tonal-band keys (shadow/midtone/
    // highlight × R/G/B); the old `*Balance` keys matched nothing and the
    // preset rendered as a no-op. The authored overall balance is applied
    // uniformly across all three tonal bands.
    params: {
      shadowRed: 10, midtoneRed: 10, highlightRed: 10,
      shadowGreen: 5, midtoneGreen: 5, highlightGreen: 5,
      shadowBlue: -5, midtoneBlue: -5, highlightBlue: -5,
    },
    createdAt: 0,
  },
  {
    id: "builtin-cool-shadows",
    name: "Cool Shadows",
    effectKind: "color-balance",
    category: "built-in",
    params: {
      shadowRed: -10, midtoneRed: -10, highlightRed: -10,
      shadowGreen: 0, midtoneGreen: 0, highlightGreen: 0,
      shadowBlue: 15, midtoneBlue: 15, highlightBlue: 15,
    },
    createdAt: 0,
  },
];

/**
 * Get default presets for a specific effect kind
 */
export function getDefaultPresetsForEffect(effectKind: string): EffectPreset[] {
  return DEFAULT_PRESETS.filter((p) => p.effectKind === effectKind);
}

/**
 * Generate unique preset ID
 */
export function generatePresetId(): string {
  return `preset_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`;
}
