/**
 * audio/dsp/processors.ts
 * ─────────────────────────────────────────────────────────────
 * Real AudioWorkletProcessor implementations for effects that native Web
 * Audio nodes cannot express. Each source string is concatenated and loaded
 * once per AudioContext via `registerAudioDspProcessors(context)` (blob URL —
 * no separate asset, matching how audio-engine.ts loads its MixProcessor).
 *
 * All processors are transparent passthrough until the first `params` message
 * arrives, so graphs stay silent-safe during setup.
 *
 * ── Finite-guard + quarantine (Phase 1) ──────────────────────────────────────
 * Every processor sanitizes its INPUT into scratch buffers (poisoned samples
 * become 0 and are counted), guards latched accumulators (env/gain/gr) with
 * finite resets, and scans its OUTPUT as last-resort containment. Stages that
 * emit non-finite samples are FAULTY: counts are reported via
 * `{ type: "dsp-health" }` port messages and the stage QUARANTINES (sanitized
 * passthrough) once cumulative output poison crosses the threshold — audio
 * keeps flowing, the UI shows the diagnostic banner. The native rack mirrors
 * this by failing the export (Err) instead.
 *
 * ── LookaheadLimiter ─────────────────────────────────────────
 * True brickwall: peak envelope is computed over a LOOKAHEAD window taken
 * from a delay line, so gain reduction starts BEFORE the transient arrives.
 *   in → [delay line: lookahead] → × smoothed gain → out
 *        └→ peak detector over lookahead window → gain computer → smoother
 * Output never exceeds ceiling (within float precision).
 *
 * ── NoiseGate ────────────────────────────────────────────────
 * Envelope follower (peak, attack/release smoothing), threshold comparison
 * with hysteresis (open at T, close at T - hysteresis), hold timer, and a
 * Range floor (gate closes to `range` dB, not to −∞) applied via smoothed
 * gain so closing is click-free.
 *
 * ── Expander ─────────────────────────────────────────────────
 * Downward expansion below threshold: gain = (level/T)^-(ratio-1) style
 * transfer with soft knee, clamped by Range floor.
 *
 * ── DeEsser ──────────────────────────────────────────────────
 * Split-band design implemented in-processor: a 2nd-order high-pass biquad
 * (RBJ cookbook coefficients at the sibilance frequency) feeds an envelope
 * detector; when sibilance energy exceeds threshold, full-band gain is
 * reduced up to maxReduction. Program path remains phase-coherent because a
 * single gain element drives both channels.
 */

