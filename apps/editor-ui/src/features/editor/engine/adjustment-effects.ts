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
 *
 * ── Instance identity (the one contract) ─────────────────────────────────
 *
 * `clip.appliedEffects` is an *ordered stack of instances*, identified by
 * `id` — never by `kind`. The generic Effects tab can apply the same kind
 * more than once (engine-core::APPLY_EFFECT dedupes on `id` and appends;
 * the native reducer in `octavius-core/src/reducer.rs` mirrors that exactly),
 * so a kind is not a key.
 *
 * An earlier version of this function resolved with
 * `findIndex((e) => e.kind === def.kind)` and removed with
 * `filter((e) => e.kind !== def.kind)`. With a generic same-kind instance
 * ahead of the adjustment instance in the stack, the quick-Adjustments
 * write landed on the *generic* instance's params, and returning to default
 * *deleted the generic instance* instead of the adjustment one. The generic
 * instance was then dropped from the canonical stack, so both preview and
 * native export lost it.
 *
 * The adjustment instance is now identified by the id this module mints
 * (`{kind}_{nanoid}`), which is what the rest of the pipeline already keys
 * on: `makeEffectPropertyId(effectId, paramKey)` namespaces keyframes as
 * `effect.{effectId}.{param}`, and `snapshot-canonicalize` re-emits
 * adjustment tracks under the matching `appliedEffects` instance's id.
 */

/**
 * The id prefix this module mints for adjustment instances.
 * Exported so the readers that resolve an adjustment instance from a clip
 * (`snapshot-canonicalize`, `use-keyframe-playback`) share one ownership
 * rule instead of each re-deriving it.
 */
export function adjustmentIdPrefix(kind: string): string {
  return `${kind}_`;
}

/**
 * Is this instance the adjustment instance this module owns for `kind`?
 *
 * Ownership means "the id was minted here for this kind". The Effects tab
 * and the AI tools mint plain `nanoid()` ids, so they can never satisfy the
 * `{kind}_` prefix and can never be captured by an adjustment write.
 */
export function isOwnedAdjustment(
  instance: { id?: string; kind?: string } | undefined | null,
  kind: string,
): boolean {
  return (
    !!instance &&
    typeof instance.id === "string" &&
    instance.id.startsWith(adjustmentIdPrefix(kind))
  );
}

/**
 * The adjustment instance this module owns for `kind`, if present.
 *
 * Preferred over a bare `find((e) => e.kind === kind)` at every read site:
 * a same-kind generic instance must not be mistaken for the adjustment.
 */
export function findOwnedAdjustment<T extends { id?: string; kind?: string }>(
  effects: readonly T[] | undefined,
  kind: string,
): T | undefined {
  return (effects ?? []).find((e) => isOwnedAdjustment(e, kind));
}

/**
 * Find the index of the adjustment instance this module owns for `kind`.
 *
 * Deliberately no kind-only fallback: an unowned same-kind instance must
 * never be treated as the adjustment. That fallback is exactly the bug this
 * module had — `findIndex((e) => e.kind === def.kind)` resolved to a generic
 * same-kind instance and the adjustment write overwrote its params.
 */
function findOwnedAdjustmentIndex(
  effects: AppliedEffect[],
  kind: string,
): number {
  return effects.findIndex((e) => isOwnedAdjustment(e, kind));
}

/**
 * Drop only the adjustment instance this module owns, preserving any
 * same-kind instance it does not own (and their order).
 */
function removeOwnedAdjustment(
  effects: AppliedEffect[],
  kind: string,
): AppliedEffect[] {
  const idx = findOwnedAdjustmentIndex(effects, kind);
  if (idx < 0) return effects;
  return effects.filter((_, i) => i !== idx);
}

export function syncAdjustmentEffects(
  details: Record<string, unknown>,
  effects: AppliedEffect[],
): AppliedEffect[] {
  let next = effects;
  for (const key of ADJUSTMENT_KEYS) {
    const def = ADJUSTMENT_DEFS[key];
    const value = readNumber(details[key], def.defaultValue);
    const existingIdx = findOwnedAdjustmentIndex(next, def.kind);

    if (value === def.defaultValue) {
      if (existingIdx >= 0) {
        next = removeOwnedAdjustment(next, def.kind);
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
