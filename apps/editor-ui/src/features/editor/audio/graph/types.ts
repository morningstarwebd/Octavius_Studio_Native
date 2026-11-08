/**
 * audio/graph/types.ts
 * ─────────────────────────────────────────────────────────────
 * Declarative Web Audio graph schema.
 *
 * An AudioChainSpec is a PURE description of a sub-graph. It is compiled by
 * graph-compiler.ts onto either an AudioContext (preview) or an
 * OfflineAudioContext (export) — the SAME spec, so preview == export.
 *
 * The spec must be complete: every connection — including dry taps, channel
 * indices and modulator (→AudioParam) edges — is declared explicitly here.
 * The runtime contains NO per-effect special cases. graph-validator.ts
 * enforces this before anything reaches the engine.
 */

/** Node types understood by node-factory.ts. */
export const AUDIO_NODE_TYPES = [
  "gain",
  "biquad",
  "dynamics-compressor",
  "delay",
  "oscillator",
  "waveshaper",
  "convolver",
  "stereo-panner",
  "channel-splitter",
  "channel-merger",
  "worklet",
] as const;

export type AudioNodeType = (typeof AUDIO_NODE_TYPES)[number];

export interface AudioNodeSpec {
  id: string;
  type: AudioNodeType;
  /**
   * Node-type-specific parameters.
   *
   * Convention for custom behaviors implemented by the factory:
   *  - delay:    `pingPong` is NOT allowed here (ping-pong must be expressed
   *              with splitter/merger topology so the graph stays declarative).
   *  - waveshaper:`curve` is a curve-generator name ("soft-clip", "tube", …)
   *              expanded to a Float32Array by the factory.
   *  - convolver:`irRoomSize`/`irDecaySec`/`irDamping` trigger IR synthesis.
   *  - oscillator:`phaseDeg` is realized as a delayed start (LFO offset).
   */
  params?: Record<string, unknown>;
}

/**
 * One connection inside the chain.
 *
 *  - `toParam` present  → AudioNode → AudioParam MODULATION edge
 *                         (e.g. LFO gain → delay.delayTime).
 *  - `fromChannel`      → source output index (channel-splitter outputs,
 *                         or any node output when fanning out channels).
 *  - `toChannel`        → destination input index (channel-merger inputs).
 *  - `gain`             → inline scalar applied on this connection by
 *                         inserting a GainNode at compile time (used for
 *                         M/S math: mid/side sum/difference coefficients).
 */
export interface AudioEdgeSpec {
  from: string;
  to: string;
  toParam?: string;
  fromChannel?: number;
  toChannel?: number;
  gain?: number;
}

/**
 * A complete effect sub-graph.
 *  - `input`  : node the PREVIOUS stage connects into.
 *  - `output` : node whose output continues to the next stage / destination.
 * Every node referenced by `input`, `output` or any edge MUST exist in
 * `nodes` — enforced by the validator (no implicit taps, no phantom nodes).
 */
export interface AudioChainSpec {
  nodes: AudioNodeSpec[];
  edges: AudioEdgeSpec[];
  input: string;
  output: string;
}

/** Empty passthrough chain (identity). */
export function identityChain(): AudioChainSpec {
  return {
    nodes: [{ id: "bypass", type: "gain", params: { gain: 1 } }],
    edges: [],
    input: "bypass",
    output: "bypass",
  };
}

/** Implementation tier — WHERE the DSP runs. Independent of `status`. */
export type AudioImplementation =
  | "native-webaudio"
  | "worklet"
  | "wasm"
  | "analysis"
  | "native-rust";

/**
 * Lifecycle status — WHETHER it actually works today.
 * This is what the UI should gate on (never infer from implementation tier).
 */
export type AudioEffectStatus =
  /** fully working: preview AND offline render verified */
  | "production"
  /** works but approximate / partial quality; labeled honestly in UI */
  | "preview"
  /** schema + UI only; chain passes audio through untouched */
  | "stub"
  /** measurement tool rendered in a panel, never inserted in a chain */
  | "analysis";

export interface AudioEffectMeta {
  implementation: AudioImplementation;
  status: AudioEffectStatus;
  /** Planned rollout phase (build order only — says nothing about readiness). */
  phase: 1 | 2 | 3 | 4 | 5 | 6 | 7;
}

// ─── Compiled handle ──────────────────────────────────────────────────────────

/**
 * Result of compiling an AudioChainSpec onto a live context.
 * The compiler owns these nodes; dispose() disconnects everything it created.
 */
export interface CompiledAudioChain {
  input: AudioNode;
  output: AudioNode;
  /** All nodes created for this chain (including inline edge-gain inserts). */
  nodes: Map<string, AudioNode>;
  /**
   * Fixed algorithmic latency in samples (lookahead delays etc.). The host
   * MUST compensate video sync by this amount. 0 for most effects.
   */
  latencySamples: number;
  dispose: () => void;
}
