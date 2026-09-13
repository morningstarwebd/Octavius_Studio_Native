"use client";

/**
 * audio-analysis-engine.ts — THE single source of audio measurement.
 *
 * Architecture (per the approved plan):
 *   AnalyserNode ──▶ AudioAnalysisEngine ──▶ AudioAnalysisFrame ──▶ any # of graphs
 *
 * Rules enforced here:
 *   1. The engine owns ALL analyser reads. Graph components MUST NOT call
 *      AnalyserNode methods directly — they receive an AudioAnalysisFrame.
 *   2. Exactly ONE requestAnimationFrame loop drives every subscriber, across
 *      every clipId. There is never one rAF per visible graph.
 *   3. Float32Array buffers are allocated ONCE per clip and REUSED every frame
 *      (no per-frame garbage / GC pressure).
 *   4. The frame is a MEASUREMENT of the real processed signal — nothing here
 *      is derived from effect parameters.
 *
 * The wet tap is post-complete-rack. We therefore label it "COMPLETE RACK" and
 * never attribute it to a single effect. True per-effect gain reduction / gate
 * state belongs in EffectTelemetry (future), NOT in this measured frame.
 */

import { previewAudioMixer } from "../audio/preview-mixer";

export interface AudioAnalysisFrame {
  /** Time-domain samples in [-1, 1]. Persistent buffer — draw synchronously in the listener. */
  dryWave: Float32Array | null;
  wetWave: Float32Array | null;
  /** Frequency magnitude in dB (getFloatFrequencyData). Persistent buffer. */
  drySpec: Float32Array | null;
  wetSpec: Float32Array | null;

  dryPeakDb: number | null;
  wetPeakDb: number | null;
  dryRmsDb: number | null;
  wetRmsDb: number | null;

  /**
   * Rough level difference between the complete-rack wet and the dry input.
   * Labeled ONLY as "rack level delta" — it is NOT compressor gain reduction.
   */
  dryWetLevelDeltaDb: number | null;

  // --- M2A: per-channel (stereo-field) measurement ---
  dryLWave: Float32Array | null;
  dryRWave: Float32Array | null;
  wetLWave: Float32Array | null;
  wetRWave: Float32Array | null;
  dryLRmsDb: number | null;
  dryRRmsDb: number | null;
  wetLRmsDb: number | null;
  wetRRmsDb: number | null;
  /** Inter-channel correlation (-1..1), from the post-rack wet signal. */
  correlation: number | null;
  /** Stereo width (0 = mono .. ~1 = wide), from the post-rack wet signal. */
  stereoWidth: number | null;

  sampleRate: number | null;
  /** Display range of the float-frequency data, from the analyser node. */
  minDb: number;
  maxDb: number;

  /** True when at least one tap shows actual signal above the noise floor. */
  hasSignal: boolean;
}

type Listener = (frame: AudioAnalysisFrame) => void;

interface ClipState {
  dryWave: Float32Array<ArrayBuffer> | null;
  wetWave: Float32Array<ArrayBuffer> | null;
  drySpec: Float32Array<ArrayBuffer> | null;
  wetSpec: Float32Array<ArrayBuffer> | null;
  dryLWave: Float32Array<ArrayBuffer> | null;
  dryRWave: Float32Array<ArrayBuffer> | null;
  wetLWave: Float32Array<ArrayBuffer> | null;
  wetRWave: Float32Array<ArrayBuffer> | null;
  fftSize: number;
  binCount: number;
  listeners: Set<Listener>;
  lastFrame: AudioAnalysisFrame;
}

interface TelemetryState {
  inputBuf: Float32Array<ArrayBuffer> | null;
  outputBuf: Float32Array<ArrayBuffer> | null;
  inputSpecBuf: Float32Array<ArrayBuffer> | null;
  outputSpecBuf: Float32Array<ArrayBuffer> | null;
  fftSize: number;
  binCount: number;
  listeners: Set<(t: EffectTelemetryFrame) => void>;
}

function emptyFrame(): AudioAnalysisFrame {
  return {
    dryWave: null,
    wetWave: null,
    drySpec: null,
    wetSpec: null,
    dryPeakDb: null,
    wetPeakDb: null,
    dryRmsDb: null,
    wetRmsDb: null,
    dryWetLevelDeltaDb: null,
    dryLWave: null,
    dryRWave: null,
    wetLWave: null,
    wetRWave: null,
    dryLRmsDb: null,
    dryRRmsDb: null,
    wetLRmsDb: null,
    wetRRmsDb: null,
    correlation: null,
    stereoWidth: null,
    sampleRate: null,
    minDb: -100,
    maxDb: -30,
    hasSignal: false,
  };
}

