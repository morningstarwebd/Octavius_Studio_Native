/**
 * render-graph.ts
 * ─────────────────────────────────────────────────────────────
 * Compiles engine state into a render graph (IR).
 * Takes clips, tracks, effects, transitions from the engine
 * and produces an optimized render pass tree.
 */

import { nanoid } from "../engine/engine-core";
import { computeTransitionOverlap } from "../engine/transition-overlap";
import type {
  CompositeGraph,
  RenderNode,
  RenderPass,
  EffectPass,
  TransitionPass,
  EffectPassParams,
  RenderSize,
  RenderTransform,
  RenderOpacity,
  BlendMode,
  CropRect,
  MaskData,
} from "./render-types";
import type { Clip, Track, Transition } from "../engine/engine-core";
import { encodeTransitionParams } from "../transitions/params";
import { getTransitionDef } from "../data/video-transitions";

export interface EngineStateSnapshot {
  clips: Record<string, Clip>;
  tracks: Record<string, Track>;
  transitions: Record<string, Transition>;
  currentTime: number;
  duration: number;
  size: RenderSize;
  assets?: Record<string, { url?: string; duration?: number; width?: number; height?: number }>;
}

export interface RenderGraphOptions {
  previewMode: boolean;
  maxEffectsPerPass: number;
  enableCaching: boolean;
}

const DEFAULT_OPTIONS: RenderGraphOptions = {
  previewMode: true,
  maxEffectsPerPass: 8,
  enableCaching: true,
};

export function compileRenderGraph(
  state: EngineStateSnapshot,
  options: Partial<RenderGraphOptions> = {}
): CompositeGraph {
  const opts = { ...DEFAULT_OPTIONS, ...options };
  const graphId = nanoid();

  const orderedTracks = Object.values(state.tracks)
    .filter((t) => !t.hidden)
    .sort((a, b) => a.order - b.order);

  const nodes: Map<string, RenderNode> = new Map();
  const passes: RenderPass[] = [];
  const inputs: string[] = [];
  const outputs: string[] = [];

  for (const track of orderedTracks) {
    const trackClips = Object.values(state.clips).filter(
      (c) => c.trackId === track.id
    );

    const sortedClips = trackClips.sort(
      (a, b) => a.display.from - b.display.from
    );

    for (let i = 0; i < sortedClips.length; i++) {
      const clip = sortedClips[i];
      const node = compileClipNode(clip, track, state, i, sortedClips.length);

      nodes.set(node.id, node);

      if (i === 0) {
        inputs.push(node.id);
      }

      if (i === sortedClips.length - 1) {
        outputs.push(node.id);
      }
    }
  }

  // Get sorted clips for transition pass compilation
  const allNodes = Array.from(nodes.values());
  const sortedClipsForTransition = allNodes
    .filter(n => n.trim && n.trim.start !== undefined)
    .sort((a, b) => (a.trim?.start ?? 0) - (b.trim?.start ?? 0));

  const effectPasses = compileEffectPasses(nodes, opts, state);
  passes.push(...effectPasses);

  const transitionPasses = compileTransitionPasses(nodes, sortedClipsFromNodes(Array.from(nodes.values())), state);
  passes.push(...transitionPasses);

  const mainPass: RenderPass = {
    id: nanoid(),
    nodes: Array.from(nodes.values()),
    inputs,
    outputs,
    dependencies: [],
    backend: opts.previewMode ? "css" : "webgl",
    size: state.size,
  };
  passes.push(mainPass);

  return {
    id: graphId,
    name: "Main Composition",
    passes,
    nodes,
    duration: state.duration,
    size: state.size,
    currentTime: state.currentTime,
    previewBackend: opts.previewMode ? "css" : "webgl",
    exportBackend: "webgl",
  };
}

function sortedClipsFromNodes(nodes: RenderNode[]): RenderNode[] {
  return nodes.sort((a, b) => (a.trim?.start ?? 0) - (b.trim?.start ?? 0));
}

