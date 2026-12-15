/**
 * FilmCraft adoption — pure command/plan builders.
 *
 * No React, no store. Every function returns explicit commands or nothing;
 * invalid states return empty arrays instead of inventing a "best guess" edit.
 */

import type { EditorCommand, Project } from "../engine/engine-core";
import {
  addClip,
  addTrack,
  clearMarks,
  linkClips,
  rippleDelete,
  setClipLabel,
  setMarkIn,
  setMarkOut,
  setPlayhead,
  setVolume,
  splitClip,
  updateDetails,
  updateTransform,
} from "../engine/commands";
import type { AdoptionContext, ClipRef } from "./plan";
import { gapRegions } from "./plan";
import { createTrack } from "../engine/engine-core";
import { DEFAULT_CAPTION_SCALE } from "../constants/constants";

export function activeClip(ctx: AdoptionContext): ClipRef | null {
  return ctx.selectedIds[0] ? ctx.clips[ctx.selectedIds[0]] ?? null : null;
}

export function rangeFrom(ctx: AdoptionContext): { from: number; to: number } | null {
  if (ctx.markIn != null && ctx.markOut != null && ctx.markOut > ctx.markIn) {
    return { from: ctx.markIn, to: ctx.markOut };
  }
  const clips = ctx.selectedIds.map((id) => ctx.clips[id]).filter(Boolean) as ClipRef[];
  if (clips.length === 0) return null;
  const from = Math.min(...clips.map((c) => c.from));
  const to = Math.max(...clips.map((c) => c.to));
  return to > from ? { from, to } : null;
}

/** Sequence > Add Edit / Add Edit to All Tracks. */
export function splitCommands(ctx: AdoptionContext, allTracks: boolean): EditorCommand[] {
  const t = ctx.playheadMs;
  const targets = allTracks
    ? Object.values(ctx.clips).filter((c) => c.from < t && c.to > t)
    : [activeClip(ctx)].filter((c): c is ClipRef => !!c && c.from < t && c.to > t);
  return targets.map((c) => splitClip(c.id, t));
}

/** Markers > Mark Clip / Mark Selection. */
export function markCommands(ctx: AdoptionContext, mode: "clip" | "selection"): EditorCommand[] {
  const clips = mode === "clip"
    ? [activeClip(ctx)].filter((c): c is ClipRef => !!c)
    : ctx.selectedIds.map((id) => ctx.clips[id]).filter(Boolean) as ClipRef[];
  if (clips.length === 0) return [];
  const from = Math.min(...clips.map((c) => c.from));
  const to = Math.max(...clips.map((c) => c.to));
  return [setMarkIn(from), setMarkOut(to)];
}

// NOTE: Lift is intentionally NOT implemented and has no menu row. The ripple
// planner bakes displacement into split fragments and does not partition
// keyframes, so a "delete without ripple" built on it would move retained
// material and lose keyframes. Use Extract / Ripple Delete instead.

/** Sequence > Extract: ripple delete the range through the engine planner. */
export function extractCommands(ctx: AdoptionContext): EditorCommand[] {
  const range = rangeFrom(ctx);
  return range ? [rippleDelete([range], { mode: "all-unlocked" })] : [];
}

/**
 * Close Gap ripples only the lanes that own gaps. All gaps of one lane go into
 * ONE planner pass; separate passes would use stale pre-edit coordinates and
 * could delete a clip that shifted into a later gap.
 */
export function closeGapCommands(ctx: AdoptionContext): EditorCommand[] {
  const byTrack = new Map<string, { from: number; to: number }[]>();
  for (const gap of gapRegions(ctx)) {
    const list = byTrack.get(gap.trackId) ?? [];
    list.push({ from: gap.from, to: gap.to });
    byTrack.set(gap.trackId, list);
  }
  return [...byTrack].map(([trackId, regions]) => rippleDelete(regions, {
    mode: "selected-tracks",
    trackIds: [trackId],
  }));
}

export function goToGapCommand(ctx: AdoptionContext, direction: "next" | "previous"): EditorCommand | null {
  const gaps = gapRegions(ctx);
  if (!gaps.length) return null;
  const t = ctx.playheadMs;
  const gap = direction === "next"
    ? gaps.find((g) => g.from > t)
    : [...gaps].reverse().find((g) => g.to < t);
  return gap ? setPlayhead(direction === "next" ? gap.from : gap.to) : null;
}

export function clearInCommand(ctx: AdoptionContext): EditorCommand | null {
  return ctx.markIn != null ? setMarkIn(null) : null;
}

export function clearOutCommand(ctx: AdoptionContext): EditorCommand | null {
  return ctx.markOut != null ? setMarkOut(null) : null;
}