export interface EffectTelemetryFrame {
  /** Measured level at the effect's INPUT (dB RMS). */
  inputLevelDb: number | null;
  /** Measured level at the effect's OUTPUT (dB RMS). */
  outputLevelDb: number | null;
  /**
   * Measured level change ACROSS this effect's boundary (outputLevelDb minus
   * inputLevelDb; positive = quieter at output). It is a genuine, per-effect
   * measurement (isolated from the rest of the rack) but it is NOT necessarily
   * the processor's internal gain reduction — e.g. compressor makeup gain
   * offsets it. Use this as the generic "what did this effect's boundary do".
   */
  inputOutputDeltaDb: number | null;
  /**
   * TRUE gain reduction as exposed by a processor's own detector/gain-control
   * node. Reserved: only populated when an effect explicitly reports it. The
   * stock DynamicsCompressorNode does NOT expose this, so it is null for now.
   * Never synthesize this from parameters.
   */
  gainReductionDb: number | null;
  /** Actual measured time-domain signal ENTERING the effect (BEFORE). */
  beforeWave: Float32Array | null;
  /** Actual measured time-domain signal LEAVING the effect (AFTER). */
  afterWave: Float32Array | null;
  /** Measured magnitude spectrum (dB) ENTERING the effect (BEFORE). */
  beforeSpec: Float32Array | null;
  /** Measured magnitude spectrum (dB) LEAVING the effect (AFTER). */
  afterSpec: Float32Array | null;
  minDb: number;
  maxDb: number;
  sampleRate: number | null;
  hasSignal: boolean;
}

export function emptyTelemetry(): EffectTelemetryFrame {
  return {
    inputLevelDb: null,
    outputLevelDb: null,
    inputOutputDeltaDb: null,
    gainReductionDb: null,
    beforeWave: null,
    afterWave: null,
    beforeSpec: null,
    afterSpec: null,
    minDb: -100,
    maxDb: -30,
    sampleRate: null,
    hasSignal: false,
  };
}

function peakRms(arr: Float32Array): { peakDb: number; rmsDb: number } {
  let peak = 0;
  let sumSq = 0;
  for (let i = 0; i < arr.length; i++) {
    const v = arr[i];
    const a = v < 0 ? -v : v;
    if (a > peak) peak = a;
    sumSq += v * v;
  }
  const rms = Math.sqrt(sumSq / arr.length);
  const peakDb = peak > 0 ? 20 * Math.log10(peak) : -Infinity;
  const rmsDb = rms > 0 ? 20 * Math.log10(rms) : -Infinity;
  return { peakDb, rmsDb };
}

class AudioAnalysisEngine {
  private states = new Map<string, ClipState>();
  private telemetryStates = new Map<string, TelemetryState>();
  private raf = 0;
  private running = false;

  /** Subscribe a graph to a clip's measured frames. Returns an unsubscribe fn. */
  subscribe(clipId: string, cb: Listener): () => void {
    if (typeof window === "undefined") return () => undefined;
    let st = this.states.get(clipId);
    if (!st) {
      st = {
        dryWave: null,
        wetWave: null,
        drySpec: null,
        wetSpec: null,
        dryLWave: null,
        dryRWave: null,
        wetLWave: null,
        wetRWave: null,
        fftSize: 0,
        binCount: 0,
        listeners: new Set(),
        lastFrame: emptyFrame(),
      };
      this.states.set(clipId, st);
    }
    st.listeners.add(cb);
    // Paint immediately with the last known frame so there is no one-frame gap.
    cb(st.lastFrame);
    this.ensureRunning();
    return () => this.unsubscribe(clipId, cb);
  }

  /** Subscribe to a single effect's measured input/output telemetry. */
  subscribeEffectTelemetry(
    clipId: string,
    effectId: string,
    cb: (t: EffectTelemetryFrame) => void
  ): () => void {
    if (typeof window === "undefined") return () => undefined;
    const key = `${clipId}|${effectId}`;
    let st = this.telemetryStates.get(key);
    if (!st) {
      st = { inputBuf: null, outputBuf: null, inputSpecBuf: null, outputSpecBuf: null, fftSize: 0, binCount: 0, listeners: new Set() };
      this.telemetryStates.set(key, st);
    }
    st.listeners.add(cb);
    cb(emptyTelemetry());
    this.ensureRunning();
    return () => {
      const s = this.telemetryStates.get(key);
      if (!s) return;
      s.listeners.delete(cb);
      if (s.listeners.size === 0) this.telemetryStates.delete(key);
      if (this.states.size === 0 && this.telemetryStates.size === 0) this.stop();
    };
  }

