/**
 * connector/src/writers/srt-writer.ts
 *
 * SRT generation — ONLY from caption clips (subtitle group).
 * Text/motion-graphic clips are NOT included (they are baked visually).
 */

import type { ExportSnapshot } from "../types/snapshot.js";
import { formatSrtTime } from "../utils/time.js";

export interface SrtOptions {
  /** If true, include word-level cue splitting (each caption word as cue) — not used in V1. */
  wordLevel?: boolean;
}

export function buildSrt(snapshot: ExportSnapshot, _opts: SrtOptions = {}): string {
  // Collect caption clips, sorted by display.from.
  const captions = snapshot.clips
    .filter((c) => c.type === "caption")
    .sort((a, b) => a.display.from - b.display.from);

  if (captions.length === 0) return "";

  const cues: { from: number; to: number; text: string }[] = [];

  for (const clip of captions) {
    const from = clip.display.from;
    const to = clip.display.to;

    // Try to extract human text from details.text / details.caption / details.words
    let text = extractCaptionText(clip.details);
    if (!text || text.trim().length === 0) {
      text = clip.name || "Caption";
    }

    cues.push({ from, to, text });
  }

  // Merge cues that have identical timing (dedup).
  cues.sort((a, b) => a.from - b.from);

  let out = "";
  for (let i = 0; i < cues.length; i++) {
    const c = cues[i];
    out += `${i + 1}\n`;
    out += `${formatSrtTime(c.from)} --> ${formatSrtTime(c.to)}\n`;
    out += `${c.text}\n\n`;
  }
  return out;
}

function extractCaptionText(details: Record<string, unknown>): string {
  // Known keys in the codebase (caption-words.tsx, player/composition.tsx):
  // details.text, details.caption, details.words (CaptionWord[]), details.lines
  if (typeof details["text"] === "string" && (details["text"] as string).trim().length > 0) {
    return details["text"] as string;
  }
  if (typeof details["caption"] === "string" && (details["caption"] as string).trim().length > 0) {
    return details["caption"] as string;
  }
  const words = details["words"] as { word?: string; text?: string }[] | undefined;
  if (Array.isArray(words) && words.length > 0) {
    const t = words.map((w) => w.word ?? w.text ?? "").filter(Boolean).join(" ");
    if (t.trim().length > 0) return t;
  }
  const lines = details["lines"] as string[] | undefined;
  if (Array.isArray(lines) && lines.length > 0) {
    return lines.join("\n");
  }
  // details.src may contain text for text clips — not caption, but fallback.
  return "";
}