export interface MarkerDraft {
  id: string;
  timeMs: number;
  label: string;
  color: "color1" | "color2" | "color3" | "color4";
  type: "sequence" | "clip" | "chapter";
  endTimeMs?: number;
}

export function markerDraft(ctx: AdoptionContext, kind: "range" | "chapter", id: string, label: string): MarkerDraft | null {
  if (kind === "range") {
    const range = rangeFrom(ctx);
    if (!range) return null;
    return { id, timeMs: range.from, endTimeMs: range.to, label, color: "color3", type: "sequence" };
  }
  return { id, timeMs: ctx.playheadMs, label, color: "color4", type: "chapter" };
}

/** Scale / Fit / Fill frame: cover, contain and centre-cropped cover. */
export function scalePatch(
  ctx: AdoptionContext,
  clip: ClipRef,
  mode: "scale" | "fit" | "fill",
): { scaleX: number; scaleY: number; x: number; y: number } | null {
  const srcW = Number(clip.details?.width) || 1920;
  const srcH = Number(clip.details?.height) || 1080;
  const canvasW = ctx.canvas.width || 1920;
  const canvasH = ctx.canvas.height || 1080;
  const cover = Math.max(canvasW / srcW, canvasH / srcH);
  const contain = Math.min(canvasW / srcW, canvasH / srcH);
  if (mode === "fit") return { scaleX: contain, scaleY: contain, x: 0, y: 0 };
  if (mode === "scale") return { scaleX: cover, scaleY: cover, x: 0, y: 0 };
  const scaledW = srcW * cover;
  const scaledH = srcH * cover;
  return {
    scaleX: cover,
    scaleY: cover,
    // Transform translation is applied in canvas pixels AFTER scaling.
    x: (canvasW - scaledW) / 2,
    y: (canvasH - scaledH) / 2,
  };
}

export function scaleCommand(
  ctx: AdoptionContext,
  clip: ClipRef,
  mode: "scale" | "fit" | "fill",
): EditorCommand | null {
  const patch = scalePatch(ctx, clip, mode);
  return patch ? updateTransform(clip.id, patch) : null;
}

export function interpolationCommand(clip: ClipRef, value: string): EditorCommand {
  return updateDetails(clip.id, { timeInterpolation: value });
}

export function audioGainCommand(clip: ClipRef, percent: number): EditorCommand {
  return updateDetails(clip.id, { volume: Math.max(0, Math.min(200, percent)) });
}

/**
 * Clip > Make Subclip: a real copy constrained to the marked range.
 * Source trim is shifted by the same delta so playback stays frame-aligned.
 */
export function subclipCommand(ctx: AdoptionContext, clip: ClipRef, id: string, name: string): EditorCommand | null {
  const range = rangeFrom(ctx);
  if (!range || range.from < clip.from || range.to > clip.to) return null;
  const source = (ctx.project?.clips?.[clip.id] ?? clip) as unknown as Record<string, unknown>;
  if (!source) return null;
  const trim = source.trim as { from: number; to: number } | undefined;
  if (!trim || !Number.isFinite(trim.from)) return null; // fail closed: never invent a source range
  const delta = range.from - clip.from;
  const subDur = range.to - range.from;
  // Premiere subclips live in the Project panel; Octavius has no bin-subclip
  // asset, so place the new clip in the first free slot at/after the source
  // clip's end on the same track instead of overlapping the timeline start.
  let subStart = clip.to;
  const siblings = Object.values(ctx.clips)
    .filter((c) => c.trackId === clip.trackId && c.type !== "transition" && c.id !== clip.id)
    .sort((a, b) => a.from - b.from);
  for (const sib of siblings) {
    if (subStart < sib.to && subStart + subDur > sib.from) subStart = sib.to;
  }
  const next = {
    ...source,
    id,
    name,
    linkGroupId: undefined,
    isMerged: false,
    display: { from: subStart, to: subStart + subDur },
    trim: { from: trim.from + delta, to: trim.from + delta + (range.to - range.from) },
  } as unknown as Parameters<typeof addClip>[0];
  return addClip(next, clip.trackId);
}

/**
 * Clip > Extract Audio: build a REAL audio companion (not a video clone) and
 * link it to the source, matching the canonical import-extraction shape.
 */
export function extractAudioCommands(ctx: AdoptionContext, clip: ClipRef, id: string): EditorCommand[] {
  if (clip.type !== "video") return [];
  const source = ctx.project?.clips?.[clip.id] ?? clip;
  const target = ctx.tracks.find((t) => t.group === "audio" && !t.locked);
  if (!target) return []; // fail closed: ADD_CLIP on a locked lane is refused
  const details = source.details ?? {};
  const audio = {
    id,
    type: "audio",
    trackId: target.id,
    name: `${clip.name} (Audio)`,
    assetId: undefined,
    display: { ...(source as any).display },
    trim: { ...(source as any).trim },
    transform: { ...(source as any).transform },
    details: {
      src: details.src,
      nativePath: details.nativePath,
      srcObjectUrl: details.srcObjectUrl,
      audioSourceType: "extracted",
      volume: 100,
    },
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
    linkGroupId: undefined,
  } as unknown as Parameters<typeof addClip>[0];
  return [addClip(audio, audio.trackId), linkClips([clip.id, id])];
}

