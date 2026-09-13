"use client";

/**
 * presets-store — user preset library (Phase 7)
 *
 * Phase 7 persistence: localStorage (global across projects) as v1. The plan
 * calls for engine Project persistence in a later iteration; this keeps the
 * Phase 7 gate (save/round-trip + UI) achievable without a Project schema
 * migration this phase. The API is intentionally compatible with a future
 * engine-backed implementation (save returns a preset id, list is the source).
 */

import type { EasingPresetRef } from "../engine/keyframe-engine";

export interface SavedCurvePreset {
  id: string;
  name: string;
  curve: EasingPresetRef;
  createdAt: number;
}

const STORAGE_KEY = "octavius:user-curve-presets:v1";

function loadAll(): SavedCurvePreset[] {
  try {
    const raw = typeof window !== "undefined" ? window.localStorage.getItem(STORAGE_KEY) : null;
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((p) => p && typeof p.id === "string" && p.curve && typeof p.curve.id === "string");
  } catch {
    return [];
  }
}

function saveAll(list: SavedCurvePreset[]): void {
  try {
    if (typeof window === "undefined") return;
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(list));
  } catch {}
}

export function listUserPresets(): SavedCurvePreset[] {
  return loadAll();
}

export function saveUserPreset(name: string, curve: EasingPresetRef): SavedCurvePreset {
  const all = loadAll();
  const entry: SavedCurvePreset = {
    id: `user_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
    name: name.trim() || curve.id,
    curve: { ...curve },
    createdAt: Date.now(),
  };
  all.unshift(entry);
  saveAll(all);
  return entry;
}

export function deleteUserPreset(id: string): void {
  const all = loadAll().filter((p) => p.id !== id);
  saveAll(all);
}

export function getUserPreset(id: string): SavedCurvePreset | undefined {
  return loadAll().find((p) => p.id === id);
}
