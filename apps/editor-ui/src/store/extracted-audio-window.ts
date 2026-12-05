/**
 * extracted-audio-window.ts
 *
 * Item 4A — timebase of a range-limited audio extraction.
 *
 * The companion WAV is a SLICE of the source: ffmpeg writes only
 * `[sourceInMs, sourceOutMs)`, so the WAV's sample zero is the source
 * in-point, not the start of the original file.
 *
 * Every media consumer treats `clip.trim` as an offset into the clip's OWN
 * media (the mixer and `AudioSession` seek `trim.from` inside the asset; the
 * waveform reads `trim.from` as its window start). For the companion that
 * media is the WAV, so its trim MUST start at 0. Keeping the source in-point
 * here double-offsets the audio: readers would seek `in_ms` into a file that
 * already starts at `in_ms` (and the waveform would draw the wrong region).
 *
 * Display stays aligned to the video clip, so the linked pair keeps identical
 * timeline geometry. `sourceDuration` is the WAV's probed length: it is the
 * clip's real source, and it bounds "recover to full" for this clip.
 */
export interface ExtractedAudioWindow {
  display: { from: number; to: number };
  trim: { from: number; to: number };
  sourceDurationSec: number;
  insertionIn: number;
  insertionOut: number;
}

export function resolveExtractedAudioWindow(input: {
  /** Timeline position where the video clip starts (ms). */
  displayFromMs: number;
  /** Timeline position where the video clip ends (ms). */
  displayToMs: number;
  /**
   * Probed duration of the extracted WAV (ms). `null`/`undefined` when the
   * probe could not measure it; the placed display span is then the best
   * available bound.
   */
  assetDurationMs?: number | null;
}): ExtractedAudioWindow {
  const displayFromMs = Number.isFinite(input.displayFromMs)
    ? input.displayFromMs
    : 0;
  const rawSpan = input.displayToMs - displayFromMs;
  const spanMs = Number.isFinite(rawSpan) && rawSpan > 0 ? rawSpan : 1;

  const probed = input.assetDurationMs;
  const assetMs =
    typeof probed === "number" && Number.isFinite(probed) && probed > 0
      ? probed
      : spanMs;

  // Never claim more audio than either the timeline span or the file holds.
  const trimToMs = Math.max(1, Math.min(assetMs, spanMs));

  return {
    display: { from: displayFromMs, to: displayFromMs + spanMs },
    trim: { from: 0, to: trimToMs },
    sourceDurationSec: assetMs / 1000,
    insertionIn: 0,
    insertionOut: trimToMs,
  };
}