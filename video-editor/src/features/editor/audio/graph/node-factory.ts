/**
 * audio/graph/node-factory.ts
 * ─────────────────────────────────────────────────────────────
 * Maps declarative AudioNodeSpecs onto REAL Web Audio nodes.
 *
 * This is the ONLY place that knows how spec conventions become native
 * behavior:
 *   - waveshaper `curve` name → generated Float32Array (7 modes)
 *   - convolver IR params     → synthesized impulse response buffer
 *   - oscillator `phaseDeg`   → delayed start (L/R LFO phase offset)
 *   - worklet                 → registered DSP processors (dsp/processors.ts)
 *
 * Everything else is a direct native mapping.
 */

import { registerAudioDspProcessors } from "../dsp/processors";
import { emitDspHealth, emitGateState } from "../diagnostics";

// ─── Waveshaper curve generators ─────────────────────────────────────────────

export type SaturationCurveName =
  | "soft-clip"
  | "tube"
  | "tape"
  | "overdrive"
  | "hard-clip"
  | "foldback"
  | "bit-crush";

/**
 * Build a WaveShaperNode curve for the given mode.
 * All curves map [-1,1] → [-1,1] with drive scaling input first:
 *   y = f(clamp(x * (1 + drive*DRIVE_K)))
 */
export function buildSaturationCurve(
  mode: SaturationCurveName,
  drive: number,
  bias: number,
  samples = 4096
): Float32Array {
  const curve = new Float32Array(samples);
  const d = 1 + Math.max(0, Math.min(1, drive)) * 9; // 1× … 10× input scale
  const b = Math.max(-0.5, Math.min(0.5, bias));
  for (let i = 0; i < samples; i++) {
    const x = (i / (samples - 1)) * 2 - 1;
    const xd = x * d + b; // biased, driven input
    let y: number;
    switch (mode) {
      case "soft-clip":
        y = Math.tanh(xd);
        break;
      case "tube": {
        // Asymmetric transfer — even harmonics (single-ended triode feel).
        const s = xd >= 0 ? Math.tanh(xd) : Math.tanh(xd) * 0.72;
        y = s;
        break;
      }
      case "tape":
        // Soft saturation + gentle high-frequency roll via compression curve.
        y = Math.atan(xd * 1.6) / Math.atan(1.6);
        break;
      case "overdrive":
        y = Math.tanh(xd * 0.6) / Math.tanh(0.6);
        break;
      case "hard-clip":
        y = Math.max(-1, Math.min(1, xd));
        break;
      case "foldback": {
        // Fold values beyond ±1 back into range (triangle-wave folding).
        let v = xd;
        while (v > 1 || v < -1) {
          if (v > 1) v = 2 - v;
          else if (v < -1) v = -2 - v;
        }
        y = v;
        break;
      }
      case "bit-crush": {
        // Quantize to ~5 effective bits scaled by drive (drive crushes more).
        const levels = Math.max(3, Math.round(31 - drive * 26));
        y = Math.round((Math.max(-1, Math.min(1, x)) * levels) / 2) / (levels / 2);
        continue; // bit-crush ignores drive pre-scaling by design
      }
      default:
        y = Math.tanh(xd);
    }
    curve[i] = Math.max(-1, Math.min(1, y));
  }
  return curve;
}

// ─── Convolver IR synthesis ──────────────────────────────────────────────────

const ROOM_PRESETS: Record<string, { decay: number; preDelaySec: number }> = {
  room: { decay: 0.6, preDelaySec: 0.008 },
  studio: { decay: 0.35, preDelaySec: 0.004 },
  chamber: { decay: 1.1, preDelaySec: 0.015 },
  hall: { decay: 2.4, preDelaySec: 0.028 },
  cathedral: { decay: 5.5, preDelaySec: 0.05 },
  plate: { decay: 1.8, preDelaySec: 0.001 },
};

/**
 * Synthesize a stereo exponential-decay noise IR. Damping progressively
 * low-passes the tail (air absorption). Deterministic seed so preview and
 * offline renders produce IDENTICAL reverb — critical for parity.
 */
