/**
 * preview-mixer.ts — PURE transport / automation helpers.
 *
 * The legacy per-clip Web Audio preview mixer has been REMOVED. Rust is the
 * sole audio execution authority: playback, effect racks and automation are
 * rendered by the native `AudioSession`. This module no longer creates an
 * `AudioContext`, a gain graph, analysers, or media-element sources, and it
 * exposes no `previewAudioMixer` singleton.
 *
 * What remains are the two pure contracts that the transport layer still
 * consumes and that are unit-tested without any audio API:
 *
 *   1. TRANSPORT — "align ONCE on play start and on a GENUINE seek; free-run
 *      otherwise". The store playhead advances at ~10Hz during playback
 *      (STORE_INTERVAL_MS = 100ms), so a seek threshold must be WELL ABOVE
 *      that cadence and WELL BELOW any deliberate jump.
 *
 *   2. AUTOMATION GATE — clips without effect-param keyframes never need a
 *      native session re-render on transport transitions.
 */

// ── Transport classification ────────────────────────────────────────────────
export type TransportReason = "align" | "seek" | null;

export interface TransportInput {
  elPaused: boolean;
  isPlaying: boolean;
  playheadTime: number;
  lastPlayhead: number | null;
}

/** Playback store cadence (~100ms) — seeks below this are transport jitter. */
export const SEEK_THRESHOLD_MS = 250;

export function transportReason(input: TransportInput): TransportReason {
  // Play start / resume / entry created mid-playback: always align. This
  // guarantees playback starts exactly at the playhead and gives the native
  // session a fresh automation anchor.
  if (input.elPaused && input.isPlaying) return "align";
  if (
    !input.elPaused &&
    input.isPlaying &&
    input.lastPlayhead != null &&
    Math.abs(input.playheadTime - input.lastPlayhead) > SEEK_THRESHOLD_MS
  ) {
    return "seek";
  }
  return null;
}

/** True when the clip carries any effect-param keyframe tracks. Clips with
 *  only transform/visual keyframes never need an audio re-anchor. */
export function clipHasEffectKeyframes(
  tracks: Record<string, { keyframes: unknown[] }> | undefined
): boolean {
  if (!tracks) return false;
  for (const key of Object.keys(tracks)) {
    if (key.startsWith("effect.") && tracks[key]?.keyframes?.length) return true;
  }
  return false;
}