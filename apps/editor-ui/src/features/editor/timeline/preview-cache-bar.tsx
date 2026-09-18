"use client";

/**
 * timeline/preview-cache-bar.tsx
 *
 * Premiere-style red/yellow/green render status bar.
 *
 * V1: per-clip. Each visible clip paints a band of color based on
 *     `useClipCache` status.
 * V2: per-segment. Continuous bands computed from the segment cache
 *     instead of per clip.
 *
 * The bar sits between the ruler and the first track row, 4 px tall.
 *
 * Phase 1: Tier selector UI with auto-tiering based on timeline
 * duration and clip density.
 */

import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useEngineSelector } from "../engine/engine-provider";
import { useEngineClips } from "../engine/engine-hooks";
import { selectDuration } from "../engine/selectors";
import {
  subscribePreviewCacheStatus,
  getPersistedEntries,
  previewCache,
  getCurrentTier,
  setCurrentTier,
} from "../render/preview-cache/manager";
import { hashClip } from "../render/preview-cache/hash";
import type { PreviewCacheStatus } from "../render/preview-cache/types";
import { autoTier, TIER_CONFIG, type PreviewTier } from "../render/preview-cache/preview-tiers";

interface PreviewCacheBarProps {
  scrollLeft: number;
  pixelsPerMs: number;
  trackLabelWidth: number;
  renderProgress?: {
    fraction: number;
    startMs: number;
    endMs: number;
  } | null;
}

const BAR_HEIGHT = 4;

const colorForStatus = (s: PreviewCacheStatus): string => {
  switch (s) {
    case "green":
      return "rgba(34,197,94,0.95)";
    case "yellow":
      return "rgba(234,179,8,0.95)";
    case "red":
    default:
      return "rgba(239,68,68,0.95)";
  }
};

/**
 * Tier selector dropdown for preview quality.
 */
const TierSelector: React.FC<{
  tier: PreviewTier;
  onChange: (tier: PreviewTier) => void;
}> = ({ tier, onChange }) => {
  const tiers: PreviewTier[] = ["proxy", "low", "medium", "high"];
  const tierLabels: Record<PreviewTier, string> = {
    proxy: "Proxy (480p)",
    low: "Low (480p)",
    medium: "Medium (720p)",
    high: "High (1080p)",
    export: "Export (1080p)",
  };

  return (
    <select
      value={tier}
      onChange={(e) => onChange(e.target.value as PreviewTier)}
      className="bg-[#1a1b1e] text-[#a1a1aa] text-[10px] px-1.5 py-0.5 rounded border border-border/30 outline-none hover:border-border/60 cursor-pointer"
      title="Preview quality tier"
    >
      {tiers.map((t) => (
        <option key={t} value={t}>
          {tierLabels[t]}
        </option>
      ))}
    </select>
  );
};

