/**
 * Slash-command layer.
 *
 * Slash commands are DETERMINISTIC ALIASES over the existing AI tools — they do
 * NOT implement any editing logic of their own. `/delete last clip` resolves to
 * the same `delete_clip` tool with `clipId: "last clip"`, which then goes through
 * the exact same semantic resolver, the same approval policy (APPROVAL_REQUIRED_TOOLS),
 * and the same tool .execute() that a natural-language request would.
 *
 * The trailing text after the command name is passed straight through as the
 * tool's primary reference argument, so positional/semantic references
 * ("last clip", "on V1", "at 32s") work identically whether typed or spoken.
 */
import { parseTimeMs } from "./tools/semantic-resolve";
import { CAPABILITIES } from "./capability-map";

export type SlashCommand =
  | { kind: "tool"; name: string; args: Record<string, unknown> }
  | { kind: "engine"; op: "undo" | "redo" }
  | { kind: "settings"; action: "model" | "provider"; value: string }
  | { kind: "help" };

/** Strip leading filler words that remain after a time token is removed. */
function stripFiller(text: string): string {
  return text.replace(/^(at|on|to|in|the)\s+/i, "").trim();
}

/** Pull the first time expression out of a string, returning ms and the remainder. */
function pullTime(text: string): { ms: number | null; rest: string } {
  const timeMatch = text.match(/(\d{1,3}:[0-5]?\d(?::[0-5]?\d)?)|\b(\d+(?:\.\d+)?\s*(?:ms|s|sec|secs|seconds|second))\b/i);
  if (!timeMatch) return { ms: null, rest: text };
  const ms = parseTimeMs(timeMatch[0]);
  const rest = stripFiller(
    (text.slice(0, timeMatch.index) + " " + text.slice(timeMatch.index! + timeMatch[0].length)).replace(/\s+/g, " ").trim(),
  );
  return { ms, rest };
}

function pullAllTimes(text: string): { times: number[]; rest: string } {
  let rest = text;
  const times: number[] = [];
  for (;;) {
    const { ms, rest: r } = pullTime(rest);
    if (ms == null) break;
    times.push(ms);
    rest = r;
  }
  return { times, rest };
}

