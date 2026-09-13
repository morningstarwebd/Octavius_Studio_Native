/**
 * video-effects-utils.ts
 * ─────────────────────────────────────────────────────
 * ⚠️ DEPRECATED - This file is kept for legacy compatibility only.
 * 
 * The real color grading now happens in:
 *   - render/color-grading-pipeline.ts (GPU pipeline)
 *   - render/backends/webgl.ts (grading shaders)
 *   - render/effect-executor.ts (pass execution)
 * 
 * This file should ONLY be used for:
 *   - Parameter normalization
 *   - Old-clip migration
 *   - CSS fallback for non-critical preview (when GPU unavailable)
 * 
 * DO NOT use this as the final grading truth.
 */

import { getEffectDef, AppliedEffect } from "../data/video-effects";
import { isAudioEffectKind } from "../data/audio-effects";
import {
  type LumetriColorParams,
  isLumetriColorParams,
  clampLumetriParams,
  createLumetriColorParams,
} from "../engine/lumetri-types";

export interface EffectStyleResult {
  filter: string;
  style: Record<string, string | number>;
}

/**
 * Output from Lumetri processor
 * Separates CSS-compatible operations from those needing
 * pixel-level/shader processing
 */
export interface LumetriRenderOutput {
  /** CSS filter string for preview (approximation) */
  cssFilter: string;
  /** CSS style overrides */
  cssStyle: Record<string, string | number>;
  /** Operations needing shader/canvas processing */
  shaderOps: LumetriShaderOp[];
  /** Full params for reference */
  params: LumetriColorParams | null;
}

export interface LumetriShaderOp {
  /** Operation type */
  op:
    | "rgb-curves"
    | "hsl-secondary"
    | "color-wheels"
    | "lut"
    | "vignette";
  /** Module this op belongs to */
  module: string;
  /** Whether operation is active */
  active: boolean;
  /** Parameters for the operation */
  params: Record<string, unknown>;
}

/**
 * Process Lumetri color grading params into render operations.
 * This separates what CSS can do from what needs proper grading.
 */
