/**
 * audio/diagnostics.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Main-thread registry for DSP health reports from AudioWorkletProcessors.
 *
 * Contract (reviewer-approved, Phase 1): a stage that emits non-finite samples
 * is FAULTY. The worklet detects, counts, contains (zero-fill = last resort)
 * and reports; quarantine flips the stage to sanitized passthrough so audio
 * keeps flowing. This module is the main-thread side: it receives
 * `{ type: "dsp-health", ... }` port messages, keeps a rolling log, and lets
 * the UI render the diagnostic banner ("⚠ <Effect> produced invalid samples —
 * bypassed to protect playback") instead of the engine dying silently.
 *
 * Export parity: the native rack FAILS the export instead (rack.rs returns
 * Err on non-finite stage output) — never a silent bypass on the render path.
 */

export interface DspHealthEvent {
  /** Worklet processor name, e.g. "limiter-processor". */
  processor: string;
  /** Effect instance id when attribution is known (compile-time tag). */
  effectId?: string;
  /** Non-finite samples found on the stage INPUT (upstream fault signal). */
  inNan: number;
  inInf: number;
  /** Non-finite samples the stage itself emitted (its own fault). */
  outNan: number;
  outInf: number;
  /** True once the stage tripped the quarantine threshold. */
  quarantined: boolean;
  at: number;
}

type Listener = (e: DspHealthEvent) => void;

const listeners = new Set<Listener>();
const log: DspHealthEvent[] = [];
const LOG_CAP = 50;

export function emitDspHealth(e: DspHealthEvent): void {
  log.push(e);
  if (log.length > LOG_CAP) log.shift();
  for (const l of listeners) {
    try {
      l(e);
    } catch {
      /* a broken listener must never break the audio path */
    }
  }
}

export function onDspHealth(l: Listener): () => void {
  listeners.add(l);
  return () => listeners.delete(l);
}

/** Rolling log, newest last. */
export function recentDspHealth(): readonly DspHealthEvent[] {
  return log;
}

export function clearDspHealth(): void {
  log.length = 0;
}

/** Effects currently quarantined (stage in sanitized passthrough). */
export function quarantinedEffectIds(): ReadonlySet<string> {
  const s = new Set<string>();
  for (const e of log) if (e.quarantined && e.effectId) s.add(e.effectId);
  return s;
}

/** Human-readable names for worklet processors (for the UI banner). */
export const DSP_PROCESSOR_LABELS: Record<string, string> = {
  "limiter-processor": "Limiter",
  "gate-processor": "Noise Gate",
  "expander-processor": "Expander",
  "deesser-processor": "De-Esser",
  "spectral-nr-processor": "Noise Reduction",
  "pitch-processor": "Pitch Shift",
};

export function describeDspHealth(e: DspHealthEvent): string {
  const label = DSP_PROCESSOR_LABELS[e.processor] ?? e.processor;
  return `${label} produced invalid samples. The effect has been bypassed to protect playback.`;
}

// ─── Gate state (reviewer §16) ──────────────────────────────────────────────

export interface GateStateEvent {
  effectId?: string;
  open: boolean;
  at: number;
}

type GateListener = (e: GateStateEvent) => void;

const gateListeners = new Set<GateListener>();
/** Latest gate state per effect instance (for the OPEN/CLOSED indicator). */
const gateState = new Map<string, GateStateEvent>();

export function emitGateState(e: GateStateEvent): void {
  if (e.effectId) gateState.set(e.effectId, e);
  for (const l of gateListeners) {
    try {
      l(e);
    } catch {
      /* a broken listener must never break the audio path */
    }
  }
}

export function onGateState(l: GateListener): () => void {
  gateListeners.add(l);
  return () => gateListeners.delete(l);
}

export function latestGateStates(): ReadonlyMap<string, GateStateEvent> {
  return gateState;
}

export function clearGateStates(): void {
  gateState.clear();
}
