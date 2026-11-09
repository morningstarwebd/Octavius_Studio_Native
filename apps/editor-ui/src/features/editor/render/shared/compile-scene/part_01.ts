// Part 1 of the split module (mechanical; logic unchanged).
import { compileAudioNode, compileCaptionNode, compileEffectNode, compileTransitionNode, compileVideoNode } from "./part_02";
import type { EvaluationInput, EvaluableClip, EvaluableTransition, EvaluableKeyframeTrack } from "../evaluation-input";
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
import { DefaultCompileCache, computeNodeHash } from "../compile-cache";


// ─── Schema Version ───────────────────────────────────────────────────────

export const SCHEMA_VERSION = 1;
export const ENGINE_VERSION = 1;

// ─── Stub Renderer ────────────────────────────────────────────────────────

export const STUB_RENDERER: NodeRenderer = {
  render() {
    // Rendering is handled by the backend, not the node renderer stub
  },
};

// ─── Compile Scene ────────────────────────────────────────────────────────

export const cache = new DefaultCompileCache();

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

export function getAllClips(input: EvaluationInput): readonly EvaluableClip[] {
  return input.getAllClips();
}

// ─── Compile Clip Node ────────────────────────────────────────────────────

export function compileClipNode(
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
