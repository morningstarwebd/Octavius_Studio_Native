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

// ─── Canonical Dotted-Path Resolver ───────────────────────────────────────────
//
// An effect parameter path may be DOTTED (`basicCorrection.whiteBalance.temperature`)
// because the effect's params bag is a NESTED object (Lumetri). The canonical
// property id keeps that path intact (`effect.{effectId}.{dotted.path}`), so
// every layer that reads or writes a nested effect parameter must resolve it
// the same way. These three helpers are THE resolver — the panel, the browser
// preview merge and the native evaluator all agree on the path semantics:
//
//   - a path segment addresses one level of the params bag,
//   - a missing segment resolves to `undefined` (never a throw),
//   - writing a nested path CREATES the intermediate objects and preserves
//     every sibling branch.
//
// A path is NEVER flattened to a leaf name: `temperature` alone cannot
// distinguish `basicCorrection.whiteBalance.temperature` from another
// module's `temperature`.

/** Separator between the segments of a (possibly nested) param path. */
export const EFFECT_PARAM_PATH_SEPARATOR = ".";

/** True when the path addresses a NESTED parameter (more than one segment). */
export function isNestedEffectParamPath(paramPath: string): boolean {
  return paramPath.includes(EFFECT_PARAM_PATH_SEPARATOR);
}

/**
 * Read a (possibly dotted) parameter path out of an effect's params bag.
 * Returns `undefined` when the path does not exist.
 */
export function getEffectParamValue(
  params: Record<string, unknown> | undefined | null,
  paramPath: string
): unknown {
  if (!params) return undefined;
  if (!isNestedEffectParamPath(paramPath)) return params[paramPath];
  let current: unknown = params;
  for (const segment of paramPath.split(EFFECT_PARAM_PATH_SEPARATOR)) {
    if (current === null || typeof current !== "object") return undefined;
    current = (current as Record<string, unknown>)[segment];
  }
  return current;
}

/**
 * Write a (possibly dotted) parameter path into an effect's params bag and
 * return a NEW bag. The input bag is never mutated.
 */
export function setEffectParamValue(
  params: Record<string, unknown> | undefined | null,
  paramPath: string,
  value: unknown
): Record<string, unknown> {
  const base = params ?? {};
  if (!isNestedEffectParamPath(paramPath)) {
    return { ...base, [paramPath]: value };
  }
  const segments = paramPath.split(EFFECT_PARAM_PATH_SEPARATOR);
  const root: Record<string, unknown> = { ...base };
  let current = root;
  for (let i = 0; i < segments.length - 1; i++) {
    const segment = segments[i];
    const existing = current[segment];
    current[segment] =
      existing && typeof existing === "object" && !Array.isArray(existing)
        ? { ...(existing as Record<string, unknown>) }
        : {};
    current = current[segment] as Record<string, unknown>;
  }
  current[segments[segments.length - 1]] = value;
  return root;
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
 * Look up the definition of a mask parameter track (`mask.<maskId>.<channel>`).
 */
export function resolveMaskParamDef(maskId: string, channel: string): PropertyDefinition {
  const id = `mask.${maskId}.${channel}`;
  switch (channel) {
    case "feather":
    case "feather_norm":
      return { id, scope: "clip", valueType: "number", label: "Feather", min: 0, max: 300, step: 1, defaultValue: 0, unit: "px", discrete: false };
    case "expansion":
    case "expansion_norm":
      return { id, scope: "clip", valueType: "number", label: "Expansion", min: -300, max: 300, step: 1, defaultValue: 0, unit: "px", discrete: false };
    case "opacity":
      return { id, scope: "clip", valueType: "number", label: "Opacity", min: 0, max: 100, step: 1, defaultValue: 100, unit: "%", discrete: false };
    case "rotation":
      return { id, scope: "clip", valueType: "number", label: "Rotation", min: -360, max: 360, step: 1, defaultValue: 0, unit: "°", discrete: false };
    case "positionX":
    case "x":
      return { id, scope: "clip", valueType: "number", label: "Position X", min: -2000, max: 2000, step: 1, defaultValue: 0, unit: "px", discrete: false };
    case "positionY":
    case "y":
      return { id, scope: "clip", valueType: "number", label: "Position Y", min: -2000, max: 2000, step: 1, defaultValue: 0, unit: "px", discrete: false };
    case "scaleX":
    case "width":
      return { id, scope: "clip", valueType: "number", label: "Width / Scale X", min: 0, max: 2000, step: 1, defaultValue: 100, unit: "px", discrete: false };
    case "scaleY":
    case "height":
      return { id, scope: "clip", valueType: "number", label: "Height / Scale Y", min: 0, max: 2000, step: 1, defaultValue: 100, unit: "px", discrete: false };
    case "cornerRadius":
    case "corner_radius":
      return { id, scope: "clip", valueType: "number", label: "Corner Radius", min: 0, max: 100, step: 1, defaultValue: 0, unit: "px", discrete: false };
    case "tx":
      return { id, scope: "clip", valueType: "number", label: "Track Offset X", min: -2, max: 2, step: 0.01, defaultValue: 0, discrete: false };
    case "ty":
      return { id, scope: "clip", valueType: "number", label: "Track Offset Y", min: -2, max: 2, step: 0.01, defaultValue: 0, discrete: false };
    case "a":
      return { id, scope: "clip", valueType: "number", label: "Track Scale X", min: 0, max: 5, step: 0.01, defaultValue: 1, discrete: false };
    case "d":
      return { id, scope: "clip", valueType: "number", label: "Track Scale Y", min: 0, max: 5, step: 0.01, defaultValue: 1, discrete: false };
    case "b":
      return { id, scope: "clip", valueType: "number", label: "Track Skew X", min: -2, max: 2, step: 0.01, defaultValue: 0, discrete: false };
    case "c":
      return { id, scope: "clip", valueType: "number", label: "Track Skew Y", min: -2, max: 2, step: 0.01, defaultValue: 0, discrete: false };
    default:
      return { id, scope: "clip", valueType: "number", label: channel, min: 0, max: 100, step: 1, defaultValue: 0, discrete: false };
  }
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

  if (id.startsWith("mask.")) {
    const parts = id.split(".");
    if (parts.length >= 3) {
      return resolveMaskParamDef(parts[1], parts.slice(2).join("."));
    }
  }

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
