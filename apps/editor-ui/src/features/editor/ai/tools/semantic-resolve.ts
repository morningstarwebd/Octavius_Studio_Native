/**
 * Editor Semantic Resolver
 * -------------------------
 * Translates natural-language / positional references into exact editor objects,
 * DETERMINISTICALLY. The LLM interprets intent; this code decides which object
 * that intent refers to. The resolution ladder is fixed:
 *
 *   Exact ID -> Exact name -> Semantic/positional -> Unique fuzzy -> Multiple -> ASK -> No match -> FAIL
 *
 * The resolver NEVER guesses when more than one object matches: it returns
 * `ambiguous` with candidates and the tool must ask the user. When nothing
 * matches it returns `none`.
 *
 * All helpers read the live engine store via existing selectors. No engine
 * command is invoked here — resolution only.
 */
import { engineStore } from "@/features/editor/engine";
import type { Clip, Track, UploadedFile } from "@/features/editor/engine";
import {
  selectAllClips,
  selectClipsAtPlayhead,
  selectPlayheadTime,
  selectTrackClips,
  selectTracksByGroup,
  selectActiveClip,
} from "@/features/editor/engine";

export type ClipResolutionStatus =
  | "exact-id"
  | "exact-name"
  | "semantic"
  | "unique"
  | "ambiguous"
  | "none";

export type SemanticKind =
  | "selection"
  | "last"
  | "first"
  | "playhead"
  | "at-time"
  | "on-track"
  | "after"
  | "before"
  | "next"
  | "previous";

export interface ClipSummary {
  id: string;
  name: string;
  type: string;
  trackId?: string;
  startMs?: number;
  endMs?: number;
}

export interface ClipResolution {
  status: ClipResolutionStatus;
  match: Clip | null;
  candidates: ClipSummary[];
  kind?: SemanticKind;
}

function summarize(clip: Clip): ClipSummary {
  return {
    id: clip.id,
    name: clip.name,
    type: clip.type,
    trackId: clip.trackId,
    startMs: clip.display.from,
    endMs: clip.display.to,
  };
}

function ok(status: ClipResolutionStatus, clip: Clip, kind?: SemanticKind): ClipResolution {
  return { status, match: clip, candidates: [], kind };
}

function ambiguous(clips: Clip[]): ClipResolution {
  return { status: "ambiguous", match: null, candidates: clips.map(summarize) };
}

const NONE: ClipResolution = { status: "none", match: null, candidates: [] };

/** Parse a human time expression into milliseconds. Returns null if none found. */
export function parseTimeMs(ref: string): number | null {
  const t = ref.match(/(\d{1,3}):([0-5]?\d)(?::([0-5]?\d))?/);
  if (t) {
    const hasHours = t[3] !== undefined;
    const h = hasHours ? parseInt(t[1], 10) : 0;
    const m = hasHours ? parseInt(t[2], 10) : parseInt(t[1], 10);
    const s = hasHours ? parseInt(t[3], 10) : parseInt(t[2], 10);
    return (h * 3600 + m * 60 + s) * 1000;
  }
  const sec = ref.match(/([\d.]+)\s*(?:s|sec|secs|second|seconds)/i);
  if (sec) return parseFloat(sec[1]) * 1000;
  const ms = ref.match(/([\d.]+)\s*ms/i);
  if (ms) return parseFloat(ms[1]);
  if (/\b(at|around|time|second|point)\b/i.test(ref)) {
    const num = ref.match(/(\d+(?:\.\d+)?)/);
    if (num) return parseFloat(num[1]) * 1000;
  }
  return null;
}

type TrackGroup = "video" | "audio" | "text" | "subtitle";

const GROUP_BY_LETTER: Record<string, TrackGroup> = {
  V: "video",
  A: "audio",
  T: "text",
  S: "subtitle",
};

function extractTrack(
  lower: string,
): { group: TrackGroup; ord: number } | null {
  const letter = lower.match(/\b([VAST])(\d+)\b/i);
  if (letter) {
    const group = GROUP_BY_LETTER[letter[1].toUpperCase()];
    return { group, ord: parseInt(letter[2], 10) - 1 };
  }
  const named = lower.match(/(video|audio|text|subtitle)\s+(?:track|lane)\s+(\d+)/);
  if (named) {
    return { group: named[1] as TrackGroup, ord: parseInt(named[2], 10) - 1 };
  }
  return null;
}

