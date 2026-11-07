"use client";

/**
 * audio-analysis-engine.ts — THE single source of audio measurement.
 *
 * Architecture (native-authority):
 *   Rust AudioSession::tap ──▶ AudioAnalysisEngine ──▶ AudioAnalysisFrame ──▶ graphs
 *
 * Rules enforced here:
 *   1. The engine owns ALL measurement reads. Graph components MUST NOT call
 *      any audio API directly — they receive an AudioAnalysisFrame.
 *   2. Exactly ONE requestAnimationFrame loop drives every subscriber, across
 *      every clipId. There is never one rAF per visible graph.
 *   3. The measurement is the NATIVE session mix (`octavius_audio_session_tap`):
 *      post-rack, post-fade, post-master-volume. TypeScript owns no Web Audio
 *      graph and creates no AudioContext / AnalyserNode anywhere.
 *   4. The frame is a MEASUREMENT of the real processed signal — nothing here
 *      is derived from effect parameters.
 *
 * The native tap is a MIX measurement: it has no pre-rack (dry) branch and no
 * per-effect boundary taps. Those fields stay `null` rather than being faked;
 * per-effect live telemetry is a documented native capability gap and is
 * reported through `onUnsupported`.
 */

import { isNativeShell } from "../bridge/native-event-bridge";
import { NativeAudioUnsupportedError } from "../bridge/native-audio-errors";
import {
  nativeAudioTransport,
  type NativeSessionTap,
  type NativeWaveColumn,
} from "../bridge/native-audio-transport";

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
   * The native tap exposes no dry branch, so this is null.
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
  listeners: Set<Listener>;
  lastFrame: AudioAnalysisFrame;
}

interface TelemetryState {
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

/** Native tap cadence. 20 Hz is smooth on screen and cheap on IPC. */
const TAP_INTERVAL_MS = 50;
const TAP_FRAMES = 2048;
const TAP_COLUMNS = 256;
const TAP_FFT = 1024;

function finiteOrNull(value: number | null | undefined): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** Interleave `[min,max]` columns into a drawable time-domain envelope. */
function columnsToWave(columns: NativeWaveColumn[] | null | undefined): Float32Array | null {
  if (!columns || columns.length === 0) return null;
  const out = new Float32Array(columns.length * 2);
  for (let i = 0; i < columns.length; i++) {
    out[i * 2] = columns[i][0];
    out[i * 2 + 1] = columns[i][1];
  }
  return out;
}

/** Map one native session tap into the UI frame contract. */
function frameFromTap(tap: NativeSessionTap): AudioAnalysisFrame {
  const wetL = columnsToWave(tap.left);
  const wetR = columnsToWave(tap.right);
  const wetSpec = tap.spectrumDb
    ? Float32Array.from(tap.spectrumDb, (db) => (Number.isFinite(db) ? db : -100))
    : null;
  return {
    // The native tap is the MIX (post-rack). There is no dry branch.
    dryWave: null,
    // A mono-summed envelope is the mix's visible waveform.
    wetWave: wetL ?? wetR,
    drySpec: null,
    wetSpec,
    dryPeakDb: null,
    wetPeakDb: finiteOrNull(tap.peakDb),
    dryRmsDb: null,
    wetRmsDb: finiteOrNull(tap.rmsDb),
    dryWetLevelDeltaDb: null,
    dryLWave: null,
    dryRWave: null,
    wetLWave: wetL,
    wetRWave: wetR,
    dryLRmsDb: null,
    dryRRmsDb: null,
    wetLRmsDb: finiteOrNull(tap.leftRmsDb),
    wetRRmsDb: finiteOrNull(tap.rightRmsDb),
    correlation: finiteOrNull(tap.correlation),
    stereoWidth: finiteOrNull(tap.stereoWidth),
    sampleRate: Number.isFinite(tap.sampleRate) ? tap.sampleRate : null,
    minDb: -100,
    maxDb: 0,
    hasSignal: tap.hasSignal,
  };
}

class AudioAnalysisEngine {
  private states = new Map<string, ClipState>();
  private telemetryStates = new Map<string, TelemetryState>();
  private raf = 0;
  private running = false;
  private lastTapAt = 0;
  private pendingTap = false;
  private reportedUnsupported = new Set<string>();

