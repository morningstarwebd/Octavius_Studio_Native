/**
 * Property Registry — canonical property identity for the keyframe system.
 *
 * Design contract (see Issues/keyframe_system_implementation.md §Phase 2–4):
 *
 *  - Every animatable property has a stable, serializable, deterministic
 *    string id ("property path"). The keyframe engine NEVER hard-codes
 *    individual effects; effects declare animatable controls via
 *    `EffectControl.animatable` in data/video-effects.ts.
 *
 *  - Built-in clip properties keep their legacy ids ("opacity", "positionX",
 *    ...) so existing projects and tracks remain loadable unchanged.
 *
 *  - Effect parameters use `effect.{effectInstanceId}.{paramPath}` where
 *    {paramPath} may itself be dotted (e.g. Lumetri's
 *    "basicCorrection.whiteBalance.temperature"). This matches the export
 *    canonicalization prefix consumed by the native runtime
 *    (snapshot-canonicalize.ts / crates/evaluation effect_eval.rs).
 *
 *  - Boolean and enum properties are DISCRETE: they must never be numerically
 *    interpolated (hold semantics only).
 */

import type { EffectControl } from "../data/video-effects";

// ─── Value Types ──────────────────────────────────────────────────────────────

export type PropertyValueTypeName =
  | "number"
  | "color"
  | "boolean"
  | "enum"
  | "vector2"
  | "curve"
  | "path";

export type PropertyScope = "clip" | "effect" | "mask" | "transition";

export interface PropertyDefinition {
  /** Canonical property path (stable across save/load/export). */
  id: string;
  scope: PropertyScope;
  valueType: PropertyValueTypeName;
  label: string;
  defaultValue: number | string | boolean;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  /**
   * Discrete properties change only at keyframes (hold semantics).
   * booleans and enums are always discrete.
   */
  discrete: boolean;
}

// ─── Built-in Clip Properties ─────────────────────────────────────────────────
// These ids are frozen: existing projects store keyframe tracks under them.

export interface BuiltinPropertyDefinition extends PropertyDefinition {
  scope: "clip";
  valueType: "number";
}

function builtin(
  id: string,
  label: string,
  defaultValue: number,
  min: number,
  max: number,
  unit?: string,
  step?: number
): BuiltinPropertyDefinition {
  return { id, scope: "clip", valueType: "number", label, defaultValue, min, max, step, unit, discrete: false };
}

export const BUILTIN_PROPERTIES: readonly BuiltinPropertyDefinition[] = [
  builtin("opacity",   "Opacity",      100,     0,    100,  "%"),
  builtin("positionX", "Position X",   0,       -4000, 4000, "px"),
  builtin("positionY", "Position Y",   0,       -4000, 4000, "px"),
  builtin("scale",     "Scale",        100,     1,    500,  "%"),
  builtin("scaleX",    "Scale X",      100,     1,    500,  "%"),
  builtin("scaleY",    "Scale Y",      100,     1,    500,  "%"),
  builtin("rotation",  "Rotation",     0,       -360, 360,  "°"),
  builtin("anchorX",   "Anchor X",     50,      0,    100,  "%"),
  builtin("anchorY",   "Anchor Y",     50,      0,    100,  "%"),
  builtin("volume",    "Volume",       100,     0,    200,  "%"),
  builtin("blur",      "Blur",         0,       0,    100),
  builtin("brightness","Brightness",   100,     0,    200,  "%"),
  builtin("contrast",  "Contrast",     100,     0,    200,  "%"),
  builtin("saturation","Saturation",   100,     0,    200,  "%"),
  builtin("cropLeft",  "Crop Left",    0,       0,    100,  "%"),
  builtin("cropRight", "Crop Right",   0,       0,    100,  "%"),
  builtin("cropTop",   "Crop Top",     0,       0,    100,  "%"),
  builtin("cropBottom","Crop Bottom",  0,       0,    100,  "%"),
  builtin("timeRemap", "Speed",        100,     0,    1000, "%"),
];

const BUILTIN_BY_ID: ReadonlyMap<string, BuiltinPropertyDefinition> = new Map(
  BUILTIN_PROPERTIES.map((d) => [d.id, d])
);

// ─── Effect Property Paths ────────────────────────────────────────────────────

export const EFFECT_PROPERTY_PREFIX = "effect.";

/** Build the canonical property path for an applied-effect parameter. */
export function makeEffectPropertyId(effectId: string, paramKey: string): string {
  return `${EFFECT_PROPERTY_PREFIX}${effectId}.${paramKey}`;
}

export interface ParsedEffectPropertyId {
  effectId: string;
  /** Param path — may itself contain dots (nested params). */
  paramKey: string;
}

