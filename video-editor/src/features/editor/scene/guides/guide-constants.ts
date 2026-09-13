/**
 * scene/guides/guide-constants.ts — Defaults & preset registries
 */

import type {
  PreviewGuideState,
  SafeZonePreset,
} from "./types";

// ── Precise golden ratio constants (§3 correction) ──────────────────────────

export const PHI = 1.618033988749895;
export const GOLDEN_A = 1 / (PHI * PHI); // ≈ 0.38196601125
export const GOLDEN_B = 1 / PHI; // ≈ 0.61803398875

// ── Default state (§10 hierarchical model) ──────────────────────────────────

export const DEFAULT_GUIDE_STATE: PreviewGuideState = {
  visible: true,

  composition: {
    enabled: false,
    type: "none",
    opacity: 0.55,
    lineWidth: 1,
    color: "rgba(255,255,255,0.85)",
  },

  aspectRatio: {
    enabled: false,
    preset: null,
    ratio: null,
    customRatio: null,
    maskOpacity: 0.45,
    borderEnabled: true,
  },

  safeZone: {
    enabled: false,
    presetId: null,
    visibleKinds: {
      action: true,
      title: true,
      subtitle: false,
      platform: false,
    },
    opacity: 0.55,
  },

  customOverlay: {
    enabled: false,
    assetId: null,
    resolvedUrl: null,
    opacity: 1,
    scale: 1,
    position: { x: 0.5, y: 0.5 },
  },
};

// ── Aspect ratio presets (§4 correction: 2.39:1 lives here) ─────────────────

export interface AspectPresetDef {
  id: string;
  label: string;
  ratio: number;
}

export const ASPECT_PRESETS: AspectPresetDef[] = [
  { id: "16:9", label: "16:9 Landscape", ratio: 16 / 9 },
  { id: "9:16", label: "9:16 Vertical", ratio: 9 / 16 },
  { id: "1:1", label: "1:1 Square", ratio: 1 },
  { id: "4:5", label: "4:5 Portrait", ratio: 4 / 5 },
  { id: "2:3", label: "2:3 Portrait / Photo", ratio: 2 / 3 },
  { id: "2.39:1", label: "2.39:1 Cinematic", ratio: 2.39 },
];

export function aspectPresetById(id: string | null): AspectPresetDef | undefined {
  if (!id) return undefined;
  return ASPECT_PRESETS.find((p) => p.id === id);
}

// ── Safe zone presets (§18 platform presets, extensible registry) ───────────

function rect(x: number, y: number, w: number, h: number) {
  return { x, y, w, h };
}

/**
 * Generic broadcast safe zones (SMPTE-inspired):
 *  action ~93%, title ~90%. Subtitle band at bottom.
 *  These are then specialized per platform below.
 */
const GENERIC_PRESET: SafeZonePreset = {
  id: "generic",
  name: "Generic Broadcast",
  zones: {
    action: rect(0.035, 0.035, 0.93, 0.93),
    title: rect(0.1, 0.1, 0.8, 0.8),
    subtitle: rect(0.1, 0.82, 0.8, 0.13),
  },
};

const YOUTUBE_PRESET: SafeZonePreset = {
  id: "youtube",
  name: "YouTube",
  platform: "YouTube",
  zones: {
    action: rect(0.035, 0.035, 0.93, 0.93),
    title: rect(0.1, 0.08, 0.8, 0.78),
    subtitle: rect(0.1, 0.82, 0.8, 0.13),
    // platform UI exclusion: bottom controls + top-right cards area excluded from title
    platform: rect(0.02, 0.02, 0.96, 0.9),
  },
};

const YOUTUBE_SHORTS_PRESET: SafeZonePreset = {
  id: "youtube-shorts",
  name: "YouTube Shorts (9:16)",
  platform: "YouTube",
  aspectRatio: 9 / 16,
  zones: {
    action: rect(0.05, 0.04, 0.9, 0.92),
    title: rect(0.08, 0.08, 0.84, 0.72),
    subtitle: rect(0.08, 0.82, 0.84, 0.12),
    platform: rect(0.04, 0.04, 0.92, 0.88),
  },
};

const TIKTOK_PRESET: SafeZonePreset = {
  id: "tiktok",
  name: "TikTok / Reels (9:16)",
  platform: "TikTok",
  aspectRatio: 9 / 16,
  zones: {
    action: rect(0.05, 0.05, 0.9, 0.9),
    title: rect(0.08, 0.12, 0.84, 0.68),
    subtitle: rect(0.08, 0.78, 0.84, 0.14),
    platform: rect(0.03, 0.03, 0.94, 0.86),
  },
};

const NETFLIX_PRESET: SafeZonePreset = {
  id: "netflix",
  name: "Netflix (Title / Subtitle Safe)",
  platform: "Netflix",
  zones: {
    action: rect(0.035, 0.035, 0.93, 0.93),
    title: rect(0.08, 0.08, 0.84, 0.84),
    subtitle: rect(0.12, 0.84, 0.76, 0.1),
  },
};

const INSTAGRAM_PRESET: SafeZonePreset = {
  id: "instagram",
  name: "Instagram (4:5 / 1:1)",
  platform: "Instagram",
  zones: {
    action: rect(0.04, 0.04, 0.92, 0.92),
    title: rect(0.08, 0.08, 0.84, 0.84),
    subtitle: rect(0.08, 0.8, 0.84, 0.14),
    platform: rect(0.02, 0.02, 0.96, 0.92),
  },
};

export const SAFE_ZONE_PRESETS: SafeZonePreset[] = [
  GENERIC_PRESET,
  YOUTUBE_PRESET,
  YOUTUBE_SHORTS_PRESET,
  TIKTOK_PRESET,
  INSTAGRAM_PRESET,
  NETFLIX_PRESET,
];

export function safeZonePresetById(id: string | null): SafeZonePreset | undefined {
  if (!id) return undefined;
  return SAFE_ZONE_PRESETS.find((p) => p.id === id);
}