  /**
   * Receives documented native capability gaps (e.g. per-effect live
   * telemetry). Defaults to a single loud console report per code.
   */
  onUnsupported: (error: NativeAudioUnsupportedError) => void = (error) => {
    if (this.reportedUnsupported.has(error.code)) return;
    this.reportedUnsupported.add(error.code);
    console.warn(`[audio-analysis] ${error.code}: ${error.message}`);
  };

  private reportUnsupported(error: NativeAudioUnsupportedError): void {
    try {
      this.onUnsupported(error);
    } catch {
      /* never let reporting break metering */
    }
  }

  /** Subscribe a graph to a clip's measured frames. Returns an unsubscribe fn. */
  subscribe(clipId: string, cb: Listener): () => void {
    if (typeof window === "undefined") return () => undefined;
    let st = this.states.get(clipId);
    if (!st) {
      st = { listeners: new Set(), lastFrame: emptyFrame() };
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
      st = { listeners: new Set() };
      this.telemetryStates.set(key, st);
    }
    st.listeners.add(cb);
    cb(emptyTelemetry());
    // Per-effect boundary telemetry is not exposed by the native engine. This
    // is reported explicitly instead of being silently synthesized.
    this.reportUnsupported(
      new NativeAudioUnsupportedError(
        "live-telemetry",
        "per-effect live input/output telemetry is not exposed by the native audio engine"
      )
    );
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
    this.lastTapAt = 0;
    this.raf = requestAnimationFrame(this.tick);
  }

  private stop(): void {
    this.running = false;
    if (this.raf) cancelAnimationFrame(this.raf);
    this.raf = 0;
  }

  private tick = (): void => {
    if (!this.running) return;
    const now = typeof performance !== "undefined" ? performance.now() : Date.now();
    if (!this.pendingTap && now - this.lastTapAt >= TAP_INTERVAL_MS) {
      this.lastTapAt = now;
      void this.fetchTap();
    }
    // Telemetry has no native boundary tap; keep subscribers on the empty
    // frame so parameter-driven readouts remain stable.
    for (const st of this.telemetryStates.values()) {
      st.listeners.forEach((l) => l(emptyTelemetry()));
    }
    if (
      (this.states.size > 0 || this.telemetryStates.size > 0) &&
      typeof requestAnimationFrame !== "undefined"
    ) {
      this.raf = requestAnimationFrame(this.tick);
    } else {
      this.running = false;
    }
  };

  private async fetchTap(): Promise<void> {
    this.pendingTap = true;
    try {
      if (!isNativeShell()) {
        this.reportUnsupported(
          new NativeAudioUnsupportedError(
            "no-session",
            "live audio analysis requires the native Tauri audio session"
          )
        );
        this.emitFrame(emptyFrame());
        return;
      }
      const tap = await nativeAudioTransport.sessionTap({
        frames: TAP_FRAMES,
        columns: TAP_COLUMNS,
        fftSize: TAP_FFT,
      });
      if (!tap) {
        this.reportUnsupported(
          new NativeAudioUnsupportedError(
            "no-session",
            "no native audio session is active for live analysis"
          )
        );
        this.emitFrame(emptyFrame());
        return;
      }
      this.emitFrame(frameFromTap(tap));
    } catch (error) {
      this.reportUnsupported(
        error instanceof NativeAudioUnsupportedError
          ? error
          : new NativeAudioUnsupportedError(
              "no-session",
              `native audio tap failed: ${error instanceof Error ? error.message : String(error)}`
            )
      );
      this.emitFrame(emptyFrame());
    } finally {
      this.pendingTap = false;
    }
  }

  private emitFrame(frame: AudioAnalysisFrame): void {
    for (const st of this.states.values()) {
      st.lastFrame = frame;
      st.listeners.forEach((l) => l(frame));
    }
  }
}

export const audioAnalysisEngine = new AudioAnalysisEngine();