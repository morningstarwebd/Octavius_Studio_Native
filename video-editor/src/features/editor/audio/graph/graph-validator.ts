/**
 * audio/graph/graph-validator.ts
 * ─────────────────────────────────────────────────────────────
 * Static validation for AudioChainSpecs and effect params.
 *
 * Runs BEFORE anything reaches the engine. Catches the classes of bugs the
 * audit found (phantom nodes, disconnected dry taps, cycles without a delay
 * element, out-of-range frequencies) at registry-load/test time instead of as
 * silent runtime misbehavior.
 */

import {
  AUDIO_NODE_TYPES,
  type AudioChainSpec,
} from "./types";

// ─── Graph validation ────────────────────────────────────────────────────────

export interface ChainIssue {
  severity: "error" | "warning";
  message: string;
}

/** Node types that legally break feedback cycles. */
const CYCLE_SAFE_TYPES = new Set(["delay", "worklet"]);

/**
 * Find all nodes participating in a cycle via DFS (Tarjan-style reachability).
 */
function findCyclicNodes(nodes: AudioChainSpec["nodes"], edges: AudioChainSpec["edges"]): Set<string> {
  const adj = new Map<string, string[]>();
  for (const n of nodes) adj.set(n.id, []);
  for (const e of edges) {
    // Modulation edges (→AudioParam) do not create signal cycles in Web Audio;
    // param connections are allowed to feed back without a delay node.
    if (e.toParam) continue;
    adj.get(e.from)?.push(e.to);
  }
  const cyclic = new Set<string>();
  const WHITE = 0, GRAY = 1, BLACK = 2;
  const color = new Map<string, number>();
  nodes.forEach((n) => color.set(n.id, WHITE));

  const visit = (id: string, stack: string[]) => {
    color.set(id, GRAY);
    stack.push(id);
    for (const next of adj.get(id) ?? []) {
      const c = color.get(next);
      if (c === GRAY) {
        // Found a cycle — mark every node on the stack portion of it.
        const idx = stack.indexOf(next);
        for (let i = idx; i < stack.length; i++) cyclic.add(stack[i]);
      } else if (c === WHITE) {
        visit(next, stack);
      }
    }
    stack.pop();
    color.set(id, BLACK);
  };
  nodes.forEach((n) => { if (color.get(n.id) === WHITE) visit(n.id, []); });
  return cyclic;
}