/**
 * Parse an effect property path. Returns null for non-effect paths.
 * Format: `effect.{effectId}.{paramPath...}` — split limited to 3 parts so
 * dotted nested param names survive intact.
 */
export function parseEffectPropertyId(id: string): ParsedEffectPropertyId | null {
  if (!id.startsWith(EFFECT_PROPERTY_PREFIX)) return null;
  const parts = id.slice(EFFECT_PROPERTY_PREFIX.length).split(".");
  if (parts.length < 2) return null;
  return { effectId: parts[0], paramKey: parts.slice(1).join(".") };
}

export function isEffectPropertyId(id: string): boolean {
  return parseEffectPropertyId(id) !== null;
}

/**
 * Derive a PropertyDefinition from an EffectControl schema entry.
 *
 * Mapping:
 *   range  → number (interpolatable)
 *   color  → color  (interpolated in sRGB by the evaluator)
 *   toggle → boolean (discrete / hold only)
 *   select → enum   (discrete / hold only)
 *   text   → enum   (discrete / hold only; authored strings are not
 *                   interpolatable, so they evaluate with hold semantics)
 */
export function effectControlToPropertyDef(effectId: string, control: EffectControl): PropertyDefinition {
  switch (control.type) {
    case "toggle":
      return {
        id: makeEffectPropertyId(effectId, control.key),
        scope: "effect",
        valueType: "boolean",
        label: control.label,
        defaultValue: control.default ?? false,
        discrete: true,
      };
    case "select":
      return {
        id: makeEffectPropertyId(effectId, control.key),
        scope: "effect",
        valueType: "enum",
        label: control.label,
        defaultValue: String(control.default ?? ""),
        discrete: true,
      };
    case "text":
      return {
        id: makeEffectPropertyId(effectId, control.key),
        scope: "effect",
        valueType: "enum",
        label: control.label,
        defaultValue: String(control.default ?? ""),
        discrete: true,
      };
    case "color":
      return {
        id: makeEffectPropertyId(effectId, control.key),
        scope: "effect",
        valueType: "color",
        label: control.label,
        defaultValue: String(control.default ?? "#000000"),
        discrete: false,
      };
    case "range":
    default:
      return {
        id: makeEffectPropertyId(effectId, control.key),
        scope: "effect",
        valueType: "number",
        label: control.label,
        defaultValue: typeof control.default === "number" ? control.default : Number(control.default) || 0,
        min: control.min,
        max: control.max,
        step: control.step,
        unit: control.unit,
        discrete: false,
      };
  }
}

/**
 * Look up the definition of one param on a concrete applied effect instance.
 * `controls` come from getEffectDef(effect.kind).controls. Unknown param keys
 * fall back to a generic numeric definition so hand-authored tracks still
 * evaluate.
 */
export function resolveEffectParamDef(
  effectId: string,
  controls: EffectControl[] | undefined,
  paramKey: string
): PropertyDefinition {
  if (controls) {
    const control = controls.find((c) => c.key === paramKey);
    if (control) return effectControlToPropertyDef(effectId, control);
  }
  return {
    id: makeEffectPropertyId(effectId, paramKey),
    scope: "effect",
    valueType: "number",
    label: paramKey,
    defaultValue: 0,
    discrete: false,
  };
}

/**
 * Resolve any property definition by path.
 * - Built-in clip properties resolve statically.
 * - Effect properties need the owning effect instance's controls; pass
 *   `effectControls` (getEffectDef(kind).controls) when available. Without it,
 *   a permissive numeric fallback is returned so evaluation never crashes.
 */
export function resolvePropertyDefinition(
  id: string,
  effectControls?: { effectId: string; controls: EffectControl[] }
): PropertyDefinition {
  const builtinDef = BUILTIN_BY_ID.get(id);
  if (builtinDef) return builtinDef;

  if (isEffectPropertyId(id)) {
    const parsed = parseEffectPropertyId(id)!;
    if (effectControls && effectControls.effectId === parsed.effectId) {
      const control = effectControls.controls.find((c) => c.key === parsed.paramKey);
      if (control) return effectControlToPropertyDef(parsed.effectId, control);
    }
    return {
      id,
      scope: "effect",
      valueType: "number",
      label: parsed.paramKey,
      defaultValue: 0,
      discrete: false,
    };
  }

  // Unknown legacy/hand-authored track: treat as permissive scalar.
  return {
    id,
    scope: "clip",
    valueType: "number",
    label: id,
    defaultValue: 0,
    discrete: false,
  };
}

/** Default value lookup used by stores and UI. */
export function getPropertyDefault(id: string): number | string | boolean {
  return resolvePropertyDefinition(id).defaultValue;
}
