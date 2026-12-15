"use client";

/** Named workspace snapshots: visibility + workspace id (split sizes are not captured). */

import type { PanelVisibility } from "../panel-visibility-context";

const KEY = "octavius.workspaces.v1";

export interface SavedWorkspace {
  name: string;
  workspace: string;
  panelVisibility: Partial<PanelVisibility>;
}

const PANEL_KEYS = new Set(["projectPanel", "effectControls", "preview", "sourceMonitor", "audioMeters", "keyframePanel", "timeline", "videoScopes", "rotoscopePanel", "aiChat"]);
// The Source Monitor panel returned in Phase 1: `sourceMonitor` is a live
// panel key again (default visible). No legacy keys remain to strip.
const LEGACY_PANEL_KEYS = new Set<string>();
function isVisibility(v: unknown): v is Partial<PanelVisibility> {
  if (!v || typeof v !== "object" || Array.isArray(v)) return false;
  return Object.entries(v as Record<string, unknown>).every(([k, val]) => (PANEL_KEYS.has(k) || LEGACY_PANEL_KEYS.has(k)) && typeof val === "boolean");
}
function stripLegacyVisibility(v: Partial<PanelVisibility>): Partial<PanelVisibility> {
  // No legacy keys left to strip; kept as the single read-side normalizer.
  return v;
}
let storageError = false;
export function clearStorageError(): void { storageError = false; }
export function hadStorageError(): boolean { return storageError; }
function write(next: SavedWorkspace[]): void {
  if (typeof localStorage === "undefined") { storageError = true; return; }
  try { localStorage.setItem(KEY, JSON.stringify(next)); storageError = false; }
  catch { storageError = true; }
}

export function listWorkspaces(): SavedWorkspace[] {
  if (typeof localStorage === "undefined") return [];
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    if (!Array.isArray(raw)) return [];
    return raw
      .filter((w: any) => typeof w?.name === "string" && typeof w?.workspace === "string" && isVisibility(w.panelVisibility))
      .map((w: any) => ({ ...w, panelVisibility: stripLegacyVisibility(w.panelVisibility) }));
  } catch { return []; }
}

export function saveWorkspace(name: string, workspace: string, panelVisibility: Partial<PanelVisibility>): SavedWorkspace[] {
  const all = listWorkspaces().filter((w) => w.name !== name);
  const next = [...all, { name, workspace, panelVisibility: { ...panelVisibility } }];
  write(next);
  return next;
}

export function deleteWorkspace(name: string): SavedWorkspace[] {
  const next = listWorkspaces().filter((w) => w.name !== name);
  write(next);
  return next;
}

export function getWorkspace(name: string): SavedWorkspace | null {
  return listWorkspaces().find((w) => w.name === name) ?? null;
}
