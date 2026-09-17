/**
 * AudioFeature — evaluates audio for audio/video clips.
 */

import type { FeaturePlugin, ValidationResult } from "../feature-registry";
import type { EvaluableClip } from "../evaluation-input";
import type { EvaluatedAudio } from "../evaluated-scene";

export class AudioFeature implements FeaturePlugin {
  readonly name = "audio";
  readonly clipTypes = ["audio", "video"];

  evaluate(_context: { clip: EvaluableClip; timeMs: number }, clip: EvaluableClip): EvaluatedAudio {
    const details = clip.details;
    // details.volume is percent 0-200 (100 = unity) — the ONE shared volume
    // parameter (see setVolume). Keep gain semantics here: percent → gain.
    const rawVolume = (details.volume as number) ?? 100;
    return {
      src: (details.src as string) ?? "",
      volume: rawVolume / 100,
      playbackRate: (details.playbackRate as number) ?? 1,
      fadeInMs: (details.fadeInMs as number) ?? 0,
      fadeOutMs: (details.fadeOutMs as number) ?? 0,
      trimFromMs: clip.trim.from,
      trimToMs: clip.trim.to,
      startMs: clip.display.from,
    };
  }

  validate(_clip: EvaluableClip): ValidationResult {
    return { valid: true };
  }
}