export function processLumetriColor(
  params: unknown
): LumetriRenderOutput {
  const cssFilters: string[] = [];
  const cssStyle: Record<string, string | number> = {};
  const shaderOps: LumetriShaderOp[] = [];

  // Validate and clamp params
  let lumetri: LumetriColorParams;
  if (isLumetriColorParams(params)) {
    lumetri = clampLumetriParams(params);
  } else {
    // If not proper Lumetri structure, return empty
    return {
      cssFilter: "",
      cssStyle: {},
      shaderOps: [],
      params: null,
    };
  }

  // ─── MASK (needs shader) ───
  if (lumetri.mask.enabled) {
    shaderOps.push({
      op: "color-wheels",
      module: "mask",
      active: true,
      params: {
        feather: lumetri.mask.feather,
        opacity: lumetri.mask.opacity,
        expansion: lumetri.mask.expansion,
        inverted: lumetri.mask.inverted,
      },
    });
  }

  // ─── BASIC CORRECTION ───
  if (lumetri.basicCorrection.enabled) {
    const wb = lumetri.basicCorrection.whiteBalance;
    const light = lumetri.basicCorrection.light;

    // Temperature/Tint - CSS hue-rotate approximation
    if (wb.temperature !== 0 || wb.tint !== 0) {
      const hueShift = wb.temperature * 0.15 + wb.tint * 0.1;
      cssFilters.push(`hue-rotate(${hueShift.toFixed(1)}deg)`);
    }

    // Saturation - CSS saturate
    if (wb.saturation !== 100) {
      cssFilters.push(`saturate(${wb.saturation / 100})`);
    }

    // Exposure - CSS brightness
    if (light.exposure !== 0) {
      const exp = 1 + light.exposure * 0.2; // -5 to 5 -> 0 to 2
      cssFilters.push(`brightness(${exp.toFixed(3)})`);
    }

    // Contrast - CSS contrast
    if (light.contrast !== 0) {
      const cont = 1 + light.contrast / 100;
      cssFilters.push(`contrast(${cont.toFixed(3)})`);
    }

    // Highlight/Shadow/White/Black - need tonal curve (shader)
    if (
      light.highlights !== 0 ||
      light.shadows !== 0 ||
      light.whites !== 0 ||
      light.blacks !== 0
    ) {
      shaderOps.push({
        op: "color-wheels",
        module: "basicCorrection.light",
        active: true,
        params: {
          highlights: light.highlights,
          shadows: light.shadows,
          whites: light.whites,
          blacks: light.blacks,
        },
      });
    }

    // Input LUT - needs shader
    if (lumetri.basicCorrection.inputLut !== "none") {
      shaderOps.push({
        op: "lut",
        module: "basicCorrection.inputLut",
        active: true,
        params: { lut: lumetri.basicCorrection.inputLut },
      });
    }
  }

  // ─── CREATIVE ───
  if (lumetri.creative.enabled) {
    const cr = lumetri.creative;

    // Look presets - CSS approximation
    let lookCss = "";
    switch (cr.look) {
      case "cinematic":
        lookCss = `contrast(1.1) saturate(0.9) sepia(0.1)`;
        break;
      case "vintage":
        lookCss = `sepia(0.3) contrast(0.9) saturate(0.8)`;
        break;
      case "bw":
        lookCss = `grayscale(1)`;
        break;
      case "vibrant":
        lookCss = `saturate(1.3) contrast(1.1)`;
        break;
      case "muted":
        lookCss = `saturate(0.7) contrast(1.05)`;
        break;
      case "film":
        lookCss = `sepia(0.15) contrast(1.05) saturate(0.85)`;
        break;
      case "warm":
        lookCss = `sepia(0.3) saturate(1.1)`;
        break;
      case "cool":
        lookCss = `hue-rotate(-15deg) saturate(0.9)`;
        break;
      case "high-contrast":
        lookCss = `contrast(1.3)`;
        break;
      case "faded":
        lookCss = `brightness(1.1) contrast(0.85)`;
        break;
    }
    if (lookCss) {
      // Apply look with intensity blend
      if (cr.intensity < 100) {
        // Intensity blending would need shader, but at least apply base
        cssFilters.push(lookCss);
      } else {
        cssFilters.push(lookCss);
      }
    }

    // Adjustments
    const adj = cr.adjustments;
    if (adj.fadedFilm > 0) {
      cssFilters.push(`brightness(${1 + adj.fadedFilm * 0.001})`);
      cssFilters.push(`contrast(${1 - adj.fadedFilm * 0.0015})`);
    }
    if (adj.sharpen > 0) {
      // Sharpen needs unsharp mask (shader)
      shaderOps.push({
        op: "color-wheels",
        module: "creative.adjustments.sharpen",
        active: true,
        params: { amount: adj.sharpen },
      });
    }
    if (adj.vibrance !== 0) {
      cssFilters.push(`saturate(${1 + adj.vibrance * 0.005})`);
    }
    if (adj.saturation !== 0) {
      cssFilters.push(`saturate(${1 + adj.saturation / 100})`);
    }

    // Tints - need shader for proper luma-weighted tint
    if (
      cr.shadowTint.r !== 0 ||
      cr.shadowTint.g !== 0 ||
      cr.shadowTint.b !== 0 ||
      cr.highlightTint.r !== 0 ||
      cr.highlightTint.g !== 0 ||
      cr.highlightTint.b !== 0
    ) {
      shaderOps.push({
        op: "color-wheels",
        module: "creative.tints",
        active: true,
        params: {
          shadowTint: cr.shadowTint,
          highlightTint: cr.highlightTint,
          tintBalance: cr.tintBalance,
        },
      });
    }
  }

  // ─── CURVES (needs shader) ───
  if (lumetri.curves.enabled) {
    const rgb = lumetri.curves.rgbCurves;
    const hsl = lumetri.curves.hueSatCurves;

    // Check for RGB curves (new structure with points inside enabled object)
    const hasRgbCurves = (
      rgb?.enabled && 
      ((rgb.master?.points?.length ?? 0) > 0 ||
       (rgb.red?.points?.length ?? 0) > 0 ||
       (rgb.green?.points?.length ?? 0) > 0 ||
       (rgb.blue?.points?.length ?? 0) > 0)
    );
    
    if (hasRgbCurves) {
      shaderOps.push({
        op: "rgb-curves",
        module: "curves.rgbCurves",
        active: true,
        params: {
          master: rgb.master?.points ?? [],
          red: rgb.red?.points ?? [],
          green: rgb.green?.points ?? [],
          blue: rgb.blue?.points ?? [],
        },
      });
    }

    // Check for Hue/Sat curves
    const hasHueSatCurves = (
      hsl?.enabled && 
      ((hsl.hueVsSat?.points?.length ?? 0) > 0 ||
       (hsl.hueVsHue?.points?.length ?? 0) > 0 ||
       (hsl.hueVsLuma?.points?.length ?? 0) > 0 ||
       (hsl.lumaVsSat?.points?.length ?? 0) > 0 ||
       (hsl.satVsSat?.points?.length ?? 0) > 0)
    );
    
    if (hasHueSatCurves) {
      shaderOps.push({
        op: "hsl-secondary",
        module: "curves.hueSatCurves",
        active: true,
        params: {
          hueVsSat: hsl.hueVsSat?.points ?? [],
          hueVsHue: hsl.hueVsHue?.points ?? [],
          hueVsLuma: hsl.hueVsLuma?.points ?? [],
          lumaVsSat: hsl.lumaVsSat?.points ?? [],
          satVsSat: hsl.satVsSat?.points ?? [],
        },
      });
    }
  }

  // ─── COLOR WHEELS ───
  if (lumetri.colorWheelsAndMatch.enabled) {
    const cw = lumetri.colorWheelsAndMatch;

    // Wheel adjustments need shader for proper tonal mask application
    if (
      cw.shadowsAmount !== 0 ||
      cw.midtonesAmount !== 0 ||
      cw.highlightsAmount !== 0 ||
      cw.shadows.r !== 0 ||
      cw.shadows.g !== 0 ||
      cw.shadows.b !== 0 ||
      cw.midtones.r !== 0 ||
      cw.midtones.g !== 0 ||
      cw.midtones.b !== 0 ||
      cw.highlights.r !== 0 ||
      cw.highlights.g !== 0 ||
      cw.highlights.b !== 0
    ) {
      shaderOps.push({
        op: "color-wheels",
        module: "colorWheelsAndMatch",
        active: true,
        params: {
          shadows: cw.shadows,
          midtones: cw.midtones,
          highlights: cw.highlights,
          shadowsAmount: cw.shadowsAmount,
          midtonesAmount: cw.midtonesAmount,
          highlightsAmount: cw.highlightsAmount,
        },
      });
    }
  }

  // ─── HSL SECONDARY (needs shader) ───
  if (lumetri.hslSecondary.enabled) {
    const hsl = lumetri.hslSecondary;

    shaderOps.push({
      op: "hsl-secondary",
      module: "hslSecondary",
      active: true,
      params: {
        key: hsl.key,
        selector: hsl.selector,
        refine: hsl.refine,
        correction: hsl.correction,
      },
    });
  }

  // ─── VIGNETTE ───
  if (lumetri.vignette.enabled) {
    const v = lumetri.vignette;

    if (v.amount !== 0) {
      // CSS box-shadow for basic vignette preview
      const intensity = Math.abs(v.amount) / 100;
      const startRadius = (100 - v.midpoint) * 3;
      const featherAmount = (v.feather / 100) * 50;

      cssStyle.boxShadow = `inset ${startRadius}px ${startRadius}px ${
        startRadius + featherAmount
      }px rgba(0,0,0,${intensity})`;

      // Full vignette needs shader for roundness control
      if (v.roundness !== 0 || v.feather < 25 || v.feather > 75) {
        shaderOps.push({
          op: "vignette",
          module: "vignette",
          active: true,
          params: {
            amount: v.amount,
            midpoint: v.midpoint,
            roundness: v.roundness,
            feather: v.feather,
          },
        });
      }
    }
  }

  return {
    cssFilter: cssFilters.join(" "),
    cssStyle,
    shaderOps,
    params: lumetri,
  };
}

