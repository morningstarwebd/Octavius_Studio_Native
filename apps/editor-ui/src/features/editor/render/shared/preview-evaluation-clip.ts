/**
 * render/shared/preview-evaluation-clip.ts — scene-clip adapter.
 *
 * Adapts an `EvaluableClip` (engine view) into the canonical `EvaluatedClip`
 * (renderer view) consumed by preview and export. Split from
 * `preview-evaluation.ts` (plan §437).
 */

import type { ExportClip, ExportKeyframeTrack, ExportSnapshot } from "../export/types";
import { EVALUATOR_VERSION } from "../export/types";
import type { EvaluationInput, EvaluableClip } from "./evaluation-input";
import type {
  EvaluatedAudioGraph,
  EvaluatedClip,
  EvaluatedCompositing,
  EvaluatedCrop,
  EvaluatedEffectPipeline,
  EvaluatedMedia,
} from "./evaluated-scene";
import { evaluateCaptionLayout } from "./caption-layout";
import { evaluateCaptionWordAtTime, resolvedWordToCanonical } from "./caption-word-evaluator";
import { evaluateScreenRecordingForClip } from "./screen-recording-evaluation";
import { evaluateClipAtTime } from "./preview-evaluation-clip-at-time";
import { buildResolvedRenderStyle } from "./preview-evaluation-resolved-style";

export function evaluateClipCanonical(
  clip: EvaluableClip,
  timeMs: number,
  input: EvaluationInput,
  zIndex: number,
  trackOrder: ReadonlyMap<string, number>,
): EvaluatedClip {
  const trackIndex = trackOrder.get(clip.trackId) ?? 0;

  // Core evaluation via existing function (reuses all existing logic)
  // Adapt EvaluationInput to ExportSnapshot for the existing evaluateClipAtTime
  const adaptedSnapshot = {
    id: "",
    name: "",
    version: 1,
    evaluatorVersion: EVALUATOR_VERSION,
    sceneRevision: 0,
    fps: input.fps,
    width: input.width,
    height: input.height,
    durationMs: 0,
    startFrame: 0,
    endFrame: 0,
    totalFrames: 0,
    background: input.background,
    tracks: [],
    clips: [],
    transitions: [],
    keyframesByClip: {} as Record<string, ExportKeyframeTrack>,
    fonts: [],
    globalGrading: input.globalGrading,
  };

  const evaluation = evaluateClipAtTime(
    clip as ExportClip,
    timeMs,
    adaptedSnapshot as unknown as ExportSnapshot,
  );

  // Effects pipeline
  const effects: EvaluatedEffectPipeline = {
    steps: (clip.appliedEffects ?? [])
      .filter((e) => e.enabled)
      .map((e, i) => ({
        kind: e.kind,
        order: i,
        params: e.params as Record<string, number | string | boolean>,
        execution: "css" as const,
        apply: () => {},
      })),
  };

  // Crop
  const crop = evaluateCrop(clip);

  // Compositing
  const compositing: EvaluatedCompositing = {
    opacity: evaluation.opacity,
    blendMode: "normal",
  };

  // Resolved visual style (semantic, renderer-agnostic)
  const resolvedRenderStyle = buildResolvedRenderStyle(evaluation);

  // Media (for video/image types)
  const media = evaluateMedia(clip);

  // Caption semantic layout + fully-resolved canonical words (headless
  // evaluator shared with preview — single source of truth).
  const captionCanvasW = evaluation.transform.width;
  const captionCanvasH = evaluation.transform.height;
  const captionLayout =
    clip.type === "caption"
      ? evaluateCaptionLayout(clip, timeMs, captionCanvasW, captionCanvasH)
      : null;
  const wordEvaluation =
    clip.type === "caption"
      ? evaluateCaptionWordAtTime(clip, timeMs, input.fps, captionCanvasW, captionCanvasH, {
          x: evaluation.transform.x,
          y: evaluation.transform.y,
          anchorX: evaluation.transform.anchorX,
          anchorY: evaluation.transform.anchorY,
        })
      : null;
  const canonicalWords =
    wordEvaluation && wordEvaluation.words.length > 0
      ? wordEvaluation.words.map((w) => resolvedWordToCanonical(w, clip))
      : null;

  // Screen-recording overlay: derivation lives in `screen-recording-evaluation.ts`
  // and is `null` without recordly data.
  const recordly = evaluateScreenRecordingForClip(clip, timeMs, input);

  return {
    clipId: clip.id,
    type: clip.type,
    visible: true,
    zIndex: zIndex + trackIndex * 1000,
    transform: evaluation.transform,
    compositing,
    effects,
    crop,
    typography: evaluation.typography,
    captionLayout,
    captionLayoutResult: wordEvaluation ? wordEvaluation.layout : null,
    canonicalWords,
    media,
    resolvedRenderStyle,
    transitionOpacity: 1,
    recordly,
  };
}

function evaluateCrop(clip: EvaluableClip): EvaluatedCrop | null {
  const details = clip.details;
  // Canonical snapshot crop values are fractions (0..1); the canvas renderer
  // consumes crop in the same numeric convention as before the
  // canonicalization change, so ×100 preserves that behavior.
  const cropLeft = Number(details.cropLeft ?? 0) * 100;
  const cropRight = Number(details.cropRight ?? 0) * 100;
  const cropTop = Number(details.cropTop ?? 0) * 100;
  const cropBottom = Number(details.cropBottom ?? 0) * 100;

  if (!cropLeft && !cropRight && !cropTop && !cropBottom) return null;

  return {
    top: cropTop,
    right: cropRight,
    bottom: cropBottom,
    left: cropLeft,
    asClipPath: `inset(${cropTop}% ${cropRight}% ${cropBottom}% ${cropLeft}%)`,
  };
}

function evaluateMedia(clip: EvaluableClip): EvaluatedMedia | null {
  if (clip.type !== "video" && clip.type !== "image") return null;

  const details = clip.details;
  return {
    src: (details.src as string) ?? null,
    trimFrom: clip.trim.from,
    trimTo: clip.trim.to,
  };
}

export function buildAudioGraph(clips: readonly EvaluatedClip[]): EvaluatedAudioGraph {
  const nodes = clips
    .filter((c) => c.type === "audio" || c.type === "video")
    .map((c) => ({
      id: c.clipId,
      src: c.media?.src ?? "",
      volume: c.compositing.opacity,
      playbackRate: 1,
      fadeInMs: 0,
      fadeOutMs: 0,
      trimFromMs: c.media?.trimFrom ?? 0,
      trimToMs: c.media?.trimTo ?? 0,
      startMs: 0,
    }));

  return { nodes, connections: [] };
}