  private unsubscribe(clipId: string, cb: Listener): void {
    const st = this.states.get(clipId);
    if (!st) return;
    st.listeners.delete(cb);
    if (st.listeners.size === 0) this.states.delete(clipId);
    if (this.states.size === 0 && this.telemetryStates.size === 0) this.stop();
  }

  private ensureRunning(): void {
    if (this.running) return;
    if (typeof requestAnimationFrame === "undefined") return;
    this.running = true;
    this.raf = requestAnimationFrame(this.tick);
  }

  private stop(): void {
    this.running = false;
    if (this.raf) cancelAnimationFrame(this.raf);
    this.raf = 0;
  }

  private tick = (): void => {
    if (!this.running) return;
    for (const [clipId, st] of this.states) this.sample(clipId, st);
    for (const [key, st] of this.telemetryStates) this.sampleTelemetry(key, st);
    if ((this.states.size > 0 || this.telemetryStates.size > 0) && typeof requestAnimationFrame !== "undefined") {
      this.raf = requestAnimationFrame(this.tick);
    } else {
      this.running = false;
    }
  };

  private sample(clipId: string, st: ClipState): void {
    const analysers = previewAudioMixer.getAnalysers(clipId);
    const frame = emptyFrame();
    if (!analysers || (!analysers.dry && !analysers.wet)) {
      st.lastFrame = frame;
      st.listeners.forEach((l) => l(frame));
      return;
    }

    const ref = (analysers.dry ?? analysers.wet)!;
    const fftSize = ref.fftSize;
    const binCount = ref.frequencyBinCount;

    // (Re)allocate persistent buffers ONLY when the size changes.
    if (!st.dryWave || st.fftSize !== fftSize) {
      st.dryWave = new Float32Array(fftSize);
      st.wetWave = new Float32Array(fftSize);
      st.drySpec = new Float32Array(binCount);
      st.wetSpec = new Float32Array(binCount);
      st.dryLWave = new Float32Array(fftSize);
      st.dryRWave = new Float32Array(fftSize);
      st.wetLWave = new Float32Array(fftSize);
      st.wetRWave = new Float32Array(fftSize);
      st.fftSize = fftSize;
      st.binCount = binCount;
    }

    frame.sampleRate = ref.context.sampleRate;
    frame.minDb = ref.minDecibels;
    frame.maxDb = ref.maxDecibels;

    let hasSignal = false;

    if (analysers.dry && st.dryWave && st.drySpec) {
      analysers.dry.getFloatTimeDomainData(st.dryWave);
      analysers.dry.getFloatFrequencyData(st.drySpec);
      const { peakDb, rmsDb } = peakRms(st.dryWave);
      frame.dryPeakDb = isFinite(peakDb) ? peakDb : null;
      frame.dryRmsDb = isFinite(rmsDb) ? rmsDb : null;
      if ((frame.dryPeakDb ?? -Infinity) > frame.minDb + 6) hasSignal = true;
    }
    if (analysers.wet && st.wetWave && st.wetSpec) {
      analysers.wet.getFloatTimeDomainData(st.wetWave);
      analysers.wet.getFloatFrequencyData(st.wetSpec);
      const { peakDb, rmsDb } = peakRms(st.wetWave);
      frame.wetPeakDb = isFinite(peakDb) ? peakDb : null;
      frame.wetRmsDb = isFinite(rmsDb) ? rmsDb : null;
      if ((frame.wetPeakDb ?? -Infinity) > frame.minDb + 6) hasSignal = true;
    }

    // Per-channel stereo-field taps (M2A).
    const readCh = (
      la: AnalyserNode | null,
      ra: AnalyserNode | null,
      lBuf: Float32Array<ArrayBuffer>,
      rBuf: Float32Array<ArrayBuffer>,
      side: "dry" | "wet"
    ) => {
      let lDb: number | null = null;
      let rDb: number | null = null;
      if (la) {
        la.getFloatTimeDomainData(lBuf);
        const { rmsDb } = peakRms(lBuf);
        lDb = isFinite(rmsDb) ? rmsDb : null;
      }
      if (ra) {
        ra.getFloatTimeDomainData(rBuf);
        const { rmsDb } = peakRms(rBuf);
        rDb = isFinite(rmsDb) ? rmsDb : null;
      }
      if (side === "dry") {
        frame.dryLRmsDb = lDb;
        frame.dryRRmsDb = rDb;
      } else {
        frame.wetLRmsDb = lDb;
        frame.wetRRmsDb = rDb;
      }
    };
    if (analysers.dryL && analysers.dryR && st.dryLWave && st.dryRWave) {
      readCh(analysers.dryL, analysers.dryR, st.dryLWave, st.dryRWave, "dry");
    }
    if (analysers.wetL && analysers.wetR && st.wetLWave && st.wetRWave) {
      readCh(analysers.wetL, analysers.wetR, st.wetLWave, st.wetRWave, "wet");
      // Correlation + stereo width from the wet (post-rack) stereo signal.
      let sumLR = 0, sumL2 = 0, sumR2 = 0, sumMid2 = 0, sumSide2 = 0;
      const n = st.wetLWave.length;
      for (let i = 0; i < n; i++) {
        const l = st.wetLWave[i];
        const r = st.wetRWave[i];
        sumLR += l * r;
        sumL2 += l * l;
        sumR2 += r * r;
        const mid = (l + r) * 0.5;
        const side = (l - r) * 0.5;
        sumMid2 += mid * mid;
        sumSide2 += side * side;
      }
      const normL = Math.sqrt(sumL2);
      const normR = Math.sqrt(sumR2);
      frame.correlation = normL > 1e-6 && normR > 1e-6 ? sumLR / (normL * normR) : 0;
      const midRms = Math.sqrt(sumMid2 / n);
      const sideRms = Math.sqrt(sumSide2 / n);
      const denom = midRms + sideRms;
      frame.stereoWidth = denom > 1e-9 ? sideRms / denom : 0;
    }

    frame.dryLWave = st.dryLWave;
    frame.dryRWave = st.dryRWave;
    frame.wetLWave = st.wetLWave;
    frame.wetRWave = st.wetRWave;
    frame.hasSignal = hasSignal;

    if (frame.dryRmsDb != null && frame.wetRmsDb != null) {
      frame.dryWetLevelDeltaDb = frame.dryRmsDb - frame.wetRmsDb;
    }

    st.lastFrame = frame;
    st.listeners.forEach((l) => l(frame));
  }

