/**
 * audio/time-stretch/apply.ts
 * ─────────────────────────────────────────────────────────────
 * Apply the "time-stretch" clip-level effect to a clip's audio source.
 *
 * Two paths:
 *   - preservePitch = false → set details.playbackRate = speedPct / 100.
 *     Native BufferSource.playbackRate is applied at the audio layer. This
 *     naturally changes pitch (faster = higher, slower = lower) — the
 *     expected behavior for non-pitch-preserving time stretch. No
 *     pre-render is needed; duration is recomputed.
 *   - preservePitch = true  → pre-render the source via WSOLA at the
 *     requested stretch ratio and replace the source buffer. The new
 *     buffer is `stretch`× as long. The clip's playbackRate is set to 1
 *     (so the source plays at its natural sample rate = natural pitch).
 *     Duration is the new buffer's duration.
 *
 * The host (clip engine layer) is responsible for:
 *   1. Calling applyTimeStretchToClip(...) when the user changes the
 *      time-stretch effect's parameters.
 *   2. Replacing the clip's audio source with the returned buffer.
 *   3. Updating the clip's duration to the returned durationSec.
 *   4. Re-emitting any playback events that depend on duration
 *      (timeline mapping, A/V sync, keyframes, etc.).
 *
 * Quality:
 *   - "draft"   — fastest, least CPU, slightly more phasing
 *   - "balanced"— default, good for speech and music
 *   - "high"    — best correlation, more CPU
 */

import { wsola, type WsolaQuality } from "./wsola";
import { defaultAudioParams, getAudioEffectDef } from "../../data/audio-effects";

export interface TimeStretchParams {
  /** Speed as a percentage: 100 = 1x, 50 = 0.5x, 200 = 2x. */
  speedPct: number;
  /** When true, pitch is preserved (WSOLA pre-render). */
  preservePitch: boolean;
  /** Quality of WSOLA when preservePitch is true. */
  quality?: "draft" | "balanced" | "high";
}

export interface TimeStretchResult {
  /** The (possibly pre-stretched) source buffer the clip should use. */
  source: AudioBuffer;
  /** New clip duration in seconds. */
  durationSec: number;
  /** playbackRate to set on the clip's source (1 when pitch-preserved). */
  playbackRate: number;
  /** Whether a re-render is needed (true when preservePitch=true and stretch ≠ 1). */
  prerendered: boolean;
}

export type TimeStretchQuality = WsolaQuality;

/**
 * Apply the time-stretch effect to a clip's source buffer.
 *
 * The input must be a real AudioBuffer (or an AudioBuffer-shaped object
 * the host provides). The output is a NEW AudioBuffer (for pitch-preserved
 * stretch) OR the input itself with a recommended playbackRate (for
 * non-pitch-preserved).
 */
export function applyTimeStretchToClip(
  source: AudioBuffer,
  params: TimeStretchParams
): TimeStretchResult {
  const def = getAudioEffectDef("time-stretch");
  if (!def) throw new Error("time-stretch def not found");

  // Normalize and validate the user input.
  const merged = { ...defaultAudioParams(def), ...params };
  const speedPct = Math.max(25, Math.min(400, Number(merged.speedPct) || 100));
  // WSOLA's `stretch` is the output/input duration ratio. For user-visible
  // "speed" (where 50% means half-speed, 2× as long), stretch = 100/speedPct.
  const stretch = 100 / speedPct;
  const preservePitch = !!merged.preservePitch;
  const quality: WsolaQuality = (merged.quality as WsolaQuality) ?? "balanced";

  if (stretch === 1) {
    return { source, durationSec: source.duration, playbackRate: 1, prerendered: false };
  }

  if (!preservePitch) {
    // Path A: native playbackRate. BufferSource.playbackRate is the
    // speed multiplier — 0.5 plays at half speed (slower, 2× duration),
    // 2.0 plays at double speed (faster, 0.5× duration). The host sets
    // this on the clip's source node.
    const playbackRate = speedPct / 100;
    return {
      source,
      durationSec: source.duration / playbackRate,
      playbackRate,
      prerendered: false,
    };
  }

  // Path B: pitch-preserved WSOLA pre-render.
  const chans: Float32Array[] = [];
  for (let c = 0; c < source.numberOfChannels; c++) {
    chans.push(new Float32Array(source.getChannelData(c)));
  }
  const res = wsola(chans, source.sampleRate, { stretch, quality });

  // Build an AudioBuffer from the WSOLA output. We use an OfflineAudioContext
  // to allocate a real AudioBuffer (the host's AudioContext is also OK, but
  // this avoids stealing from a live graph).
  const outLen = res.outLength;
  const out = new (globalThis as any).AudioBuffer({
    numberOfChannels: res.channels.length,
    length: outLen,
    sampleRate: source.sampleRate,
  });
  for (let c = 0; c < res.channels.length; c++) {
    out.copyToChannel(res.channels[c], c, 0);
  }

  return {
    source: out,
    durationSec: outLen / source.sampleRate,
    playbackRate: 1,
    prerendered: true,
  };
}