export const PreviewCacheBar: React.FC<PreviewCacheBarProps> = ({
  scrollLeft,
  pixelsPerMs,
  trackLabelWidth,
  renderProgress,
}) => {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [canvasWidth, setCanvasWidth] = useState(0);
  const clips = useEngineClips();
  const grading = useEngineSelector((s) => s.globalGrading);
  // Animated state is part of the clip cache identity — without it the status
  // bar kept showing a bake as "fresh" after its keyframes changed.
  const keyframesByClip = useEngineSelector((s) => s.keyframesByClip);
  const rootSequenceId = useEngineSelector((s) => s.rootSequenceId);
  const duration = useEngineSelector(selectDuration);

  // Tier state — initialized from manager, auto-tiered on mount
  const [tier, setTier] = useState<PreviewTier>(() => getCurrentTier());
  const autoTierAppliedRef = useRef(false);

  // Auto-tier on first mount based on timeline properties
  useEffect(() => {
    if (autoTierAppliedRef.current) return;
    if (duration > 0 && clips.length > 0) {
      const suggested = autoTier(duration, clips.length);
      if (suggested !== tier) {
        setTier(suggested);
        setCurrentTier(suggested);
      }
      autoTierAppliedRef.current = true;
    }
  }, [duration, clips.length, tier]);

  const handleTierChange = useCallback((newTier: PreviewTier) => {
    setTier(newTier);
    setCurrentTier(newTier);
  }, []);

  // Reactive tick — triggers re-render when cache entries change.
  const [tick, setTick] = useState(0);
  useEffect(() => subscribePreviewCacheStatus(() => { setTick((t) => t + 1); }), []);

  // Clean up orphaned cache entries when clips change (debounced).
  // This removes old segments/clips from localStorage that no longer
  // overlap any current clip, preventing stale green bars.
  // We use a serialized key of clip IDs + time ranges to avoid
  // re-triggering on reference identity changes.
  const clipKey = useMemo(
    () => clips.map((c) => `${c.id}:${c.display.from}-${c.display.to}`).join("|"),
    [clips],
  );
  useEffect(() => {
    const timer = setTimeout(() => {
      const ranges = clips.map((c) => ({
        from: c.display.from,
        to: c.display.to,
      }));
      void previewCache.cleanupOrphanedEntries(rootSequenceId, ranges);
    }, 500);
    return () => clearTimeout(timer);
  }, [clipKey, rootSequenceId]);

  // When render completes (renderProgress goes from non-null → null),
  // bump tick to force statuses recalculation so green band appears
  // immediately instead of flashing red.
  const prevRenderProgressRef = useRef(renderProgress);
  useEffect(() => {
    if (prevRenderProgressRef.current != null && renderProgress == null) {
      setTick((t) => t + 1);
    }
    prevRenderProgressRef.current = renderProgress;
  }, [renderProgress]);

  // Measure container width so the canvas matches the visible area.
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const ro = new ResizeObserver(([entry]) => {
      const w = Math.floor(entry.contentRect.width);
      if (w > 0) setCanvasWidth(w);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const statuses = useMemo(() => {
    const persisted = getPersistedEntries();
    void tick;
    type Band = { from: number; to: number; status: PreviewCacheStatus };

    // Build a union of all current clip time ranges so we can filter
    // out orphaned segment entries (from deleted clips / old sessions).
    const clipRanges: Array<{ from: number; to: number }> = clips.map((c) => ({
      from: c.display.from,
      to: c.display.to,
    }));
    const overlapsAnyClip = (from: number, to: number) =>
      clipRanges.some((r) => r.from < to && r.to > from);

    const segBands: Band[] = [];
    const segOccupied: Array<{ from: number; to: number }> = [];
    for (const e of Object.values(persisted)) {
      if (e.rootSequenceId !== rootSequenceId) continue;
      if (e.kind !== 'segment') continue;
      if (e.status !== 'fresh') continue;
      // Skip orphaned segments that don't overlap any current clip.
      if (!overlapsAnyClip(e.startMs, e.endMs)) continue;
      segBands.push({ from: e.startMs, to: e.endMs, status: 'green' });
      segOccupied.push({ from: e.startMs, to: e.endMs });
    }
    const inSegment = (from: number, to: number) =>
      segOccupied.some((s) => s.from <= from && s.to >= to);
    const out: Band[] = [...segBands];
    // For each clip, check if the clip is fully covered by the UNION
    // of V2 segment entries.  If so, skip the per-clip band entirely
    // - the V2 segment band is the source of truth and should not be
    // overwritten by a stale V1 clip-cache band.  This fixes the
    // yellow band at transition regions: previously, a clip that
    // straddled a V2 segment boundary (e.g. clip A [0,5] with
    // segments [0,4.5] and [4.5,5.5]) would get a per-clip band
    // that overwrote the V2 transition segment band with yellow
    // from a stale V1 clip-cache entry.
    const clipCoveredBySegments = (from: number, to: number): boolean => {
      // Walk all segments and check if every ms in [from, to] is
      // covered by at least one segment.
      const sorted = [...segOccupied].sort((a, b) => a.from - b.from);
      let cursor = from;
      for (const s of sorted) {
        if (s.from > cursor) return false; // gap
        if (s.to >= to) return true; // covers the rest
        cursor = Math.max(cursor, s.to);
      }
      return false;
    };
    for (const clip of clips) {
      if (clipCoveredBySegments(clip.display.from, clip.display.to)) continue;
      const hashes = hashClip(clip, grading, keyframesByClip);
      const expected = `${hashes.effectHash}:${hashes.gradingHash}:${hashes.rotoscopeVersion}`;
      let status: PreviewCacheStatus = 'red';
      for (const e of Object.values(persisted)) {
        if (e.rootSequenceId !== rootSequenceId) continue;
        if (e.compositionHash !== expected) continue;
        if (e.kind === 'clip' && e.clipId !== clip.id) continue;
        if (e.status === 'fresh') { status = 'green'; break; }
        status = 'yellow';
      }
      const details = (clip.details as Record<string, unknown> | undefined) ?? {};
      const liveCacheId = (details.previewCacheId as string | null | undefined) ?? null;
      if (liveCacheId && status === 'red') status = 'yellow';
      out.push({ from: clip.display.from, to: clip.display.to, status });
    }
    out.sort((a, b) => a.from - b.from);
    return out;
  }, [clips, grading, rootSequenceId, tick, keyframesByClip]);

  const draw = useCallback(() => {
    const canvas = canvasRef.current;
    if (!canvas || canvasWidth <= 0) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = canvasWidth * dpr;
    canvas.height = BAR_HEIGHT * dpr;
    canvas.style.width = `${canvasWidth}px`;
    canvas.style.height = `${BAR_HEIGHT}px`;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, canvasWidth, BAR_HEIGHT);

    // Draw status bands (red/yellow/green) for cached state.
    for (const s of statuses) {
      const x = s.from * pixelsPerMs - scrollLeft;
      const wpx = Math.max(0, (s.to - s.from) * pixelsPerMs);
      if (x + wpx < 0 || x > canvasWidth) continue;
      ctx.fillStyle = colorForStatus(s.status);
      ctx.fillRect(x, 0, wpx, BAR_HEIGHT);
    }

    // Draw render progress sweep — a bright green bar that overlays the
    // status bands to show rendering progress as a loader.
    if (renderProgress != null && renderProgress.fraction > 0) {
      const x1 = renderProgress.startMs * pixelsPerMs - scrollLeft;
      const x2 = renderProgress.endMs * pixelsPerMs - scrollLeft;
      const rangeWidth = Math.max(0, x2 - x1);
      const sweepWidth = rangeWidth * Math.min(1, renderProgress.fraction);
      if (sweepWidth > 0) {
        // Dim the underlying status bands in the render range.
        ctx.fillStyle = "rgba(0,0,0,0.4)";
        ctx.fillRect(x1, 0, rangeWidth, BAR_HEIGHT);
        // Draw the bright green sweep.
        ctx.fillStyle = "rgba(34,197,94,1)";
        ctx.fillRect(x1, 0, sweepWidth, BAR_HEIGHT);
      }
    }
  }, [statuses, scrollLeft, pixelsPerMs, canvasWidth, renderProgress]);

  useEffect(() => { draw(); }, [draw]);

  return (
    <div
      ref={containerRef}
      className="shrink-0 bg-[#0e0f10] flex items-center"
      style={{
        width: "100%",
        height: `${BAR_HEIGHT}px`,
      }}
    >
      {trackLabelWidth > 0 && (
        <div
          className="bg-[#151619] border-r border-border/35 shrink-0 flex items-center justify-end pr-1"
          style={{ width: `${trackLabelWidth}px`, height: `${BAR_HEIGHT}px` }}
        >
          <TierSelector tier={tier} onChange={handleTierChange} />
        </div>
      )}
      <canvas
        ref={canvasRef}
        style={{ display: "block", flex: 1, height: `${BAR_HEIGHT}px` }}
      />
    </div>
  );
};
