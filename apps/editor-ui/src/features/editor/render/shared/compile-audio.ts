/**
 * render/shared/compile-audio.ts — Audio graph compilation
 *
 * Compiles audio nodes from EvaluationInput for the unified export pipeline.
 * Audio is compiled separately from visual scene.
 */

import type { EvaluationInput, EvaluableClip } from "./evaluation-input";
import type { AudioNode } from "./scene-ir";
import { computeNodeHash } from "./compile-cache";

// ─── Compile Audio Nodes ──────────────────────────────────────────────────

/**
 * Compile audio nodes from EvaluationInput.
 * Returns AudioNode[] for the audio rendering pipeline.
 */
export function compileAudioNodes(input: EvaluationInput): AudioNode[] {
  const audioNodes: AudioNode[] = [];

  // Get all clips from representative times to capture all audio
  const allClips = getAllAudioClips(input);

  for (const clip of allClips) {
    const node = compileAudioNode(clip, input);
    if (node) {
      audioNodes.push(node);
    }
  }

  return audioNodes;
}

// ─── Helper: Get All Audio Clips ──────────────────────────────────────────

// EXPORT CONTRACT: only timeline audio clips produce audio. Video clips
// never contribute audio during export — their audio exists only as an
// extracted timeline audio clip. Restricting this filter prevents
// duplicate/overlapping audio from video-derived sources.
function getAllAudioClips(input: EvaluationInput): readonly EvaluableClip[] {
  const clips: EvaluableClip[] = [];
  const seen = new Set<string>();

  // Get clips active at time 0
  const activeAtZero = input.getActiveClips(0);
  for (const clip of activeAtZero) {
    if (!seen.has(clip.id) && clip.type === "audio") {
      seen.add(clip.id);
      clips.push(clip);
    }
  }

  // Get clips active at mid-point
  const midTime = 30000;
  const activeAtMid = input.getActiveClips(midTime);
  for (const clip of activeAtMid) {
    if (!seen.has(clip.id) && clip.type === "audio") {
      seen.add(clip.id);
      clips.push(clip);
    }
  }

  return clips;
}

// ─── Compile Audio Node ───────────────────────────────────────────────────

function compileAudioNode(
  clip: EvaluableClip,
  _input: EvaluationInput,
): AudioNode | null {
  // EXPORT CONTRACT: audio nodes are created only for timeline audio clips.
  if (clip.type !== "audio") return null;

  const src = (clip.details.src as string) ?? "";
  if (!src) return null;

  const hashData = {
    id: clip.id,
    type: clip.type,
    src,
    trim: clip.trim,
    display: clip.display,
    volume: clip.details.volume,
    playbackRate: clip.details.playbackRate,
  };
  const hash = computeNodeHash(hashData);

  return {
    kind: "audio",
    id: `${clip.id}_audio`,
    revision: 1,
    hash,
    dependencies: [clip.id],
    src,
    trimFromMs: clip.trim.from,
    trimToMs: clip.trim.to,
    startMs: clip.display.from,
    fadeInMs: 0,
    fadeOutMs: 0,
    tracks: {
      volume: {
        staticValue: ((clip.details.volume as number) ?? 100) / 100,
        keyframes: null,
      },
      playbackRate: {
        staticValue: (clip.details.playbackRate as number) ?? 1,
        keyframes: null,
      },
    },
  };
}