const TOOLS: Record<string, (rest: string) => { name: string; args: Record<string, unknown> }> = {
  cut: (rest) => {
    const { ms, rest: clip } = pullTime(rest);
    return { name: "split_clip", args: { clipId: clip || undefined, atMs: ms ?? 0 } };
  },
  split: (rest) => {
    const { ms, rest: clip } = pullTime(rest);
    return { name: "split_clip", args: { clipId: clip || undefined, atMs: ms ?? 0 } };
  },
  trim: (rest) => {
    const { times, rest: clip } = pullAllTimes(rest);
    if (times.length >= 2) return { name: "trim_clip", args: { clipId: clip || undefined, startMs: times[0], endMs: times[1] } };
    if (times.length === 1) return { name: "trim_clip", args: { clipId: clip || undefined, startMs: 0, endMs: times[0] } };
    return { name: "trim_clip", args: { clipId: rest || undefined } };
  },
  delete: (rest) => ({ name: "delete_clip", args: { clipId: rest || undefined } }),
  move: (rest) => {
    const { ms, rest: clip } = pullTime(rest);
    return { name: "move_clip", args: { clipId: clip || undefined, toMs: ms ?? 0 } };
  },
  duplicate: (rest) => ({ name: "duplicate_clip", args: { clipId: rest || undefined } }),
  import: () => ({ name: "import_media", args: {} }),
  organize: (rest) => {
    // "/organize <files> to <folder>" — files part becomes fileNames.
    const m = rest.match(/^(.*?)\s+to\s+(.+)$/i);
    if (m) {
      const files = m[1].trim();
      return {
        name: "move_media_to_folder",
        args: files
          ? { fileNames: [files], folderName: m[2].trim() }
          : { folderName: m[2].trim() },
      };
    }
    return { name: "move_media_to_folder", args: { fileNames: rest ? [rest] : undefined } };
  },
  silence: (rest) => ({ name: "remove_silence", args: { clipId: rest || undefined } }),
  captions: (rest) => ({ name: "transcribe_media", args: { fileId: rest || undefined } }),
  text: (rest) => ({ name: "add_text", args: { text: rest } }),
  effect: (rest) => {
    const [kind, ...clipParts] = rest.split(/\s+/);
    return { name: "apply_effect", args: { kind: kind ?? undefined, clipId: clipParts.join(" ") || undefined } };
  },
  transition: (rest) => {
    // "/transition crossfade 1:20 [between X and Y]" — kind first, then optional refs.
    const [kind, ...restParts] = rest.split(/\s+/);
    const tail = restParts.join(" ");
    const andMatch = tail.match(/^(.*?)\s+(?:and|between)\s+(.+)$/i);
    const reverseAnd = tail.match(/^(.+?)\s+and\s+(.+)$/i);
    if (andMatch) {
      return {
        name: "apply_transition",
        args: {
          kind: kind || undefined,
          outgoingClipId: andMatch[1].trim() || undefined,
          incomingClipId: andMatch[2].trim() || undefined,
        },
      };
    }
    if (reverseAnd) {
      return {
        name: "apply_transition",
        args: { kind: kind || undefined, outgoingClipId: reverseAnd[1].trim(), incomingClipId: reverseAnd[2].trim() },
      };
    }
    return { name: "apply_transition", args: { kind: kind || undefined, outgoingClipId: tail || undefined } };
  },
  marker: (rest) => {
    const { ms, rest: label } = pullTime(rest);
    return { name: "add_marker", args: { timeMs: ms ?? 0, label: label || undefined } };
  },

  // ── Agent-harness aliases ──────────────────────────────────────────────────
  "undo-agent": () => ({ name: "undo_agent_task", args: {} }),
  "redo-agent": () => ({ name: "redo_agent_task", args: {} }),
  usage: () => ({ name: "get_agent_usage", args: {} }),
  context: () => ({ name: "get_context", args: {} }),
  inspect: (rest) => ({ name: "inspect_frame", args: { timeMs: pullTime(rest).ms ?? undefined } }),
  skill: () => ({ name: "list_skills", args: {} }),
  audio: (rest) => {
    const [kind, ...clipParts] = rest.split(/\s+/);
    return { name: "apply_audio_effect", args: { kind: kind || undefined, clipId: clipParts.join(" ") || undefined } };
  },
  duck: () => ({ name: "duck_audio_under_clips", args: {} }),
  mask: (rest) => {
    const [shape, ...restParts] = rest.split(/\s+/);
    const s = (shape || "ellipse").toLowerCase();
    if (s === "rect" || s === "rectangle") return { name: "add_mask", args: { shape: "rect" } };
    return { name: "add_mask", args: { shape: "ellipse" } };
  },
  blend: (rest) => {
    const [mode, ...clipParts] = rest.split(/\s+/);
    return { name: "set_blend_mode", args: { mode: mode || undefined, clipId: clipParts.join(" ") || undefined } };
  },
  fade: (rest) => {
    const { times } = pullAllTimes(rest);
    const restLower = rest.toLowerCase();
    const out = restLower.includes("out") || restLower.startsWith("out ");
    if (out) return { name: "set_audio_fades", args: { fadeOutMs: times[0] ?? 0 } };
    return { name: "set_audio_fades", args: { fadeInMs: times[0] ?? 0, ...(times[1] != null ? { fadeOutMs: times[1] } : {}) } };
  },
  ramp: (rest) => {
    const { times } = pullAllTimes(rest);
    return {
      name: "set_speed_ramp",
      args: {
        segments:
          times.length >= 2
            ? [{ fromMs: 0, toMs: times[0], ratePercent: times[2] ?? 50 }, { fromMs: times[0], toMs: times[1], ratePercent: 100 }]
            : undefined,
      },
    };
  },
  animate: (rest) => {
    const [animation, ...clipParts] = rest.split(/\s+/);
    return { name: "apply_text_animation", args: { animation: animation || undefined, clipId: clipParts.join(" ") || undefined } };
  },
  grade: (rest) => ({ name: "apply_color_grading", args: { params: rest ? { basicCorrection: { contrast: 12, saturation: 108 } } : undefined } }),
  find: (rest) => ({ name: "search_media", args: { query: rest } }),
  search: (rest) => ({ name: "search_media", args: { query: rest } }),

  // ── New aliases wired to capability-map tools (P1–P9) ──────────────────────
  play: () => ({ name: "play", args: {} }),
  pause: () => ({ name: "pause", args: {} }),
  stop: () => ({ name: "stop", args: {} }),
  go: (rest) => ({ name: "set_playhead", args: { timeMs: pullTime(rest).ms ?? 0 } }),
  zoom: (rest) => {
    const lvl = rest.trim().toLowerCase();
    if (lvl === "fit") return { name: "set_zoom", args: { fit: true } };
    const n = Number(lvl);
    return { name: "set_zoom", args: { zoom: Number.isNaN(n) ? undefined : n } };
  },
  loop: (rest) => {
    // "/loop" with no args clears the work area; "/loop 5s 10s" sets it.
    const trimmed = rest.trim();
    if (!trimmed) {
      return { name: "loop", args: { markInMs: null, markOutMs: null } };
    }
    const { times } = pullAllTimes(trimmed);
    return {
      name: "loop",
      args: {
        markInMs: times[0] ?? null,
        markOutMs: times[1] ?? null,
      },
    };
  },
  step: (rest) => {
    const back = rest.trim().startsWith("-");
    const framesMatch = rest.match(/\d+/);
    const frames = framesMatch ? Number(framesMatch[0]) : 1;
    return { name: "step_frame", args: { direction: back ? -1 : 1, frames } };
  },
  ripple: (rest) => ({ name: "ripple_delete", args: { clipId: rest || undefined } }),
  merge: (rest) => {
    // "/merge A and B" | "/merge A" (merges A with its next neighbor) | "/merge" (two selected).
    const parts = rest.split(/\s+and\s+/i).map((p) => p.trim()).filter(Boolean);
    if (parts.length >= 2) return { name: "merge_clips", args: { clipIds: parts.slice(0, 2) } };
    if (parts.length === 1) return { name: "merge_clips", args: { clipId: parts[0] } };
    return { name: "merge_clips", args: {} };
  },
  unmerge: (rest) => ({ name: "unmerge_clip", args: { clipId: rest || undefined } }),
  rename: (rest) => ({ name: "rename_clip", args: { name: rest || undefined } }),
  label: (rest) => {
    const color = rest.trim();
    return { name: "set_clip_label", args: { color } };
  },
  enable: (rest) => {
    const v = rest.trim().toLowerCase();
    const on = !(v === "off" || v === "false" || v === "no");
    return { name: "toggle_clip_enabled", args: { enabled: on } };
  },
  export: () => ({ name: "export_video", args: {} }),
  "select-all": () => ({ name: "select_all", args: {} }),
  track: (rest) => {
    const m = rest.match(/(video|audio|subtitle|caption|text|overlay)/i);
    const raw = m?.[1]?.toLowerCase();
    // Map user words to the add_track tool's `type` enum exactly.
    const kind =
      raw === "subtitle" ? "caption"
      : (raw as "video" | "audio" | "caption" | "text" | "overlay" | undefined) ?? "video";
    return { name: "add_track", args: { type: kind } };
  },
};

