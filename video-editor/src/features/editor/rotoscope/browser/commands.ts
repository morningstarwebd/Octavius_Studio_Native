// Replayable rotoscope edit commands — adapted from rotomask-web-main (MIT). Every edit (brush,
// grow, shrink, smooth, feather) is a command with an explicit frame scope, so the final matte is
// ALWAYS reconstructable from (AI base matte + command log). This is what makes undo/redo, project
// serialization, and resolution changes safe. Commands are deterministic: given the same base and
// log, the result is identical.

import type { BrushStrokeCommand, FrameScope, MorphCommand, RotoscopeCommand } from "./types";
import {
  dilate,
  erode,
  paintBrushStamp,
  paintStrokeLine,
  smoothMaskEdges,
} from "./mask-ops";

export function newCommandId(): string {
  if (typeof crypto !== "undefined" && crypto.randomUUID) return crypto.randomUUID();
  return `cmd_${Date.now()}_${Math.random().toString(36).slice(2)}`;
}

export function commandCoversFrame(cmd: RotoscopeCommand, frameIndex: number): boolean {
  const s = cmd.scope;
  if (s.kind === "current") return s.frameIndex === frameIndex;
  if (s.kind === "next") return frameIndex >= s.frameIndex && frameIndex < s.frameIndex + s.count;
  return frameIndex >= s.startFrame && frameIndex <= s.endFrame;
}

function applyBrush(alpha: Uint8Array, w: number, h: number, cmd: BrushStrokeCommand): void {
  const pts = cmd.points;
  if (pts.length === 1) {
    const [nx, ny] = pts[0];
    paintBrushStamp(alpha, w, h, nx, ny, cmd.brushSize, cmd.opacity, cmd.feather, cmd.type === "erase");
    return;
  }
  for (let i = 1; i < pts.length; i++) {
    const [ax, ay] = pts[i - 1];
    const [bx, by] = pts[i];
    paintStrokeLine(alpha, w, h, ax, ay, bx, by, cmd.brushSize, cmd.opacity, cmd.feather, cmd.type === "erase");
  }
}

function applyMorph(alpha: Uint8Array, w: number, h: number, cmd: MorphCommand): void {
  switch (cmd.kind) {
    case "grow":
      dilate(alpha, w, h, cmd.radius);
      break;
    case "shrink":
      erode(alpha, w, h, cmd.radius);
      break;
    case "smooth":
      smoothMaskEdges(alpha, w, h);
      break;
    case "feather":
      smoothMaskEdges(alpha, w, h);
      if (cmd.radius > 1) dilate(alpha, w, h, 1);
      break;
  }
}

export function applyCommand(alpha: Uint8Array, w: number, h: number, cmd: RotoscopeCommand): void {
  if (cmd.kind === "brushStroke") applyBrush(alpha, w, h, cmd);
  else applyMorph(alpha, w, h, cmd);
}

/**
 * Reconstruct the final matte for a single frame by folding every command whose scope covers it
 * onto a COPY of the AI base matte. Non-destructive and deterministic.
 */
export function deriveFinalMatte(
  baseAlpha: Uint8Array,
  width: number,
  height: number,
  commands: RotoscopeCommand[],
  frameIndex: number,
): Uint8Array {
  const out = baseAlpha.slice();
  for (const cmd of commands) {
    if (commandCoversFrame(cmd, frameIndex)) applyCommand(out, width, height, cmd);
  }
  return out;
}

export function scopeToIndices(scope: FrameScope): number[] {
  if (scope.kind === "current") return [scope.frameIndex];
  if (scope.kind === "next") {
    const out: number[] = [];
    for (let i = scope.frameIndex; i < scope.frameIndex + scope.count; i++) out.push(i);
    return out;
  }
  const out: number[] = [];
  for (let i = scope.startFrame; i <= scope.endFrame; i++) out.push(i);
  return out;
}
