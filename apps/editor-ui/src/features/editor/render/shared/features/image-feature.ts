/**
 * ImageFeature — evaluates media for image clips.
 */

import type { FeaturePlugin, ValidationResult } from "../feature-registry";
import type { EvaluableClip } from "../evaluation-input";
import type { EvaluatedMedia } from "../evaluated-scene";

export class ImageFeature implements FeaturePlugin {
  readonly name = "image";
  readonly clipTypes = ["image"];

  evaluate(_context: { clip: EvaluableClip; timeMs: number }, clip: EvaluableClip): EvaluatedMedia {
    const details = clip.details;
    return {
      src: (details.src as string) ?? null,
      trimFrom: clip.trim.from,
      trimTo: clip.trim.to,
    };
  }

  validate(_clip: EvaluableClip): ValidationResult {
    return { valid: true };
  }
}