const ENGINE: Record<string, "undo" | "redo"> = {
  undo: "undo",
  redo: "redo",
};

const SETTINGS: Record<string, "model" | "provider"> = {
  model: "model",
  models: "model",
  provider: "provider",
};

export function parseSlashCommand(input: string): SlashCommand | null {
  if (!input.startsWith("/")) return null;
  const body = input.slice(1).trim();
  if (!body) return { kind: "help" };
  const sp = body.indexOf(" ");
  const name = (sp === -1 ? body : body.slice(0, sp)).toLowerCase();
  const rest = sp === -1 ? "" : body.slice(sp + 1).trim();

  if (name === "help" || name === "?") return { kind: "help" };
  if (name in ENGINE) return { kind: "engine", op: ENGINE[name] };
  if (name in SETTINGS) return { kind: "settings", action: SETTINGS[name], value: rest };
  if (name in TOOLS) {
    const { name: toolName, args } = TOOLS[name](rest);
    return { kind: "tool", name: toolName, args };
  }
  return { kind: "help" };
}

export const SLASH_COMMAND_NAMES = [
  ...Object.keys(TOOLS),
  ...Object.keys(ENGINE),
  ...Object.keys(SETTINGS),
  "help",
];

/** Command palette entries for the AI input dropdown (P5): alias → tool id + label. */
export interface SlashPaletteEntry {
  alias: string;
  toolId: string;
  description?: string;
}

export const SLASH_PALETTE: SlashPaletteEntry[] = [
  ...Object.keys(TOOLS).map((alias) => {
    const { name } = TOOLS[alias]("");
    return { alias, toolId: name, description: CAPABILITIES.find((c) => c.id === name)?.label };
  }),
  ...Object.keys(ENGINE).map((alias) => ({ alias, toolId: `engine:${alias}`, description: alias })),
  ...Object.keys(SETTINGS).map((alias) => ({ alias, toolId: `settings:${alias}`, description: alias })),
  { alias: "help", toolId: "help", description: "Show available commands" },
];
