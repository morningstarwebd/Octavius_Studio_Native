/**
 * render/shared/compile-scene.ts — Scene compilation
 *
 * Converts EvaluationInput (live Project or frozen ExportSnapshot) into
 * immutable SceneIR. Per-node caching ensures only changed nodes are recompiled.
 */

import type { EvaluationInput, EvaluableClip, EvaluableTransition, EvaluableKeyframeTrack } from "./evaluation-input";
import type { AppliedEffect } from "../../engine/engine-core";
import type { EffectParamValue } from "./scene-ir";
import { dbg } from "../../utils/debug-logger";
import { resolveClipBox } from "./clip-box";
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
} from "./scene-ir";
import { DefaultCompileCache, computeNodeHash } from "./compile-cache";

// ─── Schema Version ───────────────────────────────────────────────────────

const SCHEMA_VERSION = 1;
const ENGINE_VERSION = 1;

// ─── Stub Renderer ────────────────────────────────────────────────────────

const STUB_RENDERER: NodeRenderer = {
  render() {
    // Rendering is handled by the backend, not the node renderer stub
  },
};

// ─── Compile Scene ────────────────────────────────────────────────────────

const cache = new DefaultCompileCache();

/**
 * Compile EvaluationInput into SceneIR.
 * Per-node caching: only changed nodes are recompiled.
 */
export function compileScene(input: EvaluationInput): SceneIR {
  const nodes: SceneNode[] = [];

  // Compile video and image clips
  const allClips = getAllClips(input);
  for (const clip of allClips) {
    const node = compileClipNode(clip, input);
    if (node) nodes.push(node);
  }

  // Compile audio clips — EXPORT CONTRACT: only timeline audio clips
  // produce audio. Video clips never contribute audio during export;
  // their audio exists only as an extracted timeline audio clip.
  for (const clip of allClips) {
    if (clip.type === "audio") {
      const audioNode = compileAudioNode(clip, input);
      if (audioNode) nodes.push(audioNode);
    }
  }

  // Compile transitions
  const transitions = input.getTransitions();
  for (const transition of transitions) {
    const transitionNode = compileTransitionNode(transition, allClips);
    if (transitionNode) nodes.push(transitionNode);
  }

  // Compile effects
  for (const clip of allClips) {
    if (clip.appliedEffects) {
      for (let i = 0; i < clip.appliedEffects.length; i++) {
        const effect = clip.appliedEffects[i];
        if (effect.enabled) {
          const effectNode = compileEffectNode(clip, effect, i);
          if (effectNode) nodes.push(effectNode);
        }
      }
    }
  }

  const nodeIndex = new Map<string, SceneNode>();
  const effectIndex = new Map<string, EffectNode[]>();

  for (const node of nodes) {
    nodeIndex.set(node.id, node);
    if (node.kind === "effect") {
      const existing = effectIndex.get(node.parentClipId) ?? [];
      existing.push(node);
      effectIndex.set(node.parentClipId, existing);
    }
  }

  return {
    version: 1,
    schemaVersion: SCHEMA_VERSION,
    engineVersion: ENGINE_VERSION,
    width: input.width,
    height: input.height,
    fps: input.fps,
    durationMs: input.getDuration(),
    background: input.background,
    nodes,
    nodeIndex,
    effectIndex,
  };
}

/**
 * Clear the compile cache.
 */
export function clearCompileCache(): void {
  cache.clear();
}

// ─── Helper: Get All Clips ────────────────────────────────────────────────

function getAllClips(input: EvaluationInput): readonly EvaluableClip[] {
  return input.getAllClips();
}

// ─── Compile Clip Node ────────────────────────────────────────────────────

function compileClipNode(
  clip: EvaluableClip,
  input: EvaluationInput,
): VideoNode | CaptionNode | null {
  const hashData = {
    id: clip.id,
    type: clip.type,
    display: clip.display,
    trim: clip.trim,
    transform: clip.transform,
    details: clip.details,
    appliedEffects: clip.appliedEffects,
  };
  const hash = computeNodeHash(hashData);

  const cached = cache.getNode(hash);
  if (cached && (cached.kind === "video" || cached.kind === "caption")) {
    return cached as VideoNode | CaptionNode;
  }

  let node: VideoNode | CaptionNode | null = null;

  if (clip.type === "video" || clip.type === "image") {
    node = compileVideoNode(clip, hash, input);
  } else if (clip.type === "text" || clip.type === "caption") {
    node = compileCaptionNode(clip, hash, input);
  }

  if (node) {
    cache.setNode(hash, node);
  }

  return node;
}