/** Edit > Paste Attributes / Remove Attributes. Flags are explicit, never implicit. */
export interface AttributeFlags {
  transform: boolean;
  opacity: boolean;
  label: boolean;
  volume: boolean;
  effects: boolean;
}

export interface AttributeSource {
  transform?: Record<string, unknown>;
  details?: Record<string, unknown>;
  label?: string;
  appliedEffects?: unknown[];
}

export function attributeCommands(
  ctx: AdoptionContext,
  source: AttributeSource,
  flags: AttributeFlags,
  remove: boolean,
): EditorCommand[] {
  const commands: EditorCommand[] = [];
  for (const id of ctx.selectedIds) {
    const clip = ctx.clips[id];
    if (!clip) continue;
    if (flags.transform || flags.opacity) {
      const patch: Record<string, unknown> = {};
      if (flags.transform && !remove && source.transform) {
        for (const key of ["x", "y", "scaleX", "scaleY", "rotate", "flipX", "flipY", "anchorX", "anchorY"]) {
          if (key in source.transform) patch[key] = source.transform[key];
        }
      } else if (flags.transform && remove) {
        Object.assign(patch, { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, flipX: false, flipY: false });
      }
      if (flags.opacity) {
        patch.opacity = !remove && source.transform && "opacity" in source.transform
          ? source.transform.opacity
          : 1;
      }
      if (Object.keys(patch).length) commands.push(updateTransform(id, patch));
    }
    if (flags.label && (remove || source.label !== undefined)) {
      commands.push(setClipLabel(id, remove ? undefined : source.label));
    }
    if (flags.volume && typeof source.details?.volume === "number") {
      commands.push(setVolume(id, remove ? 100 : source.details.volume));
    }
    if (flags.effects && (remove || (source.appliedEffects && source.appliedEffects.length > 0))) {
      // `appliedEffects` is a canonical top-level Clip field. The reducer
      // DELETES it from `details`, so writing it there would be a silent no-op.
      // Pasting from an empty source must not wipe the destination.
      commands.push({
        type: "UPDATE_CLIP",
        payload: { clipId: id, appliedEffects: remove ? [] : source.appliedEffects },
      } as EditorCommand);
    }
  }
  return commands;
}

export function clearMarksCommands(ctx: AdoptionContext): EditorCommand[] {
  return ctx.markIn != null || ctx.markOut != null ? [clearMarks()] : [];
}

/** Graphics & Titles > Text / Add Caption at Playhead. */
export function addTextClipCommands(
  ctx: AdoptionContext,
  kind: "text" | "caption",
  id: string,
): EditorCommand[] {
  const wanted = kind === "text" ? "text" : "caption";
  const candidates = ctx.tracks.filter((t) => t.type === wanted);
  let track = candidates[0];
  const created = !track;
  if (!track) track = createTrack(wanted as "text" | "caption", { name: kind === "text" ? "T1" : "S1", order: ctx.tracks.length });
  const from = kind === "caption" ? ctx.playheadMs : 0;
  const clip = {
    id,
    trackId: track.id,
    type: wanted,
    name: kind === "text" ? "Text" : "Caption",
    display: { from, to: from + 5000 },
    trim: { from: 0, to: 5000 },
    transform: {
      x: 0, y: 0, scaleX: DEFAULT_CAPTION_SCALE, scaleY: DEFAULT_CAPTION_SCALE,
      rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
    },
    details: {
      text: kind === "text" ? "New Text" : "Caption",
      fontSize: kind === "text" ? 80 : 60,
      color: "#ffffff",
      textAlign: "center",
      scaleX: DEFAULT_CAPTION_SCALE,
      scaleY: DEFAULT_CAPTION_SCALE,
    },
    appliedEffects: [],
    effectIds: [],
    keyframeIds: [],
  } as unknown as Parameters<typeof addClip>[0];
  return [...(created ? [addTrack(track as any)] : []), addClip(clip, track.id)];
}

/**
 * Edit > Paste Insert. Shifts every clip starting at/after the playhead by the
 * clipboard duration, then adds the pasted copies. Returns NOTHING if a clip
 * straddles the playhead (there is no safe insertion point) — the caller shows
 * that reason instead of producing an overlapping timeline.
 */

export { pasteInsertCommands, transitionCommand } from "./edit-commands";

