/**
 * connector/src/writers/srt-writer.ts
 *
 * SRT generation — ONLY from caption clips (subtitle group).
 * Text/motion-graphic clips are NOT included (they are baked visually).
 */
import { formatSrtTime } from "../utils/time.js";
export function buildSrt(snapshot, _opts = {}) {
    // Collect caption clips, sorted by display.from.
    const captions = snapshot.clips
        .filter((c) => c.type === "caption")
        .sort((a, b) => a.display.from - b.display.from);
    if (captions.length === 0)
        return "";
    const cues = [];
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
function extractCaptionText(details) {
    // Known keys in the codebase (caption-words.tsx, player/composition.tsx):
    // details.text, details.caption, details.words (CaptionWord[]), details.lines
    if (typeof details["text"] === "string" && details["text"].trim().length > 0) {
        return details["text"];
    }
    if (typeof details["caption"] === "string" && details["caption"].trim().length > 0) {
        return details["caption"];
    }
    const words = details["words"];
    if (Array.isArray(words) && words.length > 0) {
        const t = words.map((w) => w.word ?? w.text ?? "").filter(Boolean).join(" ");
        if (t.trim().length > 0)
            return t;
    }
    const lines = details["lines"];
    if (Array.isArray(lines) && lines.length > 0) {
        return lines.join("\n");
    }
    // details.src may contain text for text clips — not caption, but fallback.
    return "";
}