function compileClipNode(
  clip: Clip,
  track: Track,
  state: EngineStateSnapshot,
  clipIndex: number,
  totalClips: number
): RenderNode {
  const effects = compileEffects(clip, clipIndex);
  const transition = compileTransition(clip, clipIndex, totalClips, state);

  const transform = extractTransform(clip);
  const opacity = extractOpacity(clip);

  return {
    id: clip.id,
    type: "media",
    media: extractMediaSource(clip, state),
    effects,
    transition,
    transform,
    opacity,
    crop: (clip.details?.crop as CropRect) ?? { top: 0, right: 0, bottom: 0, left: 0 },
    mask: (clip.details?.mask as MaskData) ?? { type: "none", inverted: false, feather: 0, expansion: 0 },
    trim: {
      start: clip.display.from,
      end: clip.display.to,
      offset: clip.trim.from,
    },
    trackId: track.id,
  };
}

function compileEffects(clip: Clip, clipIndex: number): EffectPass[] {
  const appliedEffects = (clip.appliedEffects ?? clip.details?.appliedEffects ?? []) as Array<{ kind: string; params: Record<string, unknown> }>;

  return appliedEffects.map((applied, idx) => {
    // CRITICAL: Lumetri is GPU-first, not CSS. Detect and set correct backend.
    const isLumetri = applied.kind === "lumetri-color";
    
    return {
      id: `${clip.id}-effect-${idx}`,
      effectKind: applied.kind,
      name: applied.kind,
      enabled: !(applied.params?.__muted),
      params: applied.params as EffectPassParams,
      execution: {
        // Lumetri goes to GPU pipeline, all other effects use CSS with WebGL fallback
        preferred: isLumetri ? "webgl" : "css",
        fallback: isLumetri ? ["canvas2d"] : ["webgl", "canvas2d"],
        supportsKeyframes: true,
        complexity: isLumetri ? "high" : "medium",
        estimatedMemory: isLumetri ? 64 * 1024 * 1024 : 0,
      },
    };
  });
}

function compileTransition(
  clip: Clip,
  clipIndex: number,
  totalClips: number,
  state: EngineStateSnapshot
): TransitionPass | undefined {
  if (clipIndex === totalClips - 1) return undefined;

  // Read from state.transitions (first-class objects)
  const transition = Object.values(state.transitions).find(
    (t) => t.outgoingClipId === clip.id
  );
  if (!transition) return undefined;

  // Use canonical overlap computation (handles all alignments, not just "end")
  const incomingClip = transition.incomingClipId
    ? state.clips[transition.incomingClipId]
    : undefined;

  const overlap = computeTransitionOverlap(
    ((String(transition.params?.alignment ?? "end")) || "end") as "start" | "center" | "end",
    transition.durationMs,
    clip.display.to,
    {
      display: clip.display,
      trim: clip.trim,
      details: clip.details ?? {},
    },
    incomingClip
      ? {
          display: incomingClip.display,
          trim: incomingClip.trim,
          details: incomingClip.details ?? {},
        }
      : {
          display: { from: 0 },
          trim: { from: 0, to: 0 },
          details: {},
        },
  );

  // Compute progress using renderWindow — renderer guard
  let progress = 0;
  if (overlap.renderWindow.status === "renderable") {
    const rw = overlap.renderWindow;
    if (state.currentTime >= rw.start && state.currentTime <= rw.end) {
      progress = (state.currentTime - rw.start) / rw.duration;
    } else if (state.currentTime > rw.end) {
      progress = 1;
    }
  }
  // If unrenderable or shortened, progress stays 0 — renderer decides fallback

  // Apply easing
  const raw = Math.max(0, Math.min(1, progress));
  let eased = raw;
  switch (transition.easing) {
    case "ease-in": eased = raw * raw; break;
    case "ease-out": eased = 1 - (1 - raw) * (1 - raw); break;
    case "ease-in-out": eased = 3 * raw * raw - 2 * raw * raw * raw; break;
    case "ease-in-out-cubic": eased = raw < 0.5 ? 4 * raw * raw * raw : 1 - Math.pow(-2 * raw + 2, 3) / 2; break;
  }

  return {
    id: transition.id,
    transitionKind: transition.kind,
    name: transition.kind,
    duration: transition.durationMs,
    easing: transition.easing,
    direction: transition.reverse ? "reverse" : "forward",
    progress: eased,
    // The graph node carries shader uniforms; encode the typed project bag
    // here (single crossing point, see transitions/params.ts).
    params: Object.keys(transition.params).length > 0
      ? encodeTransitionParams(getTransitionDef(transition.kind), transition.params)
      : undefined,
  };
}

