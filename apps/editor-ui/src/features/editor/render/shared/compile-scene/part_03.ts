// Part 3 of the split module (mechanical; logic unchanged).
import type { EvaluationInput, EvaluableClip, EvaluableTransition, EvaluableKeyframeTrack } from "../evaluation-input";
import type { EffectParamValue } from "../scene-ir";
import { dbg } from "../../../utils/debug-logger";
import type {
  SceneIR,
  SceneNode,
  VideoNode,
  AudioNode,
  CaptionNode,
  TransitionNode,
  EffectNode,
  PropertyTrack,
  Keyframe,
  NodeRenderer,
  SemanticWord,
  LineBreak,
  EvaluatedTypography,
} from "../scene-ir";


/** Returns undefined when the value is not JSON-transportable. */
export function sanitizeParamValue(key: string, value: unknown, effectId: string): EffectParamValue | undefined {
  if (
    typeof value === "number" ||
    typeof value === "string" ||
    typeof value === "boolean" ||
    value === null
  ) {
    return value;
  }
  if (Array.isArray(value)) {
    const mapped: EffectParamValue[] = [];
    for (const item of value) {
      const sanitized = sanitizeParamValue(key, item, effectId);
      if (sanitized !== undefined) mapped.push(sanitized);
    }
    return mapped;
  }
  if (typeof value === "object") {
    const proto = Object.getPrototypeOf(value);
    if (proto === Object.prototype || proto === null) {
      return sanitizeEffectParamsShallow(value as Record<string, unknown>, effectId);
    }
  }
  dbg(
    "validator",
    `compile-scene: dropping non-serializable effect param`,
    { effectId, key, valueType: typeof value },
  );
  return undefined;
}

export function sanitizeEffectParamsShallow(
  source: Record<string, unknown>,
  effectId: string,
): Record<string, EffectParamValue> {
  const out: Record<string, EffectParamValue> = {};
  for (const [key, value] of Object.entries(source)) {
    const sanitized = sanitizeParamValue(key, value, effectId);
    if (sanitized !== undefined) out[key] = sanitized;
  }
  return out;
}

// ─── Compile PropertyTrack ────────────────────────────────────────────────

export function compilePropertyTrack(
  clip: EvaluableClip,
  property: string,
  input: EvaluationInput,
): PropertyTrack<number> {
  const defaultValue = getDefaultValue(clip, property);
  const keyframesData = input.getKeyframes(clip.id)?.[property];

  if (!keyframesData || keyframesData.keyframes.length === 0) {
    return { staticValue: defaultValue, keyframes: null };
  }

  return {
    staticValue: defaultValue,
    keyframes: keyframesData.keyframes.map((kf) => ({
      time: kf.time,
      value: typeof kf.value === "number" ? kf.value : Number(kf.value) || 0,
      interpolation: kf.interpolation as Keyframe<number>["interpolation"],
    })),
  };
}

export function getDefaultValue(clip: EvaluableClip, property: string): number {
  switch (property) {
    case "x":
      return clip.transform.x;
    case "y":
      return clip.transform.y;
    case "scaleX":
      return clip.transform.scaleX;
    case "scaleY":
      return clip.transform.scaleY;
    case "rotate":
      return clip.transform.rotate;
    case "opacity":
      return clip.transform.opacity;
    case "flipX":
      return clip.transform.flipX ? 1 : 0;
    case "flipY":
      return clip.transform.flipY ? 1 : 0;
    case "volume":
      return ((clip.details.volume as number) ?? 100) / 100;
    case "playbackRate":
      return (clip.details.playbackRate as number) ?? 1;
    default:
      return 0;
  }
}
