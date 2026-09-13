/**
 * Renderer abstraction.
 *
 * Defines the interface that both Preview (DOM) and Export (Canvas) renderers
 * implement. The evaluator produces EvaluatedScene; renderers consume it.
 */

import type { EvaluatedScene, EvaluatedClip } from "./evaluated-scene";

export interface RendererInterface {
  readonly name: string;
  initialize(width: number, height: number): Promise<void>;
  renderScene(scene: EvaluatedScene): void;
  renderClip(clip: EvaluatedClip, scene: EvaluatedScene): void;
  dispose(): void;
  capabilities(): RendererCapabilities;
}

export interface RendererCapabilities {
  readonly cssFilters: boolean;
  readonly blendModes: boolean;
  readonly masks: "none" | "clip-path" | "full";
  readonly gpuEffects: boolean;
  readonly transitions: boolean;
}
