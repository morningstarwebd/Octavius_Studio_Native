/**
 * audio/graph/clip-effects.ts
 * ─────────────────────────────────────────────────────────────
 * THE single integration point between the effect registry and any audio
 * runtime. Both ConformedAudioEngine (preview) and render/export/
 * audio-renderer.ts (OfflineAudioContext export) call compileClipEffects()
 * — there is NO second effect implementation anywhere. This is the
 * preview==export parity guarantee.
 *
 * Semantics:
 *  - Only `enabled !== false`, chainable, status:"production" effects are
 *    compiled. Stubs pass through untouched; analysis tools and clip
 *    transforms are refused by isAudioEffectChainable.
 *  - Effects compile ONE PER SPEC and are connected sequentially — so a
 *    single broken effect degrades to "that effect skipped" (recorded in
 *    `errors`) instead of silencing the clip or killing the rack. The host
 *    surfaces `errors` to the UI; audio keeps flowing.
 *  - Measurement-driven effects (Normalize) get `__measuredPeakDb` filled
 *    from the decoded source buffer when the host supplies one.
 *  - Latency is the SUM of member effects' fixed latencies (lookahead etc.);
 *    tails are the MAX (reverb decay can outlive delay repeats).
 */

import {
  getAudioEffectDef,
  isAudioEffectChainable,
} from "../../data/audio-effects";
import type { CompiledAudioChain } from "./types";
import { compileAudioChain } from "./graph-compiler";
import { measurePeak, measureLufs } from "../measure/analyze";

export interface EffectCompileError {
  kind: string;
  effectId: string;
  message: string;
}

/** Parallel, read-only telemetry taps for a single effect's own sub-graph. */
export interface EffectTelemetryTaps {
  input: AnalyserNode;
  output: AnalyserNode;
}

export interface ClipEffectsResult {
  /** Fully connected chain, or null when no applicable effects compiled. */
  chain: CompiledAudioChain | null;
  /** Summed fixed latency (samples @ ctx.sampleRate) for A/V sync. */
  latencySamples: number;
  /** Max tail seconds past clip end — export pads render length with this. */
  tailSeconds: number;
  /** Per-effect failures that were SKIPPED (audio kept flowing). */
  errors: EffectCompileError[];
  /** Kinds excluded by policy (disabled/stub/non-production), for UI surfacing. */
  skipped: string[];
  /** Per-effect input/output taps (effect boundary) for live telemetry. Only
   *  populated when opts.includeTelemetry is true (preview, real-time). It
   *  isolates each effect from the rest of the rack, so measured gain/dynamics
   *  at this boundary reflects what THAT effect did. */
  telemetry: Map<string, EffectTelemetryTaps>;
}

/** Minimal shape both engine Clip and ExportClip satisfy. */
export type AppliedEffectLike = {
  id: string;
  kind: string;
  params: Record<string, any>;
  enabled?: boolean;
};

