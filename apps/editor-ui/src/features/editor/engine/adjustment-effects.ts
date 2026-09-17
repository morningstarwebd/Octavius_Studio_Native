/**
 * engine/adjustment-effects.ts — Canonical mapping for the four quick
 * Adjustments (blur, brightness, contrast, saturation).
 *
 * `clip.appliedEffects` is the single canonical effect collection. During the
 * transition, `details.{blur,brightness,contrast,saturation}` remain as UI
 * state for the legacy preview path, but every adjustment operation must go
 * through this module. `details.appliedEffects` is never written here.
 */

import { nanoid, type AppliedEffect, type Clip } from "./engine-core";

export interface AdjustmentDef {
  kind: string;
  paramKey: string;
  defaultValue: number;
}

export const ADJUSTMENT_DEFS: Record<string, AdjustmentDef> = {
  blur: { kind: "blur", paramKey: "radius", defaultValue: 0 },
  brightness: { kind: "brightness", paramKey: "brightness", defaultValue: 100 },
  contrast: { kind: "contrast", paramKey: "contrast", defaultValue: 100 },
  saturation: { kind: "saturate", paramKey: "saturation", defaultValue: 100 },
};

export const ADJUSTMENT_KEYS = Object.keys(ADJUSTMENT_DEFS);

export function isAdjustmentKey(key: string): boolean {
  return key in ADJUSTMENT_DEFS;
}

function readNumber(value: unknown, fallback: number): number {
  return typeof value === "number" && Number.isFinite(value) ? value : fallback;
}

/**
 * Pure. Given clip details + current appliedEffects, return the canonical
 * appliedEffects with the four adjustment kinds added (non-default),
 * updated (params), or removed (default). Existing effects (ids, order,
 * enabled, non-adjustment kinds) are preserved.
 */
export function syncAdjustmentEffects(
  details: Record<string, unknown>,
  effects: AppliedEffect[],
): AppliedEffect[] {
  let next = effects;
  for (const key of ADJUSTMENT_KEYS) {
    const def = ADJUSTMENT_DEFS[key];
    const value = readNumber(details[key], def.defaultValue);
    const existingIdx = next.findIndex((e) => e.kind === def.kind);

    if (value === def.defaultValue) {
      if (existingIdx >= 0) {
        next = next.filter((e) => e.kind !== def.kind);
      }
    } else if (existingIdx >= 0) {
      const existing = next[existingIdx];
      if (existing.params[def.paramKey] === value) continue;
      const updated: AppliedEffect = {
        ...existing,
        params: { ...existing.params, [def.paramKey]: value },
      };
      next = next.map((e, i) => (i === existingIdx ? updated : e));
    } else {
      const created: AppliedEffect = {
        id: `${def.kind}_${nanoid()}`,
        kind: def.kind,
        params: { [def.paramKey]: value },
        enabled: true,
      };
      next = [...next, created];
    }
  }
  return next;
}

/**
 * Pure. Normalizes a clip so its canonical `appliedEffects` reflect any
 * non-default `details.*` adjustments. Returns the same clip reference when
 * nothing changes. Never writes `details.appliedEffects`.
 */
export function normalizeAdjustmentEffects(clip: Clip): Clip {
  const details = clip.details ?? {};
  let hasAdjustment = false;
  for (const key of ADJUSTMENT_KEYS) {
    if (typeof details[key] === "number") {
      hasAdjustment = true;
      break;
    }
  }
  if (!hasAdjustment) return clip;

  const current = clip.appliedEffects ?? [];
  const next = syncAdjustmentEffects(details, current);
  if (next === current) return clip;

  return { ...clip, appliedEffects: next };
}

/**
 * Dev-only invariant. Asserts that every clip's `details.*` adjustment value
 * matches its canonical effect param (e.g. details.blur === blur.radius).
 * Fires console.error on drift so a writer touching only one side is caught.
 */
export function verifyAdjustmentSync(clip: Clip): void {
  if (process.env.NODE_ENV !== "production" && typeof console.assert === "function") {
    const details = clip.details ?? {};
    const effects = clip.appliedEffects ?? [];
    for (const key of ADJUSTMENT_KEYS) {
      const def = ADJUSTMENT_DEFS[key];
      const detailsVal = readNumber(details[key], def.defaultValue);
      const eff = effects.find((e) => e.kind === def.kind);
      const effVal = eff ? readNumber(eff.params[def.paramKey], def.defaultValue) : def.defaultValue;
      if (detailsVal !== effVal) {
        console.assert(
          false,
          `[ADJ-SYNC] clip=${clip.id} ${key}: details=${detailsVal} effects(${def.kind})=${effVal} — DRIFT`,
        );
        console.error(
          `[ADJ-SYNC] clip=${clip.id} ${key}: details=${detailsVal} effects(${def.kind})=${effVal} — DRIFT`,
        );
      }
    }
  }
}