// ─── Compile Crop ───────────────────────────────────────────────────────────
// Parity with Rust scene.rs `canonical_details`: new-style percent keys
// (cropTop/Right/Bottom/Left, 0–100 per the AI tool contract) become 0–1
// fractions; otherwise a legacy crop{x,y,width,height} object converts against
// source dims. Absent/all-zero/non-finite → null (no-crop fast path).

function numOrUndefined(v: unknown): number | undefined {
  return typeof v === "number" && Number.isFinite(v) ? v : undefined;
}

function compileCrop(
  details: Record<string, unknown>,
  srcW: number,
  srcH: number,
): { top: number; right: number; bottom: number; left: number } | null {
  const clamp01 = (v: number) => Math.min(1, Math.max(0, v));
  const hasNew = ["cropTop", "cropRight", "cropBottom", "cropLeft"].some(
    (k) => numOrUndefined(details[k]) !== undefined,
  );
  if (hasNew) {
    const top = (numOrUndefined(details.cropTop) ?? 0) / 100;
    const right = (numOrUndefined(details.cropRight) ?? 0) / 100;
    const bottom = (numOrUndefined(details.cropBottom) ?? 0) / 100;
    const left = (numOrUndefined(details.cropLeft) ?? 0) / 100;
    if (top === 0 && right === 0 && bottom === 0 && left === 0) return null;
    return {
      top: clamp01(top),
      right: clamp01(right),
      bottom: clamp01(bottom),
      left: clamp01(left),
    };
  }
  const crop = details.crop;
  if (!crop || typeof crop !== "object") return null;
  const bag = crop as Record<string, unknown>;
  const w = numOrUndefined(details.width) && (details.width as number) > 0
    ? (details.width as number)
    : srcW;
  const h = numOrUndefined(details.height) && (details.height as number) > 0
    ? (details.height as number)
    : srcH;
  const x = numOrUndefined(bag.x) ?? 0;
  const y = numOrUndefined(bag.y) ?? 0;
  const cw = numOrUndefined(bag.width) ?? w;
  const ch = numOrUndefined(bag.height) ?? h;
  const top = y / h;
  const right = (w - (x + cw)) / w;
  const bottom = (h - (y + ch)) / h;
  const left = x / w;
  if (top === 0 && right === 0 && bottom === 0 && left === 0) return null;
  return {
    top: clamp01(top),
    right: clamp01(right),
    bottom: clamp01(bottom),
    left: clamp01(left),
  };
}

// ─── Compile Video Node ───────────────────────────────────────────────────

function compileVideoNode(
  clip: EvaluableClip,
  hash: string,
  input: EvaluationInput,
): VideoNode {
  const trackOrder = input.getTrackOrder();
  const trackIndex = trackOrder.get(clip.trackId) ?? 0;
  const box = resolveClipBox(clip, input.width, input.height);

  return {
    kind: "video",
    id: clip.id,
    revision: 1,
    hash,
    dependencies: [],
    zIndex: trackIndex * 1000,
    trackOrder: trackIndex,
    src: (clip.details.src as string) ?? "",
    displayFrom: clip.display.from,
    displayTo: clip.display.to,
    trimFrom: clip.trim.from,
    trimTo: clip.trim.to,
    staticTransform: {
      anchorX: clip.transform.anchorX ?? 0.5,
      anchorY: clip.transform.anchorY ?? 0.5,
      width: box.width,
      height: box.height,
    },
    crop: compileCrop(
      clip.details as Record<string, unknown>,
      box.width,
      box.height,
    ),
    effectIds: (clip.appliedEffects ?? []).filter((e) => e.enabled).map((e) => e.id),
    tracks: {
      x: compilePropertyTrack(clip, "x", input),
      y: compilePropertyTrack(clip, "y", input),
      scaleX: compilePropertyTrack(clip, "scaleX", input),
      scaleY: compilePropertyTrack(clip, "scaleY", input),
      rotate: compilePropertyTrack(clip, "rotate", input),
      opacity: compilePropertyTrack(clip, "opacity", input),
      // Parity with Rust Transform{flip_x/flip_y}: booleans ride the numeric
      // track type as 0/1 (getDefaultValue), so keyframed flips keep working.
      flipX: compilePropertyTrack(clip, "flipX", input),
      flipY: compilePropertyTrack(clip, "flipY", input),
    },
    renderer: STUB_RENDERER,
  };
}

