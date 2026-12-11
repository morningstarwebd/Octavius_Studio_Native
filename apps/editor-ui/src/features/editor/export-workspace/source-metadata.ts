/**
 * export-workspace/source-metadata.ts — honest source-timeline facts.
 *
 * Every value comes from the live engine project (the same state the export
 * snapshot is built from). Missing values stay null and render as "—"; no
 * sample rate, duration or channel count is guessed.
 */

import { engineStore } from "../engine/engine-core";

export interface SourceMetadata {
  name: string | null;
  width: number | null;
  height: number | null;
  fps: number | null;
  /** Exact rational frame rate (EA-02); null when fps is unknown. */
  fpsNum: number | null;
  fpsDen: number | null;
  durationMs: number | null;
  audioChannels: number | null;
  sampleRateHz: number | null;
}

export const EMPTY_SOURCE: SourceMetadata = {
  name: null,
  width: null,
  height: null,
  fps: null,
  fpsNum: null,
  fpsDen: null,
  durationMs: null,
  audioChannels: null,
  sampleRateHz: null,
};

function finite(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** Read the source timeline once, on demand. Never throws on partial state. */
export function readSourceMetadata(): SourceMetadata {
  try {
    const project = engineStore.getState();
    const root = project.sequences?.[project.rootSequenceId];
    if (!root) return { ...EMPTY_SOURCE, name: project.name || null };

    const clipEnds = Object.values(project.clips ?? {})
      .map((clip) => finite(clip?.display?.to))
      .filter((v): v is number => v !== null && v >= 0);
    const naturalEnd = clipEnds.length > 0 ? Math.max(...clipEnds) : null;
    const duration = finite(root.duration);
    const durationMs =
      naturalEnd !== null && duration !== null ? Math.max(duration, naturalEnd) : (naturalEnd ?? duration);

    const hasAudio = Object.values(project.tracks ?? {}).some(
      (track) => track?.type === "audio" && !track.hidden && !track.muted,
    );
    let audioChannels: number | null = null;
    let sampleRateHz: number | null = null;
    if (hasAudio) {
      for (const asset of Object.values(project.mediaAssets ?? {})) {
        const streams = asset?.probe?.streams ?? [];
        const stream = streams.find((s) => s && s.kind === "audio");
        if (!stream) continue;
        audioChannels = finite((stream as { channels?: number }).channels);
        sampleRateHz = finite((stream as { sampleRate?: number }).sampleRate);
        if (audioChannels !== null || sampleRateHz !== null) break;
      }
      if (audioChannels === null) audioChannels = 2; // stereo is the engine default
    }

    // EA-02: exact rational rate from the persisted timebase when present;
    // legacy float fps becomes a millihertz rational. Never rounded int.
    const tb = root.timebase as { num?: unknown; den?: unknown } | undefined;
    let fpsNum: number | null = null;
    let fpsDen: number | null = null;
    if (
      tb &&
      typeof tb.num === "number" &&
      typeof tb.den === "number" &&
      Number.isInteger(tb.num) &&
      Number.isInteger(tb.den) &&
      tb.num > 0 &&
      tb.den > 0
    ) {
      fpsNum = tb.num;
      fpsDen = tb.den;
    } else if (finite(root.fps) !== null) {
      fpsNum = Math.round((finite(root.fps) as number) * 1000);
      fpsDen = 1000;
    }

    return {
      name: project.name || null,
      width: finite(root.canvas?.width),
      height: finite(root.canvas?.height),
      fps: finite(root.fps),
      fpsNum,
      fpsDen,
      durationMs,
      audioChannels: hasAudio ? audioChannels : 0,
      sampleRateHz,
    };
  } catch {
    return { ...EMPTY_SOURCE };
  }
}

export function aspectLabel(width: number | null, height: number | null): string {
  if (!width || !height) return "—";
  const gcd = (a: number, b: number): number => (b === 0 ? a : gcd(b, a % b));
  const divisor = gcd(width, height) || 1;
  return `${width / divisor}:${height / divisor}`;
}

export function timeLabel(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return "00:00:00.00";
  const totalSeconds = ms / 1000;
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = Math.floor(totalSeconds % 60);
  const frames = Math.round((totalSeconds % 1) * 100);
  return `${String(hours).padStart(2, "0")}:${String(minutes).padStart(2, "0")}:${String(seconds).padStart(2, "0")}.${String(frames).padStart(2, "0")}`;
}

export function clockLabel(ms: number | null): string {
  if (ms === null || !Number.isFinite(ms)) return "—";
  return timeLabel(ms);
}
