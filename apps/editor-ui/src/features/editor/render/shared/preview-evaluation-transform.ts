/**
 * render/shared/preview-evaluation-transform.ts — transform and effect evaluation.
 *
 * Split from `preview-evaluation.ts` (plan §437); behaviour is unchanged.
 */

import { buildEffectStyle } from "@/features/editor/utils/video-effects-utils";
import type { ExportClip, ExportSnapshot } from "../export/types";
import { resolveClipBox } from "./clip-box";
import type { EvaluatedEffects, EvaluatedTransform } from "./preview-evaluation-types";
import { interpolateKeyframes } from "./preview-evaluation-keyframes";

export function evaluateTransform(
  clip: ExportClip,
  canvasWidth: number,
  canvasHeight: number,
  timeMs: number,
  snapshot: ExportSnapshot
): EvaluatedTransform {
  const transform = clip.transform;

  // Apply keyframes to transform properties. The snapshot writer
  // (snapshot-canonicalize.ts) has already canonicalized every track name
  // (positionX→x, positionY→y, rotation→rotate, scale→scaleX+scaleY) and
  // normalized percent-unit tracks (opacity/scale/anchor) to 0..1 factors,
  // so only canonical names are read here. Legacy `position`/`scale` tracks
  // never survive the writer boundary and are not read.
  let x = transform.x;
  let y = transform.y;
  let scaleX = transform.scaleX;
  let scaleY = transform.scaleY;
  let rotate = transform.rotate;
  // Parity with Rust Transform{flip_x/flip_y} (scene.rs project_to_state):
  // the canonical evaluator carries the flags; renderers negate scale.
  const flipX = transform.flipX ?? false;
  const flipY = transform.flipY ?? false;
  let anchorX = transform.anchorX ?? 0.5;
  let anchorY = transform.anchorY ?? 0.5;

  const keyframes = snapshot.keyframesByClip[clip.id];
  if (keyframes) {
    if (keyframes.x) {
      x = interpolateKeyframes(keyframes.x.keyframes, timeMs, keyframes.x.defaultValue);
    }
    if (keyframes.y) {
      y = interpolateKeyframes(keyframes.y.keyframes, timeMs, keyframes.y.defaultValue);
    }
    if (keyframes.scaleX) {
      scaleX = interpolateKeyframes(keyframes.scaleX.keyframes, timeMs, keyframes.scaleX.defaultValue);
    }
    if (keyframes.scaleY) {
      scaleY = interpolateKeyframes(keyframes.scaleY.keyframes, timeMs, keyframes.scaleY.defaultValue);
    }
    if (keyframes.rotate) {
      rotate = interpolateKeyframes(keyframes.rotate.keyframes, timeMs, keyframes.rotate.defaultValue);
    }
    if (keyframes.anchorX) {
      anchorX = interpolateKeyframes(keyframes.anchorX.keyframes, timeMs, keyframes.anchorX.defaultValue);
    }
    if (keyframes.anchorY) {
      anchorY = interpolateKeyframes(keyframes.anchorY.keyframes, timeMs, keyframes.anchorY.defaultValue);
    }
  }

  // Width/height for the clip — canonical box resolver shared with the
  // SceneIR compiler (render/shared/clip-box.ts).
  const box = resolveClipBox(clip, canvasWidth, canvasHeight);

  return {
    x,
    y,
    width: box.width,
    height: box.height,
    scaleX,
    scaleY,
    rotate,
    flipX,
    flipY,
    anchorX,
    anchorY,
  };
}

export function evaluateEffects(
  clip: ExportClip,
  timeMs: number,
  snapshot: ExportSnapshot
): { effects: EvaluatedEffects; filter: string; opacity: number; clipPath: string } {
  const details = clip.details;

  // Base filters from details
  const blur = (details.blur as number) ?? 0;
  const brightness = (details.brightness as number) ?? 100;
  const contrast = (details.contrast as number) ?? 100;
  const saturation = (details.saturation as number) ?? 100;

  const baseFilter = `blur(${blur}px) brightness(${brightness}%) contrast(${contrast}%) saturate(${saturation}%)`;

  // Applied effects from snapshot
  const appliedEffects = (clip.appliedEffects ?? []) as { id: string; kind: string; params: Record<string, number | string | boolean>; enabled: boolean }[];
  const effectResult = buildEffectStyle(appliedEffects);

  // Combine filters
  const combinedFilters = [baseFilter, effectResult.filter]
    .filter(Boolean)
    .join(" ");

  // Opacity with keyframe support
  let opacity = clip.transform.opacity;
  const keyframes = snapshot.keyframesByClip[clip.id];
  if (keyframes?.opacity) {
    opacity = interpolateKeyframes(
      keyframes.opacity.keyframes,
      timeMs,
      keyframes.opacity.defaultValue
    );
  }

  // Crop/clip-path — the snapshot writer (snapshot-canonicalize.ts) stores
  // cropTop/Right/Bottom/Left as canonical FRACTIONS (0..1). The CSS inset
  // needs percent, so multiply by 100. The legacy details.crop object is
  // migrated to fractions at the writer boundary and never reaches the
  // runtime, so no old-format handling belongs here.
  let clipPath = "none";
  const cropLeft = Number(details.cropLeft ?? 0) * 100;
  const cropRight = Number(details.cropRight ?? 0) * 100;
  const cropTop = Number(details.cropTop ?? 0) * 100;
  const cropBottom = Number(details.cropBottom ?? 0) * 100;

  if (cropLeft || cropRight || cropTop || cropBottom) {
    clipPath = `inset(${cropTop}% ${cropRight}% ${cropBottom}% ${cropLeft}%)`;
  }

  return {
    effects: { filter: effectResult.filter, style: effectResult.style },
    filter: combinedFilters,
    opacity,
    clipPath,
  };
}
