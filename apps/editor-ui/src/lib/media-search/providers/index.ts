import type { MediaProvider } from "../types";
import { pexelsProvider } from "./pexels";

// Registry — add future providers here (YouTube, etc.) and they auto-appear in UI + agent.
export const allMediaProviders: MediaProvider[] = [pexelsProvider];

export const mediaProviderById = new Map<string, MediaProvider>(
  allMediaProviders.map((p) => [p.id, p]),
);

export function getMediaProvider(id: string): MediaProvider | undefined {
  return mediaProviderById.get(id);
}

export function selectMediaProviders(
  intentProviderIds: string[] | undefined,
  available: MediaProvider[] = allMediaProviders,
): MediaProvider[] {
  if (!intentProviderIds?.length) return [...available];
  const wanted = new Set(intentProviderIds.map((s) => s.toLowerCase()));
  const picked = available.filter((p) => wanted.has(p.id.toLowerCase()));
  return picked.length ? picked : [...available];
}
