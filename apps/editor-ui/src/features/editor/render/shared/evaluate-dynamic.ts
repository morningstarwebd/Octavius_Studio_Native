/**
 * render/shared/evaluate-dynamic.ts — Per-frame dynamic evaluation
 *
 * @deprecated Export pipeline migrated to evaluateSceneAtTime() (preview-evaluation.ts).
 * Retained for rollback comparison. Remove after parity validation.
 *
 * Takes SceneIR + timeMs and produces EvaluatedFrame.
 * Only dynamic properties are evaluated per frame.
 * Static properties are computed at compile time.
 */

import type {
  SceneIR,
  SceneNode,
  VideoNode,
  CaptionNode,
  PropertyTrack,
  EvaluatedFrame,
  NodeFrameState,
} from "./scene-ir";

// ─── Evaluate Dynamic ─────────────────────────────────────────────────────

/**
 * Evaluate dynamic properties for all nodes at a given time.
 *
 * This is the per-frame evaluation step in the pipeline.
 * Clips with no keyframes return static values with zero interpolation cost.
 */
export function evaluateDynamic(
  scene: SceneIR,
  timeMs: number,
): EvaluatedFrame {
  const nodeStates = new Map<string, NodeFrameState>();

  for (const node of scene.nodes) {
    // Skip transition and effect nodes (handled separately)
    if (node.kind === "transition" || node.kind === "effect") continue;

    const state = evaluateNode(node, timeMs, scene);
    if (state) {
      nodeStates.set(node.id, state);
    }
  }

  // NOTE: processTransition() removed — transition opacity now owned by
  // preview-evaluation.ts TransitionCompositor only. No double application.

  return {
    timeMs,
    frame: Math.round((timeMs / 1000) * scene.fps),
    nodeStates,
  };
}

// ─── Evaluate Node ────────────────────────────────────────────────────────

function evaluateNode(
  node: SceneNode,
  timeMs: number,
  scene: SceneIR,
): NodeFrameState | null {
  if (node.kind === "video" || node.kind === "caption") {
    return evaluateClipNode(node as VideoNode | CaptionNode, timeMs, scene);
  }
  return null;
}

function evaluateClipNode(
  node: VideoNode | CaptionNode,
  timeMs: number,
  scene: SceneIR,
): NodeFrameState | null {
  // Check if time is in display range
  const displayFrom = node.kind === "video" ? node.displayFrom : (node as CaptionNode).displayFrom;
  const displayTo = node.kind === "video" ? node.displayTo : (node as CaptionNode).displayTo;

  if (timeMs < displayFrom || timeMs >= displayTo) {
    return null;
  }

  // Evaluate property tracks
  const x = evaluatePropertyTrack(node.tracks.x, timeMs);
  const y = evaluatePropertyTrack(node.tracks.y, timeMs);
  const opacity = evaluatePropertyTrack(node.tracks.opacity, timeMs);

  // Video and caption nodes carry full transform tracks (captions gained
  // theirs in the Phase 4 caption contract; both match Rust block transforms).
  let scaleX = 1;
  let scaleY = 1;
  let rotate = 0;
  let flipX = 0;
  let flipY = 0;
  if (node.kind === "video" || node.kind === "caption") {
    const tracks = node.tracks as VideoNode["tracks"];
    scaleX = evaluatePropertyTrack(tracks.scaleX, timeMs);
    scaleY = evaluatePropertyTrack(tracks.scaleY, timeMs);
    rotate = evaluatePropertyTrack(tracks.rotate, timeMs);
    flipX = evaluatePropertyTrack(tracks.flipX, timeMs);
    flipY = evaluatePropertyTrack(tracks.flipY, timeMs);
  }

  return {
    nodeId: node.id,
    x,
    y,
    scaleX,
    scaleY,
    rotate,
    flipX,
    flipY,
    opacity,
    transitionOpacity: 1,
    transitionProgress: 0,
    effectParams: new Map(),
  };
}

// ─── Evaluate PropertyTrack ───────────────────────────────────────────────

function evaluatePropertyTrack<T extends number>(
  track: PropertyTrack<T>,
  timeMs: number,
): T {
  // Fast path: no keyframes, return static value
  if (track.keyframes === null || track.keyframes.length === 0) {
    return track.staticValue;
  }

  // Find surrounding keyframes
  let prev = track.keyframes[0];
  let next = track.keyframes[track.keyframes.length - 1];

  for (let i = 0; i < track.keyframes.length; i++) {
    const kf = track.keyframes[i];
    if (kf.time <= timeMs) {
      prev = kf;
      next = track.keyframes[i + 1] ?? kf;
    }
    if (kf.time > timeMs) {
      next = kf;
      break;
    }
  }

  // If at or beyond last keyframe, return last value
  if (timeMs >= next.time) return next.value as T;
  if (timeMs <= prev.time) return prev.value as T;

  // Interpolate
  const t = (timeMs - prev.time) / (next.time - prev.time);
  const easedT = applyEasing(t, prev.interpolation);
  return (prev.value + (next.value - prev.value) * easedT) as T;
}

// ─── Easing ───────────────────────────────────────────────────────────────

function applyEasing(t: number, interpolation: string): number {
  switch (interpolation) {
    case "ease":
      return t * t * (3 - 2 * t);
    case "ease-in":
      return t * t;
    case "ease-out":
      return t * (2 - t);
    case "ease-in-out":
      return t < 0.5 ? 2 * t * t : -1 + (4 - 2 * t) * t;
    case "bezier":
      return t * t * (3 - 2 * t);
    case "step":
      return t >= 1 ? 1 : 0;
    case "linear":
    default:
      return t;
  }
}

// ─── Process Transition ───────────────────────────────────────────────────
//
// REMOVED: processTransition() deleted. Transition opacity now computed by
// preview-evaluation.ts TransitionCompositor only (single owner).
// This eliminates the double-application bug where both evaluateDynamic
// and the export controller compositor were modifying transitionOpacity.
