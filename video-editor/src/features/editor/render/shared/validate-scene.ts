/**
 * render/shared/validate-scene.ts — Scene validation
 *
 * Detects structural errors before rendering starts.
 * If valid === false, export throws with descriptive error.
 * Warnings are logged but don't block.
 */

import type { SceneIR, SceneNode } from "./scene-ir";

// ─── Validation Types ─────────────────────────────────────────────────────

export interface ValidationResult {
  readonly valid: boolean;
  readonly errors: readonly ValidationError[];
  readonly warnings: readonly ValidationWarning[];
}

export interface ValidationError {
  readonly code: string;
  readonly message: string;
  readonly nodeId?: string;
}

export interface ValidationWarning {
  readonly code: string;
  readonly message: string;
  readonly nodeId?: string;
}

// ─── Validation ───────────────────────────────────────────────────────────

export function validateScene(scene: SceneIR): ValidationResult {
  const errors: ValidationError[] = [];
  const warnings: ValidationWarning[] = [];

  // Check for duplicate IDs
  const ids = new Set<string>();
  for (const node of scene.nodes) {
    if (ids.has(node.id)) {
      errors.push({
        code: "DUPLICATE_ID",
        message: `Duplicate node ID: ${node.id}`,
        nodeId: node.id,
      });
    }
    ids.add(node.id);
  }

  // Check for orphaned effect nodes
  const clipIds = new Set<string>();
  for (const node of scene.nodes) {
    if (node.kind !== "transition" && node.kind !== "effect") {
      clipIds.add((node as { id: string }).id);
    }
  }

  for (const node of scene.nodes) {
    if (node.kind === "effect") {
      const effect = node as { parentClipId: string };
      if (!clipIds.has(effect.parentClipId)) {
        errors.push({
          code: "ORPHANED_EFFECT",
          message: `Effect ${node.id} references deleted clip ${effect.parentClipId}`,
          nodeId: node.id,
        });
      }
    }

    if (node.kind === "transition") {
      const transition = node as { outgoingClipId: string; incomingClipId: string | null };
      if (!clipIds.has(transition.outgoingClipId)) {
        errors.push({
          code: "MISSING_OUTGOING_CLIP",
          message: `Transition ${node.id} references missing outgoing clip ${transition.outgoingClipId}`,
          nodeId: node.id,
        });
      }
      if (transition.incomingClipId && !clipIds.has(transition.incomingClipId)) {
        errors.push({
          code: "MISSING_INCOMING_CLIP",
          message: `Transition ${node.id} references missing incoming clip ${transition.incomingClipId}`,
          nodeId: node.id,
        });
      }
    }
  }

  // Check for missing video/image sources
  for (const node of scene.nodes) {
    if (node.kind === "video") {
      const video = node as { src: string };
      if (!video.src) {
        warnings.push({
          code: "MISSING_VIDEO_SRC",
          message: `Video node ${node.id} has no source`,
          nodeId: node.id,
        });
      }
    }
  }

  // Check scene dimensions
  if (scene.width <= 0 || scene.height <= 0) {
    errors.push({
      code: "INVALID_DIMENSIONS",
      message: `Invalid scene dimensions: ${scene.width}x${scene.height}`,
    });
  }

  if (scene.fps <= 0) {
    errors.push({
      code: "INVALID_FPS",
      message: `Invalid FPS: ${scene.fps}`,
    });
  }

  return {
    valid: errors.length === 0,
    errors,
    warnings,
  };
}
