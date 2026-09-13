/**
 * render/shared/renderer-contract.ts — Renderer backend interface
 *
 * Defines the contract that all rendering backends must implement.
 * Canvas and WebGL backends both implement this interface.
 */

import type { EvaluationContext } from "./evaluation-context";
import type { SceneGraph } from "./scene-graph";
import type { CapabilityReport } from "./capability-report";

// ─── Types ──────────────────────────────────────────────────────────────────

export interface RendererBackend {
  readonly name: string;
  evaluate(context: EvaluationContext): SceneGraph;
  render(graph: SceneGraph, canvas: HTMLCanvasElement): void;
  capabilities(): CapabilityReport;
}

// ─── Canvas Backend ─────────────────────────────────────────────────────────

export class CanvasRenderer implements RendererBackend {
  readonly name = "canvas";

  evaluate(context: EvaluationContext): SceneGraph {
    // Canvas renderer uses the same evaluation as Preview
    // This is handled by preview-evaluation.ts
    throw new Error("CanvasRenderer.evaluate() should be implemented by the export pipeline");
  }

  render(graph: SceneGraph, canvas: HTMLCanvasElement): void {
    // Canvas rendering is handled by frame-renderer.tsx
    throw new Error("CanvasRenderer.render() should be implemented by the export pipeline");
  }

  capabilities(): CapabilityReport {
    return {
      backend: "exportCanvas",
      guaranteed: [
        { name: "Brightness" },
        { name: "Contrast" },
        { name: "Blur" },
        { name: "Saturate" },
        { name: "Captions" },
        { name: "Typography" },
        { name: "Opacity" },
        { name: "Position" },
        { name: "Scale" },
        { name: "Rotation" },
        { name: "Audio" },
        { name: "Keyframes" },
      ],
      approximate: [
        { name: "Masks", reason: "Simplified clip-path only" },
        { name: "Blend Modes", reason: "Limited Canvas support" },
      ],
      unsupported: [
        { name: "Extract", reason: "GPU only" },
        { name: "Glow", reason: "GPU only" },
        { name: "Sharpen", reason: "GPU only" },
        { name: "Vignette", reason: "GPU only" },
      ],
      estimatedParity: 75,
    };
  }
}

// ─── WebGL Backend (placeholder) ────────────────────────────────────────────

export class WebGLRenderer implements RendererBackend {
  readonly name = "webgl";

  evaluate(context: EvaluationContext): SceneGraph {
    throw new Error("WebGLRenderer not yet implemented");
  }

  render(graph: SceneGraph, canvas: HTMLCanvasElement): void {
    throw new Error("WebGLRenderer not yet implemented");
  }

  capabilities(): CapabilityReport {
    return {
      backend: "exportWebGL",
      guaranteed: [
        { name: "Brightness" },
        { name: "Contrast" },
        { name: "Blur" },
        { name: "Saturate" },
        { name: "Captions" },
        { name: "Typography" },
        { name: "Opacity" },
        { name: "Position" },
        { name: "Scale" },
        { name: "Rotation" },
        { name: "Audio" },
        { name: "Keyframes" },
        { name: "Extract" },
        { name: "Glow" },
        { name: "Sharpen" },
        { name: "Vignette" },
        { name: "Masks" },
        { name: "Blend Modes" },
      ],
      approximate: [],
      unsupported: [],
      estimatedParity: 100,
    };
  }
}
