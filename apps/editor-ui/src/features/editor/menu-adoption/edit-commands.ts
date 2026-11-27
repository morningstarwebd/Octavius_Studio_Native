/**
 * Edit-level command builders split from actions.ts for the 320-line rule.
 */

import type { EditorCommand } from "./../engine/engine-core";
import { addClip, applyTransition, moveClip, setSelection } from "./../engine/commands";
import { ADOPTED_TRANSITIONS } from "./../data/adopted-transitions/catalog";
import { defaultTransitionParams } from "./../transitions/params";
import { getTransitionDef } from "./../data/video-transitions";
import type { AdoptionContext, ClipRef } from "./plan";

function activeClip(ctx: AdoptionContext): ClipRef | null {
  const id = ctx.selectedIds[0];
  return id ? ctx.clips[id] ?? null : null;
}

export function pasteInsertCommands(
  ctx: AdoptionContext,
  clipboard: { trackId: string; from: number; to: number; [key: string]: unknown }[],
  newIds: string[],
): EditorCommand[] {
  if (!clipboard.length || !ctx.project) return [];
  // Fail closed when a destination lane cannot accept the added clip; moving
  // downstream clips first would otherwise leave a shifted-but-empty timeline.
  if (clipboard.some((c) => !ctx.project!.tracks[c.trackId] || (ctx.project!.tracks[c.trackId] as any)?.locked)) return [];
  const t = ctx.playheadMs;
  const project = ctx.project;
  const straddles = Object.values(project.clips).some((c) => c.display.from < t && c.display.to > t);
  if (straddles) return [];
  const minFrom = Math.min(...clipboard.map((c) => c.from));
  const delta = Math.max(...clipboard.map((c) => c.to)) - minFrom;
  const commands: EditorCommand[] = [];
  const moved = new Set<string>();
  for (const clip of Object.values(project.clips)) {
    if (clip.display.from < t || moved.has(clip.id)) continue;
    if ((project.tracks[clip.trackId] as any)?.locked) continue;
    moved.add(clip.id);
    commands.push(moveClip(clip.id, clip.display.from + delta, clip.trackId));
    if (clip.linkGroupId) {
      for (const partner of Object.values(project.clips)) {
        if (partner.id !== clip.id && partner.display.from >= t && partner.linkGroupId === clip.linkGroupId && !moved.has(partner.id) && !(project.tracks[partner.trackId] as any)?.locked) {
          moved.add(partner.id);
          commands.push(moveClip(partner.id, partner.display.from + delta, partner.trackId));
        }
      }
    }
  }
  clipboard.forEach((src, i) => {
    const clip = {
      ...src,
      id: newIds[i],
      linkGroupId: undefined,
      display: { from: t + (src.from - minFrom), to: t + (src.to - minFrom) },
    } as unknown as Parameters<typeof addClip>[0];
    commands.push(addClip(clip, src.trackId));
  });
  commands.push(setSelection(newIds));
  return commands;
}

/** Sequence > Apply Video Transition… — real first-class transition command. */
export function transitionCommand(
  ctx: AdoptionContext,
  hostKind: string,
  transitionId: string,
): EditorCommand | null {
  const selected = activeClip(ctx);
  const project = ctx.project;
  if (!selected || !project) return null;
  const entry = ADOPTED_TRANSITIONS.find((t) => t.hostKind === hostKind);
  if (!entry) return null;
  const outgoing = project.clips[selected.id];
  if (!outgoing || (outgoing.type !== "video" && outgoing.type !== "image")) return null;
  const incoming = Object.values(project.clips)
    .filter((c) => c.trackId === outgoing.trackId && (c.type === "video" || c.type === "image") && c.display.from >= outgoing.display.to - 1)
    .sort((a, b) => a.display.from - b.display.from)[0];
  const def = getTransitionDef(hostKind);
  return applyTransition(
    outgoing.id,
    incoming?.id ?? null,
    hostKind,
    Math.max(1, entry.defaultDurationMs ?? 500),
    def ? defaultTransitionParams(def) : {},
    { placement: incoming ? "BETWEEN" : "OUT", transitionId },
  );
}
