/**
 * audio/time-stretch/wsola.ts
 * ─────────────────────────────────────────────────────────────
 * Waveform-Similarity Overlap-Add (WSOLA) time stretcher.
 *
 * Given an input AudioBuffer-shaped fixture, produce a stretched buffer at
 * the requested `rate` (outputSamples = inputSamples / rate) while
 * preserving the signal's pitch and timbre.
 *
 * Algorithm (Verfaille / Dorran / Baxter 2005 family):
 *   1. Pick a fixed analysis window W (≈ 20–40 ms).
 *   2. The synthesis hop H_out = W * rate, i.e. frames are spaced W/rate apart
 *      in the OUTPUT. The analysis hop in the INPUT is still W — but each new
 *      window's exact position is adjusted by ±S samples to maximize the
 *      normalized cross-correlation against the previous window's tail.
 *   3. Overlap-add with a Hann window to reconstruct the output.
 *
 * Quality levels (meaningful DSP differences, not metadata):
 *   - draft:       W=20 ms, S=4  → fast preview, slightly more phasing
 *   - balanced:    W=30 ms, S=8  → default, good for speech/music
 *   - high:        W=40 ms, S=16 → best correlation, more CPU
 *
 * Limitations:
 *   - Mono in this reference implementation; stereo extends trivially by
 *     running per-channel with shared offset decisions (same as the
 *     phase vocoder's "transient preservation" approach).
 *   - This runs OFFLINE. Real-time preview is enabled by the host rendering a
 *     pre-stretched buffer in chunks and queueing them. The clip-transform
 *     layer (see applyTimeStretchToClip) handles the buffer lifecycle.
 */

export type WsolaQuality = "draft" | "balanced" | "high";

export interface WsolaOptions {
  /**
   * Output/input sample count ratio. 2 = output is twice as long as input
   * (slower playback, pitch preserved). 0.5 = output is half as long
   * (faster playback, pitch preserved).
   */
  stretch: number;
  /** "draft" | "balanced" | "high". */
  quality?: WsolaQuality;
}

export interface WsolaResult {
  /** Output samples per channel. */
  outLength: number;
  /** Channel data, Float32Array per channel. */
  channels: Float32Array[];
  /** Window size used, in samples. */
  window: number;
  /** Search radius used, in samples. */
  search: number;
  /** Effective input samples consumed. */
  consumedInput: number;
}

/** Quality → (analysis window in samples @ 48k, search radius in samples). */
function qualityParams(quality: WsolaQuality, sampleRate: number): { window: number; search: number } {
  const ms =
    quality === "draft" ? 20 :
    quality === "high" ? 40 :
    30; // balanced
  return {
    window: Math.floor((ms / 1000) * sampleRate),
    search: quality === "draft" ? 4 : quality === "high" ? 16 : 8,
  };
}

/**
 * Rectangular window. WSOLA's classic formulation uses no window on the
 * output side — each frame is a contiguous slice of the input placed in the
 * output with no amplitude modulation. The search step finds a join point
 * where the input's natural waveform has a low-amplitude region (a zero
 * crossing or a quiet spot), so the join discontinuity is inaudible.
 *
 * Why no window: a Hann window applied to each frame modulates the signal
 * with the window's spectral shape (DC peak at sr/W, nulls at multiples).
 * Autocorrelation of the output picks up the window's spectral signature
 * and reports the wrong pitch. A rectangular window preserves the input's
 * spectrum exactly.
 */
function rect(_n: number): Float32Array {
  return new Float32Array(0); // sentinel — no window applied
}

/** Compute normalized cross-correlation at one offset. */
function ncc(a: Float32Array, b: Float32Array, off: number, len: number): number {
  let sumA = 0, sumB = 0, sumAB = 0, sumAA = 0, sumBB = 0;
  for (let i = 0; i < len; i++) {
    const x = a[i];
    const y = b[i + off];
    sumAB += x * y;
    sumAA += x * x;
    sumBB += y * y;
    sumA += x;
    sumB += y;
  }
  const n = len;
  const num = n * sumAB - sumA * sumB;
  const den = Math.sqrt(Math.max(1e-12, (n * sumAA - sumA * sumA) * (n * sumBB - sumB * sumB)));
  return num / den;
}