export function validateAudioChain(spec: AudioChainSpec): ChainIssue[] {
  const issues: ChainIssue[] = [];
  const err = (m: string) => issues.push({ severity: "error", message: m });
  const warn = (m: string) => issues.push({ severity: "warning", message: m });

  if (!spec.nodes.length) err("Chain has no nodes.");
  if (!spec.input || !spec.output) err("Chain must declare input and output anchors.");

  // Duplicate IDs
  const ids = new Set<string>();
  for (const n of spec.nodes) {
    if (!n.id?.trim()) err(`Node with empty id (${n.type}).`);
    else if (ids.has(n.id)) err(`Duplicate node id "${n.id}".`);
    ids.add(n.id);
    if (!AUDIO_NODE_TYPES.includes(n.type)) {
      err(`Node "${n.id}" has unknown type "${n.type}" (custom node types are not declarative).`);
    }
  }

  // Anchors + edges reference real nodes
  if (spec.input && !ids.has(spec.input)) err(`input anchor "${spec.input}" does not exist.`);
  if (spec.output && !ids.has(spec.output)) err(`output anchor "${spec.output}" does not exist.`);
  for (const e of spec.edges) {
    if (!ids.has(e.from)) { err(`Edge source "${e.from}" does not exist.`); continue; }
    if (!ids.has(e.to)) { err(`Edge target "${e.to}" does not exist.`); continue; }
    if (e.from === e.to && !e.toParam) warn(`Self-connection on "${e.from}" (feedback requires delay/worklet).`);
    if (e.gain !== undefined && (typeof e.gain !== "number" || !Number.isFinite(e.gain))) {
      err(`Edge ${e.from}→${e.to} has non-finite gain.`);
    }
    // Modulation target sanity: oscillator params can't be modulated targets
    // we support only AudioParams; validated loosely here, strictly by compiler.
  }

  // Reachability from input to output
  if (ids.has(spec.input) && ids.has(spec.output)) {
    const adj = new Map<string, string[]>();
    for (const e of spec.edges) {
      if (!adj.has(e.from)) adj.set(e.from, []);
      adj.get(e.from)!.push(e.to);
    }
    const seen = new Set<string>([spec.input]);
    const queue = [spec.input];
    while (queue.length) {
      const cur = queue.shift()!;
      for (const nx of adj.get(cur) ?? []) if (!seen.has(nx)) { seen.add(nx); queue.push(nx); }
    }
    if (!seen.has(spec.output)) {
      err(`output "${spec.output}" is not reachable from input "${spec.input}" — audio path is broken.`);
    }
    // Orphaned nodes (not connected to anything)
    const referenced = new Set<string>([spec.input, spec.output]);
    for (const e of spec.edges) { referenced.add(e.from); referenced.add(e.to); }
    for (const n of spec.nodes) {
      if (!referenced.has(n.id)) {
        warn(`Node "${n.id}" is orphaned (no edges reference it).`);
      }
    }
  }

  // Feedback cycles must contain a cycle-safe element (delay/worklet)
  const cyclic = findCyclicNodes(spec.nodes, spec.edges);
  for (const id of cyclic) {
    const node = spec.nodes.find((n) => n.id === id);
    if (!node) continue;
    // The cycle is legal if ANY node in that cycle breaks it; approximate:
    // flag this node only when none of its cycle peers is cycle-safe.
  }
  if (cyclic.size > 0) {
    // Determine each strongly-connected set lazily: check global presence.
    const anySafeInCycles = spec.nodes.some(
      (n) => cyclic.has(n.id) && CYCLE_SAFE_TYPES.has(n.type)
    );
    if (!anySafeInCycles) {
      err(
        `Feedback cycle detected through [${[...cyclic].join(", ")}] but no delay/worklet node breaks it — Web Audio will refuse this connection.`
      );
    }
  }

  return issues;
}

// ─── Parameter validation ────────────────────────────────────────────────────

export interface ParamValidationContext {
  /** Render/preview sample rate — Nyquist checks need it. Default 48000. */
  sampleRate?: number;
}

export interface ParamRule {
  key: string;
  min?: number;
  max?: number;
  /** Value must stay below sampleRate/2 (frequencies). */
  belowNyquist?: boolean;
  positive?: boolean;
}

/**
 * Validate numeric params against rules + dynamic Nyquist.
 * Returns human-readable error strings; empty array = valid.
 */
export function validateNumericParams(
  params: Record<string, unknown>,
  rules: ParamRule[],
  ctx: ParamValidationContext = {}
): string[] {
  const errors: string[] = [];
  const nyquist = (ctx.sampleRate ?? 48000) / 2;
  for (const rule of rules) {
    const v = params[rule.key];
    if (v === undefined || v === null) continue; // absent → default applies
    if (typeof v !== "number" || !Number.isFinite(v)) {
      errors.push(`${rule.key}: not a finite number (${String(v)})`);
      continue;
    }
    if (rule.positive && v <= 0) errors.push(`${rule.key}: must be > 0 (got ${v})`);
    if (rule.min !== undefined && v < rule.min) errors.push(`${rule.key}: ${v} < min ${rule.min}`);
    if (rule.max !== undefined && v > rule.max) errors.push(`${rule.key}: ${v} > max ${rule.max}`);
    if (rule.belowNyquist && v >= nyquist) {
      errors.push(`${rule.key}: ${v} Hz exceeds Nyquist ${nyquist} Hz @ ${nyquist * 2} Hz sample rate`);
    }
  }
  return errors;
}

/**
 * Convenience: build Nyquist-aware frequency rules from EffectControl ranges
 * whose unit is Hz.
 */
export function hzRulesFromControls(
  controls: { key: string; type: string; min?: number; max?: number; unit?: string }[]
): ParamRule[] {
  return controls
    .filter((c) => c.type === "range" && c.unit === "Hz")
    .map((c) => ({ key: c.key, min: c.min, max: c.max, belowNyquist: true, positive: true }));
}