export async function compileClipEffects(
  ctx: BaseAudioContext,
  effects: AppliedEffectLike[] | undefined,
  opts: {
    sourceBuffer?: AudioBuffer;
    includeTelemetry?: boolean;
    /**
     * Precomputed source measurements (Phase 3): preview passes cached
     * peak/LUFS values for measurement-driven effects so it does not need
     * to decode the asset at all. Takes precedence over `sourceBuffer`
     * analysis; `sourceBuffer` remains the export path.
     */
    measuredSource?: { peakDb?: number | null; lufs?: number | null };
  } = {}
): Promise<ClipEffectsResult> {
  const telemetry = new Map<string, EffectTelemetryTaps>();
  const result: ClipEffectsResult = {
    chain: null,
    latencySamples: 0,
    tailSeconds: 0,
    errors: [],
    skipped: [],
    telemetry,
  };
  if (!effects?.length) return result;

  // Fill measurement inputs for measurement-driven effects (Normalize /
  // Loudness Normalize). Phase 3: preview passes `measuredSource` (cached);
  // export passes `sourceBuffer` and the measurement runs here once.
  let measuredPeakDb: number | null = null;
  let measuredLufs: number | null = null;

  // One CompiledAudioChain per effect → sequential connection. Per-effect
  // isolation means one bad definition can never silence a whole rack.
  const compiled: { tailSec: number; chain: CompiledAudioChain }[] = [];

  for (const effect of effects) {
    if (effect.enabled === false) continue;
    const def = getAudioEffectDef(effect.kind);
    if (!def || def.status !== "production" || !isAudioEffectChainable(effect.kind)) {
      // Disabled / stub / analysis / clip-transform — record for UI surfacing.
      result.skipped.push(effect.kind);
      continue;
    }
    try {
      // Copy params — builders are pure but measurement injection must not
      // leak into engine state. Finite guard: digital silence measures −Inf,
      // which would compile to an Inf gain (NaN on any signal) — fall back
      // to the def default instead.
      const params: Record<string, any> = { ...effect.params };
      if (effect.kind === "normalize" && params.__measuredPeakDb === undefined) {
        if (opts.measuredSource?.peakDb != null && Number.isFinite(opts.measuredSource.peakDb)) {
          // Phase 3 preview path: cached measurement, no decode needed.
          params.__measuredPeakDb = opts.measuredSource.peakDb;
        } else if (opts.sourceBuffer) {
          if (measuredPeakDb === null) {
            measuredPeakDb = measurePeak(opts.sourceBuffer).peakDb;
          }
          if (measuredPeakDb !== null && Number.isFinite(measuredPeakDb)) {
            params.__measuredPeakDb = measuredPeakDb;
          }
        }
      }
      if (effect.kind === "loudness-normalize" && params.__measuredLufs === undefined) {
        if (opts.measuredSource?.lufs != null && Number.isFinite(opts.measuredSource.lufs)) {
          params.__measuredLufs = opts.measuredSource.lufs;
        } else if (opts.sourceBuffer) {
          if (measuredLufs === null) {
            measuredLufs = measureLufs(opts.sourceBuffer, opts.sourceBuffer.sampleRate).loudnessLufs;
          }
          if (measuredLufs !== null && Number.isFinite(measuredLufs)) {
            params.__measuredLufs = measuredLufs;
          }
        }
      }
      const spec = def.buildChain(params);
      // Tag worklet stages with the effect instance id so dsp-health reports
      // (finite-guard/quarantine telemetry) attribute to the guilty effect.
      for (const n of spec.nodes) {
        if (n.type === "worklet") {
          n.params = { ...(n.params ?? {}), __effectId: effect.id };
        }
      }
      const chain = await compileAudioChain(ctx, spec);

      // Per-effect telemetry: parallel taps at THIS effect's own input/output
      // boundary. Isolated from the rest of the rack, so the measured gain /
      // dynamics is attributable to this effect (unlike rack-level dry→wet).
      if (opts.includeTelemetry) {
        const inA = ctx.createAnalyser();
        inA.fftSize = 1024;
        inA.smoothingTimeConstant = 0.85;
        const outA = ctx.createAnalyser();
        outA.fftSize = 1024;
        outA.smoothingTimeConstant = 0.85;
        try { chain.input.connect(inA); } catch { /* ignore */ }
        try { chain.output.connect(outA); } catch { /* ignore */ }
        telemetry.set(effect.id, { input: inA, output: outA });
      }

      compiled.push({ chain, tailSec: def.tailSeconds?.(params) ?? 0 });
      result.latencySamples +=
        def.latencySamples?.(params, ctx.sampleRate) ?? chain.latencySamples;
      result.tailSeconds = Math.max(result.tailSeconds, def.tailSeconds?.(params) ?? 0);
    } catch (err) {
      result.errors.push({
        kind: effect.kind,
        effectId: effect.id,
        message: err instanceof Error ? err.message : String(err),
      });
    }
  }

  if (compiled.length === 0) return result;

  for (let i = 1; i < compiled.length; i++) {
    compiled[i - 1].chain.output.connect(compiled[i].chain.input);
  }

  result.chain = {
    input: compiled[0].chain.input,
    output: compiled[compiled.length - 1].chain.output,
    nodes: new Map(compiled.flatMap((c) => [...c.chain.nodes])),
    latencySamples: result.latencySamples,
    dispose: () => {
      for (const c of compiled) c.chain.dispose();
      // Drop telemetry analysers so they are released by GC.
      for (const t of telemetry.values()) {
        try { t.input.disconnect(); } catch { /* ignore */ }
        try { t.output.disconnect(); } catch { /* ignore */ }
      }
    },
  };
  return result;
}

/**
 * Tail padding (seconds) an effect list requires past its clip end, WITHOUT
 * compiling anything. Used to size OfflineAudioContext render buffers so
 * reverb/delay tails are not chopped. Uses live params where provided.
 */export function computeTailPadding(
  effects: AppliedEffectLike[] | undefined
): number {
  if (!effects?.length) return 0;
  let max = 0;
  for (const effect of effects) {
    if (effect.enabled === false) continue;
    const def = getAudioEffectDef(effect.kind);
    if (!def || def.status !== "production") continue;
    max = Math.max(max, def.tailSeconds?.(effect.params as Record<string, any>) ?? 0);
  }
  return max;
}

/**
 * Schedule a BufferSource through a latency-carrying chain such that its
 * AUDIBLE output lands at `startSec` on the timeline (offline rendering).
 * The source starts earlier by exactly the chain latency; if that crosses
 * timeline zero, the head that would precede zero is trimmed off the SOURCE
 * read so downstream alignment stays exact.
 */
export function scheduleWithLatency(
  source: AudioBufferSourceNode,
  startSec: number,
  trimOffsetSec: number,
  durationSec: number,
  latencySec: number
): void {
  if (latencySec <= 0) {
    source.start(startSec, trimOffsetSec, durationSec);
    return;
  }
  const shiftedStart = startSec - latencySec;
  if (shiftedStart >= 0) {
    source.start(shiftedStart, trimOffsetSec, durationSec);
    return;
  }
  // Chain pushes content past zero by |shiftedStart|; skip that much source.
  const skipSec = Math.min(-shiftedStart, durationSec);
  const remaining = durationSec - skipSec;
  if (remaining > 0) {
    source.start(0, trimOffsetSec + skipSec, remaining);
  }
}
