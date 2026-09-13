/**
 * audio/graph/graph-compiler.ts
 * ─────────────────────────────────────────────────────────────
 * Compiles a validated AudioChainSpec onto a live BaseAudioContext
 * (AudioContext for preview, OfflineAudioContext for export) using the SAME
 * node factory — this is the parity guarantee between preview and render.
 *
 * Responsibilities:
 *  - create every spec node via node-factory (incl. worklets + curves + IRs)
 *  - realize edges: signal, channel-indexed signal, →AudioParam modulation,
 *    and inline edge gains (inserted as hidden GainNodes)
 *  - report accumulated fixed latency (lookahead limiters) for A/V sync
 *  - dispose() cleanly
 *
 * It contains ZERO per-effect special cases — if an effect needs behavior the
 * graph can't express, the graph schema or factory gets extended instead.
 */

import type { AudioChainSpec, CompiledAudioChain } from "./types";
import { createAudioNode } from "./node-factory";
import { validateAudioChain } from "./graph-validator";

export class ChainValidationError extends Error {
  constructor(public issues: ReturnType<typeof validateAudioChain>) {
    super(
      `Invalid audio chain:\n${issues
        .map((i) => `  [${i.severity}] ${i.message}`)
        .join("\n")}`
    );
  }
}

export async function compileAudioChain(
  ctx: BaseAudioContext,
  spec: AudioChainSpec,
  opts: { validate?: boolean } = {}
): Promise<CompiledAudioChain> {
  if (opts.validate !== false) {
    const issues = validateAudioChain(spec).filter((i) => i.severity === "error");
    if (issues.length > 0) throw new ChainValidationError(issues);
  }

  const created = new Map<string, AudioNode>();
  const all: AudioNode[] = [];
  let latencySamples = 0;

  // 1. Create nodes.
  for (const nodeSpec of spec.nodes) {
    const { node, latencySamples: lat } = await createAudioNode(ctx, nodeSpec);
    created.set(nodeSpec.id, node);
    all.push(node);
    latencySamples += lat;
  }

  // 2. Realize edges.
  const edgeGains: GainNode[] = [];
  try {
    for (const e of spec.edges) {
      const src = created.get(e.from);
      const dst = created.get(e.to);
      if (!src || !dst) continue; // validator already errored

      if (e.toParam) {
        // Modulation edge: AudioNode → AudioParam.
        const param = getAudioParam(dst, e.toParam);
        if (!param) {
          throw new Error(
            `[audio-graph] Node "${e.to}" (${spec.nodes.find((n) => n.id === e.to)?.type}) has no AudioParam "${e.toParam}"`
          );
        }
        connectWithOptionalGain(src, param, e.gain, edgeGains);
      } else {
        // Signal edge with optional channel indices:
        //   connect(destination, outputIndex, inputIndex)
        const outIdx = e.fromChannel ?? 0;
        if (e.toChannel !== undefined) {
          connectWithOptionalGainIndexed(src, dst, outIdx, e.toChannel, e.gain, edgeGains);
        } else {
          connectWithOptionalGain(src, dst, e.gain, edgeGains, outIdx);
        }
      }
    }
  } catch (err) {
    // Never leave a half-built graph attached to the context.
    for (const n of all) safeDisconnect(n);
    for (const g of edgeGains) safeDisconnect(g);
    throw err;
  }

  const input = created.get(spec.input)!;
  const output = created.get(spec.output)!;
  if (!input || !output) throw new Error("[audio-graph] Missing input/output anchor after compile.");

  return {
    input,
    output,
    nodes: created,
    latencySamples,
    dispose: () => {
      // Stop any oscillators so they don't leak running sources.
      for (const n of all) {
        try {
          (n as OscillatorNode).stop?.call?.(n);
        } catch {
          /* not an oscillator or already stopped */
        }
        safeDisconnect(n);
      }
      for (const g of edgeGains) safeDisconnect(g);
    },
  };
}

// ─── Internals ───────────────────────────────────────────────────────────────

/** Reflectively fetch a named AudioParam from a node. */
function getAudioParam(node: AudioNode, name: string): AudioParam | null {
  const candidate = (node as unknown as Record<string, unknown>)[name];
  if (
    candidate &&
    typeof candidate === "object" &&
    "value" in candidate &&
    typeof (candidate as AudioParam).setValueAtTime === "function"
  ) {
    return candidate as AudioParam;
  }
  return null;
}

function insertEdgeGain(
  ctx: BaseAudioContext,
  gain: number,
  sink: AudioNode | AudioParam,
  edgeGains: GainNode[]
): GainNode {
  const g = ctx.createGain();
  g.gain.value = gain;
  edgeGains.push(g);
  if ("connect" in sink && typeof (sink as AudioNode).connect === "function") {
    g.connect(sink as AudioNode);
  } else {
    g.connect(sink as AudioParam);
  }
  return g;
}

function connectWithOptionalGain(
  src: AudioNode,
  sink: AudioNode | AudioParam,
  gain: number | undefined,
  edgeGains: GainNode[],
  outputIndex = 0
): void {
  if (gain === undefined || gain === 1) {
    src.connect(sink as AudioNode, outputIndex);
  } else {
    // Route through a hidden inline gain node.
    const ctx = (src as unknown as { context: BaseAudioContext }).context;
    const g = insertEdgeGain(ctx, gain, sink, edgeGains);
    src.connect(g, outputIndex);
  }
}

function connectWithOptionalGainIndexed(
  src: AudioNode,
  dst: AudioNode,
  outputIndex: number,
  inputIndex: number,
  gain: number | undefined,
  edgeGains: GainNode[]
): void {
  if (gain === undefined || gain === 1) {
    src.connect(dst, outputIndex, inputIndex);
  } else {
    const ctx = (src as unknown as { context: BaseAudioContext }).context;
    // Channel-indexed + gain requires gain first, then indexed hop.
    const g = ctx.createGain();
    g.gain.value = gain;
    edgeGains.push(g);
    src.connect(g, outputIndex);
    g.connect(dst, 0, inputIndex);
  }
}

function safeDisconnect(n: AudioNode): void {
  try { n.disconnect(); } catch { /* already disconnected */ }
}
