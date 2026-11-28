/**
 * FilmCraft menu adoption — declarative row catalogue.
 *
 * This module is deliberately React-free: the exact row set, order, shortcuts,
 * enabled gates and reason tooltips are data so they can be contract-tested.
 * `useMenuAdoptions` attaches click handlers and renders the dialogs.
 *
 * Rule (repo engineering standard §5 / D3 of the adoption plan): a row is
 * never "fake". If the host engine cannot perform the operation, the row is
 * disabled with a reason that names the missing capability.
 */

import type { Project } from "../engine/engine-core";

export interface ClipRef {
  id: string;
  type: string;
  trackId: string;
  name: string;
  from: number;
  to: number;
  trim?: { from: number; to: number };
  assetId?: string;
  details?: Record<string, unknown>;
  transform?: Record<string, unknown>;
  appliedEffects?: unknown[];
  effectIds?: string[];
  keyframeIds?: string[];
}

export interface TrackRef {
  id: string;
  name: string;
  type: string;
  group: string;
  order: number;
  locked?: boolean;
}

export interface AdoptionContext {
  playheadMs: number;
  markIn: number | null;
  markOut: number | null;
  selectedIds: string[];
  clips: Record<string, ClipRef>;
  tracks: TrackRef[];
  hasClipboard: boolean;
  hasMarkers: boolean;
  canvas: { width: number; height: number };
  fps: number;
  snapEnabled: boolean;
  guidesSnap: boolean;
  workspaceId: string;
  savedWorkspaces: string[];
  /** Authoritative project snapshot, used by planners that must preserve clips exactly. */
  project?: Project;
}

export interface AdoptedMenuItem {
  id: string;
  label: string;
  shortcut?: string;
  tooltip?: string;
  disabled?: boolean;
  checked?: boolean;
  submenu?: AdoptedMenuItem[];
  separator?: boolean;
}

export interface AdoptionSection {
  menu: string;
  /** Insert immediately AFTER this existing label; null = append at the end. */
  after: string | null;
  /** Replace the anchor row itself instead of inserting after it. */
  replace?: boolean;
  items: AdoptedMenuItem[];
}


export { buildAdoptionSections } from "./catalog";

export function mergeAdoptedMenus<T extends { label?: string; separator?: boolean }>(
  base: Record<string, T[]>,
  sections: AdoptionSection[],
  convert: (item: AdoptedMenuItem) => T,
): Record<string, T[]> {
  const result: Record<string, T[]> = {};
  for (const [menu, rows] of Object.entries(base)) result[menu] = [...rows];
  for (const section of sections) {
    const target = result[section.menu];
    if (!target) continue;
    // Locate the anchor BEFORE removing dead rows, then adjust the insertion
    // index for rows removed ahead of it. This preserves menu order even when
    // the anchor itself is one of the dead rows being replaced.
    const originalIndex = section.after === null
      ? target.length - 1
      : target.findIndex((row) => row.label === section.after);
    const adoptedLeaves = new Set(section.items.filter((i) => !i.submenu).map((i) => i.label));
    const duplicates = new Set(target.filter((row) => adoptedLeaves.has(row.label ?? "")));
    if (section.replace && originalIndex >= 0) duplicates.add(target[originalIndex]);
    let removedBeforeAnchor = 0;
    for (let i = 0; i < originalIndex; i += 1) {
      if (duplicates.has(target[i])) removedBeforeAnchor += 1;
    }
    for (let i = target.length - 1; i >= 0; i -= 1) {
      if (duplicates.has(target[i])) target.splice(i, 1);
    }
    const converted = section.items.map(convert);
    if (originalIndex < 0) {
      target.push(...converted);
      continue;
    }
    const at = originalIndex - removedBeforeAnchor + (section.replace ? 0 : 1);
    target.splice(at, 0, ...converted);
  }
  return result;
}

/** Gap regions on the timeline, used by Close Gap / Go to Gap. */
export function gapRegions(ctx: AdoptionContext): { from: number; to: number; trackId: string }[] {
  const byTrack = new Map<string, ClipRef[]>();
  for (const clip of Object.values(ctx.clips)) {
    if (clip.type === "transition") continue;
    const list = byTrack.get(clip.trackId) ?? [];
    list.push(clip);
    byTrack.set(clip.trackId, list);
  }
  const gaps: { from: number; to: number; trackId: string }[] = [];
  for (const [trackId, list] of byTrack) {
    list.sort((a, b) => a.from - b.from);
    for (let i = 1; i < list.length; i += 1) {
      if (list[i].from > list[i - 1].to + 1) {
        gaps.push({ from: list[i - 1].to, to: list[i].from, trackId });
      }
    }
  }
  gaps.sort((a, b) => a.from - b.from || a.to - b.to);
  return gaps;
}
