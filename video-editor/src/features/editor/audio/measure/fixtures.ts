/**
 * audio/measure/fixtures.ts
 * ─────────────────────────────────────────────────────────────
 * Programmatic, deterministic audio fixtures for runtime DSP certification.
 * No randomness — every fixture is reproducible from its parameters so a test
 * that passes once passes forever.
 *
 * Fixtures:
 *   A. sine100 / sine1k / sine10k   — single-frequency tones (EQ, filter, pitch)
 *   B. impulse                     — transient (reverb tail, limiter, WSOLA)
 *   C. speech-shaped noise         — band-limited noise modulated to look like
 *                                     speech envelopes (speech focus, NR)
 *   D. speech + controlled noise   — known-noise mix for SNR assertion
 *   E. percussive clicks           — transient pattern (time stretch, pitch)
 *   F. stereo L/R differ           — L=440 Hz, R=660 Hz (stereo tools, phase)
 *
 * The fixtures construct a plain JS object with the buffer shape OfflineAudioContext
 * uses (numberOfChannels, length, sampleRate, getChannelData). Tests can feed
 * these into `analyze.ts` and the production audio engine interchangeably —
 * the engine only depends on the AudioBuffer-shaped surface.
 */

export interface FixtureBuffer {
  numberOfChannels: number;
  length: number;
  sampleRate: number;
  getChannelData(ch: number): Float32Array;
  duration: number;
}

/** Wrap Float32Array channel data in the AudioBuffer-shaped surface. */
function pack(channels: Float32Array[], sampleRate: number): FixtureBuffer {
  return {
    numberOfChannels: channels.length,
    length: channels[0].length,
    sampleRate,
    getChannelData: (ch: number) => channels[ch],
    duration: channels[0].length / sampleRate,
  };
}

function zeroBuf(samples: number): Float32Array {
  return new Float32Array(samples);
}

function tone(freq: number, durationSec: number, sampleRate: number, amplitude = 0.5, phase = 0): Float32Array {
  const n = Math.floor(durationSec * sampleRate);
  const out = new Float32Array(n);
  const w = (2 * Math.PI * freq) / sampleRate;
  for (let i = 0; i < n; i++) out[i] = amplitude * Math.sin(w * i + phase);
  return out;
}

/** Fade in/out to avoid boundary clicks when a fixture is processed. */
function applyHannRamp(buf: Float32Array, rampMs = 10, sampleRate = 48000): Float32Array {
  const ramp = Math.floor((rampMs / 1000) * sampleRate);
  const n = buf.length;
  for (let i = 0; i < Math.min(ramp, n / 2); i++) {
    const g = i / ramp;
    buf[i] *= g;
    buf[n - 1 - i] *= g;
  }
  return buf;
}

// ─── Fixture A — sine tones ──────────────────────────────────────────────────

export function sineTone(opts: { freq: number; durationSec: number; sampleRate?: number; amplitude?: number; channels?: number }): FixtureBuffer {
  const sr = opts.sampleRate ?? 48000;
  const ch = opts.channels ?? 1;
  const amps: Float32Array[] = [];
  for (let c = 0; c < ch; c++) amps.push(applyHannRamp(tone(opts.freq, opts.durationSec, sr, opts.amplitude ?? 0.5, c * 0.1), 5, sr));
  return pack(amps, sr);
}

// ─── Fixture B — impulse (reverb / limiter tail) ─────────────────────────────

export function impulseResponse(opts: { durationSec?: number; sampleRate?: number; channels?: number; leadSilenceMs?: number } = {}): FixtureBuffer {
  const sr = opts.sampleRate ?? 48000;
  const ch = opts.channels ?? 1;
  const dur = opts.durationSec ?? 1.0;
  const lead = Math.floor(((opts.leadSilenceMs ?? 50) / 1000) * sr);
  const n = Math.floor(dur * sr);
  const channels: Float32Array[] = [];
  for (let c = 0; c < ch; c++) {
    const buf = zeroBuf(n);
    buf[lead] = 0.9; // single full-scale impulse
    channels.push(applyHannRamp(buf, 2, sr));
  }
  return pack(channels, sr);
}

// ─── Fixture C — speech-shaped noise (deterministic envelope) ───────────────

/**
 * Band-limited noise (200–4000 Hz) modulated by a syllabic-rate envelope
 * (3–6 Hz tremolo). Not real speech, but it has the spectral tilt and
 * amplitude dynamics that voice-enhancement effects should react to.
 */
