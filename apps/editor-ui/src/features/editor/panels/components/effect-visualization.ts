/**
 * panels/components/effect-visualization.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Phase 6 (Audacity model, reviewer-approved): the effect-level visualization
 * contract is NARROWED to four shared graph components plus numeric states.
 * Only FOUR graphs exist:
 *
 *   A. eqCurve        — Parametric EQ (full), Bass & Treble (compact)
 *   B. dynamicsCurve  — Compressor / Limiter / Gate / Expander
 *   C. localWaveform  — De-Click (contextual zoomed region)
 *   D. spectralPreview— Noise Reduction (collapsed), spectrum-analyzer
 *
 * Everything else is `numeric` (parameter/measurement readouts, no canvas) or
 * `null` (controls only — Reverb, Delay, etc.). `numeric` and `null` are
 * visualization STATES, not graph components.
 *
 * Graphs compute ONLY through audio/dsp/math.ts (the UI never owns DSP math).
 */

import type { AudioAnalysisFrame } from "../audio-analysis-engine";

export type EffectVisualization =
  | { type: "eqCurve"; variant: "full" | "compact" }
  | { type: "dynamicsCurve"; /** Attach the post-effect static waveform under the transfer curve (user directive: compressor). */ withWaveform?: boolean }
  | { type: "localWaveform" }
  | { type: "spectralPreview"; collapsed: boolean }
  /** Live dB meter (peak/RMS bars) — amplify/gain measurement. */
  | { type: "levelMeter" }
  /**
   * Whole-clip POST-EFFECT waveform, re-rendered as params change.
   * `chain: "full"` renders the clip's ENTIRE live rack (e.g. Gain → Normalize)
   * so the graph shows the true current status of the audio (user directive for
   * normalize / loudness-normalize); absent → single-effect render (compressor).
   */
  | { type: "staticWaveform"; chain?: "single" | "full" }
  | { type: "numeric"; rows: NumericRowSpec[] }
  | null;

/** A numeric readout row. `frameKey` selects a MEASURED value from the live
 *  analysis frame; `paramKey` selects a parameter value; `harmonics` derives
 *  the de-hum notch list (baseFreq × 1..N, the ACTUAL notches in the chain);
 *  `requiredGain` derives target − measured (the gain Normalize WANTS to
 *  apply, before boost/cut clamping — honest UI: Applied may differ);
 *  text rows are static. */
export interface NumericRowSpec {
  label: string;
  source:
    | { kind: "param"; key: string; unit?: string; transform?: "db" | "pct" | "raw" }
    | { kind: "frame"; key: "dryPeakDb" | "wetPeakDb" | "dryWetDeltaDb" | "wetRmsDb" }
    | { kind: "requiredGain" }
    | { kind: "harmonics" }
    | { kind: "text"; value: string };
  /** Optional formatting hint. */
  format?: "db" | "dbfs" | "lufs" | "dbtp" | "hz" | "pct" | "raw" | "hzList";
}

const V = <T,>(v: T): EffectVisualization => v as unknown as EffectVisualization;

/**
 * The per-effect visualization mapping (frozen table, reviewer §17).
 */