// ─── Compile Caption Node ─────────────────────────────────────────────────

function compileCaptionNode(
  clip: EvaluableClip,
  hash: string,
  input: EvaluationInput,
): CaptionNode {
  const trackOrder = input.getTrackOrder();
  const trackIndex = trackOrder.get(clip.trackId) ?? 0;
  const box = resolveClipBox(clip, input.width, input.height);

  const words = (clip.details.words as SemanticWord[]) ?? [];
  const lineBreaks = (clip.details.lineBreaks as number[]) ?? [];
  const wordBehavior = (clip.details.wordBehavior as string) ?? "plain";
  const perWordStaggerMs = (clip.details.perWordStaggerMs as number) ?? 0;
  const animationDuration = ((clip.details.animationDuration as number) ?? 200) / 1000;

  const typography: EvaluatedTypography = {
    fontFamily: (clip.details.fontFamily as string) || "Inter",
    fontWeight: (clip.details.fontWeight as string | number) || "normal",
    fontStyle: (clip.details.fontStyle as string) || "normal",
    fontSize: (clip.details.fontSize as number | string) || "16px",
    lineHeight: (clip.details.lineHeight as string | number) || "normal",
    letterSpacing: (clip.details.letterSpacing as string | number) || "normal",
    wordSpacing: (clip.details.wordSpacing as string | number) || "normal",
    textAlign: (clip.details.textAlign as string) || "center",
    color: (clip.details.color as string) || "#ffffff",
    textShadow: "none",
    WebkitTextStroke: "none",
    paintOrder: "stroke fill",
    textTransform: (clip.details.textTransform as string) || "none",
    wordWrap: (clip.details.wordWrap as string) || "break-word",
    wordBreak: (clip.details.wordBreak as string) || "normal",
    direction: (clip.details.direction as string) || "ltr",
    writingMode: (clip.details.writingMode as string) || "horizontal-tb",
    maxWidth: (clip.details.maxWidth as number | string) || 600,
    textDecoration: (clip.details.textDecoration as string) || "none",
  };

  // Layout follows the panel's wordBehavior (layout-section.tsx), validated
  // against the node union — unknown values degrade to straight, never leak.
  const wb = clip.details.wordBehavior as Record<string, unknown> | undefined;
  const layoutMode =
    wb?.layoutMode === "break" ||
    wb?.layoutMode === "doubleLine" ||
    wb?.layoutMode === "stackedLines"
      ? wb.layoutMode
      : "straight";

  return {
    kind: "caption",
    id: clip.id,
    revision: 1,
    hash,
    dependencies: [],
    displayFrom: clip.display.from,
    displayTo: clip.display.to,
    zIndex: trackIndex * 1000,
    trackOrder: trackIndex,
    layoutMode,
    words,
    lineBreaks: lineBreaks.map((idx, i) => ({ afterWordIndex: idx, lineIndex: i })),
    wordBehavior,
    perWordStaggerMs,
    animationDuration,
    typography,
    staticTransform: {
      anchorX: clip.transform.anchorX ?? 0.5,
      anchorY: clip.transform.anchorY ?? 0.5,
      width: box.width,
      height: box.height,
    },
    tracks: {
      x: compilePropertyTrack(clip, "x", input),
      y: compilePropertyTrack(clip, "y", input),
      // Parity with Rust caption block transforms: full transform survives.
      scaleX: compilePropertyTrack(clip, "scaleX", input),
      scaleY: compilePropertyTrack(clip, "scaleY", input),
      rotate: compilePropertyTrack(clip, "rotate", input),
      flipX: compilePropertyTrack(clip, "flipX", input),
      flipY: compilePropertyTrack(clip, "flipY", input),
      opacity: compilePropertyTrack(clip, "opacity", input),
    },
    renderer: STUB_RENDERER,
  };
}

// ─── Compile Audio Node ───────────────────────────────────────────────────

