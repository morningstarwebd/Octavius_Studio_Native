/**
 * render/shared/scene-graph.ts — Canonical scene representation
 *
 * Separates logical state (timeline, visibility) from render state (matrix, opacity).
 * SceneGraph is the single source of truth consumed by both Preview and Export.
 *
 * Immutable by convention (TypeScript readonly).
 */

import type { ExportSnapshot } from "../export/types";
import type { EvaluatedTransform, EvaluatedEffects } from "./preview-evaluation";

// ─── Types ──────────────────────────────────────────────────────────────────

export type VisibleReason =
  | "visible"
  | "hidden"
  | "outsideTimeline"
  | "opacityZero"
  | "masked"
  | "trackMuted"
  | "parentHidden";

// Logical state (no Canvas knowledge)
export interface SceneNode {
  readonly id: string;
  readonly type: "video" | "image" | "text" | "caption" | "audio";
  readonly display: Readonly<{ from: number; to: number }>;
  readonly trim: Readonly<{ from: number; to: number }>;
  readonly visibleReason: VisibleReason;
  readonly zIndex: number;
  readonly keyframesApplied: readonly string[];
}

// Render state (no timeline knowledge)
export interface RenderNode {
  readonly matrix: DOMMatrix;
  readonly opacity: number;
  readonly filter: string;
  readonly clipPath: string;
  readonly blendMode: string;
  readonly effects: EvaluatedEffects;
}

// Combined node
export interface SceneEntry {
  readonly scene: SceneNode;
  readonly render: RenderNode;
}

// Scene graph
export interface SceneGraph {
  readonly id: string;
  readonly fps: number;
  readonly width: number;
  readonly height: number;
  readonly time: number;
  readonly background: Readonly<{ type: "color" | "image"; value: string }>;
  readonly nodes: readonly SceneEntry[];
}

// ─── Factory ────────────────────────────────────────────────────────────────

export function createSceneGraph(
  snapshot: ExportSnapshot,
  time: number,
  nodes: SceneEntry[]
): SceneGraph {
  return {
    id: snapshot.id,
    fps: snapshot.fps,
    width: snapshot.width,
    height: snapshot.height,
    time,
    background: snapshot.background,
    nodes,
  };
}

export function createSceneNode(
  id: string,
  type: SceneNode["type"],
  display: SceneNode["display"],
  trim: SceneNode["trim"],
  visibleReason: VisibleReason,
  zIndex: number,
  keyframesApplied: readonly string[] = []
): SceneNode {
  return {
    id,
    type,
    display,
    trim,
    visibleReason,
    zIndex,
    keyframesApplied,
  };
}

export function createRenderNode(
  matrix: DOMMatrix,
  opacity: number,
  filter: string,
  clipPath: string,
  blendMode: string,
  effects: EvaluatedEffects
): RenderNode {
  return {
    matrix,
    opacity,
    filter,
    clipPath,
    blendMode,
    effects,
  };
}