export function effectVisualization(kind: string): EffectVisualization {
  switch (kind) {
    // A. EQ curve — the one effect family where a big graph is justified.
    case "parametric-eq":
      return V({ type: "eqCurve", variant: "full" });
    case "bass-treble":
      return V({ type: "eqCurve", variant: "compact" });

    // B. Shared dynamics transfer curve + live GR/state.
    //    Compressor additionally carries the post-effect static waveform
    //    (user directive) — one card, transfer curve on top, waveform under.
    case "compressor":
      return V({ type: "dynamicsCurve", withWaveform: true });
    case "limiter":
    case "noise-gate":
    case "expander":
      return V({ type: "dynamicsCurve" });

    // C. Local waveform — only where the waveform itself explains the effect.
    case "de-click":
      return V({ type: "localWaveform" });

    // D. Spectral preview — collapsed by default.
    case "noise-reduction":
      return V({ type: "spectralPreview", collapsed: true });
    case "spectrum-analyzer":
      return V({ type: "spectralPreview", collapsed: false });

    // Live dB meter (user directive: replace the numeric card with a real
    // meter; Mono/Stereo toggle lives in the MeterGraph component itself).
    case "amplify-gain":
      return V({ type: "levelMeter" });
    // Whole-clip post-effect waveform over the FULL live rack (user directive:
    // normalize/loudness-normalize show the CURRENT status of the audio — a
    // Gain applied before Normalize must visibly change the graph). Graph-only:
    // the numeric card was replaced by this static snapshot per user decision.
    case "normalize":
    case "loudness-normalize":
      return V({ type: "staticWaveform", chain: "full" });
    case "de-hum":
      return V({
        type: "numeric",
        rows: [
          { label: "Frequency", source: { kind: "param", key: "baseFreq" }, format: "hz" },
          { label: "Harmonics", source: { kind: "param", key: "harmonics" }, format: "raw" },
          { label: "Reduction", source: { kind: "param", key: "reductionDb", unit: "dB" }, format: "db" },
          { label: "Detected", source: { kind: "harmonics" }, format: "hzList" },
        ],
      });
    case "de-esser":
      return V({
        type: "numeric",
        rows: [
          { label: "Sibilance Frequency", source: { kind: "param", key: "freqHz", unit: "Hz" }, format: "hz" },
          { label: "Max Reduction", source: { kind: "param", key: "reductionDb", unit: "dB" }, format: "db" },
        ],
      });
    case "stereo-tools":
      return V({
        type: "numeric",
        rows: [
          { label: "Width", source: { kind: "param", key: "widthPct", unit: "%" }, format: "pct" },
          { label: "Output Level", source: { kind: "frame", key: "wetRmsDb" }, format: "dbfs" },
        ],
      });

    // Controls only — no graph, no fake decoration.
    case "reverb":
    case "delay":
    case "chorus":
    case "flanger":
    case "phaser":
    case "audio-saturation":
    case "speech-focus":
    case "pitch-shift":
    case "time-stretch":
    case "loudness-meter":
    default:
      return null;
  }
}

/** True when the effect card should render ANY visualization surface. */
export function hasEffectVisualization(kind: string): boolean {
  return effectVisualization(kind) !== null;
}

// ─── Formatting for numeric rows ────────────────────────────────────────────

export function formatNumericRow(
  row: NumericRowSpec,
  params: Record<string, any>,
  frame: AudioAnalysisFrame | null
): string {
  let value: number | null = null;
  let text: string | null = null;
  if (row.source.kind === "param") {
    const v = params[row.source.key];
    if (typeof v === "number") value = v;
    else if (typeof v === "string" && row.format === "hz") {
      const n = Number(v);
      if (Number.isFinite(n)) value = n;
    }
  } else if (row.source.kind === "requiredGain") {
    // Required gain = targetPeakDb − measuredPeakDb, computed from the SAME
    // whole-clip measurement the chain builder consumes (__measuredPeakDb,
    // injected at compile time). NOT the live per-frame dry level — normalize
    // is a whole-clip measurement. "—" until a measurement exists: the UI
    // never invents a number.
    const target = params.targetPeakDb;
    const measured = params.__measuredPeakDb;
    if (typeof target === "number" && typeof measured === "number" && Number.isFinite(measured)) {
      value = target - measured;
    }
  } else if (row.source.kind === "frame" && frame) {
    switch (row.source.key) {
      case "dryPeakDb": value = frame.dryPeakDb ?? null; break;
      case "wetPeakDb": value = frame.wetPeakDb ?? null; break;
      case "dryWetDeltaDb": value = frame.dryWetLevelDeltaDb ?? null; break;
      case "wetRmsDb": value = frame.wetRmsDb ?? null; break;
    }
  } else if (row.source.kind === "harmonics") {
    // The ACTUAL notch list the chain builds (baseFreq × 1..N ≤ 18 kHz —
    // same cap as the de-hum builder). Informational, not a measurement.
    const base = Number(params.baseFreq ?? 60);
    const count = Math.max(0, Math.round(Number(params.harmonics ?? 4)));
    const list: number[] = [];
    for (let h = 1; h <= count; h++) {
      const f = base * h;
      if (f > 18000) break;
      list.push(f);
    }
    text = list.length ? list.map((f) => `${Math.round(f)}`).join(" · ") + " Hz" : "—";
  } else if (row.source.kind === "text") {
    text = row.source.value;
  }
  if (text !== null) return text;
  if (value == null || !Number.isFinite(value)) return "—";
  switch (row.format) {
    case "db": return `${value >= 0 ? "+" : ""}${value.toFixed(1)} dB`;
    case "dbfs": return `${value.toFixed(1)} dBFS`;
    case "lufs": return `${value.toFixed(1)} LUFS`;
    case "dbtp": return `${value.toFixed(1)} dBTP`;
    case "hz": return value >= 1000 ? `${(value / 1000).toFixed(1)} kHz` : `${Math.round(value)} Hz`;
    case "pct": return `${Math.round(value)}%`;
    case "hzList": return text ?? "—";
    default: return value.toFixed(1);
  }
}
