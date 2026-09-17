/**
 * VideoFeature — evaluates media for video clips.
 */

import type { FeaturePlugin, ValidationResult } from "../feature-registry";
import type { EvaluableClip } from "../evaluation-input";
import type { EvaluatedMedia } from "../evaluated-scene";

export class VideoFeature implements FeaturePlugin {
  readonly name = "video";
  readonly clipTypes = ["video"];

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