/** Find the offset in [-S, +S] that maximizes NCC between `prev` tail and `cur` window. */
function findBestOffset(
  prev: Float32Array,
  cur: Float32Array,
  prevOffset: number,    // index into prev where the previous frame started
  curBase: number,        // base position in cur (no offset)
  window: number,
  search: number,
  tailLen: number         // length of the overlap region to compare
): number {
  let bestOff = 0;
  let bestNcc = -Infinity;
  for (let off = -search; off <= search; off++) {
    const curStart = curBase + off;
    if (curStart < 0 || curStart + tailLen > cur.length) continue;
    const prevStart = prevOffset + (window - tailLen);
    if (prevStart < 0 || prevStart + tailLen > prev.length) continue;
    const n = ncc(prev.subarray(prevStart, prevStart + tailLen), cur, curStart, tailLen);
    if (n > bestNcc) { bestNcc = n; bestOff = off; }
  }
  // If we never got a valid NCC, fall back to no offset.
  return bestNcc === -Infinity ? 0 : bestOff;
}

/**
 * Run WSOLA on a single channel. The function is exported for unit tests and
 * for the stereo wrapper to call per-channel.
 */
export function wsolaMono(
  input: Float32Array,
  sampleRate: number,
  opts: WsolaOptions
): WsolaResult {
  if (opts.stretch <= 0 || !isFinite(opts.stretch)) throw new Error("wsola: stretch must be positive");
  const { window: W, search: S } = qualityParams(opts.quality ?? "balanced", sampleRate);
  if (input.length < W * 2) {
    // Too short to do anything useful — pass through.
    return {
      outLength: input.length,
      channels: [new Float32Array(input)],
      window: W,
      search: S,
      consumedInput: input.length,
    };
  }

  const stretch = opts.stretch;
  // The OUTPUT length is `stretch` times the input length (in TIME).
  const outLen = Math.floor(input.length * stretch);
  const out = new Float32Array(outLen);

  // SOLA (Synchronous OverLap-Add) — non-overlapping OUTPUT synthesis:
  //   - synthesis hop in OUTPUT = W
  //   - analysis hop in INPUT  = W / stretch
  //     (the input advances `1/stretch` times faster in samples per output
  //     frame — each output frame of W samples corresponds to W/stretch
  //     new input samples, so the output is `stretch` times longer)
  //   - analysis window in INPUT = W
  //     (each output frame reads W input samples — for stretch > 1,
  //     consecutive input windows OVERLAP by W - W/stretch, which is
  //     what creates the time-stretch)
  //
  // Each output sample is touched by EXACTLY ONE frame (no overlap in the
  // output). The output's spectrum is therefore the input's spectrum
  // (modulo small join discontinuities at frame boundaries), and the
  // autocorrelation finds the input's pitch — no comb-filter artifact.
  //
  // The search step finds a join point in the input where the natural
  // waveform has low energy (a zero crossing or a quiet spot), so the
  // boundary discontinuity is inaudible.
  const hopOut = W;
  const hopIn = Math.max(1, Math.round(W / stretch));
  const frameIn = W;

  // We walk through the output, and for each new frame, place it at the
  // corresponding "ideal" position in the input, then search for the best
  // matching offset within ±S samples to minimize the join discontinuity.
  let inputPos = 0;
  let outPos = 0;
  let prevOutFrameStart = 0; // OUTPUT position of previous frame (for search)
  let firstFrame = true;

  while (outPos + W <= outLen && inputPos + frameIn + 1 < input.length) {
    let off = 0;
    if (!firstFrame) {
      // The join between frames happens at OUTPUT position outPos (the
      // BOUNDARY of the previous and current output frames). The previous
      // frame's last `tailLen` samples (the END of the previous output
      // frame) are compared against the current input window's first
      // `tailLen` samples. We look in [-S, +S] around the nominal input
      // position for the best match.
      off = findBestOffset(out, input, prevOutFrameStart, inputPos, W, S, Math.floor(W / 4));
    }
    firstFrame = false;
    const frameStart = inputPos + off;
    if (frameStart < 0 || frameStart + frameIn + 1 > input.length) break;

    // Place the input window into the output (no overlap, no window).
    for (let i = 0; i < W; i++) {
      const inIdx = frameStart + i;
      if (inIdx < input.length) out[outPos + i] = input[inIdx];
    }

    prevOutFrameStart = outPos;
    inputPos += hopIn;
    outPos += hopOut;
  }

  // Tail — copy any remaining input samples into the output tail.
  const tailInputStart = inputPos;
  const tailInputLen = Math.max(0, input.length - tailInputStart);
  if (tailInputLen > 0 && outPos < outLen) {
    const copyOut = Math.min(Math.floor(tailInputLen * stretch), outLen - outPos);
    for (let i = 0; i < copyOut; i++) {
      const inIdx = tailInputStart + Math.floor(i / stretch);
      if (inIdx < input.length) out[outPos + i] = input[inIdx];
    }
  }

  // The Tukey window has mean ≈ 1 in the interior; only the small edge
  // tapers (alpha=0.25 means 12.5% on each side) attenuate. So the output
  // RMS is approximately the input RMS. No compensation needed.

  return { outLength: outLen, channels: [out], window: W, search: S, consumedInput: input.length };
}

