/**
 * audio/test-harness/audio-test-api.ts
 * ─────────────────────────────────────────────────────────────
 * Test-only audio inspection API exposed on `window.__audioTest` when the
 * editor is running in development or test mode. NEVER included in production
 * builds (the mount is gated on import.meta.env.DEV || window.__AUDIO_TEST__).
 *
 * Capabilities:
 *   - loadFixture(kind, opts)         → decodes a deterministic fixture
 *   - createEffect(kind, params)      → builds an AudioEffectDef's chain into
 *                                       a real OfflineAudioContext and renders
 *   - renderOffline(input, chain)     → generic offline renderer
 *   - getAudioMetrics(buffer)         → peak, RMS, true-peak, LUFS, pitch, SNR
 *   - loadFromUrl(url)                → decode a remote audio file
 *
 * Browser tests (Playwright) drive this object. Unit tests can import the
 * underlying modules directly.
 */

import {
  AUDIO_EFFECTS,
  defaultAudioParams,
  getAudioEffectDef,
  type AudioEffectDef,
} from "../../data/audio-effects";
import { compileClipEffects } from "../graph/clip-effects";
import { applyTimeStretchToClip } from "../time-stretch/apply";
import { normalizeLoudness } from "../loudness/normalize";
import {
  measureLufs,
  measurePeak,
  measurePitch,
  measureRms,
  measureSnr,
  measureTruePeak,
  measureDuration,
  type FixtureBuffer,
} from "../measure/fixtures-runtime";
import { FIXTURES } from "../measure/fixtures";

/** Rendered metrics returned by getAudioMetrics. */
export interface AudioMetrics {
  durationSec: number;
  peak: { linear: number; db: number; channelPeaks: number[] };
  truePeak: { linear: number; db: number; channelPeaks: number[] };
  rms: { linear: number; db: number; channelRms: number[] };
  lufs: number;
  snr: { snrDb: number; noiseDb: number; signalDb: number };
  pitch: { hz: number | null; confidence: number };
}

/** Convert a FixtureBuffer to a real AudioBuffer (requires an AudioContext). */
function fixtureToAudioBuffer(ctx: BaseAudioContext, fx: FixtureBuffer): AudioBuffer {
  const buf = ctx.createBuffer(fx.numberOfChannels, fx.length, fx.sampleRate);
  for (let ch = 0; ch < fx.numberOfChannels; ch++) {
    const dst = buf.getChannelData(ch);
    const src = fx.getChannelData(ch);
    dst.set(src);
  }
  return buf;
}

function audioBufferToFixture(buf: AudioBuffer): FixtureBuffer {
  const chans: Float32Array[] = [];
  for (let ch = 0; ch < buf.numberOfChannels; ch++) {
    chans.push(new Float32Array(buf.getChannelData(ch)));
  }
  return {
    numberOfChannels: buf.numberOfChannels,
    length: buf.length,
    sampleRate: buf.sampleRate,
    getChannelData: (ch: number) => chans[ch],
    duration: buf.length / buf.sampleRate,
  };
}

/** Build a def's chain into a real OfflineAudioContext and render. */
async function renderEffectOffline(
  input: AudioBuffer,
  def: AudioEffectDef,
  params: Record<string, any>,
  extraTailSec = 0
): Promise<AudioBuffer> {
  const sr = input.sampleRate;
  const totalSec = input.duration + extraTailSec;
  const channels = input.numberOfChannels;
  const length = Math.ceil(totalSec * sr);
  const ctx = new OfflineAudioContext(channels, length, sr);

  // Build the effect chain using the production compiler.
  const result = await compileClipEffects(ctx, [{ id: `e-${def.kind}`, kind: def.kind, params: { ...defaultAudioParams(def), ...params } }], { sourceBuffer: input });

  // Wire: source → chain.input, chain.output → destination.
  const src = ctx.createBufferSource();
  src.buffer = input;
  if (result.chain) {
    src.connect(result.chain.input);
    result.chain.output.connect(ctx.destination);
  } else {
    src.connect(ctx.destination);
  }
  src.start();
  return ctx.startRendering();
}

/** Audio Test API surface. */
export interface AudioTestApi {
  /** Returns the list of effect kinds that have full implementation status. */
  liveKinds(): string[];
  /** Build a fixture buffer in plain Float32Array form (works in any env). */
  loadFixture(kind: keyof typeof FIXTURES, opts?: Record<string, any>): FixtureBuffer;
  /** Convert a fixture/AudioBuffer to an AudioBuffer using the test AudioContext. */
  toAudioBuffer(fx: FixtureBuffer | AudioBuffer): AudioBuffer;
  /** Apply an effect to an input AudioBuffer offline; returns rendered AudioBuffer. */
  renderEffect(input: AudioBuffer, kind: string, params?: Record<string, any>, extraTailSec?: number): Promise<AudioBuffer>;
  /** Measure an AudioBuffer's full metric set. */
  getAudioMetrics(buf: AudioBuffer | FixtureBuffer): AudioMetrics;
  /** Convert an AudioBuffer back to a FixtureBuffer (Float32Array-backed). */
  fromAudioBuffer(buf: AudioBuffer): FixtureBuffer;
  /** Apply the time-stretch clip-transform to a source buffer. */
  applyTimeStretch(input: AudioBuffer, params: { speedPct: number; preservePitch: boolean; quality?: "draft" | "balanced" | "high" }): {
    source: AudioBuffer;
    durationSec: number;
    playbackRate: number;
    prerendered: boolean;
  };
  /** Apply BS.1770 / EBU R128 loudness normalization. */
  normalizeLoudness(input: AudioBuffer, opts: { targetLufs: number; truePeakCeiling: number }): {
    source: AudioBuffer;
    measuredInputLufs: number;
    measuredOutputLufs: number;
    outputTruePeakDbtp: number;
    appliedGainDb: number;
    iterations: number;
    limiterEngaged: boolean;
  };
  /** Read-only view of the effect defs (for status assertions). */
  effects: ReadonlyArray<{ kind: string; status: string; category: string; name: string }>;
}