export function buildEffectStyle(applied: AppliedEffect[]): EffectStyleResult {
  const filters: string[] = [];
  const style: Record<string, string | number> = {};

  for (const eff of applied) {
    if (eff.params?.__muted) continue;
    // Audio effects are processed solely by the audio pipeline (preview
    // ConformedAudioEngine + offline audio-renderer). They must NEVER alter
    // video frames, regardless of which clip (video or combined) they sit on.
    if (isAudioEffectKind(eff.kind)) continue;

    const def = getEffectDef(eff.kind);
    if (!def) continue;

    try {
      const result = def.buildFilter(eff.params ?? {});

      if (result.filter && result.filter.trim()) {
        filters.push(result.filter.trim());
      }

      if (result.style) {
        Object.assign(style, result.style);
      }
    } catch {
      // Never let a broken effect crash the player
    }
  }

  return {
    filter: filters.join(" ") || "",
    style,
  };
}

export function mergeEffectFilter(
  baseFilter: string,
  applied: AppliedEffect[] = []
): string {
  const { filter } = buildEffectStyle(applied);
  const parts = [baseFilter, filter].filter(Boolean);
  return parts.join(" ");
}

// Split effects: GPU-capable go to WebGL path, CSS-only use filter strings
export function splitEffectsByExecution(
  applied: AppliedEffect[]
): {
  gpu: AppliedEffect[];
  css: AppliedEffect[];
} {
  const { isGpuCapable } = require("../data/video-effects");
  
  const gpu: AppliedEffect[] = [];
  const css: AppliedEffect[] = [];

  for (const eff of applied) {
    // Audio effects are not rendered on the video pipeline at all.
    if (isAudioEffectKind(eff.kind)) continue;
    if (isGpuCapable(eff.kind)) {
      gpu.push(eff);
    } else {
      css.push(eff);
    }
  }

  return { gpu, css };
}

// Build CSS-only style (for fallback or non-GPU items)
export function buildCssEffectStyle(applied: AppliedEffect[]): EffectStyleResult {
  const cssOnly = splitEffectsByExecution(applied).css;
  return buildEffectStyle(cssOnly);
}

export function isEffectApplied(
  appliedEffects: AppliedEffect[] = [],
  kind: string
): boolean {
  return appliedEffects.some((e) => e.kind === kind);
}

export function getEffectParams(
  appliedEffects: AppliedEffect[] = [],
  kind: string
): Record<string, number | string | boolean> | undefined {
  return appliedEffects.find((e) => e.kind === kind)?.params;
}