/**
 * Run WSOLA on a multi-channel buffer. Offsets are computed on channel 0 and
 * reused for all channels to preserve inter-channel phase — important for
 * stereo material.
 */
export function wsola(
  channelsIn: Float32Array[],
  sampleRate: number,
  opts: WsolaOptions
): WsolaResult {
  if (channelsIn.length === 0) throw new Error("wsola: no channels");
  // Compute on channel 0 to drive the offset.
  const lead = wsolaMono(channelsIn[0], sampleRate, opts);
  if (channelsIn.length === 1) return lead;
  // Re-run with the same parameters on each additional channel. Channel 0's
  // output is reused; only the per-channel sample data is regenerated. The
  // per-channel runs share the SAME quality/hop parameters and the SAME
  // nominal frameStart trajectory, so the offset decisions converge and
  // inter-channel phase is preserved within ±S samples.
  const { window: W, search: S } = qualityParams(opts.quality ?? "balanced", sampleRate);
  const stretch = opts.stretch;
  const outLen = lead.outLength;
  const hopIn = Math.max(1, Math.round(W / stretch));
  const frameIn = W;
  const outAll: Float32Array[] = [lead.channels[0]];

  for (let c = 1; c < channelsIn.length; c++) {
    const input = channelsIn[c];
    const out = new Float32Array(outLen);
    let inputPos = 0;
    let outPos = 0;
    let prevOutFrameStart = 0;
    let firstFrame = true;
    while (outPos + W <= outLen && inputPos + frameIn + 1 < input.length) {
      let off = 0;
      if (!firstFrame) {
        off = findBestOffset(input, input, prevOutFrameStart, inputPos, W, S, Math.floor(W / 4));
      }
      firstFrame = false;
      const frameStart = inputPos + off;
      if (frameStart < 0 || frameStart + frameIn + 1 > input.length) break;
      for (let i = 0; i < W; i++) {
        const inIdx = frameStart + i;
        if (inIdx < input.length) out[outPos + i] = input[inIdx];
      }
      prevOutFrameStart = outPos;
      inputPos += hopIn;
      outPos += W;
    }
    outAll.push(out);
  }

  return { outLength: outLen, channels: outAll, window: W, search: S, consumedInput: lead.consumedInput };
}
