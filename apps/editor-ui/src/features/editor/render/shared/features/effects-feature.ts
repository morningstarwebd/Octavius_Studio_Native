/**
 * EffectsFeature — evaluates the ordered effect pipeline for a clip.
 */

import type { FeaturePlugin, ValidationResult } from "../feature-registry";
import type { EvaluableClip } from "../evaluation-input";
import type { EvaluatedEffectPipeline, EffectStep } from "../evaluated-scene";
import { getEffectDef, isGpuCapable } from "@/features/editor/data/video-effects";
import { buildEffectStyle } from "@/features/editor/utils/video-effects-utils";

export class EffectsFeature implements FeaturePlugin {
  readonly name = "effects";
  readonly clipTypes = ["video", "image", "text", "caption"];

  evaluate(_context: { clip: EvaluableClip; timeMs: number }, clip: EvaluableClip): EvaluatedEffectPipeline {
    const steps: EffectStep[] = [];

    // Base CSS filters from details
    const blur = (clip.details.blur as number) ?? 0;
    const brightness = (clip.details.brightness as number) ?? 100;
    const contrast = (clip.details.contrast as number) ?? 100;
    const saturation = (clip.details.saturate as number) ?? 100;

    if (blur > 0 || brightness !== 100 || contrast !== 100 || saturation !== 100) {
      steps.push({
        kind: "css-filter",
        order: 0,
        params: { blur, brightness, contrast, saturation },
        execution: "css",
        apply: (ctx) => {
          ctx.filter = `blur(${blur}px) brightness(${brightness}%) contrast(${contrast}%) saturate(${saturation}%)`;
        },
      });
    }

    // Applied effects (preserving order)
    const appliedEffects = clip.appliedEffects ?? [];
    for (let i = 0; i < appliedEffects.length; i++) {
      const eff = appliedEffects[i];
      if (!eff.enabled) continue;
      if ((eff.params as Record<string, unknown>)?.__muted) continue;

      const def = getEffectDef(eff.kind);
      const cssResult = def?.buildFilter(eff.params as Record<string, number>);

      steps.push({
        kind: eff.kind,
        order: i + 1,
        params: eff.params as Record<string, number | string | boolean>,
        execution: isGpuCapable(eff.kind) ? "webgl" : "css",
        apply: (ctx) => {
          if (cssResult?.filter) {
            ctx.filter = ctx.filter ? `${ctx.filter} ${cssResult.filter}` : cssResult.filter;
          }
        },
      });
    }

    return { steps };
  }

  validate(_clip: EvaluableClip): ValidationResult {
    return { valid: true };
  }
}
