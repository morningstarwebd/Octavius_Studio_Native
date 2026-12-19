/**
 * settings/app-preferences.ts
 *
 * Global, project-independent application preferences. This is the single store
 * for settings that are not owned by a more specific infrastructure module:
 * preview quality already owns `octavius.preview.quality`, and shortcuts own
 * `octavius.shortcuts.v1`; neither is duplicated here.
 *
 * Stored values are untrusted. Parsing is fail-safe per field, keeps unknown
 * persisted keys, and migrates version 1 records without discarding data.
 */

import {
  coerceRenderingProfile,
  DEFAULT_RENDERING_PROFILE,
  getPreviewQuality,
  setPreviewQuality,
  type PreviewQualityMode,
  type RenderingProfile,
} from "../player/preview-quality";

export type { RenderingProfile } from "../player/preview-quality";

export const APP_PREFERENCES_KEY = "octavius.app-preferences.v2";
export const APP_PREFERENCES_VERSION = 2;

const QUALITY_MODES: readonly PreviewQualityMode[] = [
  "performance",
  "balanced",
  "quality",
  "full",
];

export interface AppPreferences {
  version: number;
  timeline: { snapByDefault: boolean };
  /** Working precision for preview and newly-created export configurations. */
  rendering: { profile: RenderingProfile };
  /** Unknown or future fields are preserved verbatim across migrations. */
  [key: string]: unknown;
}

export const DEFAULT_APP_PREFERENCES: AppPreferences = {
  version: APP_PREFERENCES_VERSION,
  timeline: { snapByDefault: true },
  rendering: { profile: DEFAULT_RENDERING_PROFILE },
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function parseAppPreferences(raw: unknown): AppPreferences {
  const base: AppPreferences = {
    ...DEFAULT_APP_PREFERENCES,
    timeline: { ...DEFAULT_APP_PREFERENCES.timeline },
    rendering: { ...DEFAULT_APP_PREFERENCES.rendering },
  };
  if (!isRecord(raw)) return base;

  // Preserve everything we do not own before applying typed defaults.
  const preserved: Record<string, unknown> = { ...raw };
  const version = typeof raw.version === "number" && Number.isFinite(raw.version) ? raw.version : 0;

  // v1 stored the snap flag at the top level. Migrate it into the v2 shape but
  // leave the original key in `legacy` so a downgrade cannot lose the value.
  const legacySnap = typeof raw.snapByDefault === "boolean" ? raw.snapByDefault : undefined;
  const rawTimeline = isRecord(raw.timeline) ? raw.timeline : {};
  const rawRendering = isRecord(raw.rendering) ? raw.rendering : {};
  const snap = typeof rawTimeline.snapByDefault === "boolean"
    ? rawTimeline.snapByDefault
    : legacySnap;
  if (snap !== undefined && version < 2) {
    preserved.legacy = { ...(isRecord(preserved.legacy) ? preserved.legacy : {}), snapByDefault: snap };
  }

  return {
    ...preserved,
    version: APP_PREFERENCES_VERSION,
    timeline: { snapByDefault: snap === undefined ? base.timeline.snapByDefault : snap },
    rendering: {
      ...rawRendering,
      profile: coerceRenderingProfile(rawRendering.profile),
    },
  };
}

let current: AppPreferences = readStored();
const listeners = new Set<() => void>();

function storage(): Storage | null {
  try {
    return typeof window === "undefined" ? null : window.localStorage;
  } catch {
    return null;
  }
}

function readStored(): AppPreferences {
  const store = storage();
  if (!store) return parseAppPreferences(null);
  try {
    const raw = store.getItem(APP_PREFERENCES_KEY);
    return parseAppPreferences(raw ? JSON.parse(raw) : null);
  } catch {
    return parseAppPreferences(null);
  }
}

export function getAppPreferences(): AppPreferences {
  return current;
}

export function subscribeAppPreferences(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function publish(next: AppPreferences): void {
  current = next;
  const store = storage();
  try {
    store?.setItem(APP_PREFERENCES_KEY, JSON.stringify(next));
  } catch {
    /* storage unavailable — in-memory truth still holds for this session */
  }
  for (const listener of listeners) listener();
}

export function updateAppPreferences(patch: Partial<AppPreferences>): void {
  publish(parseAppPreferences({ ...current, ...patch }));
}

export function resetAppPreferences(): void {
  publish(parseAppPreferences(null));
}

export function readPlaybackQuality(): PreviewQualityMode {
  return getPreviewQuality();
}

export function setPlaybackQuality(quality: PreviewQualityMode): void {
  if (!QUALITY_MODES.includes(quality)) return;
  setPreviewQuality(quality);
  updateAppPreferences({
    playback: { ...((current.playback as object | undefined) ?? {}), quality },
  });
}

export function getRenderingProfile(): RenderingProfile {
  return current.rendering.profile;
}

export function setRenderingProfile(profile: RenderingProfile): void {
  const coerced = coerceRenderingProfile(profile);
  if (coerced === current.rendering.profile) return;
  updateAppPreferences({
    rendering: { ...current.rendering, profile: coerced },
  });
}

export function setSnapByDefault(value: boolean): void {
  updateAppPreferences({ timeline: { ...current.timeline, snapByDefault: value } });
}
