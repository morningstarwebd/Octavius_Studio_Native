/**
 * export-workspace/saved-presets.ts — localStorage-backed user presets.
 *
 * Stored values are re-coerced on read, so a stale or hand-edited entry can
 * never inject an illegal pairing into the canonical config.
 */

import { coerceConfig, type ExportConfiguration } from "../render/export/export-config";

export interface SavedPreset {
  name: string;
  config: ExportConfiguration;
}

const SAVED_KEY = "octavius.export.savedPresets";

export function loadSavedPresets(): SavedPreset[] {
  try {
    if (typeof localStorage === "undefined") return [];
    const raw = JSON.parse(localStorage.getItem(SAVED_KEY) ?? "[]") as unknown;
    if (!Array.isArray(raw)) return [];
    return raw.slice(0, 12).flatMap((item): SavedPreset[] => {
      if (!item || typeof item !== "object") return [];
      const row = item as { name?: unknown; config?: unknown };
      return [
        {
          name: typeof row.name === "string" && row.name.trim() ? row.name : "Saved preset",
          config: coerceConfig(row.config),
        },
      ];
    });
  } catch {
    return [];
  }
}

export function persistSavedPresets(presets: SavedPreset[]): void {
  try {
    localStorage.setItem(SAVED_KEY, JSON.stringify(presets));
  } catch {
    // Storage is best-effort; the in-memory preset still applies.
  }
}