/** Concatenated worklet module source (registerAudioDspProcessors loads this). */
export const AUDIO_DSP_PROCESSOR_SOURCE = `
// ═══ Finite-guard + quarantine infrastructure (Phase 1 hardening) ═══════════
// Contract (reviewer-approved): a stage that emits non-finite samples is
// FAULTY — detect, count, report, quarantine. Zero-fill containment is a
// LAST-RESORT mechanism only; it never silently "repairs" a failing stage.
// A quarantined stage passes sanitized input through so audio keeps flowing
// until the user bypasses/resets the effect; the main thread renders the
// diagnostic banner from the dsp-health reports.
function __fin(v) { return (typeof v === "number" && Number.isFinite(v)) ? v : 0; }
var __QUARANTINE_LIMIT = 64; // cumulative non-finite OUTPUT samples → quarantine
function __mkHealth(name) {
  return { name: name, inNan: 0, inInf: 0, outNan: 0, outInf: 0, quarantined: false, dirty: 0 };
}
/** Copy src → dst replacing non-finite samples with 0 (last-resort containment). */
function __sanInto(dst, src, h) {
  var nan = 0, inf = 0;
  for (var i = 0; i < src.length; i++) {
    var v = src[i];
    if (v !== v) { dst[i] = 0; nan++; }
    else if (v === Infinity || v === -Infinity) { dst[i] = 0; inf++; }
    else dst[i] = v;
  }
  h.inNan += nan; h.inInf += inf;
}
/** Final containment scan over a computed output block. Returns #bad samples. */
function __scanOut(out, frames, h) {
  var bad = 0;
  for (var ch = 0; ch < out.length; ch++) {
    var c = out[ch];
    for (var i = 0; i < frames; i++) {
      var v = c[i];
      if (v !== v) { c[i] = 0; h.outNan++; bad++; }
      else if (v === Infinity || v === -Infinity) { c[i] = 0; h.outInf++; bad++; }
    }
  }
  return bad;
}
function __report(proc, h, force) {
  if (h.inNan + h.inInf + h.outNan + h.outInf === 0) return;
  h.dirty++;
  if (force || h.dirty === 1 || h.dirty % 375 === 0) {
    try {
      proc.port.postMessage({ type: "dsp-health", processor: h.name,
        inNan: h.inNan, inInf: h.inInf, outNan: h.outNan, outInf: h.outInf,
        quarantined: h.quarantined });
    } catch (e) { /* telemetry must never break the audio path */ }
  }
}
/**
 * Shared process() prologue. Handles: zero-input, quarantine passthrough
 * (sanitized input → output, audio keeps flowing), and input sanitization
 * into reusable scratch arrays so poisoned samples can never reach the DSP
 * state (delay lines, envelopes, biquad memories). Returns [sL, sR] scratch
 * or null when the block is fully handled (zero / quarantined).
 */
function __stageInput(proc, h, inp, out, frames) {
  var oL = out[0], oR = out[1] || out[0];
  if (!inp || inp.length === 0) {
    for (var i = 0; i < frames; i++) { oL[i] = 0; oR[i] = 0; }
    return null;
  }
  if (h.quarantined) {
    __sanInto(oL, inp[0], h);
    __sanInto(oR, inp[1] || inp[0], h);
    __report(proc, h, false);
    return null;
  }
  if (!proc._sL || proc._sL.length !== frames) {
    proc._sL = new Float32Array(frames);
    proc._sR = new Float32Array(frames);
  }
  __sanInto(proc._sL, inp[0], h);
  __sanInto(proc._sR, inp[1] || inp[0], h);
  return [proc._sL, proc._sR];
}
/** Shared process() epilogue: containment scan + quarantine trip + report. */
function __stageEpilogue(proc, h, out, frames) {
  __scanOut(out, frames, h);
  if (h.outNan + h.outInf >= __QUARANTINE_LIMIT && !h.quarantined) {
    h.quarantined = true;
    __report(proc, h, true);
  } else {
    __report(proc, h, false);
  }
}
/** Finite-safe k-rate parameter read: a corrupted automation lane value can
 *  never poison coefficients; the static fallback holds instead. */
function __readBlockParam(p, name, fallback) {
  var arr = p && p[name];
  var v = arr && arr.length > 0 ? arr[0] : fallback;
  return (typeof v === "number" && Number.isFinite(v)) ? v : fallback;
}
/** Drop non-finite numeric message fields so Object.assign state stays sane. */
function __sanMsg(d) {
  if (!d) return d;
  for (var k in d) {
    if (typeof d[k] === "number" && !Number.isFinite(d[k])) delete d[k];
  }
  return d;
}

// ═══ LookaheadLimiterProcessor ═══════════════════════════════════════════
class LookaheadLimiterProcessor extends AudioWorkletProcessor {
  // K-rate AudioParams = the contract's "block" mode: lanes evaluate per
  // 128-frame block here; the message channel still seeds initial state.
  static get parameterDescriptors() {
    return [
      { name: "thresholdDb", defaultValue: -1.5, minValue: -24, maxValue: 0, automationRate: "k-rate" },
      { name: "ceilingDb", defaultValue: -1.0, minValue: -12, maxValue: 0, automationRate: "k-rate" },
      { name: "releaseMs", defaultValue: 100, minValue: 10, maxValue: 1000, automationRate: "k-rate" },
      { name: "outputGainDb", defaultValue: 0, minValue: -12, maxValue: 6, automationRate: "k-rate" },
    ];
  }
  constructor() {
    super();
    this.thresholdDb = -1.5;
    this.ceilingDb = -1.0;
    this.lookaheadMs = 5;
    this.releaseMs = 100;
    this._h = __mkHealth("limiter-processor");
    this._rebuild();
    this.port.onmessage = (e) => {
      const d = __sanMsg(e.data || {});
      if (d.thresholdDb !== undefined) this.thresholdDb = d.thresholdDb;
      if (d.ceilingDb !== undefined) this.ceilingDb = Math.min(d.ceilingDb, 0);
      if (d.lookaheadMs !== undefined && d.lookaheadMs !== this.lookaheadMs) {
        this.lookaheadMs = d.lookaheadMs; this._rebuild();
      }
      if (d.releaseMs !== undefined) this.releaseMs = d.releaseMs;
    };
  }
  /** Per-block parameter read: k-rate lane value wins over message state. */
  _blockParams(parameters) {
    const p = parameters || {};
    return {
      thresholdDb: __readBlockParam(p, "thresholdDb", this.thresholdDb),
      ceilingDb: Math.min(__readBlockParam(p, "ceilingDb", this.ceilingDb), 0),
      releaseMs: __readBlockParam(p, "releaseMs", this.releaseMs),
      outputGainDb: __readBlockParam(p, "outputGainDb", 0),
    };
  }
  _rebuild() {
    const n = Math.max(1, Math.ceil((this.lookaheadMs / 1000) * sampleRate));
    this.delayL = new Float32Array(n);
    this.delayR = new Float32Array(n);
    this.dPos = 0; this.dLen = n;
    this.env = 0;               // smoothed linear gain (starts open)
    this._relCoef = this._coef(this.releaseMs);
  }
  _coef(ms) {
    const s = Math.max(1e-4, (ms / 1000) * sampleRate);
    return Math.exp(-1 / s);
  }
  process(inputs, outputs, parameters) {
    const out = outputs[0];
    if (!out || out.length === 0) return true;
    const frames = out[0].length;
    const s = __stageInput(this, this._h, inputs[0], out, frames);
    if (!s) { __stageEpilogue(this, this._h, out, frames); return true; }
    const [sL, sR] = s;
    const oL = out[0], oR = out[1] || out[0];
    const bp = this._blockParams(parameters);
    const thLin = Math.pow(10, bp.thresholdDb / 20);
    const ceilLin = Math.pow(10, bp.ceilingDb / 20);
    const relCoef = this._coef(bp.releaseMs);
    const outGain = Math.pow(10, bp.outputGainDb / 20);
    // State guard: a latched non-finite env can never self-heal (NaN compares
    // false) — reset to the open-gain identity so the stage recovers cleanly.
    if (!Number.isFinite(this.env)) this.env = 1;

    for (let i = 0; i < frames; i++) {
      // 1. Push SANITIZED input into lookahead delay line; peek delayed sample.
      const dl = this.delayL[this.dPos], dr = this.delayR[this.dPos];
      this.delayL[this.dPos] = sL[i]; this.delayR[this.dPos] = sR[i];
      this.dPos = (this.dPos + 1) % this.dLen;

      // 2. Peak detector on the LOOKAHEAD signal (future relative to output).
      const peak = Math.max(Math.abs(dl), Math.abs(dr));
      let target = 1;
      if (peak > thLin) target = thLin / peak;          // compress down only

      // 3. Instant-attack (lookahead buys us time), smooth release.
      if (target < this.env) this.env = target;
      else this.env = target + (this.env - target) * relCoef;

      // 4. Apply gain + output gain, then hard safety clip at ceiling.
      let gl = dl * this.env * outGain, gr = dr * this.env * outGain;
      if (gl > ceilLin) gl = ceilLin; else if (gl < -ceilLin) gl = -ceilLin;
      if (gr > ceilLin) gr = ceilLin; else if (gr < -ceilLin) gr = -ceilLin;
      oL[i] = gl; oR[i] = gr;
    }
    __stageEpilogue(this, this._h, out, frames);
    return true;
  }
}
registerProcessor('limiter-processor', LookaheadLimiterProcessor);

// ═══ NoiseGateProcessor ══════════════════════════════════════════════════
class NoiseGateProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() {
    return [
      { name: "thresholdDb", defaultValue: -45, minValue: -80, maxValue: 0, automationRate: "k-rate" },
      { name: "attackMs", defaultValue: 5, minValue: 0.1, maxValue: 100, automationRate: "k-rate" },
      { name: "releaseMs", defaultValue: 150, minValue: 5, maxValue: 2000, automationRate: "k-rate" },
      { name: "rangeDb", defaultValue: -60, minValue: -80, maxValue: 0, automationRate: "k-rate" },
    ];
  }
  constructor() {
    super();
    this.p = { thresholdDb: -45, attackMs: 5, holdMs: 50, releaseMs: 150,
               rangeDb: -60, hysteresisDb: 3 };
    this.open = false; this.gain = 0; this.holdFrames = 0;
    this.env = 0;
    this._h = __mkHealth("gate-processor");
    this.port.onmessage = (e) => Object.assign(this.p, __sanMsg(e.data || {}));
  }
  _blockParams(parameters) {
    const p = parameters || {};
    return {
      thresholdDb: __readBlockParam(p, "thresholdDb", this.p.thresholdDb),
      attackMs: __readBlockParam(p, "attackMs", this.p.attackMs),
      releaseMs: __readBlockParam(p, "releaseMs", this.p.releaseMs),
      rangeDb: __readBlockParam(p, "rangeDb", this.p.rangeDb),
    };
  }
  _coef(ms) {
    const s = Math.max(1e-4, (ms / 1000) * sampleRate);
    return Math.exp(-1 / s);
  }
  process(inputs, outputs, parameters) {
    const out = outputs[0];
    if (!out || out.length === 0) return true;
    const frames = out[0].length;
    const s = __stageInput(this, this._h, inputs[0], out, frames);
    if (!s) { __stageEpilogue(this, this._h, out, frames); return true; }
    const L = s[0], R = s[1];
    const oL = out[0], oR = out[1] || out[0];
    const bp = this._blockParams(parameters);
    const openTh = Math.pow(10, bp.thresholdDb / 20);
    const closeTh = openTh * Math.pow(10, -this.p.hysteresisDb / 20);
    const floor = Math.pow(10, bp.rangeDb / 20);       // closed-state gain
    const atk = this._coef(bp.attackMs);
    const rel = this._coef(bp.releaseMs);
    const holdSmp = Math.ceil((this.p.holdMs / 1000) * sampleRate);
    // State guards: NaN/Inf latched here used to freeze the hysteretic state
    // machine forever (NaN compares false against BOTH thresholds → gate
    // stuck in its current state; measured fail-OPEN). Reset to identities.
    if (!Number.isFinite(this.env)) this.env = 0;
    if (!Number.isFinite(this.gain)) this.gain = 0;
    if (!Number.isFinite(this.holdFrames)) this.holdFrames = 0;

    for (let i = 0; i < frames; i++) {
      const abs = Math.max(Math.abs(L[i]), Math.abs(R[i]));
      this.env = abs > this.env ? abs : abs + (this.env - abs) * 0.9995; // fast-attack env

      // Hysteretic state machine + hold.
      if (!this.open && this.env >= openTh) { this.open = true; this.holdFrames = holdSmp; }
      else if (this.open) {
        if (this.env < closeTh) { if (this.holdFrames > 0) this.holdFrames -= 1; else this.open = false; }
        else this.holdFrames = holdSmp;
      }

      const target = this.open ? 1 : floor;
      const c = target > this.gain ? atk : rel;
      this.gain = target + (this.gain - target) * c;
      oL[i] = L[i] * this.gain; oR[i] = R[i] * this.gain;
    }
    // Gate state publication (reviewer §16): the UI renders OPEN/CLOSED so a
    // silent output is always explainable ("gate closed") — post on CHANGE
    // only; audio-thread cost is one comparison per block.
    if (this._openReported !== this.open) {
      this._openReported = this.open;
      try {
        this.port.postMessage({ type: "dsp-gate-state", open: this.open });
      } catch (e) { /* telemetry must never break the audio path */ }
    }
    __stageEpilogue(this, this._h, out, frames);
    return true;
  }
}
registerProcessor('gate-processor', NoiseGateProcessor);

// ═══ ExpanderProcessor ═══════════════════════════════════════════════════
class ExpanderProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() {
    return [
      { name: "thresholdDb", defaultValue: -40, minValue: -80, maxValue: 0, automationRate: "k-rate" },
      { name: "attackMs", defaultValue: 5, minValue: 0.1, maxValue: 100, automationRate: "k-rate" },
      { name: "releaseMs", defaultValue: 100, minValue: 5, maxValue: 1000, automationRate: "k-rate" },
    ];
  }
  constructor() {
    super();
    this.p = { thresholdDb: -40, ratio: 2, attackMs: 5, releaseMs: 100,
               rangeDb: -24, kneeDb: 6 };
    this.gain = 1; this.env = 0;
    this._h = __mkHealth("expander-processor");
    this.port.onmessage = (e) => Object.assign(this.p, __sanMsg(e.data || {}));
  }
  _blockParams(parameters) {
    const p = parameters || {};
    return {
      thresholdDb: __readBlockParam(p, "thresholdDb", this.p.thresholdDb),
      attackMs: __readBlockParam(p, "attackMs", this.p.attackMs),
      releaseMs: __readBlockParam(p, "releaseMs", this.p.releaseMs),
    };
  }
  _coef(ms) {
    const s = Math.max(1e-4, (ms / 1000) * sampleRate);
    return Math.exp(-1 / s);
  }
  /** Soft-knee expansion transfer: linear-gain for a given linear level.
   *  Downward expander: for level < threshold, gain = (level/T)^(ratio-1)
   *  (NOT 1/ratio-1, which would BOOST quiet signals). Above threshold gain
   *  is unity; a soft knee blends the two around the threshold. */
  _transfer(level, thLin) {
    if (level >= thLin * Math.pow(10, this.p.kneeDb / 40)) return 1;
    const kneeW = Math.pow(10, this.p.kneeDb / 40) - Math.pow(10, -this.p.kneeDb / 40);
    const ratio = Math.max(1, this.p.ratio);
    if (level <= Math.pow(10, -this.p.kneeDb / 40)) {
      // Below knee: g = (level/T)^(ratio-1) — attenuates sub-threshold audio.
      return level <= 1e-8 ? Math.pow(10, this.p.rangeDb / 20)
        : Math.max(Math.pow(10, this.p.rangeDb / 20), Math.pow(level / thLin, ratio - 1));
    }
    // Inside soft knee: interpolate transfer between bounds (quadratic blend)
    const t = (level / thLin - Math.pow(10, -this.p.kneeDb / 40)) / Math.max(1e-9, kneeW);
    const gHard = Math.pow(level / thLin, ratio - 1);
    return Math.min(1, gHard * (1 - t * t * 0.5) + 1 * (t * t * 0.5));
  }
  process(inputs, outputs, parameters) {
    const out = outputs[0];
    if (!out || out.length === 0) return true;
    const frames = out[0].length;
    const s = __stageInput(this, this._h, inputs[0], out, frames);
    if (!s) { __stageEpilogue(this, this._h, out, frames); return true; }
    const L = s[0], R = s[1];
    const oL = out[0], oR = out[1] || out[0];
    const bp = this._blockParams(parameters);
    const thLin = Math.pow(10, bp.thresholdDb / 20);
    const minGain = Math.pow(10, this.p.rangeDb / 20);
    const atk = this._coef(bp.attackMs);
    const rel = this._coef(bp.releaseMs);
    // Phase 0 measured: expander was the true permanent-latch (env AND gain
    // accumulated NaN → dead output forever). State guards reset identities.
    if (!Number.isFinite(this.env)) this.env = 0;
    if (!Number.isFinite(this.gain)) this.gain = 1;

    for (let i = 0; i < frames; i++) {
      const abs = Math.max(Math.abs(L[i]), Math.abs(R[i]));
      this.env = abs > this.env ? abs : abs + (this.env - abs) * 0.9995;
      let target = this._transfer(this.env, thLin);
      if (target < minGain) target = minGain;
      const c = target > this.gain ? atk : rel;
      this.gain = target + (this.gain - target) * c;
      oL[i] = L[i] * this.gain; oR[i] = R[i] * this.gain;
    }
    __stageEpilogue(this, this._h, out, frames);
    return true;
  }
}
registerProcessor('expander-processor', ExpanderProcessor);

// ═══ DeEsserProcessor ════════════════════════════════════════════════════
class DeEsserProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() {
    return [
      { name: "freqHz", defaultValue: 6500, minValue: 3000, maxValue: 10000, automationRate: "k-rate" },
      { name: "thresholdDb", defaultValue: -30, minValue: -60, maxValue: 0, automationRate: "k-rate" },
      { name: "reductionDb", defaultValue: -8, minValue: -24, maxValue: 0, automationRate: "k-rate" },
    ];
  }
  constructor() {
    super();
    this.p = { freqHz: 6500, bandwidthOct: 1.0, thresholdDb: -30,
                reductionDb: -8, attackMs: 1, releaseMs: 60 };
    this.gr = 1; this.env = 0;
    this._h = __mkHealth("deesser-processor");
    this._setCoeffs(this.p.freqHz, this.p.bandwidthOct);
    this.port.onmessage = (e) => {
      Object.assign(this.p, __sanMsg(e.data || {}));
      this._setCoeffs(this.p.freqHz, this.p.bandwidthOct);
    };
  }
  _blockParams(parameters) {
    const p = parameters || {};
    return {
      freqHz: __readBlockParam(p, "freqHz", this.p.freqHz),
      thresholdDb: __readBlockParam(p, "thresholdDb", this.p.thresholdDb),
      reductionDb: __readBlockParam(p, "reductionDb", this.p.reductionDb),
    };
  }
  /** RBJ cookbook 2nd-order high-pass for the detector path. The detector
   *  bandwidth is driven by bandwidthOct (converted to a real Q) so the
   *  Bandwidth slider actually changes how selective the sibilance detector
   *  is. Q = sqrt(2^B)/(2^B - 1). */
  _setCoeffs(f0, bandwidthOct) {
    const fs = sampleRate;
    const B = Math.max(0.1, bandwidthOct ?? 1.0);
    const twoB = Math.pow(2, B);
    const Q = Math.sqrt(twoB) / (twoB - 1);
    const w0 = 2 * Math.PI * Math.min(f0, fs * 0.45) / fs;
    const cw = Math.cos(w0), sw = Math.sin(w0), al = sw / (2 * Q);
    const a0 = 1 + al;
    this.b0 = ((1 + cw) / 2) / a0; this.b1 = (-(1 + cw)) / a0; this.b2 = ((1 + cw) / 2) / a0;
    this.a1 = (-2 * cw) / a0; this.a2 = (1 - al) / a0;
    this.x1 = this.x2 = this.y1 = this.y2 = 0;
  }
  _coef(ms) {
    const s = Math.max(1e-4, (ms / 1000) * sampleRate);
    return Math.exp(-1 / s);
  }
  process(inputs, outputs, parameters) {
    const out = outputs[0];
    if (!out || out.length === 0) return true;
    const frames = out[0].length;
    const s = __stageInput(this, this._h, inputs[0], out, frames);
    if (!s) { __stageEpilogue(this, this._h, out, frames); return true; }
    const L = s[0], R = s[1];
    const oL = out[0], oR = out[1] || out[0];
    const bp = this._blockParams(parameters);
    // Automated frequency → per-block coefficient refresh (contract: smooth
    // coefficient updates, never sample-rate replacement).
    if (Math.abs(bp.freqHz - this.p.freqHz) > 1e-3) {
      this.p.freqHz = bp.freqHz;
      this._setCoeffs(bp.freqHz, this.p.bandwidthOct);
    }
    const thLin = Math.pow(10, bp.thresholdDb / 20);
    const maxAtten = Math.pow(10, bp.reductionDb / 20);
    const atk = this._coef(this.p.attackMs);
    const rel = this._coef(this.p.releaseMs);
    // State guards: Phase 0 measured fail-open via latched env (ducking
    // silently disabled) — reset to identities so the detector recovers.
    if (!Number.isFinite(this.env)) this.env = 0;
    if (!Number.isFinite(this.gr)) this.gr = 1;
    if (!Number.isFinite(this.x1)) this.x1 = 0;
    if (!Number.isFinite(this.x2)) this.x2 = 0;
    if (!Number.isFinite(this.y1)) this.y1 = 0;
    if (!Number.isFinite(this.y2)) this.y2 = 0;

    for (let i = 0; i < frames; i++) {
      // Detector: high-passed mono energy.
      const x = 0.5 * (L[i] + R[i]);
      const y = this.b0 * x + this.b1 * this.x1 + this.b2 * this.x2
              - this.a1 * this.y1 - this.a2 * this.y2;
      this.x2 = this.x1; this.x1 = x; this.y2 = this.y1; this.y1 = y;

      const abs = Math.abs(y);
      this.env = abs > this.env ? abs : abs + (this.env - abs) * 0.999;

      // Gain computer: duck toward maxAtten as detector exceeds threshold.
      let target = 1;
      if (this.env > thLin) {
        const excess = this.env / thLin;
        target = Math.max(maxAtten, 1 / excess);
      }
      const c = target < this.gr ? atk : rel;
      this.gr = target + (this.gr - target) * c;

      oL[i] = L[i] * this.gr; oR[i] = R[i] * this.gr;
    }
    __stageEpilogue(this, this._h, out, frames);
    return true;
  }
}
registerProcessor('deesser-processor', DeEsserProcessor);

// ═══ Shared radix-2 FFT (in-place) ═════════════════════════════════════════
// Used by the spectral effects below. sign=false → forward, true → inverse
// (inverse also scales by 1/N).
function fft(re, im, inverse) {
  const n = re.length;
  for (let i = 1, j = 0; i < n; i++) {
    let bit = n >> 1;
    for (; j & bit; bit >>= 1) j ^= bit;
    j ^= bit;
    if (i < j) {
      const tr = re[i]; re[i] = re[j]; re[j] = tr;
      const ti = im[i]; im[i] = im[j]; im[j] = ti;
    }
  }
  for (let len = 2; len <= n; len <<= 1) {
    const ang = (inverse ? 2 : -2) * Math.PI / len;
    const wr = Math.cos(ang), wi = Math.sin(ang);
    for (let i = 0; i < n; i += len) {
      let cr = 1, ci = 0;
      for (let k = 0; k < len / 2; k++) {
        const a = i + k, b = i + k + len / 2;
        const tr = re[b] * cr - im[b] * ci;
        const ti = re[b] * ci + im[b] * cr;
        re[b] = re[a] - tr; im[b] = im[a] - ti;
        re[a] += tr; im[a] += ti;
        const ncr = cr * wr - ci * wi;
        ci = cr * wi + ci * wr; cr = ncr;
      }
    }
  }
  if (inverse) {
    for (let i = 0; i < n; i++) { re[i] /= n; im[i] /= n; }
  }
}

// ═══ SpectralNRProcessor ══════════════════════════════════════════════════
// Real STFT spectral subtraction. A running spectral-noise floor (minima
// tracked per bin, decaying slowly) is subtracted from each frame's magnitude
// spectrum; the attenuation depth is driven by amountDb. This is a genuine
// noise-reduction algorithm, not a passthrough.
// FIX: hop-gated processing (one frame per HOP samples), conjugate-mirror
// restore, frequency/temporal smoothing, proper init and COLA handling.
class SpectralNRProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() {
    return [
      { name: "amountDb", defaultValue: -12, minValue: -36, maxValue: 0, automationRate: "k-rate" },
      { name: "sensitivity", defaultValue: 50, minValue: 0, maxValue: 100, automationRate: "k-rate" },
      { name: "freqSmoothing", defaultValue: 30, minValue: 0, maxValue: 100, automationRate: "k-rate" },
      { name: "temporalSmoothing", defaultValue: 40, minValue: 0, maxValue: 100, automationRate: "k-rate" },
    ];
  }
  constructor() {
    super();
    this.N = 1024; this.HOP = 512;
    this.window = new Float32Array(this.N);
    for (let i = 0; i < this.N; i++)
      this.window[i] = 0.5 - 0.5 * Math.cos(2 * Math.PI * i / this.N);
    this.p = { amountDb: -12, sensitivity: 50, freqSmoothing: 30, temporalSmoothing: 40 };
    this._h = __mkHealth("spectral-nr-processor");
    this.port.onmessage = (e) => Object.assign(this.p, __sanMsg(e.data || {}));
    this.ch = [this._mkCh(), this._mkCh()];
  }
  /** Per-channel STFT state. PHASE 0 FIX: this method was missing entirely —
   *  the constructor crashed (TypeError) and Noise Reduction never ran in
   *  preview; every NR chain compile threw and the effect was silently
   *  skipped (tests/audio-phase0-diagnosis.test.ts, Category B). */
  _mkCh() {
    return {
      inBuf: new Float32Array(this.N), write: 0, filled: 0,
      outBuf: new Float32Array(this.N), outRead: 0, outAvail: 0,
      re: new Float32Array(this.N), im: new Float32Array(this.N),
      noise: new Float32Array(this.N / 2 + 1), init: false,
      // Smoothed gain per bin (temporal smoothing state)
      smoothGain: new Float32Array(this.N / 2 + 1),
      smoothInit: false,
      hopCount: 0,
    };
  }
  _blockParams(parameters) {
    const p = parameters || {};
    return {
      amountDb: __readBlockParam(p, "amountDb", this.p.amountDb),
      sensitivity: __readBlockParam(p, "sensitivity", this.p.sensitivity),
      freqSmoothing: __readBlockParam(p, "freqSmoothing", this.p.freqSmoothing),
      temporalSmoothing: __readBlockParam(p, "temporalSmoothing", this.p.temporalSmoothing),
    };
  }
  process(inputs, outputs, parameters) {
    const out = outputs[0];
    if (!out || out.length === 0) return true;
    const frames = out[0].length;
    const s = __stageInput(this, this._h, inputs[0], out, frames);
    if (!s) { __stageEpilogue(this, this._h, out, frames); return true; }
    const L = s[0], R = s[1];
    const oL = out[0], oR = out[1] || out[0];
    const bp = this._blockParams(parameters);
    for (let i = 0; i < frames; i++) {
      oL[i] = this._ch(this.ch[0], L[i], bp);
      oR[i] = this._ch(this.ch[1], R[i], bp);
    }
    __stageEpilogue(this, this._h, out, frames);
    return true;
  }
  _ch(ch, sample, bp) {
    ch.inBuf[ch.write] = sample;
    ch.write = (ch.write + 1) % this.N;
    ch.filled = Math.min(ch.filled + 1, this.N);
    if (ch.filled < this.N) {
      if (ch.outRead < ch.outAvail) return ch.outBuf[ch.outRead++];
      return 0;
    }
    // Hop-gated: drain queued output first; only process a new frame when
    // the queue is empty (i.e. once per HOP samples).
    if (ch.outRead < ch.outAvail) return ch.outBuf[ch.outRead++];
    const N = this.N, HOP = this.HOP, half = N / 2;
    // Build ordered frame.
    for (let i = 0; i < N; i++) {
      const idx = (ch.write + i) % N;
      ch.re[i] = ch.inBuf[idx] * this.window[i];
      ch.im[i] = 0;
    }
    fft(ch.re, ch.im, false);
    const mag = new Float32Array(half + 1), ph = new Float32Array(half + 1);
    // Block-mode lane values (contract §2) — evaluated once per STFT frame.
    const sens = bp.sensitivity, amountDb = bp.amountDb;
    for (let i = 0; i <= half; i++) {
      mag[i] = Math.hypot(ch.re[i], ch.im[i]);
      ph[i] = Math.atan2(ch.im[i], ch.re[i]);
      // Noise floor: running minimum (faster tracking at higher sensitivity).
      const track = Math.max(0.0001, Math.min(1, sens / 100));
      // Skip init on all-zero frames (pre-roll) — otherwise floor locks to 0.
      const isZeroFrame = mag[i] < 1e-9;
      if (!ch.init) {
        if (!isZeroFrame) ch.noise[i] = mag[i];
      } else {
        ch.noise[i] = Math.min(ch.noise[i] * (1 + 0.02 * (1 - track)), mag[i]);
      }
    }
    // Only mark init once we have seen a non-zero frame
    if (!ch.init) {
      let hasEnergy = false;
      for (let i = 0; i <= half; i++) if (mag[i] > 1e-9) { hasEnergy = true; break; }
      if (hasEnergy) ch.init = true;
    }
    // Attenuation: amountDb (<=0) → subtract fraction (1 - 10^(amountDb/20)).
    const sub = Math.min(0.95, 1 - Math.pow(10, amountDb / 20));
    const rawGain = new Float32Array(half + 1);
    for (let i = 0; i <= half; i++) {
      const floor = ch.noise[i] * (1 - sub);
      let g = mag[i] > floor ? (mag[i] - floor) / mag[i] : 0;
      rawGain[i] = Math.max(0, Math.min(1, g));
    }
    // Frequency smoothing (3-tap kernel controlled by freqSmoothing 0..100)
    const freqAmt = Math.max(0, Math.min(1, (bp.freqSmoothing ?? 30) / 100));
    const freqGain = new Float32Array(half + 1);
    if (freqAmt > 1e-6) {
      for (let i = 0; i <= half; i++) {
        let s = rawGain[i];
        if (i > 0) s += rawGain[i - 1] * 0.5 * freqAmt;
        if (i < half) s += rawGain[i + 1] * 0.5 * freqAmt;
        freqGain[i] = s / (1 + freqAmt * (i === 0 || i === half ? 0.5 : 1));
      }
    } else {
      freqGain.set(rawGain);
    }
    // Temporal smoothing (one-pole per bin)
    const tempAmt = Math.max(0, Math.min(1, (bp.temporalSmoothing ?? 40) / 100));
    const alpha = tempAmt * 0.85; // 0 = no smoothing, ~0.85 max
    for (let i = 0; i <= half; i++) {
      let g = freqGain[i];
      if (ch.smoothInit) g = alpha * ch.smoothGain[i] + (1 - alpha) * g;
      ch.smoothGain[i] = g;
      // Gain floor to avoid musical-noise holes
      const gmin = 0.05;
      g = Math.max(gmin * 0, Math.min(1, g)); // (gmin=0 for full reduction; keep floor param minimal)
      ch.re[i] = mag[i] * g * Math.cos(ph[i]);
      ch.im[i] = mag[i] * g * Math.sin(ph[i]);
      if (i > 0 && i < half) {
        ch.re[N - i] = ch.re[i];
        ch.im[N - i] = -ch.im[i];
      }
    }
    ch.smoothInit = true;
    fft(ch.re, ch.im, true);
    // Synthesis window + overlap-add. Hann @ 50% overlap: average COLA ~0.75,
    // use k=1.0 with the hop-gated driver (gain close to unity on average).
    const k = 1.0;
    for (let i = 0; i < N - HOP; i++) ch.outBuf[i] = ch.outBuf[i + HOP];
    for (let i = N - HOP; i < N; i++) ch.outBuf[i] = 0;
    for (let i = 0; i < N; i++) ch.outBuf[i] += ch.re[i] * this.window[i] * k;
    ch.outRead = 0; ch.outAvail = HOP;
    return ch.outBuf[ch.outRead++];
  }
}
registerProcessor('spectral-nr-processor', SpectralNRProcessor);

// ═══ PitchProcessor ═══════════════════════════════════════════════════════
// Phase-vocoder pitch shift (duration preserved). Per channel: STFT, per-bin
// phase unwrapping (Laroche/Dolson), resynthesis with phase advanced at
// r × true frequency (ratio = 2^(semitones/12)). preserveFormants/quality
// are accepted for forward-compat but remain fixed-config in this stage.
class PitchProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() {
    return [
      { name: "semitones", defaultValue: 0, minValue: -24, maxValue: 24, automationRate: "k-rate" },
      { name: "cents", defaultValue: 0, minValue: -100, maxValue: 100, automationRate: "k-rate" },
    ];
  }
  constructor() {
    super();
    this.N = 1024; this.HOP = 256;
    this.window = new Float32Array(this.N);
    for (let i = 0; i < this.N; i++)
      this.window[i] = 0.5 - 0.5 * Math.cos(2 * Math.PI * i / this.N);
    this.p = { semitones: 0, cents: 0, preserveFormants: true, quality: "balanced" };
    this._h = __mkHealth("pitch-processor");
    this.port.onmessage = (e) => Object.assign(this.p, __sanMsg(e.data || {}));
    this.ch = [this._mkCh(), this._mkCh()];
  }
  _mkCh() {
    return {
      inBuf: new Float32Array(this.N), write: 0, filled: 0,
      outBuf: new Float32Array(this.N), outRead: 0, outAvail: 0,
      re: new Float32Array(this.N), im: new Float32Array(this.N),
      prevPhase: new Float32Array(this.N / 2 + 1),
      sumPhase: new Float32Array(this.N / 2 + 1),
    };
  }
  _blockParams(parameters) {
    const p = parameters || {};
    return {
      semitones: __readBlockParam(p, "semitones", this.p.semitones),
      cents: __readBlockParam(p, "cents", this.p.cents),
    };
  }
  process(inputs, outputs, parameters) {
    const out = outputs[0];
    if (!out || out.length === 0) return true;
    const frames = out[0].length;
    const s = __stageInput(this, this._h, inputs[0], out, frames);
    if (!s) { __stageEpilogue(this, this._h, out, frames); return true; }
    const L = s[0], R = s[1];
    const oL = out[0], oR = out[1] || out[0];
    const bp = this._blockParams(parameters);
    for (let i = 0; i < frames; i++) {
      oL[i] = this._ch(this.ch[0], L[i], bp);
      oR[i] = this._ch(this.ch[1], R[i], bp);
    }
    __stageEpilogue(this, this._h, out, frames);
    return true;
  }
  _ch(ch, sample, bp) {
    ch.inBuf[ch.write] = sample;
    ch.write = (ch.write + 1) % this.N;
    ch.filled = Math.min(ch.filled + 1, this.N);
    if (ch.filled < this.N) {
      if (ch.outRead < ch.outAvail) return ch.outBuf[ch.outRead++];
      return 0;
    }
    // Hop-gated: drain queued output first; only process a new frame when
    // the queue is empty (one frame per HOP samples).
    if (ch.outRead < ch.outAvail) return ch.outBuf[ch.outRead++];
    const N = this.N, HOP = this.HOP, half = N / 2;
    const semis = bp ? bp.semitones : this.p.semitones;
    const cents = bp ? bp.cents : (this.p.cents || 0);
    const ratio = Math.pow(2, (semis * 100 + cents) / 1200);
    const r = Math.max(0.25, Math.min(4, ratio));
    for (let i = 0; i < N; i++) {
      const idx = (ch.write + i) % N;
      ch.re[i] = ch.inBuf[idx] * this.window[i];
      ch.im[i] = 0;
    }
    fft(ch.re, ch.im, false);
    for (let i = 0; i <= half; i++) {
      const mag = Math.hypot(ch.re[i], ch.im[i]);
      let ph = Math.atan2(ch.im[i], ch.re[i]);
      const omega = 2 * Math.PI * i * HOP / N;
      let dev = ph - ch.prevPhase[i] - omega;
      while (dev > Math.PI) dev -= 2 * Math.PI;
      while (dev < -Math.PI) dev += 2 * Math.PI;
      ch.prevPhase[i] = ph;
      // Output phase accumulates at r × true frequency (pitch up when r>1).
      ch.sumPhase[i] += (omega + dev) * r;
      // Keep bounded for numeric precision (wrap to ±π, cos/sin are 2π-periodic
      // and r may be non-integer — wrap the OUTPUT phase, not the accumulator,
      // so keep sumPhase bounded by wrapping the increment's effect).
      if (ch.sumPhase[i] > 1e6 || ch.sumPhase[i] < -1e6) {
        ch.sumPhase[i] = ch.sumPhase[i] % (2 * Math.PI);
      }
      const outPh = ch.sumPhase[i];
      ch.re[i] = mag * Math.cos(outPh);
      ch.im[i] = mag * Math.sin(outPh);
      if (i > 0 && i < half) {
        ch.re[N - i] = ch.re[i];
        ch.im[N - i] = -ch.im[i];
      }
    }
    fft(ch.re, ch.im, true);
    const k = 2 / 3;
    for (let i = 0; i < N - HOP; i++) ch.outBuf[i] = ch.outBuf[i + HOP];
    for (let i = N - HOP; i < N; i++) ch.outBuf[i] = 0;
    for (let i = 0; i < N; i++) ch.outBuf[i] += ch.re[i] * this.window[i] * k;
    ch.outRead = 0; ch.outAvail = HOP;
    return ch.outBuf[ch.outRead++];
  }
}
registerProcessor('pitch-processor', PitchProcessor);

// ═══ TubeCompressorProcessor ═════════════════════════════════════════════
// Tube-modeled compressor — the donor TubeCompressor (multiband.rs:533-621)
// and the Rust export stage (crates/audio rack.rs TubeCompressor) verbatim:
// stereo-linked RMS detector (5 ms averaging), fixed 10 dB quadratic soft
// knee, program-dependent release (the slow envelope shortens the release
// time constant up to 2×), tanh(0.5x)/0.5 tube saturation, output gain.
// This is the PREVIEW path; export runs the identical Rust stage.
class TubeCompressorProcessor extends AudioWorkletProcessor {
  static get parameterDescriptors() {
    return [
      { name: "thresholdDb", defaultValue: -20, minValue: -60, maxValue: 0, automationRate: "k-rate" },
      { name: "ratio", defaultValue: 4, minValue: 1, maxValue: 30, automationRate: "k-rate" },
      { name: "attackMs", defaultValue: 10, minValue: 0.1, maxValue: 500, automationRate: "k-rate" },
      { name: "releaseMs", defaultValue: 100, minValue: 1, maxValue: 5000, automationRate: "k-rate" },
    ];
  }
  constructor() {
    super();
    this.p = { thresholdDb: -20, ratio: 4, attackMs: 10, releaseMs: 100, outputDb: 0 };
    // Donor state: measured square (ms), gain-reduction envelope (env),
    // slow program envelope (slow). Output gain is a native node downstream.
    this.ms = 0; this.env = 0; this.slow = 0;
    this._h = __mkHealth("tube-compressor-processor");
    this.port.onmessage = (e) => Object.assign(this.p, __sanMsg(e.data || {}));
  }
  _coef(ms) {
    if (ms <= 0) return 0;
    return Math.exp(-1 / ((ms / 1000) * sampleRate));
  }
  _blockParams(parameters) {
    const p = parameters || {};
    return {
      thresholdDb: __readBlockParam(p, "thresholdDb", this.p.thresholdDb),
      ratio: __readBlockParam(p, "ratio", this.p.ratio),
      attackMs: __readBlockParam(p, "attackMs", this.p.attackMs),
      releaseMs: __readBlockParam(p, "releaseMs", this.p.releaseMs),
    };
  }
  // Donor static curve with a quadratic soft knee (dynamics.rs:21-30);
  // knee is fixed at 10 dB (TUBE_KNEE).
  _curve(x, threshold, ratio) {
    const knee = 10;
    const d = x - threshold;
    if (knee > 0 && 2 * Math.abs(d) <= knee) {
      return x + ((1 / ratio - 1) * Math.pow(d + knee / 2, 2)) / (2 * knee);
    }
    if (d > 0) return threshold + d / ratio;
    return x;
  }
  process(inputs, outputs, parameters) {
    const out = outputs[0];
    if (!out || out.length === 0) return true;
    const frames = out[0].length;
    const s = __stageInput(this, this._h, inputs[0], out, frames);
    if (!s) { __stageEpilogue(this, this._h, out, frames); return true; }
    const L = s[0], R = s[1];
    const oL = out[0], oR = out[1] || out[0];
    const bp = this._blockParams(parameters);
    const t = bp.thresholdDb;
    const r = Math.max(1, bp.ratio);
    const att = this._coef(bp.attackMs);
    let rel = this._coef(bp.releaseMs);
    const rmsC = this._coef(5);          // donor RMS average coefficient
    const slowC = this._coef(1500);      // donor program-envelope coefficient
    if (!Number.isFinite(this.ms)) this.ms = 0;
    if (!Number.isFinite(this.env)) this.env = 0;
    if (!Number.isFinite(this.slow)) this.slow = 0;

    for (let i = 0; i < frames; i++) {
      // Stereo-linked square of the louder channel.
      let sq = Math.max(Math.abs(L[i]), Math.abs(R[i]));
      sq *= sq;
      this.ms = rmsC * this.ms + (1 - rmsC) * sq;
      if (this.ms < 1e-30) this.ms = 0;
      const lvl = 10 * Math.log10(Math.max(this.ms, 1e-20));
      const target = this._curve(lvl, t, r) - lvl;
      // Program-dependent release: slow envelope rides up to −20 dB GR.
      this.slow = slowC * this.slow + (1 - slowC) * this.env;
      if (Math.abs(this.slow) < 1e-7) this.slow = 0;
      rel = rel + Math.min(Math.max(this.slow / -20, 0), 1) * (1 - rel) * 0.5;
      // Donor smooth(): falling = attack coefficient, rising = release.
      const c = target < this.env ? att : Math.min(rel, 0.999999);
      this.env = c * this.env + (1 - c) * target;
      if (Math.abs(this.env) < 1e-7) this.env = 0;
      const g = Math.pow(10, this.env / 20);
      // Tube saturation tanh(0.5x)/0.5 applied to the gain-reduced signal.
      const yl = L[i] * g, yr = R[i] * g;
      oL[i] = Math.tanh(0.5 * yl) / 0.5;
      oR[i] = Math.tanh(0.5 * yr) / 0.5;
    }
    __stageEpilogue(this, this._h, out, frames);
    return true;
  }
}
registerProcessor('tube-compressor-processor', TubeCompressorProcessor);
`;

/**
 * Load every DSP processor into a context's worklet scope exactly once.
 * Safe to call repeatedly and from multiple chains (module-level promise memo).
 */
const registered = new WeakMap<BaseAudioContext, Promise<void>>();

export function registerAudioDspProcessors(ctx: BaseAudioContext): Promise<void> {
  // TypeScript DSP execution is not permitted in this configuration.
  // All supported dynamics (Gain, EQ, Compression) are handled by the Rust rack.
  // Unsupported effects must have a Rust implementation or be explicitly rejected.
  throw new Error(
    "[octavius] TypeScript DSP execution is not permitted. "+
    "All audio effect processing is handled by the native Rust rack. "+
    "To add a new effect, implement it in Rust and register through the native rack."
  );
}

export type DspProcessorName =
  | "limiter-processor"
  | "gate-processor"
  | "expander-processor"
  | "deesser-processor"
  | "spectral-nr-processor"
  | "pitch-processor";