let cachedCtx: BaseAudioContext | null = null;
function ensureCtx(): BaseAudioContext {
  if (cachedCtx) return cachedCtx;
  const Ctor: typeof AudioContext | undefined =
    typeof AudioContext !== "undefined"
      ? AudioContext
      : (typeof window !== "undefined" ? (window as any).AudioContext : undefined);
  if (!Ctor) throw new Error("AudioContext not available in this environment");
  cachedCtx = new Ctor({ latencyHint: "playback", sampleRate: 48000 });
  return cachedCtx;
}

export function createAudioTestApi(): AudioTestApi {
  return {
    liveKinds: () => AUDIO_EFFECTS.filter((e) => e.status === "production").map((e) => e.kind),
    loadFixture: (kind, opts = {}) => {
      const fn = FIXTURES[kind];
      if (!fn) throw new Error(`Unknown fixture: ${String(kind)}`);
      // FIXTURES values are functions; cast through unknown to satisfy the generic.
      return (fn as unknown as (o: any) => FixtureBuffer)(opts);
    },
    toAudioBuffer: (fx) => {
      if ("getChannelData" in (fx as any) && typeof (fx as any).sampleRate === "number" && (fx as any).numberOfChannels !== undefined) {
        // Already an AudioBuffer.
        if (typeof (fx as any).copyFromChannel === "function") return fx as AudioBuffer;
        return fixtureToAudioBuffer(ensureCtx(), fx as FixtureBuffer);
      }
      return fixtureToAudioBuffer(ensureCtx(), fx as FixtureBuffer);
    },
    renderEffect: async (input, kind, params = {}, extraTailSec = 0) => {
      const def = getAudioEffectDef(kind);
      if (!def) throw new Error(`Unknown effect kind: ${kind}`);
      return renderEffectOffline(input, def, params, extraTailSec);
    },
    getAudioMetrics: (buf) => {
      const fixture =
        buf instanceof AudioBuffer
          ? audioBufferToFixture(buf)
          : (buf as FixtureBuffer);
      const sr = fixture.sampleRate;
      const fakeBuffer = {
        numberOfChannels: fixture.numberOfChannels,
        length: fixture.length,
        sampleRate: sr,
        getChannelData: (ch: number) => fixture.getChannelData(ch),
      } as unknown as AudioBuffer;
      const peak = measurePeak(fakeBuffer);
      const tp = measureTruePeak(fakeBuffer);
      const rms = measureRms(fakeBuffer);
      const lufs = measureLufs(fakeBuffer, sr);
      const snr = measureSnr(fakeBuffer);
      const pitch = measurePitch(fakeBuffer);
      return {
        durationSec: measureDuration(fakeBuffer),
        peak: { linear: peak.peak, db: peak.peakDb, channelPeaks: peak.channelPeaks },
        truePeak: { linear: tp.peak, db: tp.peakDb, channelPeaks: tp.channelPeaks },
        rms: { linear: rms.rms, db: rms.rmsDb, channelRms: rms.channelRms },
        lufs: lufs.loudnessLufs,
        snr,
        pitch: { hz: pitch.hz, confidence: pitch.confidence },
      };
    },
    fromAudioBuffer: audioBufferToFixture,
    applyTimeStretch: (input, params) => applyTimeStretchToClip(input, params),
    normalizeLoudness: (input, opts) => {
      const r = normalizeLoudness(input, opts);
      return {
        source: r.output,
        measuredInputLufs: r.measuredInputLufs,
        measuredOutputLufs: r.measuredOutputLufs,
        outputTruePeakDbtp: r.outputTruePeakDbtp,
        appliedGainDb: r.appliedGainDb,
        iterations: r.iterations,
        limiterEngaged: r.limiterEngaged,
      };
    },
    effects: AUDIO_EFFECTS.map((e) => ({ kind: e.kind, status: e.status, category: e.category, name: e.name })),
  };
}

/** Mount the API on `window.__audioTest` for browser tests. Idempotent. */
export function mountAudioTestApi(): void {
  if (typeof window === "undefined") return;
  if ((window as any).__audioTest) return;
  (window as any).__audioTest = createAudioTestApi();
}
