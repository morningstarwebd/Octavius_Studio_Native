/**
 * source-time.ts
 *
 * One shared display→source mapping for the editor, mirroring the Rust
 * contract `octavius_core::time_convert::source_time_for_display`:
 *
 *   rel = max(0, display - clipStart) * |speed|     (preroll clamps explicitly)
 *   forward: trimFrom + rel
 *   reverse: trimTo   - rel
 *
 * Known open semantics (pinned by tests, not silently changed): reverse
 * anchors at the exclusive `trimTo`, and preroll clamps to the clip start.
 * Correcting either changes editing behaviour and needs golden evidence.
 */

export interface SourceTimeParams {
  /** Display-relative time in ms. */
  displayMs: number;
  /** Clip start on the timeline in ms. */
  clipStartMs: number;
  trimFrom: number;
  trimTo: number;
  /** Playback speed multiplier; its sign is ignored (direction is explicit). */
  speed: number;
  reverse: boolean;
}

export function sourceTimeForDisplay({
  displayMs,
  clipStartMs,
  trimFrom,
  trimTo,
  speed,
  reverse,
}: SourceTimeParams): number {
  const rel = Math.max(0, displayMs - clipStartMs) * Math.abs(speed);
  return reverse ? trimTo - rel : trimFrom + rel;
}
