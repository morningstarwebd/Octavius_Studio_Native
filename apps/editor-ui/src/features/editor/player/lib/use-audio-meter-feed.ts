"use client";

/**
 * use-audio-meter-feed.ts — keeps audioDataManager in sync with the engine.
 *
 * audioDataManager.getAudioDataForFrame() only knows about clips registered
 * through setItems() — and NOTHING called setItems, so every meter consumer
 * (timeline dB meter, VerticalTimelineMeter, player audio-bar visualizations)
 * read 512 zeros forever and pinned at -∞. This hook registers every enabled,
 * un-muted clip that carries a playable audio source, together with its
 * display/trim window, so per-frame lookups map to the right segment.
 */

import { useEffect, useMemo } from "react";
import { audioDataManager } from "./audio-data";
import { useEngineSelector } from "../../engine/engine-hooks";
import { selectFps } from "../../engine/selectors";

type EngineClip = {
  id: string;
  type: string;
  trackId: string;
  display: { from: number; to: number };
  trim?: { from: number; to: number };
  details: { src?: unknown; enabled?: unknown; volume?: unknown };
};

type EngineTrack = { id: string; muted?: boolean };

type MeterItem = {
  id: string;
  type: string;
  trackId: string;
  display: { from: number; to: number };
  trim: { from: number; to: number };
  details: Record<string, unknown>;
};

export function useAudioMeterFeed(): MeterItem[] {
  const clips = useEngineSelector(
    (s: { clips?: Record<string, EngineClip> }) => s.clips ?? {},
  ) as Record<string, EngineClip>;
  const tracks = useEngineSelector(
    (s: { tracks?: Record<string, EngineTrack> }) => s.tracks ?? {},
  ) as Record<string, EngineTrack>;
  const fps = useEngineSelector(selectFps);

  // The manager's frame math divides milliseconds by this fps — keep it current.
  useEffect(() => {
    audioDataManager.setAudioDataManager(fps || 30);
  }, [fps]);

  const items = useMemo<MeterItem[]>(() => {
    const result: MeterItem[] = [];
    for (const clip of Object.values(clips)) {
      if (!clip) continue;
      const src = clip.details?.src;
      if (typeof src !== "string" || !src) continue;
      if (clip.details?.enabled === false) continue;
      const track = tracks[clip.trackId];
      if (track?.muted) continue;
      // Only audio clips and videos with audible embedded audio. Videos that
      // went through audio extraction are muted (volume 0) and have a
      // companion audio clip carrying the real source — don't double-count.
      if (clip.type === "audio") {
        // included
      } else if (clip.type === "video") {
        const volume = (clip.details?.volume as number) ?? 100;
        if (volume <= 0) continue;
      } else {
        continue;
      }
      result.push({
        id: clip.id,
        type: clip.type,
        trackId: clip.trackId,
        display: { from: clip.display.from, to: clip.display.to },
        trim: { from: clip.trim?.from ?? 0, to: clip.trim?.to ?? 0 },
        details: { src },
      });
    }
    return result;
  }, [clips, tracks]);

  // setItems re-decodes new sources; only run it when the audible set or its
  // geometry actually changed (id/src/display/trim), not on unrelated edits.
  const signature = useMemo(
    () =>
      items
        .map(
          (i) =>
            `${i.id}:${i.details.src}:${i.display.from}:${i.display.to}:${i.trim.from}:${i.trim.to}`,
        )
        .join("|"),
    [items],
  );

  useEffect(() => {
    // Fire-and-forget: AudioData decode is async; meters pick it up as soon
    // as decoding finishes.
    audioDataManager.setItems(items as Parameters<typeof audioDataManager.setItems>[0]);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [signature]);

  return items;
}