function clipsOnTrack(state: ReturnType<typeof engineStore.getState>, trackId: string): Clip[] {
  return selectTrackClips(trackId)(state);
}

function resolveSemantic(ref: string, state: ReturnType<typeof engineStore.getState>, scope: Clip[]): ClipResolution | null {
  const lower = ref.toLowerCase().trim();

  // after / before <anchor>
  const afterM = lower.match(/\bafter\b\s+(.+)/);
  const beforeM = lower.match(/\bbefore\b\s+(.+)/);
  if (afterM || beforeM) {
    const dir: "after" | "before" = afterM ? "after" : "before";
    const anchorText = ((afterM ?? beforeM)![1] as string).trim();
    const anchor = resolveClipRef(anchorText); // recursion on the inner anchor
    if (anchor.match) {
      const trackClips = clipsOnTrack(state, anchor.match.trackId);
      const idx = trackClips.findIndex((c) => c.id === anchor.match!.id);
      if (idx >= 0) {
        const target = dir === "after" ? trackClips[idx + 1] : trackClips[idx - 1];
        if (target) return ok("semantic", target, dir);
      }
    }
    return null;
  }

  // next / previous (relative to selection, else playhead)
  if (/\b(next|previous|following|preceding)\b/.test(lower)) {
    const sel = selectActiveClip(state);
    const anchor = sel ?? selectClipsAtPlayhead(state)[0] ?? null;
    if (anchor) {
      const trackClips = clipsOnTrack(state, anchor.trackId);
      const idx = trackClips.findIndex((c) => c.id === anchor.id);
      if (idx >= 0) {
        const target =
          /\b(next|following)\b/.test(lower) ? trackClips[idx + 1] : trackClips[idx - 1];
        if (target) return ok("semantic", target, /\b(next|following)\b/.test(lower) ? "next" : "previous");
      }
    }
    return null;
  }

  // selected / this / current / active clip
  if (/\b(selected|this clip|current clip|active clip)\b/.test(lower)) {
    const sel = selectActiveClip(state);
    if (sel) return ok("semantic", sel, "selection");
    const selected = state.ui?.selection ?? [];
    if (selected.length > 1) {
      const clips = selected
        .map((id) => state.clips[id])
        .filter((c): c is Clip => Boolean(c));
      if (clips.length > 0) return ambiguous(clips);
    }
    return null;
  }

  // last / first
  if (/\b(last|final|latest|bottom|end)\b/.test(lower)) {
    const sorted = [...scope].sort((a, b) => a.display.from - b.display.from);
    if (sorted.length > 0) return ok("semantic", sorted[sorted.length - 1], "last");
  }
  if (/\b(first|earliest|top|beginning)\b/.test(lower)) {
    const sorted = [...scope].sort((a, b) => a.display.from - b.display.from);
    if (sorted.length > 0) return ok("semantic", sorted[0], "first");
  }

  // under / at the playhead
  if (/\b(playhead|under (the )?playhead|at (the )?playhead|current (time|position))\b/.test(lower)) {
    const at = selectClipsAtPlayhead(state);
    if (at.length === 1) return ok("semantic", at[0], "playhead");
    if (at.length > 1) return ambiguous(at);
    return null;
  }

  // at <time>
  const timeMs = parseTimeMs(ref);
  if (timeMs !== null) {
    const spanning = scope.filter((c) => c.display.from <= timeMs && timeMs < c.display.to);
    if (spanning.length === 1) return ok("semantic", spanning[0], "at-time");
    if (spanning.length > 1) return ambiguous(spanning);
    return null;
  }

  return null;
}

/**
 * Resolve a single clip reference using the fixed ladder:
 * Exact ID -> Exact name -> Semantic/positional -> Unique fuzzy -> Multiple -> ASK -> No match -> FAIL.
 */