export function buildImpulseResponse(
  ctx: BaseAudioContext,
  roomSize: string,
  decaySec: number,
  damping: number,
  sampleRate?: number
): AudioBuffer {
  const sr = sampleRate ?? ctx.sampleRate;
  const preset = ROOM_PRESETS[roomSize] ?? ROOM_PRESETS.room;
  const seconds = Math.max(0.05, Math.min(8, decaySec || preset.decay));
  // The convolver IR holds ONLY the decay tail. Pre-delay is applied by a
  // dedicated DelayNode in the reverb chain (audio-effects.ts), so we must NOT
  // also bake silence into the IR — that would double the pre-delay.
  const len = Math.max(1, Math.floor(sr * seconds));
  const ir = ctx.createBuffer(2, len, sr);

  // xorshift deterministic PRNG — same IR every render.
  let seed = 0x9e3779b9 ^ len;
  const rand = () => {
    seed ^= seed << 13; seed ^= seed >>> 17; seed ^= seed << 5;
    return ((seed >>> 0) / 4294967295) * 2 - 1;
  };

  const dampCoef = 1 - Math.max(0, Math.min(1, damping)) * 0.85; // one-pole LP state
  for (let ch = 0; ch < 2; ch++) {
    const data = ir.getChannelData(ch);
    let lp = 0;
    for (let i = 0; i < len; i++) {
      const t = i / len;
      const env = Math.pow(1 - t, 2.2); // exponential-ish decay
      const n = rand();
      lp += dampCoef * (n - lp);       // damping filter on tail
      data[i] = (n * 0.4 + lp * 0.6) * env;
    }
  }
  return ir;
}

// ─── Node factory ────────────────────────────────────────────────────────────

export interface CreateNodeResult {
  node: AudioNode;
  /** Extra latency introduced by this node, in samples. */
  latencySamples: number;
}

/** True when the context's worklet scope already has our processors. */
async function ensureWorklets(ctx: BaseAudioContext): Promise<void> {
  await registerAudioDspProcessors(ctx);
}

