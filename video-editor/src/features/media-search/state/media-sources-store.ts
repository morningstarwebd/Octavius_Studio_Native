"use client";

import { create } from "zustand";

// Session-only BYOK store — never persisted (mirrors ai-store policy).
// Keys live in memory, travel per-request to /api/media-search, and are discarded server-side.

export type MediaProviderId = "pexels";

export interface MediaProviderConfig {
  id: MediaProviderId;
  label: string;
  keyHelpUrl: string;
  tutorialUrl: string;
  hint: string;
}

export const MEDIA_PROVIDER_CONFIGS: Record<MediaProviderId, MediaProviderConfig> = {
  pexels: {
    id: "pexels",
    label: "Pexels",
    keyHelpUrl: "https://www.pexels.com/api/",
    tutorialUrl: "https://www.pexels.com/api/documentation/",
    hint: "Paste your Pexels API key. Free, no watermark on downloaded files. Key stays in memory for this session only.",
  },
};

interface MediaSourcesState {
  keys: Partial<Record<MediaProviderId, string>>;
  setKey: (id: MediaProviderId, key: string) => void;
  clearKey: (id: MediaProviderId) => void;
  clearAll: () => void;
  getKey: (id: MediaProviderId) => string | null;
  hasKey: (id: MediaProviderId) => boolean;
}

export const useMediaSourcesStore = create<MediaSourcesState>((set, get) => ({
  keys: {},
  setKey: (id, key) => set((s) => ({ keys: { ...s.keys, [id]: key } })),
  clearKey: (id) =>
    set((s) => {
      const next = { ...s.keys };
      delete next[id];
      return { keys: next };
    }),
  clearAll: () => set({ keys: {} }),
  getKey: (id) => get().keys[id] ?? null,
  hasKey: (id) => Boolean(get().keys[id]?.trim()),
}));

export function getMediaProviderKey(id: MediaProviderId): string | null {
  return useMediaSourcesStore.getState().getKey(id);
}
