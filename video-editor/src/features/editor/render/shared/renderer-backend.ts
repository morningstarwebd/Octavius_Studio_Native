/**
 * render/shared/renderer-backend.ts — RendererBackend interface
 *
 * Abstract drawing backends. Renderer is pure drawing — no media loading,
 * no caching, no business logic.
 */

import type { EvaluatedFrame, SceneIR } from "./scene-ir";

// ─── BackendCapabilities ──────────────────────────────────────────────────

export interface BackendCapabilities {
  readonly cssFilters: boolean;
  readonly blendModes: boolean;
  readonly masks: "none" | "clip-path" | "full";
  readonly gpuEffects: boolean;
  readonly transitions: boolean;
}

// ─── RendererBackend ──────────────────────────────────────────────────────

export interface RendererBackend {
  readonly name: string;
  initialize(width: number, height: number): Promise<void>;
  render(frame: EvaluatedFrame, scene: SceneIR, context: unknown): void;
  getOutput(): HTMLCanvasElement;
  dispose(): void;
  capabilities(): BackendCapabilities;
}

// ─── CanvasBackend ────────────────────────────────────────────────────────

export class CanvasBackend implements RendererBackend {
  readonly name = "canvas2d";
  private canvas: HTMLCanvasElement | null = null;
  private ctx: CanvasRenderingContext2D | null = null;

  async initialize(width: number, height: number): Promise<void> {
    this.canvas = document.createElement("canvas");
    this.canvas.width = width;
    this.canvas.height = height;
    this.ctx = this.canvas.getContext("2d")!;
  }

  render(frame: EvaluatedFrame, scene: SceneIR, _context: unknown): void {
    if (!this.ctx || !this.canvas) throw new Error("Not initialized");
    const ctx = this.ctx;

    // Clear canvas
    ctx.clearRect(0, 0, scene.width, scene.height);

    // Draw background
    if (scene.background.type === "color") {
      ctx.fillStyle = scene.background.value;
      ctx.fillRect(0, 0, scene.width, scene.height);
    }

    // Render each node's frame state
    for (const [nodeId, state] of Array.from(frame.nodeStates.entries())) {
      const node = scene.nodes.find((n) => n.kind !== "transition" && n.kind !== "effect" && (n as { id: string }).id === nodeId);
      if (!node || node.kind === "transition" || node.kind === "effect") continue;

      ctx.save();

      // Apply opacity
      ctx.globalAlpha = state.opacity;

      // Apply transform
      ctx.translate(scene.width / 2, scene.height / 2);
      ctx.translate(state.x, state.y);
      ctx.scale(state.scaleX, state.scaleY);
      if (state.rotate !== 0) {
        ctx.rotate((state.rotate * Math.PI) / 180);
      }
      ctx.translate(-scene.width / 2, -scene.height / 2);

      // Node-specific rendering is handled by NodeRenderer
      // This backend only sets up the canvas state

      ctx.restore();
    }
  }

  getOutput(): HTMLCanvasElement {
    if (!this.canvas) throw new Error("Not initialized");
    return this.canvas;
  }

  dispose(): void {
    this.canvas = null;
    this.ctx = null;
  }

  capabilities(): BackendCapabilities {
    return {
      cssFilters: true,
      blendModes: true,
      masks: "clip-path",
      gpuEffects: false,
      transitions: false,
    };
  }
}
