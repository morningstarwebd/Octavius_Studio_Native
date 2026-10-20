import React, { createContext, useContext, useState, useCallback } from "react";

/**
 * HSL Secondary eyedropper context.
 *
 * Mirrors Adobe Premiere's "Key" section in Lumetri Color > HSL Secondary:
 * the user picks one of three eyedropper modes (Set / Add / Remove), then
 * clicks on the preview to sample a color. The preview pixel's HSL is
 * converted to H/S/L ranges and dispatched into the active effect.
 *
 * "Set"    -> replace the existing H/S/L range with a tight band around
 *              the sampled pixel.
 * "Add"    -> widen the existing H/S/L range outward so the new color is
 *              included.
 * "Remove" -> narrow the existing H/S/L range so the new color is
 *              excluded.
 */

export type HSLEyedropperMode = "set" | "add" | "remove";

export interface HSLEyedropperTarget {
  clipId: string;
  effectId: string;
  /**
   * Spread (in user units) applied when sampling:
   *   hue:    degrees  (default plus or minus 15)
   *   sat:    0-100    (default plus or minus 15)
   *   luma:   0-100    (default plus or minus 15)
   */
  hueSpread?: number;
  satSpread?: number;
  lumaSpread?: number;
}

export interface HSLEyedropperResult {
  hueRange: { min: number; max: number };
  saturationRange: { min: number; max: number };
  lumaRange: { min: number; max: number };
  addColors?: string[];
  removeColors?: string[];
  setColor?: string | null;
}

interface HSLEyedropperContextValue {
  active: boolean;
  mode: HSLEyedropperMode;
  target: HSLEyedropperTarget | null;
  /** Activate the eyedropper. Subsequent clicks on the preview are
   *  captured and dispatched into `target` effect. */
  activate: (mode: HSLEyedropperMode, target: HSLEyedropperTarget) => void;
  /** Cancel the eyedropper without sampling. */
  cancel: () => void;
  /**
   * Called from the preview canvas with the sampled RGB color (0-1
   * linear, but we will accept 0-255 sRGB too and detect).
   * Returns the new H/S/L ranges the UI should apply.
   */
  apply: (r: number, g: number, b: number) => HSLEyedropperResult | null;
}

const HSLEyedropperContext = createContext<HSLEyedropperContextValue | null>(null);

/**
 * The context object, exported so that surfaces which may be mounted OUTSIDE
 * the provider (the Program Monitor's eyedropper overlay is mounted by
 * `scene/scene.tsx`, which is also rendered by the Color Workspace and by
 * tests) can read it without throwing.
 */
export { HSLEyedropperContext };

/**
 * Non-throwing variant of {@link useHSLEyedropper}.
 *
 * Returns `null` when no provider is mounted. Use it for surfaces that are
 * optionally mounted; use {@link useHSLEyedropper} where a missing provider
 * is a programming error.
 */
export function useOptionalHSLEyedropper(): HSLEyedropperContextValue | null {
  return useContext(HSLEyedropperContext);
}

export const HSLEyedropperProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [active, setActive] = useState(false);
  const [mode, setMode] = useState<HSLEyedropperMode>("set");
  const [target, setTarget] = useState<HSLEyedropperTarget | null>(null);

  const activate = useCallback((m: HSLEyedropperMode, t: HSLEyedropperTarget) => {
    setMode(m);
    setTarget(t);
    setActive(true);
  }, []);

  const cancel = useCallback(() => {
    setActive(false);
    setTarget(null);
  }, []);

  const apply = useCallback(
    (rIn: number, gIn: number, bIn: number): HSLEyedropperResult | null => {
      if (!target) return null;
      // Accept either 0-1 or 0-255 samples.
      const max = Math.max(rIn, gIn, bIn);
      const r = max > 1.5 ? rIn / 255 : rIn;
      const g = max > 1.5 ? gIn / 255 : gIn;
      const b = max > 1.5 ? bIn / 255 : bIn;

      const hsl = rgbToHSL(r, g, b);
      const rec709Luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      const lumaPct = rec709Luma * 100;

      // Default spreads: 20 deg hue, 25 sat, 25 luma. These match the
      // ranges a colorist would expect when sampling a real-world
      // color (skin tone, sky, foliage). The old ±15 was too tight
      // for most footage and combined with the shader's hard range
      // boundaries, often produced a zero mask after sampling.
      const hueSpread = target.hueSpread ?? 20;
      const satSpread = target.satSpread ?? 25;
      const lumaSpread = target.lumaSpread ?? 25;

      const newHueRange = clampRange(hsl.h - hueSpread, hsl.h + hueSpread, 0, 360);
      const newSatRange = clampRange(hsl.s - satSpread, hsl.s + satSpread, 0, 100);
      const newLumaRange = clampRange(lumaPct - lumaSpread, lumaPct + lumaSpread, 0, 100);

      const hex = rgbToHex(r, g, b);

      const result: HSLEyedropperResult = {
        hueRange: newHueRange,
        saturationRange: newSatRange,
        lumaRange: newLumaRange,
      };
      if (mode === "set") {
        result.setColor = hex;
      } else if (mode === "add") {
        result.addColors = [hex];
      } else {
        result.removeColors = [hex];
      }
      return result;
    },
    [target, mode],
  );

  const value: HSLEyedropperContextValue = {
    active,
    mode,
    target,
    activate,
    cancel,
    apply,
  };
  return <HSLEyedropperContext.Provider value={value}>{children}</HSLEyedropperContext.Provider>;
};

export function useHSLEyedropper() {
  const ctx = useContext(HSLEyedropperContext);
  if (!ctx) {
    throw new Error("useHSLEyedropper must be used inside <HSLEyedropperProvider>");
  }
  return ctx;
}

// ------------------------------------------------------------------
// Helpers
// ------------------------------------------------------------------

function rgbToHSL(r: number, g: number, b: number): { h: number; s: number; l: number } {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) return { h: 0, s: 0, l: l * 100 };
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h: number;
  if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) / 6;
  else if (max === g) h = ((b - r) / d + 2) / 6;
  else h = ((r - g) / d + 4) / 6;
  return { h: h * 360, s: s * 100, l: l * 100 };
}

function rgbToHex(r: number, g: number, b: number): string {
  const to = (v: number) => {
    const n = Math.max(0, Math.min(255, Math.round(v * 255)));
    return n.toString(16).padStart(2, "0");
  };
  return `#${to(r)}${to(g)}${to(b)}`;
}

function clampRange(lo: number, hi: number, min: number, max: number) {
  return { min: Math.max(min, Math.min(lo, hi)), max: Math.min(max, Math.max(lo, hi)) };
}