function compileAudioNode(
  clip: EvaluableClip,
  input: EvaluationInput,
): AudioNode | null {
  // EXPORT CONTRACT: audio nodes are created only for timeline audio clips.
  if (clip.type !== "audio") return null;

  const src = (clip.details.src as string) ?? "";
  if (!src) return null;

  const hashData = {
    id: clip.id,
    type: clip.type,
    src,
    trim: clip.trim,
    display: clip.display,
    volume: clip.details.volume,
    playbackRate: clip.details.playbackRate,
  };
  const hash = computeNodeHash(hashData);

  const cached = cache.getNode(hash);
  if (cached && cached.kind === "audio") {
    return cached as AudioNode;
  }

  const node: AudioNode = {
    kind: "audio",
    id: `${clip.id}_audio`,
    revision: 1,
    hash,
    dependencies: [clip.id],
    src,
    trimFromMs: clip.trim.from,
    trimToMs: clip.trim.to,
    startMs: clip.display.from,
    fadeInMs: 0,
    fadeOutMs: 0,
    tracks: {
      volume: compilePropertyTrack(clip, "volume", input),
      playbackRate: compilePropertyTrack(clip, "playbackRate", input),
    },
  };

  cache.setNode(hash, node);
  return node;
}

// ─── Compile Transition Node ──────────────────────────────────────────────

function compileTransitionNode(
  transition: EvaluableTransition,
  allClips: readonly EvaluableClip[],
): TransitionNode {
  const hashData = {
    id: transition.id,
    kind: transition.kind,
    outgoingClipId: transition.outgoingClipId,
    incomingClipId: transition.incomingClipId,
    durationMs: transition.durationMs,
    easing: transition.easing,
    params: transition.params,
  };
  const hash = computeNodeHash(hashData);

  const cached = cache.getNode(hash);
  if (cached && cached.kind === "transition") {
    return cached as TransitionNode;
  }

  // Compute correct absolute timeRange from outgoing clip's display range
  const outgoingClip = allClips.find((c) => c.id === transition.outgoingClipId);
  const outgoingEnd = outgoingClip?.display.to ?? 0;

  const node: TransitionNode = {
    kind: "transition",
    id: transition.id,
    revision: 1,
    hash,
    outgoingClipId: transition.outgoingClipId,
    incomingClipId: transition.incomingClipId,
    durationMs: transition.durationMs,
    timeRange: {
      start: outgoingEnd - transition.durationMs,
      end: outgoingEnd,
    },
    easing: transition.easing,
    params: transition.params,
  };

  cache.setNode(hash, node);
  return node;
}

// ─── Compile Effect Node ──────────────────────────────────────────────────

function compileEffectNode(
  clip: EvaluableClip,
  effect: AppliedEffect,
  order: number,
): EffectNode {
  const hashData = {
    clipId: clip.id,
    effectId: effect.id,
    kind: effect.kind,
    params: effect.params,
    order,
  };
  const hash = computeNodeHash(hashData);

  const cached = cache.getNode(hash);
  if (cached && cached.kind === "effect") {
    return cached as EffectNode;
  }

  const node: EffectNode = {
    kind: "effect",
    id: effect.id,
    revision: 1,
    hash,
    parentClipId: clip.id,
    effectKind: effect.kind,
    order,
    params: sanitizeEffectParams(effect.params, effect.id),
    execution: "css",
  };

  cache.setNode(hash, node);
  return node;
}

// ─── Effect param boundary ────────────────────────────────────────────────

/**
 * Engine AppliedEffect.params is `Record<string, unknown>`; the SceneIR
 * transports JSON-safe values only. Primitives and plain (JSON) structures
 * pass through losslessly — structured params like a mask effect's
 * `effectMasks` must survive — while functions/symbols are dropped with a
 * warning. Nothing scalar-shaped is ever discarded.
 */
function sanitizeEffectParams(
  params: Record<string, unknown>,
  effectId: string,
): Record<string, EffectParamValue> {
  const out: Record<string, EffectParamValue> = {};
  for (const [key, value] of Object.entries(params)) {
    const sanitized = sanitizeParamValue(key, value, effectId);
    if (sanitized !== undefined) out[key] = sanitized;
  }
  return out;
}

/** Returns undefined when the value is not JSON-transportable. */
function sanitizeParamValue(key: string, value: unknown, effectId: string): EffectParamValue | undefined {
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

function sanitizeEffectParamsShallow(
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

function compilePropertyTrack(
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

function getDefaultValue(clip: EvaluableClip, property: string): number {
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
