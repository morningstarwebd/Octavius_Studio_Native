/**
 * render/shared/frame-evaluator.ts — Per-frame evaluation wrapper
 *
 * @deprecated Export pipeline migrated to evaluateSceneAtTime() (preview-evaluation.ts).
 * Retained for rollback comparison. Remove after parity validation.
 *
 * Thin abstraction over evaluateDynamic() that keeps the export controller
 * orchestration-only. The controller calls evaluator.evaluate(timeMs),
 * never evaluateDynamic() directly.
 */

import { evaluateDynamic } from "./evaluate-dynamic";
import type { SceneIR, EvaluatedFrame } from "./scene-ir";

export class FrameEvaluator {
  constructor(private scene: SceneIR) {}

  evaluate(timeMs: number): EvaluatedFrame {
    return evaluateDynamic(this.scene, timeMs);
  }
}
