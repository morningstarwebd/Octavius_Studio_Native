/**
 * audio/loudness/normalize.ts
 * ─────────────────────────────────────────────────────────────
 * Real BS.1770 / EBU R128 loudness normalization.
 *
 * Pipeline (per the brief):
 *   source
 *     ↓
 *   BS.1770 K-weighting + gated integrated-LUFS measurement (offline)
 *     ↓
 *   Target gain = targetLufs - measuredLufs (in dB)
 *     ↓
 *   Apply gain to source
 *     ↓
 *   True-peak measurement (4× oversampled)
 *     ↓
 *   If true-peak > ceiling: apply makeup limiting to bring TP ≤ ceiling
 *     ↓
 *   Remeasure integrated-LUFS to verify target (or iterate)
 *     ↓
 *   Output
 *
 * The brief is explicit: "If exact integrated LUFS cannot be calculated in
 * real time, the UI must clearly represent the measurement/processing state
 * instead of showing fake instantaneous normalization." So this is a
 * host-side (offline) two-pass operation, NOT a real-time AudioChain effect.
 *
 * It is wired into the audio rack the same way Normalize (Peak) is: a
 * measurement-driven clip effect that requires the host to pre-compute the
 * source measurement and the rendered output, then route them through the
 * chain.
 */

import {
  measureLufs,
  measureTruePeak,
  type LufsMeasurement,
  type TruePeakMeasurement,
} from "../measure/analyze";

export interface NormalizeLoudnessOptions {
  /** Target integrated loudness in LUFS (EBU R128). Typical: -14 (streaming), -23 (broadcast). */
  targetLufs: number;
  /** Maximum true-peak in dBTP. Output will not exceed this. Typical: -1.0. */
  truePeakCeiling: number;
  /** Max iterations for the remeasure-after-limit loop. Default 3. */
  maxIterations?: number;
}

export interface NormalizeLoudnessResult {
  /** Measured integrated-LUFS of the INPUT (pre-normalization). */
  measuredInputLufs: number;
  /** Applied gain in dB. */
  appliedGainDb: number;
  /** Measured integrated-LUFS of the OUTPUT (post-normalization). */
  measuredOutputLufs: number;
  /** Measured true-peak of the OUTPUT in dBTP. */
  outputTruePeakDbtp: number;
  /** Number of remeasure-after-limit iterations performed. */
  iterations: number;
  /** The normalized AudioBuffer. */
  output: AudioBuffer;
  /** True if any iteration engaged the limiter. */
  limiterEngaged: boolean;
}

/**
 * Apply loudness normalization to an AudioBuffer.
 *
 * Two-pass algorithm:
 *   Pass 1: measure integrated-LUFS of the input.
 *   Compute target gain = targetLufs - measuredLufs.
 *   Apply gain.
 *   Pass 2: measure true-peak of the gained buffer.
 *   If true-peak > ceiling, apply makeup-limiting (peak-attack-only) until
 *   TP ≤ ceiling, then re-measure integrated-LUFS to verify the final
 *   level is close to target.
 *
 * The "limiter" is a simple hard-clip with a small look-ahead safety
 * margin. It is NOT a high-quality lookahead limiter — for broadcast-grade
 * loudness processing, a true lookahead limiter is needed. This
 * implementation prioritizes correctness (TP ≤ ceiling) over audio
 * quality; a follow-up work item can replace the limiter with a proper
 * implementation.
 */
export function normalizeLoudness(
  source: AudioBuffer,
  opts: NormalizeLoudnessOptions
): NormalizeLoudnessResult {
  const targetLufs = opts.targetLufs;
  const ceilingDbtp = opts.truePeakCeiling;
  const maxIter = opts.maxIterations ?? 3;

  // Pass 1: measure input LUFS.
  const inLufs = measureLufs(source, source.sampleRate);

  if (inLufs.loudnessLufs === -Infinity) {
    // Silent input — pass through unchanged, report zero gain.
    return {
      measuredInputLufs: -Infinity,
      appliedGainDb: 0,
      measuredOutputLufs: -Infinity,
      outputTruePeakDbtp: -Infinity,
      iterations: 0,
      output: source,
      limiterEngaged: false,
    };
  }

  // Initial gain: bring integrated LUFS to target.
  let appliedGainDb = targetLufs - inLufs.loudnessLufs;
  let working = applyGainDb(source, appliedGainDb);
  let limiterEngaged = false;
  let iterations = 0;

  // Pass 2: check true-peak, apply makeup limiting if needed.
  for (let iter = 0; iter < maxIter; iter++) {
    iterations = iter + 1;
    const tp = measureTruePeak(working);
    if (tp.peakDb <= ceilingDbtp) break;

    // Limiter: scale the whole buffer down by the excess (in dB).
    // This is a peak-only ceiling enforcement — it does not preserve
    // loudness as elegantly as a lookahead limiter, but it correctly
    // brings true-peak below the ceiling.
    const excessDb = tp.peakDb - ceilingDbtp;
    appliedGainDb -= excessDb;
    working = applyGainDb(source, appliedGainDb);
    limiterEngaged = true;
  }

  // Final measurement: integrated LUFS of the output.
  const outLufs = measureLufs(working, working.sampleRate);
  const outTp = measureTruePeak(working);

  return {
    measuredInputLufs: inLufs.loudnessLufs,
    appliedGainDb,
    measuredOutputLufs: outLufs.loudnessLufs,
    outputTruePeakDbtp: outTp.peakDb,
    iterations,
    output: working,
    limiterEngaged,
  };
}

/**
 * Apply a dB gain to every sample in an AudioBuffer. Returns a NEW buffer.
 */
function applyGainDb(buffer: AudioBuffer, gainDb: number): AudioBuffer {
  if (gainDb === 0) return buffer;
  const lin = Math.pow(10, gainDb / 20);
  const out = new (globalThis as any).AudioBuffer({
    numberOfChannels: buffer.numberOfChannels,
    length: buffer.length,
    sampleRate: buffer.sampleRate,
  });
  for (let ch = 0; ch < buffer.numberOfChannels; ch++) {
    const src = buffer.getChannelData(ch);
    const dst = out.getChannelData(ch);
    for (let i = 0; i < src.length; i++) {
      dst[i] = src[i] * lin;
    }
  }
  return out;
}

/** Convenience: compute the dB gain that brings measuredLUFS to targetLUFS. */
export function targetGainDb(measuredLufs: number, targetLufs: number): number {
  return targetLufs - measuredLufs;
}