export async function createAudioNode(
  ctx: BaseAudioContext,
  spec: import("./types").AudioNodeSpec
): Promise<CreateNodeResult> {
  const params = spec.params ?? {};
  const num = (k: string, fb: number) =>
    typeof params[k] === "number" ? (params[k] as number) : fb;

  switch (spec.type) {
    case "gain": {
      const g = ctx.createGain();
      g.gain.value = num("gain", 1);
      // Optional channel-count forcing: "explicit" mode + speakers up/downmix
      // (e.g. the unlinked-gain mono→stereo upmix stage). No-op when absent.
      if (params.channelCountMode !== undefined || params.channelInterpretation !== undefined) {
        if (typeof params.channelCount === "number") g.channelCount = params.channelCount;
        if (typeof params.channelCountMode === "string") {
          g.channelCountMode = params.channelCountMode as ChannelCountMode;
        }
        if (typeof params.channelInterpretation === "string") {
          g.channelInterpretation = params.channelInterpretation as ChannelInterpretation;
        }
      }
      return { node: g, latencySamples: 0 };
    }
    case "biquad": {
      const f = ctx.createBiquadFilter();
      const type = String(params.type ?? "peaking");
      if (
        ["lowpass", "highpass", "bandpass", "lowshelf", "highshelf", "peaking", "notch", "allpass"].includes(type)
      ) {
        f.type = type as BiquadFilterType;
      }
      // Sample-rate-aware clamp: no biquad may target beyond 45% of Nyquist
      // (de-hum notches, swept phaser/chorus/flanger stages, shelf tops, etc.).
      const nyq = ctx.sampleRate / 2;
      f.frequency.value = Math.max(20, Math.min(nyq * 0.45, num("frequency", 1000)));
      // Q is ignored by shelf filters natively; gain only applies to shelves/peaking.
      f.Q.value = num("Q", 1);
      f.gain.value = num("gain", 0);
      return { node: f, latencySamples: 0 };
    }
    case "dynamics-compressor": {
      const c = ctx.createDynamicsCompressor();
      c.threshold.value = num("threshold", -24);
      c.knee.value = num("knee", 30);
      c.ratio.value = num("ratio", 12);
      c.attack.value = Math.max(0, num("attack", 0.003));
      c.release.value = Math.max(0.01, num("release", 0.25));
      return { node: c, latencySamples: 0 };
    }
    case "delay": {
      const maxSec = Math.max(0.05, num("maxDelayTime", 2));
      const d = ctx.createDelay(maxSec);
      d.delayTime.value = Math.max(0, Math.min(maxSec, num("delayTime", 0.25)));
      return { node: d, latencySamples: 0 };
    }
    case "oscillator": {
      const o = ctx.createOscillator();
      o.type = (params.type as OscillatorType) || "sine";
      o.frequency.value = num("frequency", 1);
      const phaseDeg = num("phaseDeg", 0);
      // Phase offset for continuous LFOs = delayed start at matching phase.
      const period = 1 / Math.max(1e-6, o.frequency.value);
      const startAt = ctx.currentTime + ((phaseDeg % 360) / 360) * period;
      try {
        o.start(startAt);
      } catch {
        o.start();
      }
      return { node: o, latencySamples: 0 };
    }
    case "waveshaper": {
      const ws = ctx.createWaveShaper();
      const mode = String(params.curve ?? "soft-clip") as SaturationCurveName;
      ws.curve = new Float32Array(
        buildSaturationCurve(mode, num("drive", 0.2), num("bias", 0))
      );
      ws.oversample = "4x";
      return { node: ws, latencySamples: 0 };
    }
    case "convolver": {
      const cv = ctx.createConvolver();
      cv.normalize = true;
      cv.buffer = buildImpulseResponse(
        ctx,
        String(params.irRoomSize ?? "room"),
        num("irDecaySec", 1.8),
        num("irDamping", 0.4),
        ctx.sampleRate
      );
      return { node: cv, latencySamples: 0 };
    }
    case "stereo-panner": {
      const p = ctx.createStereoPanner();
      p.pan.value = Math.max(-1, Math.min(1, num("pan", 0)));
      return { node: p, latencySamples: 0 };
    }
    case "channel-splitter": {
      return { node: ctx.createChannelSplitter(2), latencySamples: 0 };
    }
    case "channel-merger": {
      return { node: ctx.createChannelMerger(2), latencySamples: 0 };
    }
    case "worklet": {
      await ensureWorklets(ctx);
      const processor = String(params.processor ?? "");
      const w = new AudioWorkletNode(ctx, processor, {
        numberOfInputs: 1,
        numberOfOutputs: 1,
        outputChannelCount: [2],
      });
      // Health attribution: compileClipEffects tags worklet specs with the
      // effect instance id so dsp-health reports name the guilty effect.
      const effectId = typeof params.__effectId === "string" ? params.__effectId : undefined;
      // Forward all non-`processor` params as initial state.
      const init: Record<string, unknown> = { ...params };
      delete init.processor;
      delete init.__effectId;
      w.port.postMessage(init);
      // Forward dsp-health reports (finite-guard/quarantine telemetry) to the
      // main-thread diagnostics registry — this is what powers the UI banner.
      w.port.onmessage = (e: MessageEvent) => {
        const d = e.data as Record<string, unknown> | null;
        if (d && d.type === "dsp-health") {
          emitDspHealth({
            processor: String(d.processor ?? processor),
            effectId,
            inNan: Number(d.inNan ?? 0),
            inInf: Number(d.inInf ?? 0),
            outNan: Number(d.outNan ?? 0),
            outInf: Number(d.outInf ?? 0),
            quarantined: Boolean(d.quarantined),
            at: Date.now(),
          });
        } else if (d && d.type === "dsp-gate-state") {
          emitGateState({ effectId, open: Boolean(d.open), at: Date.now() });
        }
      };
      // Arm declared k-rate AudioParams from the spec params. Without this,
      // an un-automated k-rate param would read its DESCRIPTOR default and
      // silently override the message state (contract §4: runners bind
      // static config into the DSP, always).
      const wp = (w as unknown as { parameters?: Map<string, AudioParam> }).parameters;
      if (wp) {
        for (const [name, value] of Object.entries(init)) {
          if (typeof value !== "number" || !Number.isFinite(value)) continue;
          const p = wp.get(name);
          if (p) p.value = value;
        }
      }
      // Lookahead limiter reports its delay for A/V sync compensation.
      const latency =
        processor === "limiter-processor"
          ? Math.ceil(((num("lookaheadMs", 5) / 1000) * ctx.sampleRate))
          : 0;
      return { node: w as unknown as AudioNode, latencySamples: latency };
    }
    default:
      throw new Error(`[audio-graph] Unknown node type: "${spec.type}"`);
  }
}