export function speechShapedNoise(opts: { durationSec?: number; sampleRate?: number; channels?: number } = {}): FixtureBuffer {
  const sr = opts.sampleRate ?? 48000;
  const ch = opts.channels ?? 1;
  const dur = opts.durationSec ?? 2.0;
  const n = Math.floor(dur * sr);
  const channels: Float32Array[] = [];
  for (let c = 0; c < ch; c++) {
    const buf = new Float32Array(n);
    // Simple two-pole lowpass for the "voice" tilt.
    let lp1 = 0, lp2 = 0;
    const a1 = 0.9, a2 = 0.7;
    let prevNoise = 0;
    for (let i = 0; i < n; i++) {
      // White noise via simple LCG (deterministic).
      prevNoise = (prevNoise * 1664525 + 1013904223) >>> 0;
      const w = (prevNoise / 0xffffffff) * 2 - 1;
      lp1 = a1 * lp1 + (1 - a1) * w;
      lp2 = a2 * lp2 + (1 - a2) * w;
      // Band-shape: lowpass minus its difference from a slower smoother.
      const shaped = lp1 - 0.5 * lp2;
      // 4 Hz syllabic envelope.
      const env = 0.4 + 0.5 * (0.5 + 0.5 * Math.sin((2 * Math.PI * 4 * i) / sr));
      buf[i] = shaped * env * 0.5;
    }
    channels.push(applyHannRamp(buf, 20, sr));
  }
  return pack(channels, sr);
}

// ─── Fixture D — speech-shaped + controlled white noise (NR / SNR) ───────────

export function speechPlusNoise(opts: { durationSec?: number; sampleRate?: number; snrDb?: number; channels?: number } = {}): FixtureBuffer {
  const sr = opts.sampleRate ?? 48000;
  const ch = opts.channels ?? 1;
  const dur = opts.durationSec ?? 2.0;
  const targetSnrDb = opts.snrDb ?? 0; // 0 dB SNR = equal levels
  const speech = speechShapedNoise({ durationSec: dur, sampleRate: sr, channels: ch });
  const n = speech.length;
  const channels: Float32Array[] = [];
  for (let c = 0; c < ch; c++) {
    const sig = speech.getChannelData(c);
    // Measure signal RMS.
    let sumSq = 0;
    for (let i = 0; i < sig.length; i++) sumSq += sig[i] * sig[i];
    const sigRms = Math.sqrt(sumSq / sig.length);

    // Generate white noise at the desired SNR.
    const noiseRms = sigRms * Math.pow(10, -targetSnrDb / 20);
    let state = 12345 + c;
    const out = new Float32Array(sig.length);
    for (let i = 0; i < sig.length; i++) {
      state = (state * 1664525 + 1013904223) >>> 0;
      const w = (state / 0xffffffff) * 2 - 1;
      out[i] = sig[i] + w * noiseRms * 1.414; // peak-to-RMS factor
    }
    channels.push(applyHannRamp(out, 20, sr));
  }
  return pack(channels, sr);
}

// ─── Fixture E — percussive transient pattern (WSOLA, time stretch) ─────────

export function percussivePattern(opts: { durationSec?: number; sampleRate?: number; hitsPerSec?: number; channels?: number } = {}): FixtureBuffer {
  const sr = opts.sampleRate ?? 48000;
  const ch = opts.channels ?? 1;
  const dur = opts.durationSec ?? 1.0;
  const hps = opts.hitsPerSec ?? 4;
  const n = Math.floor(dur * sr);
  const channels: Float32Array[] = [];
  for (let c = 0; c < ch; c++) {
    const buf = zeroBuf(n);
    const hitEvery = Math.floor(sr / hps);
    for (let h = 0; h < n; h += hitEvery) {
      // Short click + decaying tone (200 Hz).
      const len = Math.min(Math.floor(sr * 0.05), n - h);
      for (let i = 0; i < len; i++) {
        const env = Math.exp(-i / (sr * 0.01));
        buf[h + i] += env * (0.5 * Math.sin((2 * Math.PI * 200 * (h + i)) / sr) + 0.5 * (i === 0 ? 1 : 0));
      }
    }
    channels.push(buf);
  }
  return pack(channels, sr);
}

// ─── Fixture F — stereo L=440 / R=660 (stereo tools, phase, pan) ────────────

export function stereoL_R(opts: { durationSec?: number; sampleRate?: number; leftHz?: number; rightHz?: number } = {}): FixtureBuffer {
  const sr = opts.sampleRate ?? 48000;
  const dur = opts.durationSec ?? 1.0;
  const lHz = opts.leftHz ?? 440;
  const rHz = opts.rightHz ?? 660;
  const l = applyHannRamp(tone(lHz, dur, sr, 0.5, 0), 10, sr);
  const r = applyHannRamp(tone(rHz, dur, sr, 0.5, 0), 10, sr);
  return pack([l, r], sr);
}

// ─── Silence ────────────────────────────────────────────────────────────────

export function silence(opts: { durationSec?: number; sampleRate?: number; channels?: number } = {}): FixtureBuffer {
  const sr = opts.sampleRate ?? 48000;
  const ch = opts.channels ?? 1;
  const dur = opts.durationSec ?? 0.5;
  const n = Math.floor(dur * sr);
  return pack(new Array(ch).fill(0).map(() => zeroBuf(n)), sr);
}

/** All fixtures, in one object — convenient for parameterized tests. */
export const FIXTURES = {
  sine: sineTone,
  impulse: impulseResponse,
  speech: speechShapedNoise,
  speechPlusNoise,
  percussion: percussivePattern,
  stereoLR: stereoL_R,
  silence,
} as const;