  private sampleTelemetry(key: string, st: TelemetryState): void {
    const [clipId, effectId] = key.split("|");
    const taps = previewAudioMixer.getEffectTelemetry(clipId, effectId);
    const frame = emptyTelemetry();
    if (taps && taps.input && taps.output) {
      const fft = taps.input.fftSize;
      const bin = taps.input.frequencyBinCount;
      if (!st.inputBuf || st.fftSize !== fft) {
        st.inputBuf = new Float32Array(fft);
        st.outputBuf = new Float32Array(fft);
        st.inputSpecBuf = new Float32Array(bin);
        st.outputSpecBuf = new Float32Array(bin);
        st.fftSize = fft;
        st.binCount = bin;
      }
      const ib = st.inputBuf as Float32Array<ArrayBuffer>;
      const ob = st.outputBuf as Float32Array<ArrayBuffer>;
      const isb = st.inputSpecBuf as Float32Array<ArrayBuffer>;
      const osb = st.outputSpecBuf as Float32Array<ArrayBuffer>;
      taps.input.getFloatTimeDomainData(ib);
      taps.output.getFloatTimeDomainData(ob);
      taps.input.getFloatFrequencyData(isb);
      taps.output.getFloatFrequencyData(osb);
      const inRms = peakRms(ib).rmsDb;
      const outRms = peakRms(ob).rmsDb;
      frame.inputLevelDb = isFinite(inRms) ? inRms : null;
      frame.outputLevelDb = isFinite(outRms) ? outRms : null;
      if (frame.inputLevelDb != null && frame.outputLevelDb != null) {
        frame.inputOutputDeltaDb = frame.outputLevelDb - frame.inputLevelDb;
      }
      // gainReductionDb stays null until a processor exposes its detector.
      frame.beforeWave = ib;
      frame.afterWave = ob;
      frame.beforeSpec = isb;
      frame.afterSpec = osb;
      frame.minDb = taps.input.minDecibels;
      frame.maxDb = taps.input.maxDecibels;
      frame.sampleRate = taps.input.context.sampleRate;
      frame.hasSignal = (frame.inputLevelDb ?? -Infinity) > -90;
    }
    st.listeners.forEach((l) => l(frame));
  }
}

export const audioAnalysisEngine = new AudioAnalysisEngine();