export function resolveClipRef(ref: string): ClipResolution {
  const state = engineStore.getState();
  const clips = Object.values(state.clips);
  const norm = ref.trim();

  // 1. Exact ID
  const byId = clips.find((c) => c.id === norm);
  if (byId) return ok("exact-id", byId);

  // 2. Exact name (case-insensitive)
  const exact = clips.filter((c) => (c.name ?? "").toLowerCase() === norm.toLowerCase());
  if (exact.length === 1) return ok("exact-name", exact[0]);
  if (exact.length > 1) return ambiguous(exact);

  // 3. Semantic / positional (with optional track scope)
  const track = extractTrack(norm.toLowerCase());
  let scope = selectAllClips(state);
  if (track) {
    const tracks = selectTracksByGroup(track.group)(state).sort((a, b) => a.order - b.order);
    const t = tracks[track.ord];
    if (!t) return NONE;
    scope = clipsOnTrack(state, t.id);
  }
  const sem = resolveSemantic(ref, state, scope);
  if (sem) return sem;

  // If a track was specified but no positional keyword matched, scope is the
  // track's clips: exactly one -> match, many -> ASK.
  if (track) {
    if (scope.length === 1) return ok("semantic", scope[0], "on-track");
    if (scope.length > 1) return ambiguous(scope);
    return NONE;
  }

  // 4. Unique fuzzy match by name
  const fuzzy = clips.filter((c) => (c.name ?? "").toLowerCase().includes(norm.toLowerCase()));
  if (fuzzy.length === 1) return ok("unique", fuzzy[0]);
  if (fuzzy.length > 1) return ambiguous(fuzzy);

  // 5/6. No match
  return NONE;
}

export interface ClipSetResolution {
  status: "set" | "none";
  clips: Clip[];
  label: string;
}

const SET_WORDS = /\b(all|every|everything|each)\b/i;

/** Resolve a collection of clips for bulk operations. */
export function resolveClipSet(ref: string): ClipSetResolution {
  const state = engineStore.getState();
  const lower = ref.toLowerCase().trim();

  if (!SET_WORDS.test(lower)) return { status: "none", clips: [], label: "" };

  let clips = selectAllClips(state);
  let label = "all clips";

  const track = extractTrack(lower);
  if (track) {
    const tracks = selectTracksByGroup(track.group)(state).sort((a, b) => a.order - b.order);
    const t = tracks[track.ord];
    if (!t) return { status: "none", clips: [], label: "" };
    clips = clipsOnTrack(state, t.id);
    label = `all clips on ${t.name}`;
  }

  const afterPlayhead = /\bafter (the )?playhead\b/.test(lower);
  const timeMs = afterPlayhead ? selectPlayheadTime(state) : parseTimeMs(ref);
  if (afterPlayhead || (timeMs !== null && /\bafter\b/.test(lower))) {
    const threshold = timeMs ?? 0;
    clips = clips.filter((c) => c.display.from >= threshold);
    label = afterPlayhead ? "all clips after playhead" : `all clips after ${threshold}ms`;
  }

  if (/\bvideo\b/.test(lower) && !track) {
    clips = clips.filter((c) => c.type === "video");
    label = "all video clips";
  }

  if (clips.length === 0) return { status: "none", clips: [], label };
  return { status: "set", clips, label };
}

export interface UploadSetResolution {
  status: "set" | "none";
  uploads: UploadedFile[];
  label: string;
}

const GROUP_LETTER_FROM_TRACK: Record<string, string> = {};

/** Resolve a collection of uploads/media files for bulk media operations. */
export function resolveUploadSet(ref: string): UploadSetResolution {
  const state = engineStore.getState();
  const lower = ref.toLowerCase().trim();
  if (!SET_WORDS.test(lower)) return { status: "none", uploads: [], label: "" };

  let uploads = state.uploads;
  let label = "all media";

  if (/\bmp4\b|\.mp4/.test(lower)) {
    uploads = uploads.filter((u) => /\.mp4$/i.test(u.fileName) || u.contentType === "video/mp4");
    label = "all MP4 files";
  } else if (/\bvideo\b/.test(lower)) {
    uploads = uploads.filter((u) => u.contentType.startsWith("video"));
    label = "all video files";
  } else if (/\baudio\b/.test(lower)) {
    uploads = uploads.filter((u) => u.contentType.startsWith("audio"));
    label = "all audio files";
  } else if (/\bimage\b/.test(lower)) {
    uploads = uploads.filter((u) => u.contentType.startsWith("image"));
    label = "all image files";
  }

  const folderM = lower.match(/\bin\s+([^"]+?)(?:\s+folder)?$/);
  if (folderM) {
    const folderName = folderM[1].trim();
    const folder = state.folders.find((f) => f.name.toLowerCase() === folderName.toLowerCase());
    if (folder) {
      uploads = uploads.filter((u) => u.folderId === folder.id);
      label = `all files in ${folder.name}`;
    }
  }

  if (uploads.length === 0) return { status: "none", uploads: [], label };
  return { status: "set", uploads, label };
}

export function summarizeClip(clip: Clip): ClipSummary {
  return summarize(clip);
}
