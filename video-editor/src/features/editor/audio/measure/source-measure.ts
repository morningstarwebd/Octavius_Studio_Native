/**
 * audio/measure/source-measure.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Measurement-driven effects (Normalize / Loudness Normalize) are ONLY honest
 * when the measurement actually reaches the chain compiler.
 *
 * Phase 3 root-cause fix: preview compiled effects WITHOUT a source buffer,
 * so Normalize fell back to its assumed −6 dBFS default (literally a fixed
 * +5 dB gain) and Loudness Normalize never received `__measuredLufs` at all
 * (a fixed gain toward the −18 LUFS assumption). Export DID pass the decoded
 * buffer — preview and export disagreed.
 *
 * This module decodes the clip's asset on demand (cached per URL — the same
 * buffer shape the export renderer passes to compileClipEffects → parity)
 * and computes BOTH measurements once per asset. The values travel through
 * compileClipEffects opts as `measuredSource` and are injected into the
 * PER-COMPILE params copy — engine state is never polluted.
 *
 * `computeMeasurements` is pure (buffer-like input) so Node tests prove the
 * measurement-driven behavior with synthetic fixtures.
 */
import { measureLufs, measurePeak, measureTruePeak } from "./analyze";

/** Minimal AudioBuffer shape (real AudioBuffer or Node-test fixture). */
export interface AudioBufferLike {
  numberOfChannels: number;
  length: number;
  sampleRate: number;
  getChannelData(ch: number): Float32Array;
}

/** Effect kinds that need a decoded source buffer for measurement. */
export const MEASURE_KINDS = new Set(["normalize", "loudness-normalize"]);

export interface AppliedEffectLike {
  id: string;
  kind: string;
  params: Record<string, any>;
  enabled?: boolean;
}

/** True when ANY enabled effect needs the decoded source for measurement. */
export function needsSourceMeasurement(
  effects: AppliedEffectLike[] | undefined | null
): boolean {
  return (effects ?? []).some(
    (e) => e.enabled !== false && MEASURE_KINDS.has(e.kind)
  );
}

/** Measurements consumed by compileClipEffects (either may be absent). */
export interface SourceMeasurements {
  peakDb?: number | null;
  lufs?: number | null;
  /** BS.1770-5 4×-oversampled true peak (dBTP) — Analysis Drawer snapshot. */
  truePeakDbtp?: number | null;
}

/**
 * PURE: measure peak (dBFS), true peak (dBTP) and integrated loudness (LUFS)
 * of a buffer-like fixture. Values feed `__measuredPeakDb` /
 * `__measuredLufs` injection and the Analysis Drawer snapshot.
 */
export function computeMeasurements(buf: AudioBufferLike): SourceMeasurements {
  const fake = buf as unknown as AudioBuffer;
  return {
    peakDb: measurePeak(fake).peakDb,
    truePeakDbtp: measureTruePeak(fake).peakDb,
    lufs: measureLufs(fake, buf.sampleRate).loudnessLufs,
  };
}

// ─── Preview-side decode + measurement caches (keyed by asset URL) ──────────

const decodeCache = new Map<string, Promise<AudioBuffer | null>>();
const measureCache = new Map<string, SourceMeasurements>();

/**
 * Decode an asset URL to an AudioBuffer, cached per URL. Returns null when
 * decoding fails (the effect then falls back to its documented default —
 * and the def description says so).
 */
export function getDecodedSource(
  ctx: BaseAudioContext,
  src: string
): Promise<AudioBuffer | null> {
  let p = decodeCache.get(src);
  if (!p) {
    p = (async () => {
      try {
        const res = await fetch(src);
        const ab = await res.arrayBuffer();
        return await ctx.decodeAudioData(ab);
      } catch {
        return null;
      }
    })();
    decodeCache.set(src, p);
  }
  return p;
}

/**
 * Measurements for an asset URL: decode (cached) + analyze (cached). Long
 * files are analyzed once, not on every rack rebuild.
 */
export async function measureSource(
  ctx: BaseAudioContext,
  src: string
): Promise<SourceMeasurements> {
  const cached = measureCache.get(src);
  if (cached) return cached;
  const buf = await getDecodedSource(ctx, src);
  if (!buf) return {};
  const m = computeMeasurements(buf);
  measureCache.set(src, m);
  return m;
}

/** Test hook: clear caches. */
export function clearSourceMeasureCaches(): void {
  decodeCache.clear();
  measureCache.clear();
}
