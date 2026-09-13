/**
 * migrations.ts
 * ─────────────────────────────────────────────────────────────
 * Schema migration utilities for Lumetri params.
 * Ensures backward compatibility by normalizing old schemas.
 * 
 * IMPORTANT: This module should be PURE and IDEMPOTENT.
 * - Safe to call repeatedly
 * - No destructive mutation
 * - Same input → same normalized output
 */

import type { LumetriColorParams } from "../../engine/lumetri-types";
import { LUMETRI_DEFAULTS } from "../../engine/lumetri-types";

interface NormalizedResult {
  params: Partial<LumetriColorParams>;
  wasMigrated: boolean;
  warnings: string[];
}

/**
 * Normalize Lumetri params from any old schema to canonical form.
 * Call this when loading/deserializing/importing effects.
 */
export function normalizeLumetriState(params: unknown): NormalizedResult {
  const warnings: string[] = [];
  let wasMigrated = false;
  
  if (!params || typeof params !== 'object') {
    return {
      params: {},
      wasMigrated: false,
      warnings: []
    };
  }
  
  const p = params as Record<string, unknown>;
  const result: Partial<LumetriColorParams> = {};
  
  // Migrate HSL Secondary - most common issues
  if (p.hslSecondary) {
    const hsl = p.hslSecondary as Record<string, any>;
    const normalizedHSL: any = {
      enabled: hsl.enabled !== undefined ? Boolean(hsl.enabled) : true,
      key: {},
      selector: {},
      refine: {},
      correction: {}
    };
    
    // Migrate keyColor → key.setColor
    if (hsl.keyColor !== undefined) {
      normalizedHSL.key.setColor = hsl.keyColor as string | null;
      wasMigrated = true;
      warnings.push('Migrated hslSecondary.keyColor → hslSecondary.key.setColor');
    } else if (hsl.key?.setColor !== undefined) {
      normalizedHSL.key.setColor = hsl.key.setColor;
    } else {
      normalizedHSL.key.setColor = LUMETRI_DEFAULTS.hslSecondary.key.setColor;
    }
    
    // Migrate addColors/removeColors
    if (hsl.addColors !== undefined) {
      normalizedHSL.key.addColors = hsl.addColors as string[];
      wasMigrated = true;
    } else if (hsl.key?.addColors !== undefined) {
      normalizedHSL.key.addColors = hsl.key.addColors;
    } else {
      normalizedHSL.key.addColors = LUMETRI_DEFAULTS.hslSecondary.key.addColors;
    }
    
    if (hsl.removeColors !== undefined) {
      normalizedHSL.key.removeColors = hsl.removeColors as string[];
      wasMigrated = true;
    } else if (hsl.key?.removeColors !== undefined) {
      normalizedHSL.key.removeColors = hsl.key.removeColors;
    } else {
      normalizedHSL.key.removeColors = LUMETRI_DEFAULTS.hslSecondary.key.removeColors;
    }
    
    // Migrate hueRange → selector.hueRange
    if (hsl.hueRange !== undefined) {
      normalizedHSL.selector.hueRange = hsl.hueRange as { min: number; max: number };
      wasMigrated = true;
      warnings.push('Migrated hslSecondary.hueRange → hslSecondary.selector.hueRange');
    } else if (hsl.selector?.hueRange !== undefined) {
      normalizedHSL.selector.hueRange = hsl.selector.hueRange;
    } else {
      normalizedHSL.selector.hueRange = LUMETRI_DEFAULTS.hslSecondary.selector.hueRange;
    }
    
    // Migrate saturationRange → selector.saturationRange
    if (hsl.saturationRange !== undefined) {
      normalizedHSL.selector.saturationRange = hsl.saturationRange as { min: number; max: number };
      wasMigrated = true;
      warnings.push('Migrated hslSecondary.saturationRange → hslSecondary.selector.saturationRange');
    } else if (hsl.selector?.saturationRange !== undefined) {
      normalizedHSL.selector.saturationRange = hsl.selector.saturationRange;
    } else {
      normalizedHSL.selector.saturationRange = LUMETRI_DEFAULTS.hslSecondary.selector.saturationRange;
    }
    
    // Migrate lumaRange → selector.lumaRange
    if (hsl.lumaRange !== undefined) {
      normalizedHSL.selector.lumaRange = hsl.lumaRange as { min: number; max: number };
      wasMigrated = true;
      warnings.push('Migrated hslSecondary.lumaRange → hslSecondary.selector.lumaRange');
    } else if (hsl.selector?.lumaRange !== undefined) {
      normalizedHSL.selector.lumaRange = hsl.selector.lumaRange;
    } else {
      normalizedHSL.selector.lumaRange = LUMETRI_DEFAULTS.hslSecondary.selector.lumaRange;
    }
    
    // Migrate showMask, colorOrGray, invertMask → correction.*
    if (hsl.showMask !== undefined) {
      normalizedHSL.correction.showMask = hsl.showMask as boolean;
      wasMigrated = true;
      warnings.push('Migrated hslSecondary.showMask → hslSecondary.correction.showMask');
    } else if (hsl.correction?.showMask !== undefined) {
      normalizedHSL.correction.showMask = hsl.correction.showMask;
    } else {
      normalizedHSL.correction.showMask = LUMETRI_DEFAULTS.hslSecondary.correction.showMask;
    }
    
    if (hsl.colorOrGray !== undefined) {
      normalizedHSL.correction.colorOrGray = hsl.colorOrGray as "color" | "gray" | "colored";
      wasMigrated = true;
      warnings.push('Migrated hslSecondary.colorOrGray → hslSecondary.correction.colorOrGray');
    } else if (hsl.correction?.colorOrGray !== undefined) {
      normalizedHSL.correction.colorOrGray = hsl.correction.colorOrGray;
    } else {
      normalizedHSL.correction.colorOrGray = LUMETRI_DEFAULTS.hslSecondary.correction.colorOrGray;
    }
    
    if (hsl.invertMask !== undefined) {
      normalizedHSL.correction.invertMask = hsl.invertMask as boolean;
      wasMigrated = true;
      warnings.push('Migrated hslSecondary.invertMask → hslSecondary.correction.invertMask');
    } else if (hsl.correction?.invertMask !== undefined) {
      normalizedHSL.correction.invertMask = hsl.correction.invertMask;
    } else {
      normalizedHSL.correction.invertMask = LUMETRI_DEFAULTS.hslSecondary.correction.invertMask;
    }
    
    // Copy refine (usually stable)
    if (hsl.refine) {
      normalizedHSL.refine = hsl.refine as any;
    } else {
      normalizedHSL.refine = LUMETRI_DEFAULTS.hslSecondary.refine;
    }
    
    // Copy correction (usually stable but ensure all fields)
    if (hsl.correction) {
      normalizedHSL.correction = {
        ...LUMETRI_DEFAULTS.hslSecondary.correction,
        ...(hsl.correction as object)
      };
    }
    
    result.hslSecondary = normalizedHSL;
  }
  
  // Migrate Creative params
  if (p.creative) {
    const creative = p.creative as Record<string, any>;
    const normalizedCreative: any = {
      enabled: creative.enabled !== undefined ? Boolean(creative.enabled) : true,
      look: typeof creative.look === 'string' ? creative.look : 'none',
      colorSpace: typeof creative.colorSpace === 'string' ? creative.colorSpace : 'rec709',
      intensity: typeof creative.intensity === 'number' ? creative.intensity : 100,
      adjustments: {},
      shadowTint: { r: 0, g: 0, b: 0 },
      highlightTint: { r: 0, g: 0, b: 0 },
      tintBalance: 0
    };
    
    // Handle flat vs nested adjustments
    if (creative.vibrance !== undefined) {
      normalizedCreative.adjustments.vibrance = creative.vibrance;
      wasMigrated = true;
      warnings.push('Migrated creative.vibrance → creative.adjustments.vibrance');
    }
    if (creative.sharpen !== undefined) {
      normalizedCreative.adjustments.sharpen = creative.sharpen;
      wasMigrated = true;
    }
    if (creative.fadedFilm !== undefined) {
      normalizedCreative.adjustments.fadedFilm = creative.fadedFilm;
      wasMigrated = true;
    }
    if (creative.saturation !== undefined) {
      normalizedCreative.adjustments.saturation = creative.saturation;
      wasMigrated = true;
    } else if (creative.adjustments?.saturation !== undefined) {
      normalizedCreative.adjustments.saturation = creative.adjustments.saturation;
    }
    
    // Copy nested adjustments
    if (creative.adjustments && typeof creative.adjustments === 'object') {
      normalizedCreative.adjustments = {
        ...LUMETRI_DEFAULTS.creative.adjustments,
        ...(creative.adjustments as object)
      };
    }
    
    // Copy tint values
    if (creative.shadowTint) {
      normalizedCreative.shadowTint = creative.shadowTint as any;
    }
    if (creative.highlightTint) {
      normalizedCreative.highlightTint = creative.highlightTint as any;
    }
    if (typeof creative.tintBalance === 'number') {
      normalizedCreative.tintBalance = creative.tintBalance;
    }
    
    result.creative = normalizedCreative;
  }
  
  // Migrate Color Wheels (colorWheels → colorWheelsAndMatch)
  if (p.colorWheels) {
    result.colorWheelsAndMatch = p.colorWheels as any;
    wasMigrated = true;
    warnings.push('Migrated colorWheels → colorWheelsAndMatch');
  } else if (p.colorWheelsAndMatch) {
    result.colorWheelsAndMatch = p.colorWheelsAndMatch as any;
  }
  
  // Migrate Vignette - ensure all fields have valid values
  if (p.vignette) {
    const v = p.vignette as Record<string, unknown>;
    result.vignette = {
      enabled: v.enabled !== undefined ? Boolean(v.enabled) : true,
      amount: typeof v.amount === 'number' ? clamp(v.amount, -100, 100) : 0,
      midpoint: typeof v.midpoint === 'number' ? clamp(v.midpoint, 0, 100) : 50,
      roundness: typeof v.roundness === 'number' ? clamp(v.roundness, -100, 100) : 0,
      feather: typeof v.feather === 'number' ? clamp(v.feather, 0, 100) : 50,
      invert: typeof v.invert === 'boolean' ? v.invert : false,
    };
    
    if (Object.keys(v).length < 5) {
      wasMigrated = true;
    }
  }
  
  // Copy other stable sections if they exist
  if (p.basicCorrection) {
    result.basicCorrection = p.basicCorrection as any;
  }
  if (p.curves) {
    result.curves = p.curves as any;
  }
  
  return { params: result, wasMigrated, warnings };
}

/**
 * Simple clamp utility
 */
function clamp(value: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, value));
}

/**
 * Dev-only warning helper - prevents spam in production
 */
const warnedMessages = new Set<string>();

export function warnOnce(message: string): void {
  if (process.env.NODE_ENV === 'development' && !warnedMessages.has(message)) {
    console.warn(`[LumetriMigration] ${message}`);
    warnedMessages.add(message);
  }
}