function extractTransform(clip: Clip): RenderTransform {
  const transform = clip.transform;
  return {
    positionX: transform?.x ?? 0,
    positionY: transform?.y ?? 0,
    scaleX: transform?.scaleX ?? 100,
    scaleY: transform?.scaleY ?? 100,
    rotation: transform?.rotate ?? 0,
    anchorX: (transform?.anchorX ?? 0.5) * 100,
    anchorY: (transform?.anchorY ?? 0.5) * 100,
  };
}

function extractOpacity(clip: Clip): RenderOpacity {
  return {
    opacity: clip.transform?.opacity ?? 100,
    blendMode: ((clip.details?.blendMode as string) ?? "normal") as BlendMode,
  };
}

function extractMediaSource(clip: Clip, state: EngineStateSnapshot): RenderNode["media"] {
  // Handle color matte clips — use color from clip details/metadata
  if (clip.type === "colormatte") {
    const color = (clip.details?.color as string) 
      || (clip.metadata?.color as string) 
      || "#000000";
    return { type: "color-matte", color, duration: clip.display.to - clip.display.from };
  }

  // Handle adjustment layers — transparent, no media
  if (clip.type === "adjustment") {
    return { type: "adjustment-layer", duration: clip.display.to - clip.display.from };
  }

  const assetId = clip.assetId;
  const asset = assetId ? (state.assets?.[assetId] as { url?: string; duration?: number; width?: number; height?: number } | undefined) : undefined;
  
  if (!asset) {
    return { type: "color-matte", color: "#000000", duration: clip.display.to - clip.display.from };
  }

  return {
    type: clip.type as NonNullable<RenderNode["media"]>["type"],
    src: asset.url,
    duration: asset.duration ?? (clip.display.to - clip.display.from),
    intrinsicWidth: asset.width,
    intrinsicHeight: asset.height,
  };
}

function compileEffectPasses(
  nodes: Map<string, RenderNode>,
  opts: RenderGraphOptions,
  state: EngineStateSnapshot
): RenderPass[] {
  const effectNodes = Array.from(nodes.values()).filter(
    (n) => n.effects.length > 0
  );

  if (effectNodes.length === 0) return [];

  const passNodes: RenderNode[] = [];
  let currentBatch: RenderNode[] = [];

  for (const node of effectNodes) {
    if (currentBatch.length >= opts.maxEffectsPerPass) {
      passNodes.push(...currentBatch);
      currentBatch = [node];
    } else {
      currentBatch.push(node);
    }
  }

  if (currentBatch.length > 0) {
    passNodes.push(...currentBatch);
  }

  if (passNodes.length === 0) return [];

  return [
    {
      id: nanoid(),
      nodes: passNodes,
      inputs: passNodes.map((n) => n.id),
      outputs: passNodes.map((n) => n.id),
      dependencies: [],
      backend: opts.previewMode ? "css" : "webgl",
      size: state.size,
    },
  ];
}

function compileTransitionPasses(
  nodes: Map<string, RenderNode>,
  clips: RenderNode[],
  state: EngineStateSnapshot
): RenderPass[] {
  const transitionNodes = clips.filter((n) => n.transition !== undefined);

  if (transitionNodes.length === 0) return [];

  return [
    {
      id: nanoid(),
      nodes: transitionNodes,
      inputs: transitionNodes.map((n) => n.id),
      outputs: transitionNodes.map((n) => n.id),
      dependencies: [],
      backend: "webgl",
      size: state.size,
    },
  ];
}

export function resolveKeyframes(
  keyframes: { time: number; value: number }[],
  currentTime: number
): number {
  if (keyframes.length === 0) return 0;
  if (keyframes.length === 1) return keyframes[0].value;

  let prev = keyframes[0];
  let next = keyframes[keyframes.length - 1];

  for (let i = 0; i < keyframes.length - 1; i++) {
    if (keyframes[i].time <= currentTime && keyframes[i + 1].time >= currentTime) {
      prev = keyframes[i];
      next = keyframes[i + 1];
      break;
    }
  }

  const progress = (currentTime - prev.time) / (next.time - prev.time);
  return prev.value + (next.value - prev.value) * progress;
}

export function optimizeGraph(graph: CompositeGraph): CompositeGraph {
  const optimizedNodes = new Map<string, RenderNode>();

  Array.from(graph.nodes.entries()).forEach(([id, node]) => {
    const optimizedEffects = node.effects.filter((e) => e.enabled);

    optimizedNodes.set(id, {
      ...node,
      effects: optimizedEffects,
    });
  });

  return {
    ...graph,
    nodes: optimizedNodes,
  };
}