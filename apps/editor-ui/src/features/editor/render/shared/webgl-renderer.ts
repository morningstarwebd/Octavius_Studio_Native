/**
 * render/shared/webgl-renderer.ts — WebGL rendering backend (placeholder)
 *
 * Only after Canvas parity is stable.
 * This is a placeholder for future GPU-accelerated rendering.
 */

import type { SceneGraph } from "./scene-graph";

// ─── Types ──────────────────────────────────────────────────────────────────

export interface WebGLContext {
  readonly gl: WebGLRenderingContext;
  readonly program: WebGLProgram;
  readonly framebuffer: WebGLFramebuffer;
}

// ─── Placeholder ────────────────────────────────────────────────────────────

export function createWebGLContext(canvas: HTMLCanvasElement): WebGLContext | null {
  const gl = canvas.getContext("webgl");
  if (!gl) return null;

  // TODO: Initialize WebGL shaders and programs
  // This is a placeholder for future implementation

  return {
    gl,
    program: null as unknown as WebGLProgram,
    framebuffer: null as unknown as WebGLFramebuffer,
  };
}

export function renderWithWebGL(
  ctx: WebGLContext,
  graph: SceneGraph
): void {
  // TODO: Implement WebGL rendering
  // This will handle GPU-only effects like Extract, Glow, Sharpen, Vignette
  console.warn("[WebGLRenderer] Not yet implemented");
}
